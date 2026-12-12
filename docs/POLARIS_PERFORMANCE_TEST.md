# RX 580 performance profile test

This source-only profile combines existing runtime improvements with a
bounded HDD streaming profile. It is opt-in and does not clear or replace the
playable installation, saves, configuration, or shader cache. Normal runtime
shader compilation can still add driver cache entries during a test.

In a PowerShell window used to start a locally built Old Wolf runtime, set:

```powershell
$env:VICTORY_POLARIS_PERF = '1'
$env:VICTORY_DSTORAGE_IO = 'handles'
Remove-Item Env:VICTORY_DSTORAGE_WORKERS -ErrorAction SilentlyContinue
Remove-Item Env:VICTORY_FLIGHT_PACE -ErrorAction SilentlyContinue
```

The profile opts into the CPU worker profile and releases the GPU submission
lock around waited flights. It keeps the existing 256-list in-flight limit to
bound retained memory. Direct settings such as `VICTORY_CPU_PROFILE=0`,
`VICTORY_DSTORAGE_WORKERS`, and `VICTORY_FLIGHT_PACE` take precedence. The
profile caps its default DirectStorage worker count at four for HDD use; the
default file mode is per-worker handles. Sequential archive reads now use a
bounded read-ahead window in both single-handle and per-worker-handle modes.
Each worker retains two archive windows in a fixed-size LRU, so interleaved
terrain archives can reuse their own prefetched bytes without allocating a
shared cache lock. A worker reading one archive can grow its window to 256 KiB;
when it is actively alternating between two archives, each window stays at
64 KiB to limit speculative HDD traffic. The cached tail shares its read
buffer, avoiding a second copy. Periodic disk summaries report fetched,
reused, and abandoned read-ahead bytes to show whether the access pattern
benefits from it.
Compressed file inputs and zlib-to-BCPack intermediates also reuse per-worker
scratch buffers up to 1 MiB; one-off larger requests are temporary and do not
raise the retained per-worker buffer budget. Memory-backed inputs remain
borrowed directly from the title.

## Low-physical-RAM profile

Host residency protection now enables itself by default when Windows reports
20 GiB or less of physical RAM. This covers 16 GB systems whose page file leaves
plenty of commit available while physical memory is nearly exhausted. Set
`VICTORY_RESIDENCY=0` to opt out or `VICTORY_RESIDENCY=1` to force it on another
host. The runtime logs whether the decision was automatic.

On the automatic small-RAM profile, speculative texture staging keeps 1 GiB
of physical RAM free before committing a new staging block. Existing pool
space can still be reused; required texture work and uploads already in flight
are not rejected by this reserve. `VICTORY_STAGING_RAM_RESERVE_MB` overrides
the reserve, including `0` to disable it. Pressure limits keep their existing
hysteresis and visible resources remain eligible for retries.

For a diagnostic capture, set `VICTORY_RAM_CENSUS=1`; the report samples
process, pipeline, texture, staging, buffer and VRAM categories every ten
seconds. It adds logging and should be enabled consistently in comparisons.
The separate `VICTORY_STAGING_LIMITS` experiment remains opt-in.

Pipeline boot warming and known compute-pipeline reuse remain in place. The
Polaris mesh fallback and staging changes are also included in this branch.
To collect more evidence about missing objects, enable
`VICTORY_GRAPHICS_PSO_TRACE=1` for a short capture. It logs the first 64
unhandled pipeline descriptions per method. Slot `0x1c8` is decoded as its
264-byte x64 descriptor and logs the root-signature, packet, metadata, and
seven shader-stage pointer/size pairs. Slot `0x218` retains its separate
compute-descriptor trace. To capture enough input for a later graphics-PSO
decoder, set `VICTORY_GRAPHICS_PSO_CAPTURE_DIR` to a new folder outside the
game install. It writes packet, metadata, and shader-code blobs for at most
the first eight calls, with a 32 MiB aggregate limit. All reads use the
runtime's guarded copy path. The call still returns `E_NOTIMPL`: this is
evidence collection, not a rendering fix. Set the folder before process
startup; capture once in a separate run, and do not enable PSO capture during
the timing trials.

The DirectStorage log now records destination/list pointers, page-list hashes
when `VICTORY_DSTORAGE_TRACE=1`, status-array indices, and the owning queue.
That connects an archive read to its page-list batch and the title's first
status poll. `tools/old_wolf_report.py` summarizes request queue/read latency,
archive hot spots, page-list changes, status visibility, xmem mapping costs,
and frame intervals from `VICTORY_TIMELINE` Chrome traces. New request rows
also record nanosecond direct-path permit wait, HDD read, zlib, BCPack, destination
bookkeeping, submit delay, worker-queue delay, and total service. Destination
bookkeeping excludes the fill callback, so its cost is separate from reads
and transforms. With `@dstorage_file_reads=1`, archive admission waits are
included in worker-queue delay, and memory-source queue heads can still run
while archive slots are full. The permit-wait column is retained for direct,
non-scheduler reads. The parser accepts legacy rows and the extended schema.

The per-worker archive read-ahead keeps history for two files, including when
one file's current tail is empty. Each starts at 64 KiB; interleaved streams
grow independently only after two prefetched windows are consumed, up to
256 KiB per archive. A deterministic 32-request-per-archive fixture cut
backing-read calls from 34 to 18 with the same 3 MiB read, an operation-count
result that does not predict HDD latency or in-game load time.

## RX 580 reader and frame-pacing comparison

From the repository root, set `DXC` to your installed PC `dxc.exe` and build
the isolated runtime. The `diagnostics` feature enables frame timelines.

```powershell
$env:DXC = 'C:\path\to\dxc.exe'
cargo build --locked --release -j 1 -p victory --features blake3/pure,diagnostics
```

Build with the same flags for each trial. Keep the same route, resolution,
runtime profile, and file mode; change only the worker count. Put diagnostic
output on the SSD so logging does not compete with game assets on the HDD.
Start a fresh runtime process for each worker count because worker settings
are read once.

```powershell
$env:VICTORY_POLARIS_PERF = '1'
$env:VICTORY_DSTORAGE_IO = 'handles'
$env:VICTORY_DSTORAGE_TRACE = '1'
$env:VICTORY_DSTORAGE_WORKERS = '1' # repeat with 2, 4, then 6
$env:VICTORY_DSTORAGE_LOG = 'C:\ow-tests\dstorage-1.tsv'
$env:VICTORY_TIMELINE = '60,60,C:\ow-tests\timeline-1.json'
```

After the four same-route runs, compare them with:

```powershell
python tools/old_wolf_report.py `
  --run 1=C:\ow-tests\dstorage-1.tsv `
  --run 2=C:\ow-tests\dstorage-2.tsv `
  --run 4=C:\ow-tests\dstorage-4.tsv `
  --run 6=C:\ow-tests\dstorage-6.tsv `
  --runtime-log 1=C:\ow-tests\runtime-1.log `
  --runtime-log 2=C:\ow-tests\runtime-2.log `
  --runtime-log 4=C:\ow-tests\runtime-4.log `
  --runtime-log 6=C:\ow-tests\runtime-6.log `
  --timeline 1=C:\ow-tests\timeline-1.json `
  --timeline 2=C:\ow-tests\timeline-2.json `
  --timeline 4=C:\ow-tests\timeline-4.json `
  --timeline 6=C:\ow-tests\timeline-6.json
```

Use several alternating trials if the first comparison is close; a single
HDD traversal is sensitive to filesystem cache state. The timeline reports
frame interval median, p95, and maximum. `VICTORY_TIMELINE` adds overhead, so
all four runs must use the same diagnostics build and capture length.

Record the same route and settings for each run. These reports measure
runtime stages, not the time an object first becomes visible; note asset
arrival and missing objects manually on the same route. The synthetic
interleaved-archive fixture reads the same 512 KiB in six backing reads with
two retained windows versus eight backing reads with one window, while
returning identical bytes. This verifies fewer read operations without extra
bytes for that fixture; it is not an HDD latency, gameplay FPS, or world-load
measurement. A matched hardware comparison is still needed for those results.
