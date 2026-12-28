# Fellspar 0.3 on Apple M2

## From 0.3.1 to 0.3.2

Version 0.3.2 holds the same land in 29% less main memory. It spends a little frame time on sharper surfaces seen at an angle and on reflections that follow the player beside water. Fast flight is unchanged.

| Measurement | 0.3.1 | 0.3.2 | Change |
| --- | ---: | ---: | ---: |
| Land in main memory (MB) | 305.3 | 217.8 | -28.7% |
| Four full-quality views (FPS) | 205.5 | 202.8 | -1.3% |
| Flying at 120 blocks/s (FPS) | 186.0 | 185.8 | -0.1% |
| Surface walk (FPS) | 226.8 | 220.4 | -2.8% |
| Cinderdeep walk (FPS) | 174.4 | 172.0 | -1.4% |
| Skyreach walk (FPS) | 233.4 | 228.1 | -2.3% |

Each value is the mean of two runs in the order 0.3.1, 0.3.2, 0.3.2, 0.3.1 on the same M2 at 1920 × 1080 offscreen. The 0.3.1 runs use the executable from its published Mac ZIP. The first three rows come from `bench --quick --only frames` and the walks from `bench --only play`. Two runs per version cannot show how much results vary between sessions.

## Diving in 0.3.1

Turning on **Sunbeams** added 0.23 to 0.42 ms per underwater frame across these four views. It enables a light pass at one quarter of the width and height, plus moving patterns on submerged surfaces. The pass is skipped above water, at night and at depths of 64 blocks or more. The first row shows how much timings can vary even when the pass is skipped.

| View at Coral Shoals | 0.3.0 (ms) | 0.3.1 on (ms) | 0.3.1 off (ms) |
| --- | ---: | ---: | ---: |
| Above the water | 5.458 | 5.627 | 5.590 |
| Among the kelp | 3.933 | 4.221 | 3.930 |
| Just below the surface | 3.316 | 3.772 | 3.522 |
| Looking up at the sun | 3.251 | 3.558 | 3.325 |
| Looking across the reef | 3.814 | 4.256 | 3.840 |

These are median frame times across [four pairs of runs](benchmarks/m2-shallows.csv) with World reflections on the same M2. Each run uses the optimized fast test profile at 1920 × 1080 offscreen. With streaming settled, the view rotates through 64 warmup frames and 192 timed frames, including a final GPU wait. Audio, simulation and presentation are excluded. The build order alternates by pair. Each 0.3.1 run tests Sunbeams on first, then off. Use the two 0.3.1 columns to estimate the setting's cost. The earlier build also has different seabed geometry and water shading.

To repeat the current build's measurements, run the GPU test alone. It also measures the Sky reflection setting.

```sh
cargo test --profile fast --locked -p fellspar rotating_water_views -- --ignored --nocapture --test-threads=1
```

## From 0.2.0 to 0.3.0

Fellspar 0.3.0 generated more terrain per second and loaded the 8 km horizon sooner in all six pairs. Median time to build that horizon fell from 490 to 380 ms. Rendering the four full-quality views was faster in five pairs, with a median paired gain of 7.6%. Walking varied between sessions, and some flights still had long stalls.

The [12 full runs](benchmarks/m2-horizons.csv) used the executables from the two Apple Silicon ZIPs on one Mac mini running macOS 27.0.1. The M2 has eight CPU cores, ten GPU cores and 16 GB of shared memory. The game used seven streaming workers. The Mac was shared with other workloads throughout. Rendering and encoding elsewhere on the machine can change timings considerably.

The main tables compare the median of six complete runs per version. For six values, the median averages the middle two. Adjacent runs form a pair, with the older version going first in three pairs. We kept every sample, including stalls. **Change** compares the two medians in the table. **Paired** calculates the percentage change for each consecutive pair, then takes the median of those changes. The paired comparison keeps the two measurements closer together in time. Neither method controls other work on the machine.

The CSV columns with the same run number form a pair. For example, the first pair tested 0.3.0 and then 0.2.0. The second reversed that order. Higher FPS and throughput are better. Lower times and memory use are better.

## Playing with the HUD

| Walk | 0.2.0 FPS | 0.3.0 FPS | Change | Paired | 0.2.0 range | 0.3.0 range |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Surface | 170.9 | 150.4 | -12.0% | +0.9% | 109.6–224.1 | 123.4–228.1 |
| Cinderdeep | 131.1 | 118.8 | -9.4% | +2.8% | 92.9–171.5 | 89.6–175.5 |
| Skyreach | 180.8 | 146.2 | -19.1% | -0.7% | 136.0–233.9 | 117.2–235.2 |

The walking test creates a Wander world on seed `2026`, equips an iron pick and adds eight lantern moths in each dimension. Natural spawning stays on, so the two builds can have different animal populations. After 60 warm-up frames, the player walks and turns for 600 frames per dimension. The simulation advances 1/120 s per frame. Timing covers simulation, streaming, the hand, creatures, rendering, interface and final GPU wait. Audio, display and capture are excluded.

All rendering tests run uncapped at 1920 × 1080 offscreen on Metal. Display refresh, vertical sync, limits and Retina resolution affect windowed performance. A separate three-second native smoke test presented 179 frames on the title screen.

The full-suite walking medians fell by 9.4–19.1%. Across consecutive pairs the median changes were much smaller, ranging from −0.7% to +2.8%. Load changed even within a run. In the second pair, the new build ran the four scenery views at 206.9 FPS and the Surface walk at 153.7 FPS. The first run of the same build measured 207.7 and 228.1 FPS respectively. The two shorter sessions below help show the variation.

### Walking on its own

To compare the two versions closer together in time, we ran the walking test alone in two sessions of 20 runs each. [Session A](benchmarks/m2-horizons-walk.csv) came before the full suite and [session B](benchmarks/m2-horizons-walk-b.csv) came afterwards. In A the first pair started with 0.2.0. In B it started with 0.3.0. Each subsequent pair reversed the order. The files include the individual timings, distance walked and creature count at the end of each route.

| Session and walk | 0.2.0 FPS | 0.3.0 FPS | Change | Paired | Faster on 0.3.0 | Creatures, 0.2.0 | Creatures, 0.3.0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A · Surface | 222.5 | 228.0 | +2.5% | +2.2% | 9 of 10 | 39 | 43 |
| A · Cinderdeep | 170.6 | 176.1 | +3.2% | +3.1% | 8 of 10 | 25–28 | 72–78 |
| A · Skyreach | 232.4 | 234.8 | +1.0% | +1.6% | 7 of 10 | 16–17 | 43 |
| B · Surface | 204.1 | 210.8 | +3.3% | +0.1% | 5 of 10 | 39–40 | 43 |
| B · Cinderdeep | 157.5 | 155.5 | -1.2% | +4.0% | 6 of 10 | 22–29 | 63–73 |
| B · Skyreach | 214.1 | 198.7 | -7.2% | -3.8% | 4 of 10 | 16–23 | 41–43 |

Across both focused sessions, the median paired change was +2.1% on the Surface, +3.4% in Cinderdeep and +0.8% in Skyreach. The new build was faster on 39 of the 60 routes. Each run visits all three dimensions on the same machine, so the 60 route comparisons are correlated.

| Session and walk | Game and encoding p99, 0.2.0 | 0.3.0 | Final submission and queue p99, 0.2.0 | 0.3.0 |
| --- | ---: | ---: | ---: | ---: |
| A · Surface | 3.49 ms | 1.16 ms | 6.81 ms | 7.08 ms |
| A · Cinderdeep | 3.04 ms | 1.42 ms | 9.03 ms | 7.27 ms |
| A · Skyreach | 1.75 ms | 1.27 ms | 6.63 ms | 5.20 ms |
| B · Surface | 4.39 ms | 3.22 ms | 12.25 ms | 15.41 ms |
| B · Cinderdeep | 5.07 ms | 3.36 ms | 14.91 ms | 20.76 ms |
| B · Skyreach | 4.43 ms | 2.99 ms | 13.23 ms | 20.21 ms |

Game and encoding time includes preparing each frame up to the final queue submission. Submission time can include waiting for previous GPU work. Each figure is the median of ten run-level 99th percentiles. The two stages can peak on different frames. In session B, all three routes took less time to prepare and more time in the final submission at this percentile. Skyreach saw the largest drop in paired FPS in that session.

## Generating terrain and entering worlds

| Workload | 0.2.0 | 0.3.0 | Change | Paired |
| --- | ---: | ---: | ---: | ---: |
| Generate one column, one thread | 1,371.6 µs | 916.9 µs | -33.1% | -31.6% |
| Generate across all cores | 3,290 columns/s | 4,842 columns/s | +47.2% | +45.1% |
| Light one column | 511.7 µs | 420.3 µs | -17.9% | -15.7% |
| Mesh a 32 × 32 × 32 section | 104.6 µs | 89.6 µs | -14.4% | -17.7% |
| Generate and mesh a distant column | 482.1 µs | 440.7 µs | -8.6% | -11.1% |
| 1 km horizon | 402.9 ms | 324.3 ms | -19.5% | -17.1% |
| 8 km horizon, default | 489.6 ms | 380.0 ms | -22.4% | -22.5% |
| 32 km horizon | 547.9 ms | 417.3 ms | -23.8% | -21.6% |
| Enter the Surface | 600.0 ms | 589.0 ms | -1.8% | -13.2% |
| Enter Cinderdeep | 700.2 ms | 700.5 ms | 0.0% | -6.8% |
| Enter Skyreach | 646.5 ms | 399.3 ms | -38.2% | -34.8% |
| Peak process footprint | 3,551 MB | 3,646 MB | +2.7% | -3.9% |

At 8 km, 0.3.0 finished sooner in all six pairs. Times ranged from 418.9 to 687.0 ms on 0.2.0 and from 309.6 to 458.1 ms on 0.3.0. The horizon timer stops when an empty world at the origin has finished generating and meshing. Entry also includes starting the game or saving and crossing worlds, then waiting for streaming and the GPU to finish.

Columns span 32 × 32 × 640 blocks. The distant test cycles through seven detail levels over 210 columns. The final row uses the peak memory footprint from macOS `/usr/bin/time -l` for each whole process, in decimal MB. The land counters in the CSV carry the game’s MB label, but measure MiB. They only cover terrain at the end of flight.

### Simulation stress tests

| Workload | 0.2.0 | 0.3.0 | Change | Paired |
| --- | ---: | ---: | ---: | ---: |
| Rebuild the shared path field | 68.65 µs | 69.33 µs | +1.0% | +0.6% |
| One tick with 1,000 creatures | 0.180 ms | 0.229 ms | +27.1% | +14.9% |
| One tick with 10,000 creatures | 1.20 ms | 2.27 ms | +89.0% | +76.6% |
| One tick with 100,000 creatures | 11.79 ms | 15.72 ms | +33.4% | +32.9% |
| Edit a block and repair lighting | 33.87 µs | 36.30 µs | +7.2% | +8.2% |
| Flood from 24 springs, average tick | 0.038 ms | 0.050 ms | +32.1% | -5.0% |

The [crowd benchmark](../crates/game/src/bench.rs) runs on flat ground with Mossbacks, Tuftlings, Gloams and Cinderhounds. It times simulation alone after 20 warm-up ticks. These crowds exceed the natural wildlife budget of 70 by default and 140 at the highest setting. Normal play also includes the cost of drawing each visible animal.

The full runs showed higher tick costs at every crowd size. A [separate set of ten pairs](benchmarks/m2-horizons-crowds.csv) running `bench --only creatures` gave different results. Its medians went from 0.360 to 0.181 ms for 1,000 creatures, 2.92 to 2.29 ms for 10,000 and 16.73 to 16.79 ms for 100,000. The 10,000-creature test alone ranged from 0.87 to 7.41 ms on 0.3.0. Treat these numbers as stress tests on a shared machine.

## Looking around and flying

| Workload | 0.2.0 | 0.3.0 | Change | Paired |
| --- | ---: | ---: | ---: | ---: |
| Full quality, four views | 122.7 FPS | 164.7 FPS | +34.2% | +7.6% |
| Meadow and sea | 109.5 FPS | 175.7 FPS | +60.4% | +21.4% |
| Dark forest | 124.2 FPS | 159.2 FPS | +28.2% | +3.9% |
| Mountain overlook | 125.9 FPS | 161.5 FPS | +28.3% | +2.6% |
| High above the land | 134.1 FPS | 164.2 FPS | +22.4% | +4.8% |
| Light quality, four views | 205.9 FPS | 204.2 FPS | -0.8% | +6.2% |
| 256 blocks, full quality | 183.4 FPS | 204.5 FPS | +11.5% | +7.7% |
| 256 blocks, light quality | 311.7 FPS | 255.1 FPS | -18.2% | +2.6% |
| First frame after uploading a new view | 36.2 ms | 35.8 ms | -1.3% | +2.5% |
| Fast flight | 91.1 FPS | 99.4 FPS | +9.1% | +0.9% |
| Flight frame time, 99th percentile | 28.02 ms | 25.52 ms | -8.9% | -2.2% |
| Flight through CPU submission, p99 | 7.84 ms | 7.85 ms | +0.2% | -3.5% |
| Wait after flight submission, p99 | 24.68 ms | 23.54 ms | -4.6% | +1.6% |
| Streaming during flight, p99 | 0.62 ms | 0.81 ms | +30.3% | -1.6% |
| Terrain uploads during flight, p99 | 2.06 ms | 1.12 ms | -45.7% | -46.8% |

The landscape tests start with a full-detail radius of nine columns and an 8,192-block horizon. The camera turns for 400 measured frames after 60 warm-up frames in each view. Overall FPS uses the harmonic mean of the four rates within each run. The shorter 256-block test uses the first three views, 80 warm-up frames and 600 measured frames. Light quality switches off shadows, temporal smoothing and bloom. Both tests keep each release’s default reflections. In 0.3.0 this includes a separate mirrored view of scenery outside the camera.

The full-quality ranges were 112.6–201.6 FPS on 0.2.0 and 123.9–207.7 FPS on 0.3.0. Version 0.3.0 was faster in 5 of 6 full-quality pairs and 4 of 6 flights. The median paired gain in flight was 0.9%. Terrain upload time at the 99th percentile fell in five pairs. The share of flight frames taking more than 16.67 ms dropped, but the worst individual frame rose from 52.8 to 89.3 ms. Of those 89.3 ms, 1.8 ms went to CPU submission and 87.5 ms elapsed waiting for completion.

| Flight diagnostics | Frames over 16.67 ms | Worst frame | Frames below 50% streaming progress |
| --- | ---: | ---: | ---: |
| 0.2.0 | 1,321 of 8,229 (16.05%) | 52.8 ms | 0 |
| 0.3.0 | 1,049 of 8,450 (12.41%) | 89.3 ms | 0 |

Flights run for 15 seconds at 120 blocks/s on X and −48 blocks/s on Z, waiting for the GPU every frame. The counts pool all six runs for each build. The 50% threshold only catches major gaps. The p99 rows are medians of the six run-level percentiles. Streaming and uploads are parts of CPU submission. The wait after submission can include scheduling delays. Percentiles come from separate distributions and cannot be added.

## What the renderer skips

The terrain and shadow tests render the same views twice with culling switched on and off in 0.3.0. They compare the resulting pixels at 640 × 360 on the M2. These counts measure geometry saved by each optimization in isolation.

| Pass | Frames | Quads with culling disabled | Quads skipped | Reduction |
| --- | ---: | ---: | ---: | ---: |
| [Terrain](../crates/game/src/render/terrain/tests.rs) | 60 | 31,572,937 | 3,617,904 | 11.5% |
| [Terrain shadows](../crates/game/src/render/shadow_clip.rs) | 84 | 36,843,189 | 6,747,784 | 18.3% |

The shadow comparison allows one step per 8-bit channel. The terrain comparison allows at most 15 channels per frame to differ by more than one step and rejects any difference above four steps. Both tests passed. Separate [motion tests](../crates/game/src/headless/tests.rs) found zero pixels retaining the previous animal or hand colour after the subject moved away.

### Water and distant terrain

The [water tests](../crates/game/src/headless/tests/water.rs) compare **World** reflections with **Sky** at Coral Shoals. With the island above the frame, 16,745 pixels in the right-hand test area darkened by more than 25 green-channel levels. Looking up underwater, enabling clouds changed 20,809 pixels by more than 28 red-channel levels. Both comparisons use an 800 × 450 frame, with temporal smoothing and bloom disabled.

The default **World** setting captures scenery beyond the top and sides of the screen at one third of the width and height of the 3D view. It follows one dominant water level at a time. Other water levels use the lighter reflection path. Choose **Screen** to avoid the extra scene render or **Sky** for the lowest reflection cost.

For the distant forest, the [canopy test](../crates/core/src/mesh/far_tests.rs) projects upward-facing quads onto the one-block ground grid of a 256 × 256 Frostfell patch. It counts both missed branches and extra coverage. The overlap with the actual playable crowns exceeds 75% on all three grids, with cells two, four and eight blocks across. More distant terrain still uses simplified shapes.

## Run order and variation

Load is the macOS one-minute system load average immediately before launch. It gives context for variability and cannot measure individual GPU stalls.

| Start, UTC | Version | CSV run | Load | Elapsed | Full FPS | Flight FPS | Flight p99 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2026-12-27 21:35:18 | 0.3.0 | 1 | 12.70 | 73.3 s | 207.7 | 115.5 | 20.2 ms |
| 2026-12-27 21:36:31 | 0.2.0 | 1 | 11.20 | 78.4 s | 201.3 | 109.9 | 23.9 ms |
| 2026-12-27 21:37:50 | 0.2.0 | 2 | 10.20 | 78.8 s | 201.6 | 110.3 | 22.8 ms |
| 2026-12-27 21:39:09 | 0.3.0 | 2 | 10.95 | 85.1 s | 206.9 | 111.4 | 20.9 ms |
| 2026-12-27 21:40:34 | 0.3.0 | 3 | 15.10 | 108.3 s | 126.2 | 91.4 | 24.1 ms |
| 2026-12-27 21:42:22 | 0.2.0 | 3 | 12.91 | 121.0 s | 112.6 | 75.0 | 30.1 ms |
| 2026-12-27 21:44:23 | 0.2.0 | 4 | 16.21 | 116.4 s | 124.8 | 70.9 | 35.5 ms |
| 2026-12-27 21:46:20 | 0.3.0 | 4 | 19.75 | 103.8 s | 123.9 | 64.3 | 50.2 ms |
| 2026-12-27 21:48:04 | 0.3.0 | 5 | 11.80 | 106.1 s | 138.0 | 73.0 | 40.2 ms |
| 2026-12-27 21:49:50 | 0.2.0 | 5 | 11.69 | 124.6 s | 112.6 | 75.7 | 34.9 ms |
| 2026-12-27 21:51:55 | 0.2.0 | 6 | 12.28 | 93.3 s | 120.7 | 106.6 | 26.0 ms |
| 2026-12-27 21:53:28 | 0.3.0 | 6 | 15.09 | 86.2 s | 191.4 | 107.4 | 27.0 ms |

### Earlier build under heavier load

An [earlier set of 12 runs](benchmarks/m2-before-rime.csv) used the same 0.2.0 executable and a 0.3.0 candidate from before the final tree silhouettes, commit `51c275d`. In that session the median full-quality rate rose from 119.8 to 148.7 FPS, but the three walking medians fell by 0.7–5.0%. This prompted the focused walking comparison above. The slowest 0.2.0 flight frame reached 327 ms. The two sessions ran under different loads and cannot isolate the cost of the tree change. The earlier runs are excluded from the final tables.

## Reproduce the comparison

The 0.3.0 packages came from commit `9760b65`. Set `OLD` and `NEW` to the absolute paths of the extracted executables inside `Fellspar.app/Contents/MacOS`. In an empty results directory run the following in a shell.

```sh
export FELLSPAR_HOME="$PWD/bench-home"
mkdir -p "$FELLSPAR_HOME"
for run in b1 a1 a2 b2 b3 a3 a4 b4 b5 a5 a6 b6
do
    case "$run" in
        a*) game="$OLD" ;;
        b*) game="$NEW" ;;
    esac
    /usr/bin/time -l "$game" bench --json "$run.json" >"$run.log" 2>&1 || exit 1
done
```

| Mac executable | SHA-256 |
| --- | --- |
| 0.2.0 | `422a9120b88bb84080f2e4801dd461adc0bf422cf9deba7739fa99235c56a704` |
| 0.3.0 | `af6cb0583828bd62898233522856e8ec7e372da34ba51bfdedf3ba689a8db311` |

Run the [walking benchmark](../crates/game/src/bench/play.rs) separately with `fellspar bench --only play`. For a shorter check, use `fellspar bench --only play --quick`. The [previous comparison](PERFORMANCE.md) covers 0.1.0 and 0.2.0 in a separate session.
