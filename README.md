<p align="center">
  <img src="assets/logo.png" width="104" height="104" alt="An amber crystal floating over a volcanic valley">
</p>
<h1 align="center">
  <img src="assets/wordmark.png" width="460" alt="Fellspar">
</h1>
<p align="center">
  A single-player voxel sandbox built in Rust and wgpu.<br>
  Cross the ember sea, build on floating islands and follow two moons home.
</p>
<p align="center">
  <a href="https://github.com/Dodothereal/fellspar/releases/latest">Downloads</a> &nbsp; / &nbsp;
  <a href="#controls">Controls</a> &nbsp; / &nbsp;
  <a href="docs/PERFORMANCE.md">Benchmarks</a> &nbsp; / &nbsp;
  <a href="#development">Development</a>
</p>

![Arriving in a meadow by the sea](docs/images/arrival.jpg)

## Play

The links below point to the latest published release. The guide and screenshots describe the 0.2.0 source in this checkout.

| Platform | Download | Installation |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-Windows-x64.zip) | Extract the folder and run `Fellspar.exe`. |
| macOS on Apple Silicon | [DMG](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-macOS-arm64.dmg) or [ZIP](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-macOS-arm64.zip) | Copy `Fellspar.app` to Applications and open it. |

The Windows build is cross-compiled and unsigned. The Mac app is ad hoc signed and has no Apple notarization. Your operating system may warn on first launch. Check the [release notes and checksums](https://github.com/Dodothereal/fellspar/releases/latest) for testing details.

Choose **New world**. **Wander** starts with an empty satchel. **Shape** gives you flight and a catalogue of building materials. Try seed `2026` for the meadow above. Press **H** for an illustrated guide that pauses the world.

The screenshots come from scripted play. The walkthrough uses a stocked hotbar and fixed 60 Hz input. In the live game the counter measures rendered frames.

### A first day in Wander

1. Hold the left mouse button on a tree trunk to gather two logs. Press **E** and use the recipe book to turn both into eight planks.
2. Open **Home** in the book and spend six planks on a workbench. Click a missing ingredient to see how to make it. **Back** returns to the original recipe.
3. Put the bench on the hotbar and right-click the ground to place it. Stand nearby to unlock its recipes. Two spare planks make four hafts. Look for flint in scree and gather plant fibre from reeds.
4. Pick berries for the trail. Hold the right mouse button with food selected to eat. Each drumstick holds two food points. Meals can also build a reserve called saturation, which you spend first. Hover over food to see its effects.
5. Stay above seven and a half drumsticks to recover health. At two or fewer you lose the ability to sprint. An empty stomach costs half a heart every eight seconds until you have half a heart left. Shape mode has no hunger cost.

![Making a workbench with the recipe book](docs/images/crafting.jpg)

Plan for darkness before your first night. Place lights around your bench and keep a weapon on the hotbar. Hold Shift to stop at the edge of a ledge when building.

![A lit kiln, workbench and an approaching creature after dark](docs/images/night.jpg)

### Travel

Press **M** within eight blocks of home or right-click a waystone. Choose a destination and select **Travel**. You keep your inventory, equipment and health. Each dimension remembers your position, terrain, map pin, time and machines. You can always return to the Surface from the atlas. Shape mode allows travel anywhere.

| Destination | A route to try |
| --- | --- |
| Surface | Follow the shore, search the ruins and set a new home with a bedroll. |
| Cinderdeep | Walk north across the lantern bridge to the foundry. For supplies, go a few steps south from the landing and follow the tunnel east into the geode. |
| Skyreach | Take the northern bridge to the observatory. Follow the eastern crossing south of the landing for a six-note carillon. Right-click a chime to tune it and step on its plate to play. |

<p>
  <img src="docs/images/cinderdeep.jpg" width="49%" alt="A lantern bridge leads to the foundry across a volcanic valley">
  <img src="docs/images/skyreach.jpg" width="49%" alt="A bridge through the floating orchards of Skyreach">
</p>

Drag the atlas to pan, scroll to zoom and right-click to place or clear a compass pin. After a death, follow the pack marker back to your drops. They last five minutes of active time in that dimension. A fall below the Skyreach islands carries you home with your gear and costs food in Wander.

![Atlas with discovered landmarks and dimension travel](docs/images/atlas.jpg)

## Controls

| Action | Input |
| --- | --- |
| Walk, jump, crouch, sprint | W A S D, Space, Shift, Ctrl or R |
| Mine or attack, place or use, pick block | Left, right, middle mouse button |
| Draw and fire a bow | Hold right mouse, then release |
| Select hotbar slot | Mouse wheel or 1 through 0 |
| Satchel and crafting | E or Tab |
| Move a stack, split a stack, quick move | Left-click, right-click, Shift-click |
| Divide a held stack evenly, leave one per slot | Left-drag, right-drag |
| Swap an inventory slot with the hotbar | Hover the slot and press 1 through 0 |
| Atlas and dimension travel | M |
| Field guide | H, then arrow keys or 1 through 8 |
| Drop one, drop stack | Q, Ctrl+Q |
| Fly in Shape mode | F or double-tap Space |
| Console and command history | / or T, then Up or Down |
| Hide interface, diagnostics, full screen | F1, F3, F11 |
| Pause and settings | Esc |

The top-left FPS counter is on by default. **Settings** lets you hide it, turn off walking sway, change interface size and brightness, and tune rendering quality. Reduce **Full detail** to lighten the load on world generation. Lower **Resolution** or **Shadows** to reduce graphics work.

### Worlds and backups

Worlds and settings live in `%APPDATA%\Fellspar` on Windows and `~/Library/Application Support/Fellspar` on macOS. Set `FELLSPAR_HOME` to use another folder. Under **Worlds**, archiving a world is reversible. Permanent deletion is a separate action in the archive.

When you first open a 0.1.0 world, the game saves a playable copy in `backup-v0.1.0` inside that world before upgrading it. If the name is taken by a different copy, a number is added. A failed backup stops the upgrade. Old saves start on the Surface.

Use 0.2.0 for the upgraded world. Earlier versions cannot preserve the extra dimensions. To revisit the old save, close the game and copy the backup into a **new folder** directly under `worlds`. For an independent backup, copy the complete world folder, including `realms`, to another location while the game is closed. Permanently deleting an archived world removes its internal backup too.

<p>
  <img src="docs/images/mirefen.jpg" width="49%" alt="Trees in the Mirefen">
  <img src="docs/images/circle.jpg" width="49%" alt="A stone circle on the Surface">
</p>

## Performance

The [performance notes](docs/PERFORMANCE.md) cover frame times, world loading and the cost of walking through all three dimensions. The [measured results](docs/benchmark-m2.json) use a release build on Apple Silicon. In a window, vertical sync can limit frame rate to the display refresh rate.

## Build from source

Install [stable Rust](https://rustup.rs/) and use a GPU with Metal, Vulkan or DirectX 12. Linux is untested.

```sh
git clone https://github.com/Dodothereal/fellspar.git
cd fellspar
cargo run --release --locked
```

On macOS, run `tools/package-macos.sh` to build `dist/Fellspar.app`. See the [release checklist](docs/RELEASING.md) to package both platforms.

## Development

```sh
cargo test --workspace --locked
cargo run --release --locked -- playtest
cargo run --release --locked -- bench
```

The playtest drives the game with simulated input and requires a GPU. Run `cargo run --release --locked -- help` for screenshot and audio export commands. To record a fixed-step walkthrough with the actual renderer and stereo mixer, set `FELLSPAR_CAPTURE` to an output folder and run the test below. It uses FFmpeg from your path or `FELLSPAR_FFMPEG`. Omit `FELLSPAR_CAPTURE` to run the test without video encoding.

```sh
cargo test --profile fast --locked -p fellspar playtest::walkthrough -- --ignored --nocapture
```

Run the rendering, input and audio tests on a machine with a supported GPU using `cargo test --workspace --locked --profile fast -- --ignored --test-threads=1`. Rebuild the artwork in this guide with `fellspar icon assets/logo.png --size 512` and `fellspar icon assets/wordmark.png --wordmark --size 1152`.

- [Core](crates/core) handles world generation, lighting, meshing, streaming, simulation and saves.
- [Game](crates/game) contains the renderer, procedural art, audio, interface and window.
- [Marcellus](assets/fonts/marcellus/OFL.txt) and [Alegreya Sans](assets/fonts/alegreya-sans/OFL.txt) are bundled under the SIL Open Font License.
