# Native runtime audit for V5: full-resolution moving shoreline

> Public summary of a local validation milestone. Machine-specific raw traces and generated binary receipts are not included. Generate new logs with the provided fixtures/scripts.

This audit is a negative diagnosis, not a claim that the user's visual symptom is imaginary. It narrows the root away from native resolution, camera/physics scheduling, and display pacing on this machine. The separate renderer lanes own the actual water/TAA visual fix.

## Scope
- Apple M2 Mac mini, native Metal, physical display 1920×1080 at 60 Hz, scale factor 1. No physical Retina monitor attached to reproduce a 2× monitor switch. No system display settings or user preferences changed.
- Source SHA-256 comparison of stock, V1, V2, V3, V4: unchanged native window, resolution/adaptive algorithm, camera bob, settings and core player motion. Camera and simulation update implementations are independently hashed, as is immersion from rendered eye. The reflection cache's stale predicate and post shader are also longstanding, not introduced in these files by the earlier optimizer passes.

## Actual native window measurement
Applied a temporary source-only probe to sealed V4 integration; separately compiled offline native ARM64 (fast profile). The ordinary winit window loop, real swapchain and Fifo present, Game::frame, Session::update, actual 120 Hz physical walking, world streaming, camera bob, default graphics and reflection pipeline all run. The temporary probe creates its own clearly named disposable seed-2026 world, streams the real bay, builds a short walkable deck just over the water and contrasting reflected facade, waits for streaming/exposure to settle, then holds the real KeyD movement input for 240 frames. Each run has an independent isolated profile, all outside user saves. No screenshot readback or GPU instrumentation poll during performance measurement.

Five sequential exclusive native runs after all compile/timing lanes released: original queue hint 2 / experimental hint 1 / hint 1 / hint 2, then original hint 2 with an odd physical window resize 1367×793. Captured all actual acquired frame timestamps, CPU preparation/acquisition/submit times, player and interpolated camera trajectory, physical window, configured surface extent, acquired texture extent, actual 3D target and scale. The fixture still includes normal TAA, shadows, bloom, world reflections and default particles/settings; only fixed QA setup and natural spawns disabled in the disposable test to keep the route repeatable.

| Sample | Physical/native drawable/3D | Acquired FPS | Frame p95 ms | Frame p99 ms | Maximum ms | Intervals >25 ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| A1 original queue hint 2 | 1440×860 | 60.017 | 17.138 | 17.535 | 17.751 | 0 |
| B1 experimental hint 1 | 1440×860 | 59.999 | 17.019 | 17.412 | 17.429 | 0 |
| B2 experimental hint 1 | 1440×860 | 59.992 | 17.163 | 17.378 | 17.671 | 0 |
| A2 original queue hint 2 | 1440×860 | 60.000 | 16.985 | 17.276 | 17.423 | 0 |
| Odd, original hint 2 | 1367×793 | 60.004 | 17.010 | 17.284 | 17.558 | 0 |

All **1,200/1,200 frames** have exact width/height agreement across window, configured surface, drawable texture and 3D internal buffer, scale 1. The actual Mac physical window has no hidden scaling. The original and odd resized configurations are independently verified.

All five walks traveled **17.322381 m** from the staged starting point, with grounded feet y=0 and eye y=1.60209–1.63791 m (ordinary 3.58cm walking bob), reliably above the water surface. The settled interpolated camera travel-axis motion has median 4.4125–4.4133 m/s while actual walking target is 4.4 m/s; 99th percentile residual .1955 m/s comes from smooth intentional lateral bob, not tick jumps. Frame timing is near refresh and no large native presentation intervals occurred. No mismatch between the camera handed to scene/render and interpolated eye in this path. This does **not** make a claim about untested resolutions/drivers or a much heavier specific user save.

The experimental drawable queue shorter by one retained no material frame-pacing improvement on this hardware. We did **not** measure actual monitor presentation callback/input-to-photon (only acquired-frame time) and did not impose the queue hint tradeoff on users. No production latency change.

Native initial width-identical Resized event is emitted once on launch; the odd resize produces one correct native physical size change. Winit's macOS source delivers Resized immediately following ScaleFactorChanged. A defensive redundant-resize/recovery draft was **rejected for this V5 bugfix** because there is no evidence it causes the persistent reports. Do not cherry-pick unrelated native behavior changes.

## Reproduce / use for integrated V5
- The committed diagnostic probe is **not part of shipped source**. In a separate native test checkout of the exact candidate (never the installed app), apply `perf-evidence/runtime-v5/native-probe.patch` to window.rs and render/mod.rs, and copy `perf-evidence/runtime-v5/native-probe.rs` to `crates/game/src/window/native_probe.rs`. If integrated renderer changed resize context, insert only its temporary `probe_target_size()` accessor beside Renderer::resize manually. The source asserts explicit private disposable QA profiles.
- Build with `source perf-evidence/env.sh; cargo build -p fellspar --offline --locked --profile fast`, snapshot the bin in .cache, and launch `QA_BINARY="$PWD/.cache/native-water-v5" zsh perf-evidence/runtime-v5/run-native.sh A1 odd` on an Apple M2 Mac mini (ARM64) in an exclusive timing window. The A prefix retains shipping queue hint 2. Use a separate evidence folder/copy if preserving V4 raw logs.
- The script creates fresh per-run FELLSPAR_HOME folders inside runtime-v5/profiles (ignored by Git); no user saves can be opened. Every actual native walk ends on normal app quit and saves only its disposable QA world. The summary script checks actual per-frame extents/camera/timing.
- For stricter visual diagnosis, use the renderer lane's **fixed-frame input/camera and GPU comparison** on identical scenes. Native timing has real dt and is not suitable for bit-exact visual comparison because scheduling varies by sub-millisecond as intended. The runtime diagnosis does not replace the required actual V5 reflection and blur screenshots/motion gate.

## Reflection scheduling diagnosis on measured real camera path
The sealed V4's original `Capture::stale` predicate allows a capture translation of `0.26 + |eye_y - plane| × 0.036` metres before refresh. Apply only that exact predicate and the 0.32s age predicate to each of the 1,200 recorded native camera poses, using the calm sea plane at −0.125m. Each 240-frame physical walk requests **48 modeled captures**; 46 of 47 intervals are exactly five rendered frames (initial acceleration takes 7–8). A cached capture can be up to **0.322m** away from the latest camera position before those predicates trigger. That nominal translation-driven capture content cadence is only ~12Hz on the otherwise stable 60Hz main render. Actual cache dirtiness, projection coverage and other predicates can trigger more frequent refreshes; this is a model of the translation+age rules, not a count instrumented from the GPU. It identifies a concrete longstanding source of apparent reflected-scene jumps/lag near the camera, with no evidence of simulation or native drawable lag. The reflection specialist handles the renderer-side fix and direct per-frame visual gates.
