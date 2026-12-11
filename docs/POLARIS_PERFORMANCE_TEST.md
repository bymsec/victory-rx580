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

Pipeline boot warming and known compute-pipeline reuse remain in place. The
Polaris mesh fallback and staging changes are also included in this branch.
To collect more evidence about missing objects, enable
`VICTORY_GRAPHICS_PSO_TRACE=1` for a short capture. It logs the first 64
unhandled pipeline descriptions per method. Each log includes 16 64-bit
description words and, when readable, 16 words (128 bytes) from the first
pointed-to address; it does not dump full shader binaries. Disable it because the runtime still returns
`E_NOTIMPL` for the unknown graphics packet until its ABI is decoded.

Record the same route and settings for each run. Compare median and p95
present intervals, time spent reading archives, asset arrival, and missing
objects. The repository's synthetic tests verify byte correctness and bounded
prefetch behavior, but a gameplay FPS or world-loading gain is not established
until those matched runs are done.
