<p align="center">
  <img src="assets/logo.png" width="104" height="104" alt="Three blue crystals rising from layers of rock">
</p>
<h1 align="center">
  <img src="assets/wordmark.svg" width="380" alt="Fellspar">
</h1>
<p align="center">
  A single-player voxel sandbox built in Rust and wgpu.<br>
  Dig through an ember sea, build on floating islands, and follow two moons home.
</p>
<p align="center">
  <a href="https://github.com/Dodothereal/fellspar/releases/latest">Downloads</a> &nbsp; / &nbsp;
  <a href="#controls">Controls</a> &nbsp; / &nbsp;
  <a href="docs/PERFORMANCE.md">Benchmarks</a> &nbsp; / &nbsp;
  <a href="#development">Development</a>
</p>

![Arriving in a meadow by the sea](docs/images/arrival.jpg)

## Play

| Platform | Download | Installation |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-Windows-x64.zip) | Extract the folder and run `Fellspar.exe`. |
| macOS on Apple Silicon | [DMG](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-macOS-arm64.dmg) or [ZIP](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-macOS-arm64.zip) | Copy `Fellspar.app` to Applications and open it. |

The Windows build is cross-compiled and unsigned. The Mac app is ad hoc signed and has no Apple notarization. Your operating system may warn on first launch. Check the [release notes and checksums](https://github.com/Dodothereal/fellspar/releases/latest) for testing details.

Choose **New world**. In **Wander**, gather materials, craft tools and find shelter before dark. In **Shape**, fly and build with the full catalogue of blocks.

Worlds and settings live in `%APPDATA%\Fellspar` on Windows and `~/Library/Application Support/Fellspar` on macOS. Set `FELLSPAR_HOME` to use another folder.

## Build from source

Install [stable Rust](https://rustup.rs/) and use a GPU with Metal, Vulkan or DirectX 12. Linux is untested.

```sh
git clone https://github.com/Dodothereal/fellspar.git
cd fellspar
cargo run --release --locked
```

On macOS, run `tools/package-macos.sh` to build `dist/Fellspar.app`. See the [release checklist](docs/RELEASING.md) to package both platforms.

## Controls

| Action | Input |
| --- | --- |
| Move, jump, crouch, run | W A S D, Space, Shift, Ctrl or R |
| Dig or strike, place or use, pick block | Left, right, middle mouse button |
| Satchel and crafting | E |
| Atlas | M |
| Drop one, drop all | Q, Ctrl+Q |
| Fly in Shape mode | F or double-tap Space |
| Console | / |
| Hide interface, performance stats, full screen | F1, F3, F11 |

## Explore the world

Sixteen regions stretch from coral shoals to floating isles. Beneath them lie caves, flooded galleries and an ember sea. Search ruins for loot, link waystones for fast travel, and wake the Colossus.

![Fenroot trees in the Mirefen](docs/images/mirefen.jpg)

Build with 194 blocks, craft from 76 items and work through five tool tiers. Grow crops, smelt ore, or use resonance circuits to connect gates, pushers and chimes. The game paints its materials in code and composes music as you play.

<p>
  <img src="docs/images/crafting.jpg" width="49%" alt="Crafting in the satchel">
  <img src="docs/images/atlas.jpg" width="49%" alt="Regional atlas">
</p>

Fellspar currently has no multiplayer, alternate dimensions or trading settlements.

## Performance

On a base Apple M2, the release benchmark loaded the default world in 0.38 seconds and averaged 154 fps offscreen at 1080p with an 8 km horizon. Distant terrain uses progressively coarser geometry. See the [method and limitations](docs/PERFORMANCE.md) and [raw measurements](docs/benchmark-m2.json).

## Development

```sh
cargo test --workspace --locked
cargo run --release --locked -- playtest
cargo run --release --locked -- bench
```

The playtest drives the game through simulated input and requires a GPU. Run `cargo run --release --locked -- help` for screenshot and audio export commands.

- [Core](crates/core) handles world generation, lighting, meshing, streaming, simulation and saves.
- [Game](crates/game) contains the renderer, procedural art, audio, interface and window.
- [Marcellus](assets/fonts/marcellus/OFL.txt) and [Alegreya Sans](assets/fonts/alegreya-sans/OFL.txt) are bundled under the SIL Open Font License.
