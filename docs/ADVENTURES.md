# The keepers of Fellspar

**Press J to open Adventures.** Each illustrated page shows a place, the attack to watch for and the reward you can make. Pick a page with the arrows or its key. Press **Enter** to put the bell on your compass. If a keeper is still asleep, the journal leads you to the earlier fight first. You can also open Adventures from the pause menu.

![A page from the adventure journal](images/adventure-book.png)

## First hunt

On a fresh world with seed `2026`, Briar Ring is a short walk from spawn. Bring a blade, food and a tonic. Right-click the bell and keep an eye on the ground. A line marks Thornback's run before it charges. Move across the line, let the boar skid to a halt and strike from the side.

Each of the three opening fights wakes a larger keeper. Follow one path all the way through or collect the first three crests before tackling the others.

| Key | Place | Keeper | What the crest makes |
| --- | --- | --- | --- |
| 1 | Briar Ring | Thornback | The Briar Cleaver sweeps through a crowd. |
| 4 | Heartroot | Elderbloom | The Bloom Reaper heals you when it lands a blow on a hostile creature. |
| 2 | Mirror Cloister | Glasswing | The Prism Bow splits one arrow into three. |
| 5 | Brass Meridian | Sunspindle | The Solar Lance pierces targets up to seven blocks away. |
| 3 | Chime Gate | Bellkeeper | The Chime Maul knocks enemies away from the impact. |
| 6 | Tempest Roost | Stormcrown | Gale Boots give a second jump and cushion your landing. |
| 0 | Starfall Palace | Moonwake | The Star Mantle lets you glide. Hold Space as you fall. |
| K | Ironworks | Kilnheart | The Ember Drill cuts a 3×3 tunnel. Crouch for a single block. |

Make the Cleaver, Bow and Maul at a workbench. Use an anvil for the remaining five. Press **E** and search the recipe book for the name. You can place spare crests as trophies.

## Three trials without combat

- **7 · Songwell.** Listen to the phrase or follow the lit bars. Right-click the keys in order. The first win doubles your breath underwater.
- **8 · Lantern Ascent.** Climb from the first stair to the crown, tapping the six gold lights in order. A win lets you fall four extra blocks safely. Try to beat your best time.
- **9 · Star Loom.** Each press flips a star and its direct neighbours. Light all nine to keep every third arrow you fire.

## Beyond the Surface

Use **M** near home or at a waystone to change realms. Open **J** again on arrival for a local route. After all six Surface keepers fall, take the west bridge to Starfall Palace in Skyreach and call Moonwake. Watch the floor below the whale when it dives.

The Ironworks in Cinderdeep is an independent challenge. Three waves of guards pour through its gates, then Kilnheart walks onto the furnace floor. Move between the marked slag impacts and leave room for the hammers. The journal keeps your best siege time. Bring the crest, five Iron Bars and two Ember Hearts to an anvil for the drill.

![Moonwake in Starfall Palace](images/starfall.png)

## Reasons to return

- Search each of the six Surface combat sites for a hidden reliquary. Collect all six seals to unlock **Return home** in the journal outside fights and trials. Get out of your vehicle before returning.
- Ring a cleared bell while holding its matching crest for a harder encore. Master all six Surface encores to gain ten percentage points of guard.
- Craft a **Vigil Bell** at the workbench with four Copper Bars, one Fell Brick and one Lumen Dust. Choose a keeper with **J** and **Enter**, then ring your own bell facing a broad, clear floor. Leave room eight to ten blocks ahead. In new Wander worlds, win the original fight first. In worlds made before this update you can follow the same combat progression with a crafted bell. The new structures and trials need fresh terrain generation in a new world.

## Music at home

Use a Chime, three Copper Bars and two planks at a workbench to build a **Gramophone**. Right-click it, browse with the wheel or arrow keys, and press **Enter** to lower the needle. Each keeper unlocks its battle theme in Wander. Shape has the entire collection of 24 records, including the driving and flight themes. Press **Esc** to keep listening while you build nearby. **Space** stops playback in the record browser. Breaking the cabinet, going 32 blocks away or changing worlds stops the record.

![The gramophone playing Moonwake's theme](images/gramophone.png)

## Reproduce the screenshots

Run the following on a machine with a supported GPU. These tests use disposable worlds. The tour skips the long walks and shortens the battles. The separate Wander combat tests simulate the fights with normal equipment.

```sh
FELLSPAR_ADVENTURE_SHOTS="$PWD/shots" cargo test --profile fast --locked -p fellspar playtest::adventures:: -- --ignored --test-threads=1
FELLSPAR_CAPTURE="$PWD/shots" cargo test --profile fast --locked -p fellspar across_the_vigils -- --ignored --test-threads=1
```
