# Intermediate V5 actual native close-water verification

> Public summary of a local validation milestone. Machine-specific raw traces and generated binary receipts are not included. Generate new logs with the provided fixtures/scripts.

Source: isolated disposable clone of an intermediate V5 revision before the final semantic-history and analytic-gradient corrections. Applied only the temporary QA instrumentation stored here, no persistent changes to integrated source, system display, installed game or user save. Same native winit/Metal real-window path and settings as the prior V4 native audit (default graphics, 100% render scale, world reflections/TAA/shadows/bloom, Vsync, original frame queue hint 2, auto-resolution off). Native 1920×1080 display at 60Hz, actual window 1440×860 and controlled odd resize to 1367×793. Disposable synthetic seed-2026 QA world, real deck and reflected facade, 60-frame warmup/settled streaming, actual KeyD lateral movement and 120Hz player physics for 240 frames. Independently compiled ARM64 fast-profile diagnostic executable. Two serial runs in an exclusive GPU/compile-free timing window.

## Verified native cadence / resolution

| Actual window | Native acquired FPS | Frame p95 ms | Frame p99 ms | Maximum ms | Intervals >25 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1440×860 | 59.996 | 17.059 | 17.297 | 17.442 | 0 |
| 1367×793 (odd) | 60.001 | 17.024 | 17.421 | 17.601 | 0 |

All 480 actual native frames had physical window, configured surface extent, acquired texture dimensions and real 3D target dimensions **identical**, scale 1.0; no image downscaling or hidden quality reduction. Both grounded walks traveled 17.322381m exactly as the five prior V4 native runs; eye height 1.60209–1.63791m with original bob and no submersion. These are native frame acquisition times, not a separate measured input-to-photon/presentedTime callback.

Prior V4 original-queue native sample p99 respectively 17.535/17.276ms (normal two runs), 17.284ms odd; this V5 fixture remains essentially refresh-limited with no new large frame gaps. Additional per-frame reflection work has a measurable preparation/submit cost: V4 normal total CPU draw median 3.481/3.429ms, V5 3.607ms; V4 normal p99 4.262/4.192ms, V5 4.564ms. Odd V4/V5 draw median 3.423/3.467ms, p99 4.217/4.197ms. This is a limited actual near-water native scene, not a universal FPS guarantee; heavier scenes/resolutions are measured separately in renderer/offscreen QA.

## Actual planar update gate — passed

Recorded the **accepted actual landscape reflection draw-list** (not simply a request) immediately before the real renderer encodes the pass, alongside the exact active Mirror capture state relative to the rendered camera. The frame then runs all production scene/UI passes and presents normally. This test directly confirms no held stale planar camera in the close-water route.

| Native path | Actual reflection captures / frames | Capture interval | Maximum capture age | Largest distance between capture camera and current eye |
| --- | ---: | ---: | ---: | ---: |
| 1440×860 | **240/240** | 1 frame | 0.000 ms | 0.000000000 m |
| 1367×793 (odd) | **240/240** | 1 frame | 0.000 ms | 0.000000000 m |

Every frame was classified close to visible water; every frame retained actual world reflection mode 2, every frame enabled the water TAA marker path, plane −0.125m, and zero underwater frames. Requested and accepted capture counts both equal 480. Compare with the prior recorded native V4 eye-path *model* of the original translation/age rules: 48 predicted updates per 240 frames (~12Hz on a 60Hz walk) with up to 0.322m translation reuse. That baseline is explicitly a model, not an instrumented capture counter. V5 proves actual accepted new capture every frame with no previous-eye lag and no resulting acquisition hitch in this real close-water test. Pixel-level reflection stability and overall texture sharpness are separately assessed by the renderer's fixed-frame GPU QA; these native timing and decision records are not a substitute for the visual gate.

## Reproduce locally
- `native-probe-v5.patch` modifies only disposable native QA source, exactly reproducible from the above integrated commit, and `native-probe-v5.rs` goes at `crates/game/src/window/native_probe.rs`. Apply in a separate checkout with `git apply`; compile with `source perf-evidence/env.sh; cargo build -p fellspar --offline --locked --profile fast`. No production instrumentation ships.
- Snapshot the executable to `.cache/native-water-v5`, run `zsh perf-evidence/runtime-v5-final/run-final-native.sh normal odd` on an Apple M2 Mac mini (ARM64) in an exclusive timing window. The probe requires the newly-created disposable `FELLSPAR_HOME` under runtime-v5/profiles; user saves never accessible.
- `python3 perf-evidence/runtime-v5-final/summarise-native.py normal odd` and `python3 perf-evidence/runtime-v5-final/summarise-reflection.py normal odd` reproduce the tables and strict reflection-state assertions. Raw logs and binary SHA-256 are retained locally, not published. The isolated temporary probe source was restored to the exact integrated source; the native QA branch commit holds evidence only.
- Limitations: no native Windows run, no physical Retina display on this Mac, no user's save/hardware reproduction, no direct monitor presentation timestamp or native framebuffer visual readback in this pacing/capture-instrumented trial. Actual final shipping binary/package ordinary native launch and fixed-frame pixel acceptance belong to the integrated release gates.
