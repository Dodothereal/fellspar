# Painting Fellspar

In a meadow, the eye should find the path, the flowers and the cabin before it notices a single blade of grass. Underground, a seam should be easy to spot even if you cannot see its colour. **Choose what deserves attention before choosing the palette.**

<p>
  <a href="images/material-board.png"><img src="images/material-board.png" width="49%" alt="Daylit patches of ground, rock, wood, pale surfaces, cut logs and six ore seams"></a>
  <a href="images/workshop-board.png"><img src="images/workshop-board.png" width="49%" alt="Daylit pieces of felt, woven reeds, metal, cut stone, tiles and lamps"></a>
</p>

Each patch is a three-by-three square of blocks in the game at full daylight. Look at the first board from a distance. The rock should settle into the background. The cut logs should read as rings, the planks as courses and the seams as discoveries. On the second board, the three neutral felts should separate cleanly, and the rivets should be visible on both copper and sunmetal.

## Choose a role

| Priority | What the player sees | How to paint it |
| --- | --- | --- |
| 1 · Landscape | Ground, cut banks, cliffs, snow and ice | Use broad connected shapes around a narrow middle range. Leave quiet space. A path across a hill should be easier to follow than the tile boundaries. |
| 2 · Growth | Crowns, grasses, vines and crops | Let the silhouette carry the species. Group leaves into sprays, leave holes for sky and root the smaller plants in the ground colour. |
| 3 · Construction | Timber, masonry, fabric, glass, metal and furniture | Let the method of construction show. Split, saw, weave, glaze or hammer the base material. Line up joints and keep panels calm enough to build a whole house. |
| 4 · Discoveries | Flowers, fruit, seams, gems and decorative inlays | Spend colour on the visible part of the prize. Keep the stalk, host rock, setting and surrounding ground familiar. |
| 5 · Gameplay cues | Interactions, damage, powered devices, landmarks and attacks | Keep the cue clear in motion, in shade and in grayscale. Use a distinct symbol or change in shape. Put light on the working part. |

Icons and model skins follow the same priorities at a smaller scale. A bright tool edge can stand out in the satchel. A vehicle needs a quieter body so the canopy, lights and warnings remain clear. A boss's attack cue takes priority over decorative armour.

Use the exhaustive [family list](../crates/game/src/paint/book.rs) to place a new face. A rare block used across an entire cliff still needs a landscape palette. Water has its own protected role. The magenta checker is reserved for missing art.

## Choose the pigments

Build an ordered ramp from cool or deep shadow to a warmer exposed edge. In a seven-colour ramp, draw most of the surface with steps 2, 3 and 4. Use 1 and 5 for turns. Save 0 and 6 for the tightest recess or a small glint. Skip endpoints entirely when a material needs less contrast.

| Starting point | Middle ink in sRGB | Distinguishing marks |
| --- | --- | --- |
| Sunmead turf | `#547448` | Small groups of bent tips on broad green patches |
| Duskwood turf | `#616A59` | Cool sage under violet crowns |
| Emberfall turf | `#796F48` | Dry, broken windrows under rust-coloured leaves |
| Loam | `#6C523D` | Rounded walnut-brown clods and a few cooler flints |
| Fellstone | `#797874` | Neutral warm planes with a pair of broken ledges |
| Basalt | `#48494B` | Deep charcoal blocks with vertical breaks |
| Sand | `#9D8D70` | Low, uneven crests and a fragment of shell |
| Lanternwood | `#987449` | Honey-brown heartwood with offset rings and long cuts |
| Rosestone | `#9C6A5D` | Folded pink clay with a darker iron vein |

These are inputs. The bake shades recesses and the sky changes how the result looks. Use the [shared pigments](../crates/game/src/paint/pigments.rs) for raw and finished materials. A new board should inherit its tree's cut face. A brick should inherit its quarry. Change the marks, joint depth and polish to express craft.

At a biome boundary, keep a shared earth colour and carry one tone across the join. Give the new biome a characteristic plant or rock. For example, the cool ground in Duskwood meets the ochre meadow in Emberfall through muted greens. The crowns carry most of the seasonal colour. A cut bank exposes the same loam below its roots anywhere in the world.

### Keep the light

**Preserve the game's lighting, water and reflections.** Review with the normal sun, sky, exposure, shadows, bloom, fog, refraction and reflected scene. Keep the wave painting, caustic field and their sampling intact. A newly painted bank will naturally change its reflection.

If snow disappears in the sun, bring down its middle inks and keep blue in the compressed hollows. If a board looks varnished, check the board's gloss and relief. If a forest shimmers, inspect leaf coverage, isolated highlights and the smaller mip levels. Leave the rendering settings and shaders alone for these corrections.

## Draw the face

The source of truth is [`paint`](../crates/game/src/paint/mod.rs). The game paints a 32 × 32 tile for each layer at startup. Keep existing texture, block, item and skin indices stable. Append new entries to the appropriate list, wire the painter and check the faces on the model.

1. **Start at 16 × 16.** Sketch a few connected masses. Plan the shadows, dominant direction and quiet areas. For natural faces, [`tile`, `stamp` and `sprite`](../crates/game/src/paint/nature/pixel.rs) draw each cell two texels wide. Digits `0…6` select the main ramp, `a…g` a second ramp in a sprite, and `.` leaves the previous layer intact. Short sprites sit on the bottom edge.
2. **Finish at 32 × 32.** Use `fine` for fragments, tips or seams. Use `trace` to colour inside a silhouette while keeping opacity and emission. Grouping three marks around one fracture usually reads better than scattering the same marks across the tile. The [worked materials](../crates/game/src/paint/craft.rs) use `tile` for whole cells and `detail` for single texels.
3. **Check the repeat.** Patches can wrap. Keep striations broken and vary the spacing between marks. Look for diamonds, ladders, crosses, paired dots and obvious frames. In [`material`](../crates/game/src/paint/mod.rs), negative `vary` lets the terrain mirror the face on either axis. Reserve that for orientation-independent paintings. Keep roots, bark, roof tiles and lettering upright. Ice sheets span two blocks. Other faces repeat once per block.
4. **Inspect the channels.** The colour map stores sRGB and opacity. The surface map stores normal X, normal Y, gloss and glow. [`Px` and `Art`](../crates/game/src/paint/brush.rs) supply the inputs. A raised lip casts a small contact shade on solid paint. Height must follow the drawing. Keep pockets low and rivets high. Use gloss around 0.02–0.08 for wool and dry earth, around 0.1 for sawn wood and 0.4–0.55 on clean metal. Give oxide a softer finish. Put glow on the ember, glyph or filament. Respect the existing block light and gameplay cues.
5. **Check distance.** The game bakes 32, 16, 8, 4, 2 and 1 pixel levels. Colour is averaged in linear light by coverage. Hidden RGB extends a single texel beyond a cutout after filtering. Keep silhouette holes open, inspect thin stems against sky and shade, and check the 8 × 8 image in grayscale. A good tile still reads without the finest marks.

### Specific surfaces

- **[Plants](../crates/game/src/paint/nature/plants.rs) and [trees](../crates/game/src/paint/nature/trees.rs)** need strong negative space. Keep the centre of a leaf spray dark enough to support its turned tips. Each [crop](../crates/game/src/paint/nature/crops.rs) gains visible area at every growth stage.
- **[Ore](../crates/game/src/paint/nature/stone.rs)** keeps at least half the host rock intact. Coal, copper and iron sit in Fellstone. Fellspar, starsteel and sunmetal sit in Darkfell. Give inclusions a recognizable shape, such as a coal slash or a crystal fan. Reserve emission for the rare seams.
- **[Construction](../crates/game/src/paint/craft/)** needs to work as a wall, a slab and a stair wherever those forms exist. Check exposed ends and rotated beams. Keep glass centres open. Test off and on states together. Check the gramophone from four directions and the continuity of the waystone rune across the join.
- **[Item icons](../crates/game/src/paint/items.rs)** start in a 16 × 16 grid. Leave room for a one-cell outline. Use `0…5`, `A…F`, `a…f` for the six-step material ramps. Use `#` for a deep internal seam. Match the grip and tier markings of [held tools](../crates/game/src/models/hand/tools.rs) using `TOOL_METALS` and `TOOL_BINDINGS`. Check the satchel, the belt and the hand.
- **[Skins](../crates/game/src/paint/items/skins.rs)** are sampled on boxes and multiplied by model tints. Keep `Plain` white. Check the cropped centre on small limbs, seams on broad backs, cutout masks, moving joints and distant poses. Keep targets and warning lights readable through the animation.

## Measure the result

These checks apply to baked textures before scene lighting. They prevent a blank block and a field of sparkling noise from passing on the strength of a pleasant colour alone.

| Family | Brightness spread at 8 × 8 | Mean adjacent difference at 32 × 32 |
| --- | ---: | ---: |
| Ground | 3 to under 11.5 | ≤ 8.5 |
| Canopy | 6 to under 17 | ≤ 11 |
| Masonry | 3 to under 16 | ≤ 12 |
| Planks | 4 to under 12 | ≤ 9 |
| Dyed felt | 1 to under 5.5 | ≤ 2.5 |
| Ore seams | Over 12 | Inspect the host rock and inclusions together |

Brightness is `0.21 R + 0.72 G + 0.07 B` on 0–255 sRGB bytes. Spread is the population standard deviation. Adjacent difference measures the average absolute step along the two axes, including the wrap. Ignore pixels with alpha below 108 and pairs crossing the silhouette.

On ground, keep mean HSV saturation at or below 60%, full-size spread at or below 16, and at most 12 isolated flecks. A fleck is more than 20 brightness units lighter or darker than all four neighbours. These are limits. For a typical meadow, Sunmead averages about 38% saturation, a full-size spread of 9 and an adjacent step of 4. Fellstone averages about 5%, 9 and 3. Check related materials in [the review tests](../crates/game/src/paint/review.rs) before changing a shared ink.

## Review a change

Run from the root of the checkout. The HTML carries the actual baked layers and works offline.

```sh
mkdir -p shots
cargo test --locked --profile fast -p fellspar paint::
cargo run --locked --profile fast -p fellspar -- sheet shots/textures.html
cargo run --locked --profile fast -p fellspar -- sheet shots/atlas.png
```

Search by layer number, texture name or block name. Use the arrow keys to step between drawings. Inspect colour, grayscale, normals, gloss, glow and opacity. Try **Tile 3 × 3**, then **Actual size** at 16 and 8 pixels. The book repeats the same oriented tile. Verify world-space mirroring in the game.

On a machine with a supported GPU, capture the [three daylight boards](../crates/game/src/headless/tests/materials.rs), then check the inn, the canyon, a meadow at noon and low sun, and the coast. Use the same seed, framing, time and quality for both versions.

```sh
FELLSPAR_STILLS=shots cargo test --locked --profile fast -p fellspar \
  material_boards_in_full_sun -- --ignored --nocapture
cargo run --locked --profile fast -p fellspar -- shot shots/check.png \
  --width 1440 --height 900 --detail 7 --horizon 3300 --seed 2026 \
  --tour 'OrchardInn::-18:17:0.42:29,RedCanyon:40:-19:12:0.47,Sunmead:10:-20:3:0.44,Sunmead:85:-18:2:0.27,Windmill::-13:11:0.41:26'
cargo run --locked --profile fast -p fellspar -- playtest shots/play
```

Each daylight board reports RGB, brightness spread and the share of pixels with any channel at 250 or above. A nearly white patch can still hide a beautiful drawing. Inspect the pale materials first, then compare the quiet turf with the seams and test the dyes side by side.

Open `shots/play/14-landmark.png`. At 620 blocks the marble checks merge into a single colour. The tower should still stand out against the trees and hillside on both sides. At 1 × 1, keep marble at least 32 brightness units above Fellstone and the common meadow and woodland backgrounds in the review test. If it disappears, compare those colours in the book and adjust the balance of the two stones. Check the close view on the workshop board again so the veins survive direct sun. Finally, walk past a continuous wall or hillside. Check the view while turning and look across the water.
