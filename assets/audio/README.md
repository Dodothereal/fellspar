# Fellspar sounds

The embedded bank contains 231 short effects and 19 ambience loops selected from original generations made for Fellspar with ElevenLabs Sound Effects. It covers footsteps and tools on different materials, swimming, weather, the shoreline, caves, forests and the calls of all 14 living species. Each recorded action shuffles its takes before repeating. The game mixes the recordings with its own synthesis, including material resonances, animal voices, chimes and music.

The game needs only the checked-in bank and index. No network connection, credentials or separate audio installation are required. Run `fellspar sounds <folder>` to hear a sample of each action and the three music moods.

## Rebuilding the bank

`foley.ima` holds mono IMA ADPCM in 1,024-byte blocks at 32 kHz. Each row of `foley.rs` gives the byte offset, decoded length and loop flag. Its comment records the original take number, generation ID and source frame range at the indexed rate, excluding the end frame. Loop lengths account for the crossfade at the seam.

To reproduce the selection, place the original audio files in `raw/<name>-<take>.audio` under a local source directory. Use the name and take number from the index. The originals are kept outside the repository. With Python 3.10+ and FFmpeg 9, run this from the repository root.

```sh
FELLSPAR_FOLEY_INPUT=/path/to/sources python3 tools/pack-foley.py --from-index
cargo test --locked --profile fast -p fellspar audio::
```

Set `FFMPEG` if the executable is outside your path. To change the selection, omit `--from-index` and supply the source lists and edit decisions described in [the packer](../../tools/pack-foley.py). Repacking works offline.
