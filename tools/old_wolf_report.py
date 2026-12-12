#!/usr/bin/env python3
"""Summarize Old Wolf DirectStorage logs and paired timeline captures."""

from __future__ import annotations

import argparse
import json
import math
import statistics
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable


@dataclass(frozen=True)
class Request:
    lane: int
    seq: int
    source: int
    offset: int
    source_bytes: int
    destination_bytes: int
    options: int
    enqueued: int
    submitted: int
    started: int
    done: int
    result: int
    destination: int = 0
    page_offset: int = 0
    hash_enqueued: int = 0
    hash_submitted: int = 0
    early: bool = False
    service_ns: int = 0
    file_wait_ns: int = 0
    file_read_ns: int = 0
    inflate_ns: int = 0
    bcpack_ns: int = 0
    destination_ns: int = 0
    submit_delay_ns: int = 0
    queue_delay_ns: int = 0

    @property
    def submit_ms(self) -> int:
        return max(0, self.submitted - self.enqueued)

    @property
    def queue_ms(self) -> int:
        return max(0, self.started - self.submitted)

    @property
    def service_ms(self) -> int:
        return max(0, self.done - self.started)

    @property
    def total_ms(self) -> int:
        return max(0, self.done - self.enqueued)


@dataclass(frozen=True)
class Status:
    array: int
    index: int | None
    seq: int
    enqueued: int
    written: int
    lane: int | None


@dataclass(frozen=True)
class Poll:
    array: int
    index: int | None
    written: int
    seen: int


@dataclass
class Run:
    requests: list[Request]
    statuses: list[Status]
    polls: list[Poll]
    files: dict[int, str]
    mappings: list[list[int]]


def number(value: str, *, hex_value: bool = False) -> int:
    return int(value, 16 if hex_value else 10)


def parse_log(path: Path) -> Run:
    requests: list[Request] = []
    statuses: list[Status] = []
    polls: list[Poll] = []
    files: dict[int, str] = {}
    mappings: list[list[int]] = []
    with path.open("r", encoding="utf-8", errors="replace") as log:
        for line_no, line in enumerate(log, 1):
            fields = line.rstrip("\r\n").split("\t")
            if not fields or not fields[0]:
                continue
            try:
                if fields[0] == "R" and len(fields) >= 13:
                    requests.append(Request(
                        lane=number(fields[1]), seq=number(fields[2]),
                        source=number(fields[3], hex_value=True), offset=number(fields[4]),
                        source_bytes=number(fields[5]), destination_bytes=number(fields[6]),
                        options=number(fields[7], hex_value=True), enqueued=number(fields[8]),
                        submitted=number(fields[9]), started=number(fields[10]),
                        done=number(fields[11]), result=number(fields[12], hex_value=True),
                        destination=number(fields[13], hex_value=True) if len(fields) >= 18 else 0,
                        page_offset=number(fields[14]) if len(fields) >= 18 else 0,
                        hash_enqueued=number(fields[15], hex_value=True) if len(fields) >= 18 else 0,
                        hash_submitted=number(fields[16], hex_value=True) if len(fields) >= 18 else 0,
                        early=bool(number(fields[17])) if len(fields) >= 18 else False,
                        service_ns=number(fields[18]) if len(fields) >= 26 else 0,
                        file_wait_ns=number(fields[19]) if len(fields) >= 26 else 0,
                        file_read_ns=number(fields[20]) if len(fields) >= 26 else 0,
                        inflate_ns=number(fields[21]) if len(fields) >= 26 else 0,
                        bcpack_ns=number(fields[22]) if len(fields) >= 26 else 0,
                        destination_ns=number(fields[23]) if len(fields) >= 26 else 0,
                        submit_delay_ns=number(fields[24]) if len(fields) >= 26 else 0,
                        queue_delay_ns=number(fields[25]) if len(fields) >= 26 else 0,
                    ))
                elif fields[0] == "S" and len(fields) >= 5:
                    if len(fields) >= 7:  # indexed schema
                        statuses.append(Status(number(fields[1], hex_value=True), number(fields[2]),
                                               number(fields[3]), number(fields[4]), number(fields[5]),
                                               number(fields[6])))
                    else:  # legacy schema
                        statuses.append(Status(number(fields[1], hex_value=True), None,
                                               number(fields[2]), number(fields[3]), number(fields[4]), None))
                elif fields[0] == "P" and len(fields) >= 4:
                    if len(fields) >= 5:  # indexed schema
                        polls.append(Poll(number(fields[1], hex_value=True), number(fields[2]),
                                          number(fields[3]), number(fields[4])))
                    else:  # legacy schema
                        polls.append(Poll(number(fields[1], hex_value=True), None,
                                          number(fields[2]), number(fields[3])))
                elif fields[0] == "F" and len(fields) >= 3:
                    files[number(fields[1], hex_value=True)] = "\t".join(fields[2:])
                elif fields[0] == "M" and len(fields) >= 17:
                    mappings.append([number(value) for value in fields[2:17]])
            except (ValueError, IndexError) as error:
                raise ValueError(f"{path}:{line_no}: malformed {fields[0]} row: {error}") from error
    return Run(requests, statuses, polls, files, mappings)


def percentile(values: Iterable[float], p: float) -> float | None:
    ordered = sorted(values)
    if not ordered:
        return None
    at = (len(ordered) - 1) * p
    low = math.floor(at)
    high = math.ceil(at)
    if low == high:
        return ordered[low]
    return ordered[low] + (ordered[high] - ordered[low]) * (at - low)


def ms_stats(values: Iterable[float]) -> str:
    data = list(values)
    if not data:
        return "n/a"
    return f"p50 {statistics.median(data):.1f} / p95 {percentile(data, .95):.1f} / max {max(data):.1f} ms"


def status_metrics(run: Run) -> tuple[list[float], list[float], int]:
    polls = {(p.array, p.index, p.written): p.seen for p in run.polls}
    batches: list[float] = []
    poll_delays: list[float] = []
    covered = 0
    lanes: dict[int, list[Status]] = defaultdict(list)
    for status in run.statuses:
        if status.lane is not None:
            lanes[status.lane].append(status)
        seen = polls.get((status.array, status.index, status.written))
        if seen is not None:
            poll_delays.append(max(0, seen - status.written))
    requests: dict[int, list[Request]] = defaultdict(list)
    for request in run.requests:
        requests[request.lane].append(request)
    for lane, ordered in lanes.items():
        previous = -1
        lane_requests = requests.get(lane, [])
        for status in sorted(ordered, key=lambda item: item.seq):
            batch = [r for r in lane_requests if previous < r.seq < status.seq]
            if batch:
                covered += len(batch)
                last_request = max(r.done for r in batch)
                batches.append(max(0, status.written - last_request))
            previous = status.seq
    return batches, poll_delays, covered


def report_run(label: str, path: Path) -> None:
    run = parse_log(path)
    requests = run.requests
    print(f"[{label}] {path}")
    if not requests:
        print("  no request rows")
        return
    first = min(r.enqueued for r in requests)
    last = max(r.done for r in requests)
    disk_bytes = sum(r.source_bytes for r in requests if r.result == 0 and not (r.options & (1 << 22)))
    destination_bytes = sum(r.destination_bytes for r in requests if r.result == 0)
    seconds = max(0.001, (last - first) / 1000)
    failures = sum(r.result != 0 for r in requests)
    print(f"  requests: {len(requests)} ({failures} failed), HDD source: {disk_bytes / (1 << 20):.1f} MiB, "
          f"destination writes: {destination_bytes / (1 << 20):.1f} MiB")
    print(f"  observed-window HDD throughput: {disk_bytes / (1 << 20) / seconds:.2f} MiB/s; window {seconds:.1f} s")
    print(f"  submit delay: {ms_stats(r.submit_ms for r in requests)}")
    print(f"  worker queue: {ms_stats(r.queue_ms for r in requests)}")
    print(f"  read/decode/write: {ms_stats(r.service_ms for r in requests)}")
    print(f"  enqueue-to-complete: {ms_stats(r.total_ms for r in requests)}")
    measured = [r for r in requests if r.service_ns]
    if measured:
        print("  precise request stages (p50 / p95 / max):")
        for label, field in (
            ("direct-path permit wait", "file_wait_ns"),
            ("file read", "file_read_ns"),
            ("zlib inflate", "inflate_ns"),
            ("BCPack decode", "bcpack_ns"),
            ("destination bookkeeping", "destination_ns"),
        ):
            print(f"    {label}: {ms_stats(getattr(r, field) / 1e6 for r in measured)}")
        print(f"    precise submit delay: {ms_stats(r.submit_delay_ns / 1e6 for r in measured)}")
        print(f"    precise worker queue: {ms_stats(r.queue_delay_ns / 1e6 for r in measured)}")
        print(f"    whole service: {ms_stats(r.service_ns / 1e6 for r in measured)}")

    changed = [r for r in requests if r.hash_enqueued and r.hash_submitted and r.hash_enqueued != r.hash_submitted]
    hashed = [r for r in requests if r.hash_enqueued and r.hash_submitted]
    page_lists = sum(bool(r.options & (1 << 21)) for r in requests)
    distinct_destinations = len({r.destination for r in requests if r.destination})
    print(f"  destinations: {page_lists} page-list writes, {distinct_destinations} distinct destination/list pointers")
    print(f"  page-list hashes: {len(changed)} changed across {len(hashed)} traced requests; "
          f"{sum(r.early for r in requests)} requests started before submit")
    batches, poll_delays, covered = status_metrics(run)
    print(f"  status batches: {len(run.statuses)}, correlated requests: {covered}; "
          f"write-after-last-read {ms_stats(batches)}; title poll delay {ms_stats(poll_delays)}")

    by_file: dict[str, list[Request]] = defaultdict(list)
    for request in requests:
        by_file[run.files.get(request.source, f"handle 0x{request.source:x}")].append(request)
    largest = sorted(by_file.items(), key=lambda item: sum(r.destination_bytes for r in item[1]), reverse=True)[:5]
    if largest:
        print("  busiest source archives:")
        for name, group in largest:
            count = len(group)
            size = sum(r.destination_bytes for r in group) / (1 << 20)
            print(f"    {name}: {count} requests, {size:.1f} MiB output, total latency {ms_stats(r.total_ms for r in group)}")
    if run.mappings:
        sums = [sum(row[i] for row in run.mappings) for i in range(15)]
        print(f"  xmem mapping: {sums[0]} calls / {sums[1]} pages / {sums[2] / 1e6:.1f} s; "
              f"lock wait {sums[4] / 1e6:.1f} s; alias maps {sums[5]} ({sums[6] / 1e6:.1f} s)")


def timeline_intervals(path: Path) -> list[float]:
    with path.open("r", encoding="utf-8") as source:
        trace = json.load(source)
    stamps = sorted(float(event["ts"]) for event in trace.get("traceEvents", [])
                    if event.get("name") == "a frame ends" and "ts" in event)
    return [(second - first) / 1000 for first, second in zip(stamps, stamps[1:])]


def report_timeline(label: str, path: Path) -> tuple[float, float, float] | None:
    intervals = timeline_intervals(path)
    if not intervals:
        print(f"[timeline {label}] {path}: no frame markers")
        return None
    median = statistics.median(intervals)
    p95 = percentile(intervals, .95)
    maximum = max(intervals)
    fps = 1000 / median if median > 0 else 0
    print(f"[timeline {label}] {path}: {len(intervals)} intervals; median {median:.2f} ms "
          f"({fps:.1f} FPS), p95 {p95:.2f} ms, max {maximum:.2f} ms")
    return median, p95, maximum


def report_runtime_log(label: str, path: Path) -> None:
    """Show the runtime's sampled HDD and read-ahead counters."""
    print(f"[runtime {label}] {path}")
    samples = 0
    with path.open("r", encoding="utf-8", errors="replace") as log:
        for line in log:
            if "disk reads (VICTORY_DSTORAGE_IO=" in line or "disk read-ahead fetched " in line:
                print(f"  {line.strip()}")
                samples += 1
    if not samples:
        print("  no HDD read summaries")


def labeled_path(value: str) -> tuple[str, Path]:
    label, separator, path = value.partition("=")
    if not separator or not label or not path:
        raise argparse.ArgumentTypeError("expected LABEL=PATH")
    return label, Path(path)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="append", type=labeled_path, default=[], metavar="LABEL=LOG",
                        help="one DirectStorage log; use labels 1, 2, 4, 6 for worker-count trials")
    parser.add_argument("--timeline", action="append", type=labeled_path, default=[], metavar="LABEL=TRACE.json",
                        help="a VICTORY_TIMELINE Chrome trace for frame pacing comparison")
    parser.add_argument("--runtime-log", action="append", type=labeled_path, default=[], metavar="LABEL=LOG",
                        help="a runtime log with sampled HDD/read-ahead summaries")
    args = parser.parse_args(argv)
    if not args.run and not args.timeline and not args.runtime_log:
        parser.error("provide at least one --run, --timeline, or --runtime-log")
    try:
        for label, path in args.run:
            report_run(label, path)
        for label, path in args.runtime_log:
            report_runtime_log(label, path)
        reference = None
        for label, path in args.timeline:
            measured = report_timeline(label, path)
            if measured is not None and reference is None:
                reference = (label, measured)
            elif measured is not None and reference is not None:
                name, base = reference
                print(f"  vs {name}: median {measured[0] - base[0]:+.2f} ms; "
                      f"p95 {measured[1] - base[1]:+.2f} ms; max {measured[2] - base[2]:+.2f} ms")
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(error, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
