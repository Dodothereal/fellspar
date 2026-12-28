# Follow-up exact routing loop trial

> Public summary of a local validation milestone. Machine-specific raw traces and generated binary receipts are not included. Generate new logs with the provided fixtures/scripts.

The preceding runtime V4 candidate is the direct reference here. The exact FIFO traversal is unchanged, but distance can be tracked once per breadth-first layer rather than by reloading a route byte for every queued voxel. Skip checking overhead and writing a consumed-neighbor mask when it has no candidate arrivals. Layer 60 remains encoded exactly, and, as previously, does not propagate. The compact queue is cleared before a subsequent rebuild.

Four alternating ABBA BAAB native trials per binary, separate compilation in the same fast-profile isolated checkout on an Apple M2 Mac mini (ARM64). No concurrent builds/timings by others. All eight 1,200-tick real night-walk traces retain identical state hash e3475715575357ad, 284.174m travel, 75 maximum creatures, 150 route-cadence ticks and four deaths. All timing samples, including first-pair OS noise, were retained in the local validation record; median of per-run percentiles below.

| Night walk slice | Sealed first runtime V4 (µs) | Wave follow-up (µs) | Change |
| --- | ---: | ---: | ---: |
| All ticks p50 | 16.750 | 16.688 | −0.4% |
| All ticks p95 | 78.041 | 70.146 | −10.1% |
| All ticks p99 | 86.459 | 77.938 | −9.9% |
| Route-cadence tick p50 | 77.145 | 69.041 | −10.5% |
| Route-cadence tick p95 | 89.728 | 81.938 | −8.7% |
| Route-cadence tick p99 | 162.458 | 158.021 | −2.7% |
| All ticks total active CPU, ms | 27.919 | 26.900 | −3.6% |

All four independent V3 navigation/terrain-mask oracles passed again. The earlier reference+candidate paired V3 comparison is in RESULTS.md; do not sum percentages as actual whole-game FPS. This follow-up adds another 0.0085ms saving at the night p99 simulation slice, with median effectively flat. No feature or route simplification. Complete core suite passed before this small follow-up; rerun in integrated V4.

## Waterworks phase diagnosis (not a speedup claim)

A test-only copy of Sim::step's sequence measures each unchanged phase. The actual worst waterworks tick is 265, after the sources were removed at tick 161: 28.563ms total, **28.540ms in run_later**, with 283 pending scheduled cells at its start, react <1µs, growth+machines 5µs, creatures+population+player 17µs. Other spikes also land in run_later (tick 120 5.779/5.794ms). This localizes the large drain cascade to scheduled fluid processing, which synchronously repairs opacity and colored emission when World::set changes a block. This profile does not itself time the lighting subroutine or prove a lighting improvement. World lane was informed, and handles any exact relighting changes; no mutating world/light implementation was changed here.
