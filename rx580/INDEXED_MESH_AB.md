# Indexed mesh A/B test protocol (RX 580)

This document is for the opt-in `-IndexedMesh` path on the
`rx580-indexed-mesh-test` branch. It does not claim an FPS gain.

## Safety and prerequisites

- Use only your own legally obtained game files.
- Save Windows work before launching. A GPU driver reset or full system
  freeze has been observed in this experimental runtime.
- The measured game footprint is about 20–23 GB RAM. A 16 GB system is
  below the documented 32 GB recommendation; the default watchdog may
  close the game early. Do not disable the watchdog to force this test.
- Keep the normal launch path as the control. Do not change quality,
  resolution, skip lists, driver settings, or background applications
  between the two runs.
- The indexed path remains opt-in and must not become the default based
  only on a successful compile.

## Test matrix

Run the same repeatable scene twice, after the first-run shader/pipeline
warm-up has completed:

| Run | Command | Expected path |
|---|---|---|
| A (control) | `rx580\\run_rx580.ps1 -GameDir <game-folder> -Output 1920x1080` | Existing corner/vertex emulation |
| B (candidate) | `rx580\\run_rx580.ps1 -GameDir <game-folder> -Output 1920x1080 -IndexedMesh` | Indexed emulation where eligible |

Use the same save, camera position, player/NPC activity, and capture length.
Do not compare the first 10–20 minutes of a cold run with a warmed run.

## Record for each run

1. Average and 1% low FPS (or frame-time median and p95 if FPS capture is
   unavailable).
2. GPU utilization, VRAM use, system RAM/commit, and CPU utilization.
3. The log's `emu mesh draws per frame` line: indexed vs corner draws.
4. Visual correctness: missing/stretched geometry, incorrect silhouettes,
   flicker, or disappearing NPC/vehicle meshes.
5. Stability: driver reset, device removed, game exit, or system hang.

Keep the complete `run.log` from each run and note the exact build commit,
driver version, output resolution, and scene.

## Acceptance criteria

The candidate is not an improvement if it only increases indexed draw
counts. Keep it experimental unless repeated, warmed A/B runs show:

- no new visual corruption or missing geometry;
- no increase in driver resets, device removal, or hangs;
- a repeatable frame-time improvement beyond run-to-run variation; and
- no unacceptable increase in memory use or watchdog closures.

If any correctness or stability regression appears, return to Run A and
leave `-IndexedMesh` off. Do not change the default launch settings until
the evidence supports doing so.

## Current implementation boundary

The indexed path is limited to emulated mesh groups with no per-primitive
outputs and at most 512 vertices. `VICTORY_PASCAL_BARY=1` disables indexed
mode. The option explicitly sets `VICTORY_MESH_VS=1` and
`VICTORY_EMU_INDEXED=1`; without `-IndexedMesh`, the normal launch
behavior is unchanged.
