import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import old_wolf_report as report


class DirectStorageReportTests(unittest.TestCase):
    def test_runtime_log_report_shows_hdd_and_abandoned_read_ahead(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "runtime.log"
            path.write_text(
                "disk reads (VICTORY_DSTORAGE_IO=Handles, 4 readers): 5.9 MB/s, "
                "96 reads a second of 48 KB on average, 7.56 ms a read on average "
                "(longest 274.7 ms); the readers spent 14 % of the time reading; "
                "read-ahead fetched 64 KB, reused 32 KB, abandoned 8 KB\n"
                "disk read-ahead fetched 0 KB, reused 16 KB, and abandoned 4 KB "
                "without a backing-read sample\n",
                encoding="utf-8",
            )
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                report.report_runtime_log("hdd", path)
            self.assertIn("5.9 MB/s", output.getvalue())
            self.assertIn("abandoned 8 KB", output.getvalue())
            self.assertIn("reused 16 KB", output.getvalue())

    def test_correlates_requests_status_write_and_title_poll(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "run.tsv"
            path.write_text(
                "F\t10\tD:\\game\\world.pak\n"
                "R\t3\t0\t10\t0\t4096\t4096\t200000\t1000\t1001\t1002\t1012\t0\t3000\t128\taa\taa\t0\t10000\t0\t2000\t3000\t0\t5000\t1000\t1000\n"
                "R\t3\t1\t10\t4096\t4096\t4096\t200000\t1010\t1011\t1012\t1022\t0\t3000\t4224\taa\taa\t0\n"
                "S\t20\t0\t2\t1021\t1023\t3\n"
                "P\t20\t0\t1023\t1028\n",
                encoding="utf-8",
            )
            run = report.parse_log(path)
            self.assertEqual(len(run.requests), 2)
            self.assertEqual(run.requests[0].queue_ms, 1)
            self.assertEqual(run.requests[0].service_ns, 10_000)
            self.assertEqual(run.requests[0].inflate_ns, 3_000)
            self.assertEqual(run.requests[0].destination_ns, 5_000)
            self.assertEqual(run.files[0x10], "D:\\game\\world.pak")
            flush, poll, covered = report.status_metrics(run)
            self.assertEqual(flush, [1])
            self.assertEqual(poll, [5])
            self.assertEqual(covered, 2)

    def test_parses_legacy_rows_and_optional_mapping_census(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "legacy.tsv"
            path.write_text(
                "R\t1\t0\t10\t0\t10\t10\t0\t100\t101\t102\t103\t0\n"
                "S\t20\t1\t103\t104\n"
                "P\t20\t104\t107\n"
                "M\t105\t" + "\t".join(str(i) for i in range(15)) + "\n",
                encoding="utf-8",
            )
            run = report.parse_log(path)
            self.assertEqual(run.requests[0].destination, 0)
            self.assertEqual(run.statuses[0].lane, None)
            self.assertEqual(run.polls[0].seen - run.polls[0].written, 3)
            self.assertEqual(run.mappings[0], list(range(15)))

    def test_timeline_uses_present_markers_for_frame_intervals(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "timeline.json"
            path.write_text(json.dumps({"traceEvents": [
                {"name": "a frame ends", "ts": 1000},
                {"name": "a frame ends", "ts": 2000},
                {"name": "a frame ends", "ts": 3500},
                {"name": "not a frame", "ts": 9000},
            ]}), encoding="utf-8")
            self.assertEqual(report.timeline_intervals(path), [1.0, 1.5])


if __name__ == "__main__":
    unittest.main()
