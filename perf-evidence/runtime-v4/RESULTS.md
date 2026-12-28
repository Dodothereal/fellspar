# Runtime V4: exact simulation and navigation CPU work (isolated lane)

> Public summary of a local validation milestone. Machine-specific raw traces and generated binary receipts are not included. Generate new logs with the provided fixtures/scripts.

Sealed V3 integration versus this isolated candidate on an Apple M2 Mac mini (ARM64), offline Rust fast profile, identical flags and fixture source. This test invokes the real Player::travel and Sim::step used inside each native game's Session::update: six 120 Hz movement/physics controls, one 20 Hz world tick. Not a GPU or FPS measurement. Two fixtures cover stress cases absent from the V3 ordinary homestead trace.

* Nighttime settlement: playable village with roof, walls, alleys and open ground, initial 70 living actors (29 hostiles), moving/jumping/sprinting player in Wander, full normal weather, creature behavior and population survey, ordinary respawn after death. 1,200 consecutive world ticks, 284.174m traveled (not counting respawn cuts), max 75 entities, 150 normal route-cadence ticks, four deaths. Both reference and candidate independently produced state hash e3475715575357ad across all eight invocations.
* Settlement waterworks: 20 repeating water/ember sources are opened and closed during a 480-tick player walk, including a functioning wire/switch/lamp circuit, normal Shape-mode movement and wildlife. Reached 1,553 changed-position notifications and 1,471 deferred cells, 35 entities, 127.727m traveled. State hash c2d2355a79a415e5 matched in all eight invocations.
* Hash coverage: at each tick complete player Debug state (including physical scratch), weather, ordered event sequence, ordered terrain notifications, RNG state and every creature; final sorted column coordinates, revisions, edited flags, sky heights, all modified section voxels, every light value in modified columns, and full sorted scheduled heap. Hash corroborates independent exact navigation tests, not a proof alone.
* Four native samples/version in ABBA BAAB order. Only timed movement and world work, not hashing, setup, source placements, or test-process launch. All other lanes stopped builds and benchmarks. Full raw timing, SHA-256 of both actual binaries and test output are retained locally, not published. The first V3 and V4 route samples and final V4 water sample have visible outliers: all included, median of per-run percentiles used, never a cherry-picked run.

| Slice | V3 µs | V4 µs | change |
| --- | ---: | ---: | ---: |
| Night walk, all ticks p50 | 16.584 | 17.145 | +3.4% (+0.00056 ms) |
| Night walk, all ticks p95 | 100.459 | 79.313 | −21.0% |
| Night walk, all ticks p99 | 188.480 | 87.125 | −53.8% |
| Night walk, route-cadence ticks p50 | 72.959 | 77.521 | +6.3% |
| Night walk, route-cadence ticks p95 | 192.167 | 92.104 | −52.1% |
| Night walk, route-cadence ticks p99 | 204.458 | 168.229 | −17.7% |
| Night walk, total active CPU time | 32.035 ms | 28.616 ms | −10.7% |
| Waterworks, all ticks p50 | 9.271 | 9.604 | +3.6% (+0.00033 ms) |
| Waterworks, all ticks p95 | 382.958 | 371.062 | −3.1% |
| Waterworks, all ticks p99 | 3056.084 | 2978.416 | −2.5% |
| Waterworks, median sample peak | 26472.687 | 26427.730 | effectively flat |
| Waterworks, total active CPU time | 78.571 ms | 76.624 ms | −2.5% |

Magnitude matters: this is a reduction of roughly 0.1 ms in the night p99 simulation slice, or 0.078 ms in waterworks p99. It is not a 54% increase in whole-game FPS. Most ordinary ticks are fractionally slower in these paired medians; the navigation-tail win is useful despite that. The largest cascade spike (26ms) persists; no change to cadence, work caps, fluid amounts, particles, geometry, or behavior.

## Code and exactness
* A hunter route still uses the identical 64×64×24 grid, FIFO cardinal and height tie ordering, original route-byte encoding, all blocked and supporting cells, and original rebuild cadence. Retain the same-sized pair of raw 32-bit blocked/support masks across eight additional vertical layers, so ordinary jumps and step-ups can reuse an unchanged overlap. Never reuse changed column identities or readiness. Missing/unlit cells remain blocked and cannot seed or support a route. Terrain classifications depend on block ID as before, and use an immutable 1 KiB table. Packed queue entries are four bytes instead of twelve; no extra per-cell storage, just a four-byte vertical anchor. Route memory is not claimed to be process RSS.
* An independent pre-change scalar path (V3 profile sampling and original tuple BFS, test-only) compares every route byte after stream edits, missing or replaced columns, different dimensions, explicit rebuilds, lateral and vertical movement, a 144-point mixed-terrain terrace/jump/teleport path, and 192 additional edit-and-travel sequences. The raw-mask tests inspect blocked/support bits at every vertical boundary including world bounds, uniform, byte and wide block sections, water, ember, doors and plants.
* Block support fast-rejects IDs with no support rule, before a redundant world lookup; only relevant resonant IDs may have a delayed resonance tick. Read-only resonance detection shares one existing column borrow inside horizontal seams, with the original lookup fallback on seams and missing columns. No mutation ordering, reaction timing, circuit truth table, fluid amount, or support rule changes. Tests compare the original neighborhood detection at all faces/slopes, across column/section/world boundaries.
* Full isolated native core suite: **288 passed, 0 failed, 6 ignored** (ignored benchmarks explicitly run separately); this includes all fluid, resonance, collision, wildlife, route validity, save, light, mesh and stream tests. This is the runtime lane; final app launch/game-window pixels and integrated renderer/streaming A/B are orchestrator responsibilities. No user save or installed app touched.
