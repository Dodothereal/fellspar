# Fellspar on Apple M2

For the newer comparison, see [Fellspar 0.3.0 on Apple M2](PERFORMANCE-0.3.md).

These measurements compare local Apple Silicon packages of 0.1.0 and 0.2.0 on one Mac mini running macOS 27.0.1. The M2 has eight CPU cores, ten GPU cores and 16 GB of shared memory. The tests use Metal at 1920 × 1080 offscreen without a frame cap. In a window, display refresh, vertical sync and the actual pixel dimensions affect frame rate.

The main tables report the median of five complete runs per build on a shared machine, alongside ranges where noted. All ten runs, including stalls, are in the [per-run CSV](benchmarks/m2-runs.csv). The [0.2.0 medians](benchmark-m2.json) retain the benchmark's JSON field names. The change column measures the newer value relative to the older one. Higher FPS and throughput are better. Lower times and memory use are better.

## Rendering and flight

Both builds use seed `2026`, full detail out to nine columns and an 8,192-block horizon. Each of four views has 60 warm-up frames and 400 measured frames with the camera turning. Overall FPS uses the harmonic mean of the four rates. The light setting disables shadows, temporal smoothing and bloom. These tests render the landscape. The walking tests below include gameplay.

| Workload | 0.1.0 | 0.2.0 | Change |
| --- | ---: | ---: | ---: |
| Full quality, four views | 150.0 FPS | 201.0 FPS | +34.0% |
| Meadow and sea | 136.3 FPS | 180.2 FPS | +32.3% |
| Inside a dark forest | 131.3 FPS | 199.3 FPS | +51.7% |
| Mountain overlook | 156.9 FPS | 209.7 FPS | +33.7% |
| High above everything | 176.3 FPS | 217.5 FPS | +23.4% |
| Light quality, four views | 277.6 FPS | 282.8 FPS | +1.9% |
| Fast flight | 144.2 FPS | 162.2 FPS | +12.4% |
| Flight frame time, 99th percentile | 14.2 ms | 15.2 ms | +7.0% |
| Slowest flight frame per run | 18.7 ms | 77.0 ms | +311.9% |
| First frame after a full terrain upload | 57.8 ms | 29.5 ms | -49.0% |
| 256 blocks, full quality | 189.4 FPS | 242.2 FPS | +27.9% |
| 256 blocks, light quality | 385.7 FPS | 358.8 FPS | -7.0% |

Full-quality results were 116.7–155.9 FPS in 0.1.0 and 131.6–201.4 FPS in 0.2.0. The shorter 256-block test uses three views, 80 warm-up frames and 600 timed frames per view. At that distance all the land is full detail.

The flight follows the same diagonal for 15 seconds per run, moving 120 blocks/s on X and 48 blocks/s on negative Z. Every flight frame waits for the GPU. Across 10,499 frames on 0.2.0, 593 exceeded 16.67 ms (5.65%). The slowest individual frame took 187.1 ms. The streamer's reported progress stayed at or above 50% in every frame. That threshold catches severe gaps only. Upload and streaming times at the 99th percentile were 1.04 ms and 0.17 ms. The GPU wait metric includes scheduling delays after submission.

The slowest 0.2.0 flight frame occurred in run 5. Its 187.1 ms included 30.9 ms for CPU work through submission and 156.2 ms waiting after submission. The CPU interval includes 0.3 ms of streaming and 24.1 ms of upload work. Across the five runs the 99th percentile ranged from 11.0 to 87.7 ms. The timing breakdown identifies where the test waited. It cannot isolate the cause of the delay on a shared GPU.

Flight throughput ranged from 48.1 to 187.6 FPS on the final build. In run 5, 488 of 722 frames exceeded 16.67 ms. The machine load table below gives the conditions at the start of each run.

## Walking with the HUD

The new test starts a Wander game, equips an iron pick, adds eight lantern moths and walks for 600 frames per dimension. The simulation advances by 1/120 s per frame. The camera, player, creatures, hand, interface and terrain update together. FPS includes the final GPU drain. Audio, the window system and disk capture are excluded.

| Dimension | Median FPS | FPS range | Enter and settle | Game and encoding p99 | Submit p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Surface | 215.9 | 81.1–223.2 | 461.8 ms | 1.80 ms | 8.76 ms |
| Cinderdeep | 137.3 | 84.8–169.6 | 794.5 ms | 1.45 ms | 16.2 ms |
| Skyreach | 230.7 | 167.2–235.4 | 496.6 ms | 1.35 ms | 6.84 ms |

Entry includes creating the world or saving and crossing, then waiting for streaming to settle. The game and encoding column stops before the last submission. Submit times include any wait for space in the graphics queue. The two percentiles each come from their own distribution.

The lowest route throughput was 81.1 FPS on the Surface in run 5. Its 99th percentile was 7.644 ms for simulation and encoding, and 111.1 ms for the final submission and queue. These waits include system scheduling and backpressure.

A separate window smoke test of the packaged app rendered 223 frames in 4.0 seconds on the title screen with vertical sync, a 60 Hz menu limit and focus-dependent redraws. This checks native window presentation and is excluded from gameplay throughput.

## Loading, simulation and memory

| Workload | 0.1.0 | 0.2.0 | Change |
| --- | ---: | ---: | ---: |
| Generate all cores, 32 × 32 columns | 5,443.3 columns/s | 5,335.7 columns/s | -2.0% |
| Light one column | 501.0 µs | 376.9 µs | -24.8% |
| Mesh a 32 × 32 × 32 section | 113.4 µs | 78.5 µs | -30.8% |
| Generate and mesh a distant column | 458.0 µs | 368.8 µs | -19.5% |
| Load 1 km | 317.8 ms | 261.3 ms | -17.8% |
| Load 8 km | 429.3 ms | 344.6 ms | -19.7% |
| Load 32 km | 517.3 ms | 393.4 ms | -23.9% |
| Pathfinding field around the player | 274.0 µs | 75.1 µs | -72.6% |
| One tick for 10,000 creatures | 0.550 ms | 0.508 ms | -7.6% |
| One tick for 100,000 creatures | 7.15 ms | 5.45 ms | -23.8% |
| Peak memory footprint | 7.58 GB | 3.68 GB | -51.4% |
| Maximum resident size | 3.46 GB | 2.65 GB | -23.2% |

The load test starts with an empty world and ends with the generated columns and meshes ready for upload. Timing excludes window creation and shader compilation. The creature counts are synthetic stress tests.

Memory figures come from macOS `/usr/bin/time -l` for the whole benchmark process, including graphics allocations where the OS accounts for them. The 0.2.0 suite also includes the three walking routes. The two builds run different amounts of total work. Offscreen rendering in 0.2.0 limits outstanding frames to keep transient buffers bounded in the absence of a window swap chain. Peak benchmark footprint can be higher than ordinary play.

## Changes in what is measured

- The older block test changed 180 blocks in 4,000 calls. The new benchmark keeps that trace as a separate legacy metric. A second trace checks all 4,000 edits, including moving lamps and repairing light, and measured 24.1 µs per actual change.
- In the old 24-spring test the sources stayed suspended at height eight. A ground-level cell count after propagation rose from zero to 2,674 in the repaired simulation. The repaired simulation propagates water, costing 0.033 ms per tick compared with 0.013 ms in the old test. The additional fluid work makes those timings unsuitable for a speedup claim.
- The old CPU sample used a fixed camera and clock. The updated benchmark measures frozen and moving views separately. On 0.2.0, full-quality CPU submission took 0.270 ms in the frozen view and 0.646 ms while moving, with a GPU drain after each sample excluded from the time.

## Distant foliage

A separate test varied only the foliage shader in the same executable. The camera turned over the forest at (-55.5, 48, -9.5) on seed 2026 at 1600 × 900 with an 8 km horizon. Each pass warmed up for 70 frames and measured 500 frames including the final GPU drain. The two versions drew the same number of visible quads on the last frame at each setting. All [four paired turns per setting](benchmarks/m2-canopy.csv) are included.

| Full detail radius | Previous shading | Final shading | Change |
| --- | ---: | ---: | ---: |
| 128 blocks | 333.2 FPS | 331.1 FPS | -0.63% |
| 288 blocks | 261.0 FPS | 259.8 FPS | -0.42% |

The final shader keeps groups of leaves shaded together as smaller details disappear. Both terrain paths sample the same pattern at the same world coordinates. It reuses the terrain colour lookup, so the change adds no texture fetches.

An [earlier set of ten runs](benchmarks/m2-before-canopy.csv) used the previous shading in the 0.2.0 executable with SHA-256 `d1afcac97bde3ae890919dd6c5f759c4f3cf8a9ca4d3144fb06a47423eda60cd`. That separate test caught a 448.0 ms flight frame, with 446.8 ms spent waiting after submission. The Surface and Cinderdeep walks in its second run dropped to 64.8 and 57.2 FPS. A busy machine can fall well below the medians. These earlier runs are excluded from the final build tables.

## Stability without smoothing

With temporal smoothing off, the renderer holds the noise pattern still and skips the four neighbouring texel reads for sharpening at native resolution. In a 960 × 540 fixed-camera test with a frozen clock, two successive frames previously differed at 508,835 pixels, including small colour changes. The same test now finds zero changed pixels at native resolution, with bloom on, with upscaling and after a quality switch. The same comparison with smoothing enabled, taken before the separate foliage change, matched the previous smoothed image byte for byte.

## Load on the test machine

Each entry records the start time in UTC on 27 December 2026, the one-minute system load average reported by macOS `uptime` immediately before launch and the full-quality frame rate measured later in that run. Load averages include work outside the game and can remain elevated after a burst. They cannot measure GPU use or establish the cause of an individual stall. No run was removed based on load.

| Run | 0.1.0 start | Load | FPS | 0.2.0 start | Load | FPS |
| ---: | --- | ---: | ---: | --- | ---: | ---: |
| 1 | 15:13:48 | 19.34 | 150.0 | 15:12:31 | 53.68 | 188.3 |
| 2 | 15:15:02 | 9.60 | 116.7 | 15:16:23 | 12.68 | 201.4 |
| 3 | 15:18:51 | 7.65 | 150.9 | 15:17:38 | 9.05 | 201.3 |
| 4 | 15:20:05 | 8.62 | 155.9 | 15:21:16 | 7.08 | 201.0 |
| 5 | 15:25:24 | 116.83 | 135.9 | 15:22:53 | 295.14 | 131.6 |

## Reproduce

Extract both Mac ZIPs, use a fresh working directory and run the two executables sequentially. Set `OLD` and `NEW` to the respective paths inside `Fellspar.app/Contents/MacOS`. All files in the sample below are local.

```sh
export FELLSPAR_HOME="$PWD/bench-home"
mkdir -p "$FELLSPAR_HOME"
for run in b1 a1 a2 b2 b3 a3 a4 b4 b5 a5
do
    case "$run" in
        a*) game="$OLD" ;;
        b*) game="$NEW" ;;
    esac
    /usr/bin/time -l "$game" bench --json "$run.json" >"$run.log" 2>&1 || exit 1
done
```

For a quick gameplay sample, use `fellspar bench --only play --quick`. The timing tables above use full runs. Scripted screenshots and video use a fixed clock, so their FPS readouts do not measure throughput.

| Mac executable | SHA-256 |
| --- | --- |
| 0.1.0 | `d74310d949eb81e362f5f51dbb7c2f6e842452bd65aea307e9bc2ce70e2abe95` |
| 0.2.0 | `422a9120b88bb84080f2e4801dd461adc0bf422cf9deba7739fa99235c56a704` |
