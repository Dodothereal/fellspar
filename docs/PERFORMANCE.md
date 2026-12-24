# Performance

Measured with `fellspar bench` on a Mac mini with a base Apple M2 (8 CPU cores, 10 GPU cores, 16 GB), macOS 27, optimised release build. Raw output: [benchmark-m2.json](benchmark-m2.json).

| | |
|---|---|
| Generate land, all cores | 23,125 chunk areas (16 x 16 x 640) a second |
| Load the default world from nothing (8 km horizon) | 0.38 s |
| Load with a 32 km horizon | 0.43 s |
| 1080p, everything on, 8 km horizon | 154 frames a second (141 to 180 by view) |
| 1080p, shadows, smoothing and bloom off | 277 frames a second |
| The same two, with the view cut to 256 blocks | 185 and 382 frames a second |
| Flying 120 blocks a second over new land | 154 frames a second, slowest frame 17.6 ms |
| Processor time per frame | 0.6 ms |
| One tick with 10,000 creatures | 0.52 ms |
| One tick with 100,000 creatures | 6.5 ms of the 50 ms available |
| Change a block and repair its light | 6 us |

Frames are drawn off screen without a cap. In a window with the display's refresh matched, the game runs at the display's rate.

## Against published figures for Minecraft: Java Edition

Minecraft was not run for this comparison. These are other people's measurements on other hardware, and the two games do different work, so read the ratios as orders of magnitude.

| | Published | Fellspar on M2 | Ratio |
|---|---|---|---|
| World generation, unmodified server | [22.8 chunks/s](https://github.com/tsurutanmen/minecraft-server-parallelism), Core i5-14600KF | 23,125/s | about 1,000x |
| World generation, another test | [116.3 chunks/s](https://github.com/TheProKnightGamer/SuperChunk) | 23,125/s | about 200x |
| Land in view at about 155 frames a second, 1080p | [16 chunks (256 blocks)](https://github.com/noahdunnagan/mcopt), Mac mini M4 | 8,192 blocks | about 1,000x the area |
| Time per creature per tick | [28.5 ms for 5,000 zombies with AI](https://minecraftservertips.com/reduce-mob-lag-entity-counts) | 0.52 ms for 10,000 | about 109x (87x at 100,000) |
| Frame rate at the same 256-block view, 1080p | [156 frames/s](https://github.com/noahdunnagan/mcopt), Mac mini M4 | 382 frames/s with extras off, 185 with everything on | 2.4x and 1.2x |

What to keep in mind:

- **A hundred times is reached for generating land, for how much of it is drawn, and roughly for creatures. It is not reached for frame rate, and cannot be on this hardware.** A hundred times 156 is 15,600 frames a second. An almost empty 1080p view of the sky already takes 0.7 ms on this GPU, which caps it near 1,400.
- Land beyond about 288 blocks is drawn with progressively larger voxels, not at full detail.
- Fellspar's terrain rules are simpler than Minecraft's, and its creatures think less.
- The published generation tests ran inside a full server, which also stores what it generates. Fellspar saves only what players change, because the rest can be generated again.

## Where the speed comes from

- Noise is evaluated sixteen samples at a time in loops the compiler vectorises, and whole cells of rock are accepted or rejected from their corners.
- Lighting and meshing are pure functions of a small neighbourhood, so every core works without locks.
- Visible faces are found 32 at a time with bitmasks and merged into 16-byte quads.
- A quadtree of detail levels comes straight from the terrain function. No block data is kept for distant land.
- The processor only lists visible runs of quads; the GPU expands them, so a frame is a few dozen draws.
- Land behind nearer hills is skipped with a horizon test that costs microseconds.
- Vertices carry about 30 bytes instead of 80. On tile-based GPUs that alone cut the slowest view by nearly a third.
- Every hunting creature follows one shared path field instead of searching for its own way.
