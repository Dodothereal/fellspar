# Runtime CPU trials: sealed V2 vs V3

> Public summary of a local validation milestone. Machine-specific raw traces and generated binary receipts are not included. Generate new logs with the provided fixtures/scripts.

Apple M2, offline native ARM64, same Rust fast profile and effective target flags, isolated on an isolated external SSD. No graphics, gameplay, quality, spawn or simulation settings are lowered. These are CPU slices, not GPU benchmarks or whole-game FPS. Captured during an uncontended window.

## Moving player and living world

The trace used generated seed 73, 121 resident columns (81 lit), including 25 central columns flagged previously edited to model a homestead. A fixed sequence of real forward, turning, sprint and jump inputs went through six Player::travel collision/physics updates at 120 Hz and one Sim::step at 20 Hz per tick. 1,800 ticks, 214.999 m walked, at most 37 creatures. V2 and combined V3 used separately compiled test executables and identical fixtures. The per-tick digest outside the timer covers the full Debug data of player, weather, event sequence and all creatures. All four ABBA runs ended with the same digest 2ab3f7975b15aa3a. The digest is corroborative, not the sole oracle.

| CPU time, one tick including its six travel updates | V2 | V3 | change |
| --- | ---: | ---: | ---: |
| median | 25.60 µs | 15.67 µs | −38.8% |
| p95 | 32.48 µs | 19.75 µs | −39.2% |
| p99 | 36.02 µs | 23.13 µs | −35.8% |

Absolute median saving is about 0.010 ms per 20 Hz tick. This is not a 39% FPS or whole-game gain. Raw timings are retained in the local validation record, not published. Within-process ABBA BAAB on the hot growth routine uses the old and new sampling order (shared leaf implementation in that breakdown): median p50 9.125 → 4.083 µs and p99 14.792 → 6.604 µs across four pairs. The underlying raw sample is retained locally.

Consecutive draws which cannot cause an action share the exact same current column. Any potentially mutating draw still takes the original update path immediately; the code reacquires the terrain and PRNG seed before continuing. For leaf support, an exact bounded BFS visits the same seven-step radius plus its neighbors; a fixed 17³-bit read mask and local column borrows avoid allocating and repeatedly hashing world coordinates. No support update is deferred. 700-tick independently evaluated growth/terrain edits compare ordered mutation notifications, RNG state and drop counts, then every physical voxel and sky height in affected columns. 980 separate dense-leaf queries against the original scalar implementation include the maximum-size disconnected canopy, column boundaries and nearby timber.

## Weather preparation

The changing-camera trace runs 4,096 full-density frames per phase over generated terrain, unchanged direction/time, full storm amounts and 1,594,050 rain / 1,793,850 snow actor instances submitted over each corresponding phase. The measured code is Particles::weather's actual prepare step, not the game render queue, GPU time or whole-frame FPS. The raw ABBA BAAB phases are retained locally. Every V2/V3 pair emitted identical counts.

| CPU weather preparation, moving camera | V2 | V3 | change |
| --- | ---: | ---: | ---: |
| Rain p50 | 19.75 µs | 16.46 µs | -16.7% |
| Rain p99 | 23.83 µs | 17.75 µs | -25.5% |
| Snow p50 | 22.29 µs | 22.06 µs | -1.0% |
| Snow p99 | 26.25 µs | 24.25 µs | -7.6% |

Exact seeds shared across frames (28.1 KiB lazy immutable table); all visible instances still rebuilt from the actual camera, time and world. Exact periodic height arithmetic and camera-facing rotation reuse; unusual over-range storms are not capped. Native independent V2 scalar oracle matched **all bytes of 53,424 weather instances** across 320 moving frames with varied density, angular motion, terrain occlusion, area boundaries and out-of-range storm strengths. IEEE wrapping checked on 20,000 finite/edge-pattern trials. Detailed correctness output is retained locally. Tested CPU preparation; the integrated game/Metal gates are run by the orchestrator.
