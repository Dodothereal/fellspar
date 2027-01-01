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
  <a href="docs/PERFORMANCE-0.3.md">Benchmarks</a> &nbsp; / &nbsp;
  <a href="#development">Development</a>
</p>

![A lamplit boathouse and a rising moon reflected in Coral Shoals](docs/images/boathouse.png)

## Play

**[Fellspar 0.6.1](https://github.com/Dodothereal/fellspar/releases/tag/v0.6.1)** adds GPU-driven two-pass Hi-Z occlusion culling, native 16-bit fragment shading, early-Z planar water reflections and 2D quad-shared TAA on top of **[0.6.0 · A World Repainted](https://github.com/Dodothereal/fellspar/releases/tag/v0.6.0)**, raising frame rates on high settings with the same artwork, lighting, shadows, water and reflections.

| Platform | Download | Installation |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-Windows-x64.zip) | Extract the folder and run `Fellspar.exe`. |
| macOS on Apple Silicon | [DMG](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-macOS-arm64.dmg) or [ZIP](https://github.com/Dodothereal/fellspar/releases/latest/download/Fellspar-macOS-arm64.zip) | Copy `Fellspar.app` to Applications and open it. |

The Windows build is cross-compiled and unsigned. The Mac app is ad hoc signed and has no Apple notarization. Your operating system may warn on first launch. Check the [release notes and checksums](https://github.com/Dodothereal/fellspar/releases/latest) for testing details.

Choose **New world**. **Wander** starts with an empty satchel. **Shape** gives you flight and a catalogue of building materials. Try seed `2026` to start in a meadow by the sea. Press **H** for an illustrated guide that pauses the world.

Download the [texture book and before-and-after gallery](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Textures.zip). Extract the ZIP and open either HTML file in a browser. Compare 18 views with 0.5.0 or look through every layer at its actual size. Both work offline.

Watch the [76-second showcase](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Showcase.mp4), [a dive through the shallows](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Shallows.mp4), the [adventure tour](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Adventures.mp4) or the [fleet showcase](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Fleet.mp4), or browse the [full-resolution screenshots](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Screenshots.zip). These captures use scripted play, a stocked hotbar and fixed 60 Hz input. The tours skip long journeys and shorten battles.

Listen to the [music sampler](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Sampler.mp3) or download the [complete soundtrack and playlist](https://github.com/Dodothereal/fellspar/releases/download/v0.6.0/Fellspar-Soundtrack.zip). All music and effects are included in both game builds.

### Ring a Vigil Bell

Start a fresh **Wander** world on seed `2026`. Press **J**, choose **Briar Ring** with **1**, then press **Enter** to chart a path. Right-click the bell in the clearing to challenge Thornback. Watch the line of its charge, step sideways and hit it while its tusks are in the dirt.

<p>
  <img src="docs/images/heartroot.png" width="49%" alt="Elderbloom opens three sets of jaws under the Heartroot canopy">
  <img src="docs/images/ironworks.png" width="49%" alt="Kilnheart raises its hammers over the Ironworks floor">
</p>

The [adventure guide](docs/ADVENTURES.md) covers eight keepers, three trials, hidden seals, rematches, the Ironworks siege and the records you can play at home. Old worlds keep their landscapes. Craft a Vigil Bell to fight the keepers there.

### Explore the expanded Surface

**Start a new world in this build** to explore all 32 biomes and 28 kinds of landmark. Earlier saves keep their original terrain generator, even beyond the edge of the explored map. Keep new worlds in this build or later.

Try seed `2026` in Shape mode. Press **/**, type `locate Windmill` and press **Enter** to mark a grain windmill on the compass and atlas. Follow the coast to the lighthouse, then try `/locate Orchard Inn` to find a warm room among fruit trees. Each search replaces the current pin. Use the same command with a biome name, such as `/locate Moss Karst`.

<p>
  <img src="docs/images/orchard-inn.png" width="49%" alt="A timber inn with striped awning and flowering trees among the autumn woods">
  <img src="docs/images/lighthouse.png" width="49%" alt="A striped lighthouse, keeper's cottage and jetty above clear shallows">
</p>

| New biomes | Landmarks to look for |
| --- | --- |
| Blossom Vale, Amberwood, Chalk Downs | Grain windmill, Orchard inn, Glasshouse |
| Willow Marsh, Cloud Forest, Moss Karst, Moon Grove | Apothecary, Forest archive, Moon shrine |
| Sunsteppe, Red Canyon, Glass Desert, Ash Barrens | Caravanserai, Mosaic baths, Sun temple |
| Heather Moors, Silver Taiga, Glacier Basin | Woodcutters' lodge, Bell abbey, Aurora beacon |
| Kelp Forest, Prism Reef and the surrounding ocean | Lighthouse, Shipwreck, Tide temple |

<p>
  <img src="docs/images/red-canyon.png" width="49%" alt="Bands of red, gold and pink stone crossing the walls of Red Canyon">
  <img src="docs/images/prism-reef.png" width="49%" alt="Sunbeams crossing pink coral and blue crystals in Prism Reef">
</p>

Look for supplies in each landmark's coffer. Bring some stone home to try two new workbench recipes. Four pieces of Rosestone or Jasper make four Rose Bricks. Four Ochrestone Bricks and one Verdigris make four Azure Tiles.

### Watch the shore

Hold **Z** to bring distant animals into focus. The view moves in smoothly and your mouse slows down for finer control. Release **Z** to return to your usual field of view. You can draw a bow while zoomed in.

Watch for grazing Brambleharts in the meadow. Keep a little distance and listen for their calls. Frostfoxes hunt in snowy country. Follow a Sailwing out over the coast, then dive to look for schools of Ribbonrays. Press **H**, then **9** for field marks and habitats.

<p>
  <img src="docs/images/brambleharts.png" width="49%" alt="A pair of Brambleharts looking up from the meadow at the sound of the player">
  <img src="docs/images/frostfox.png" width="49%" alt="A blue and white Frostfox raising its muzzle in a snowy clearing">
</p>

At the water's edge, **World** reflections show the underside of islands even when they are above the top of the screen. Dive below the kelp and look up. Ripples bend the view of the sky, shafts of sunlight cross the water and bright patterns move across the seabed. At a shallow viewing angle, the underside of the surface reflects the reef.

<p>
  <img src="docs/images/shoals.png" width="49%" alt="Suspended islands mirrored in the ripples above a kelp bed">
  <img src="docs/images/surfacing.png" width="49%" alt="Light through the reef surface beside the boathouse">
</p>

### Build a lakeside home

Press **H**, then **0** for the building guide. Try copperbound beams with timber frames and lime plaster. Add lattice glass, a bookshelf and a wicklight panel to light the room. Finish with woven rushes, a sunbell mosaic and herringbone parquet. You can also cut parquet, river paving, clay roof tiles and slate shingles into stairs and slabs. All 20 additions are craftable in Wander and available in Shape.

### A first day in Wander

1. Hold the left mouse button on a tree trunk to gather two logs. Press **E** and use the recipe book to turn both into eight planks.
2. Open **Home** in the book and spend six planks on a workbench. Click a missing ingredient to see how to make it. **Back** returns to the original recipe.
3. Put the bench on the hotbar and right-click the ground to place it. Stand nearby to unlock its recipes. Two spare planks make four hafts. Look for flint in scree and gather plant fibre from reeds.
4. Pick berries for the trail. Hold the right mouse button with food selected to eat. Each drumstick holds two food points. Meals can also build a reserve called saturation, which you spend first. Hover over food to see its effects.
5. Stay above seven and a half drumsticks to recover health. At two or fewer you lose the ability to sprint. An empty stomach costs half a heart every eight seconds until you have half a heart left. Shape mode has no hunger cost.

![Making a workbench with the recipe book](docs/images/crafting.jpg)

Plan for darkness before your first night. Place lights around your bench and keep a weapon on the hotbar. Hold Shift to stop at the edge of a ledge when building.

<p>
  <img src="docs/images/night.jpg" width="49%" alt="A lit kiln, workbench and an approaching creature after dark">
  <img src="docs/images/moonrise.png" width="49%" alt="Two cratered moons rising over the lake">
</p>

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
| Zoom in | Hold Z |
| Select hotbar slot | Mouse wheel or 1 through 0 |
| Satchel and crafting | E or Tab |
| Move a stack, split a stack, quick move | Left-click, right-click, Shift-click |
| Divide a held stack evenly, leave one per slot | Left-drag, right-drag |
| Swap an inventory slot with the hotbar | Hover the slot and press 1 through 0 |
| Atlas and dimension travel | M |
| Field guide | H, then arrow keys or 1 through 0 |
| Adventures and routes | J, then arrows or 1–9, 0, K. Enter charts a route |
| Gramophone | Right-click to browse, Enter to play, Space to stop, Esc to leave |
| Drop one, drop stack | Q, Ctrl+Q |
| Fly in Shape mode | F or double-tap Space |
| Console and command history | / or T, then Up or Down |
| Hide interface, diagnostics, full screen | F1, F3, F11 |
| Pause and settings | Esc |

### Drive and fly in Shape

<p>
  <img src="docs/images/shape-fleet.png" width="49%" alt="The Shape inventory with a Roadster, Rover, Falcon and Kestrel">
  <img src="docs/images/falcon-flight.png" width="49%" alt="Banking the Falcon over the autumn woods">
</p>

Press **E** in **Shape** and select **Vehicles**, or type a model name in the catalogue. Choose a vehicle and point at open ground. **Q** or the wheel rotates the preview in 45° steps. **Left-click** to park it, **right-click** to take the controls, or press **Esc** to cancel. To start an aircraft in midair, fly up with **F** and **Space** until the ground is well below you, face the horizon and right-click.

| Vehicle | Controls | Rockets per rack |
| --- | --- | --- |
| Roadster | W to accelerate, S to brake and reverse, A/D to steer, Space to drift | 2 |
| Rover | Same controls, with more grip and clearance on rocky slopes | 4 |
| Falcon | W to build speed, Space to lift off at 15 m/s, mouse to pitch and turn, A/D to bank. Release W to cruise. Shift to descend, S to slow down and land | 6 |
| Kestrel | Space to rise, Shift to descend, mouse to turn and aim, WASD to fly and strafe. Release the controls to hover | 4 |

Hold **W** with **R** or **Ctrl** to boost. **C** switches between chase and nose views, **X** centres the view or levels the jet, and **Z** zooms in. Use the mouse to look around a car and **B** to sound its horn.

**Weapons damage buildings and terrain.** Hold **left mouse** for the cannon and watch the heat gauge. **Right mouse** launches a rocket. Keep the sight near a visible creature or parked vehicle until the brackets turn red and you hear the lock tone. A locked rocket follows a moving target. Fire before lock or press **G** for direct fire to aim at the ground. Rockets can destroy parked vehicles and leave craters up to about 15 blocks across. An empty rack reloads in 3.2 seconds.

Press **V** to get out, then look at a vehicle and press **V** or **right-click** to board again. On foot in Shape, **Shift+V** removes the vehicle under the crosshair. Only the Shape catalogue can create vehicles. In Wander, you can board existing vehicles and must slow down and land to get out. The atlas marks parked vehicles in the current dimension. Each dimension saves its own fleet, including your seat if you quit while driving or flying.

### Tune performance, motion and sound

Music follows the time of day, weather and terrain. Listen for string and piano themes in the fields, quieter music underground, and separate scores for Cinderdeep and Skyreach. Returning from a quick detour picks up the piece where you left it. The soundtrack and sound effects [run offline](assets/audio/README.md).

Press **Esc** and open **Settings**. The top-left FPS counter is on by default. **F3** shows more detail.

- **Magnification** sets the strength of the Z lens from 1.5× to 8×. The default is 3.5×. Equipped items sit on the right. Only an empty slot shows your hand. **Hand sway** adjusts idle and walking motion. **Bob** controls camera movement.
- **Reflections** defaults to **World**. **Screen** uses scenery already in view. **Sky** is the lightest setting. Lower **Shadows** to reduce graphics work and **Full detail** to generate fewer nearby columns.
- **Sunbeams** controls underwater light shafts and moving patterns of focused light. Turn it off to save GPU time underwater. You can still see the sky and land through the surface.
- **Effects** adjusts footsteps, tools, wildlife and other actions. **Ambience** controls the sounds of your surroundings, including surf, wind, rain and caves. **Music** sets the score and **Master** adjusts the entire mix.
- **Night light** brings up the ambient light on the Surface after sunset. Leave it at zero for the original dark skies or move it to 100% for the brighter nights from 0.2.0. **Brightness** adjusts the entire view.
- **Frame limit** caps gameplay FPS. **Auto FPS** is off by default. Set a target to let the game adjust the resolution of the 3D view during sustained slowdowns. **Scale** sets the upper limit. Text and menus stay at the window's native resolution. A lower frame cap or synced display refresh limits the target.
- **Wildlife** sets the natural spawn budget, including a reserve for night creatures. **Particles** adjusts effects such as sparks and rain.

### Worlds and backups

Worlds and settings live in `%APPDATA%\Fellspar` on Windows and `~/Library/Application Support/Fellspar` on macOS. Set `FELLSPAR_HOME` to use another folder. Under **Worlds**, archiving a world is reversible. Permanent deletion is a separate action in the archive.

Version 0.6.1 reads the same saves as 0.5.0 and 0.6.0. Open your world as usual. Buildings, explored land and inventories stay where you left them.

Version 0.3.1 fills gaps under the water when generating seabeds, including unedited sections of existing worlds. Previously edited sections keep their saved blocks, including any old air pockets, so existing underwater rooms stay dry.

Opening an older world creates a playable backup inside its folder before the game upgrades it. Saves from 0.1 and 0.2 use `backup-v0.1.0` and `backup-v0.2.0`. The 0.3 and 0.4 releases shared a save format, so both use `backup-v0.4.0`. If the name is taken by a different copy, a number is added. A failed backup stops the upgrade. Browsing the world list leaves the saves alone.

**Keep upgraded saves in 0.5.0 or later.** The 0.4.0 release cannot open an upgraded save. To revisit the old save, close the game and copy the backup into a **new folder** directly under `worlds` before using the older version. For an independent backup, copy the complete world folder, including `realms`, to another location while the game is closed. Permanently deleting an archived world removes its internal backup too.

<p>
  <img src="docs/images/mirefen.jpg" width="49%" alt="Trees in the Mirefen">
  <img src="docs/images/circle.jpg" width="49%" alt="A stone circle on the Surface">
</p>

## Performance

The [Apple M2 benchmarks](docs/PERFORMANCE-0.3.md) compare 0.3.2 with 0.3.1, measure underwater rendering in 0.3.1 and compare 0.3.0 with 0.2.0 at 1080p. The [full runs](docs/benchmarks/m2-horizons.csv) cover terrain generation, memory, frame rates and stalls. Two sets of walking tests, [session A](docs/benchmarks/m2-horizons-walk.csv) and [session B](docs/benchmarks/m2-horizons-walk-b.csv), cover play in all three dimensions with wildlife and the HUD. In a window, vertical sync can limit frame rate to the display refresh rate.

## Build from source

Install [stable Rust](https://rustup.rs/) and use a GPU with Metal, Vulkan or DirectX 12. Linux is untested.

```sh
git clone https://github.com/Dodothereal/fellspar.git
cd fellspar
cargo run --release --locked
```

On macOS, run `tools/package-macos.sh` to build `dist/Fellspar.app`. See the [release checklist](docs/RELEASING.md) to package both platforms.

## Development

The [texture guide](docs/TEXTURES.md) covers the visual hierarchy, shared palettes and daylight checks. Run `cargo run --locked --profile fast -p fellspar -- sheet textures.html` to browse the full atlas offline, including individual material channels and every mip level.

```sh
cargo test --workspace --locked
cargo run --release --locked -- playtest
cargo run --release --locked -- bench
```

The playtest drives the game with simulated input and requires a GPU. Run `cargo run --release --locked -- help` for screenshot and audio export commands. To record a fixed-step walkthrough with the actual renderer and stereo mixer, set `FELLSPAR_CAPTURE` to an output folder and run the test below. It uses FFmpeg from your path or `FELLSPAR_FFMPEG`. Omit `FELLSPAR_CAPTURE` to run the test without video encoding.

```sh
cargo test --profile fast --locked -p fellspar playtest::walkthrough -- --ignored --test-threads=1 --nocapture
```

Replace `playtest::walkthrough` with `through_the_shallows` for a 29-second route. Mine a seam, swing a blade, draw a bow and dive through a staged shoal of fish before surfacing at the boathouse. Use `along_the_tide` for the longer coastal route. It begins with a natural herd on seed `2026`, then stages encounters with the other animals and builds a boathouse in a temporary world. The game runs each animal's movement, animation and sound. Use `FELLSPAR_STILLS` instead of `FELLSPAR_CAPTURE` for stills without FFmpeg.

Use `playtest::vehicles::` with `FELLSPAR_STILLS` to capture the Shape catalogue, a runway flight, a guided attack on a workshop and the saved crater. Use `fleet_showcase` with `FELLSPAR_CAPTURE` for a video of the four vehicles with engine and weapon audio. These tests use disposable worlds.

Run the rendering, input and audio tests on a machine with a supported GPU using `cargo test --workspace --locked --profile fast -- --ignored --test-threads=1`. Rebuild the artwork in this guide with `fellspar icon assets/logo.png --size 512` and `fellspar icon assets/wordmark.png --wordmark --size 1152`.

- [Core](crates/core) handles world generation, lighting, meshing, streaming, simulation and saves.
- [Game](crates/game) contains the renderer, procedural art, audio, interface and window.
- [Game audio](assets/audio/README.md) combines 250 original ElevenLabs sound effects and ambience takes with synthesized calls, material sounds and an adaptive score. The game plays offline.
- [Marcellus](assets/fonts/marcellus/OFL.txt) and [Alegreya Sans](assets/fonts/alegreya-sans/OFL.txt) are bundled under the SIL Open Font License.
