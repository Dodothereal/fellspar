# Fellspar sounds

Sound effects and music are built into the game. Playback works offline with no credentials, extra files or audio plug-ins. Use `fellspar sounds <folder>` to export examples of the effects and three stretches of the Surface score.

## Music

The shared bank holds 14 instrumental pieces composed for Fellspar with ElevenLabs Music v2.5. The title, different times of day, forests and fields, coast, snow, rain, caves, danger, Cinderdeep and Skyreach have their own cues. Individual expansions add their own banks. The player pauses the score with the game, waits for a change of scenery to settle, and keeps a separate playback position for every piece. A fight can interrupt immediately.

Each `score.pack` concatenates the original 48 kHz stereo MP3 files in the order listed by its neighbouring `score.rs`. That index records the byte ranges, source generation IDs and individual gains for loudness matching. Only audible tracks have active decoders. They stream from memory one MP3 frame at a time. Tests read every track to the end and check its channel format, level and duration.

## Effects

The shared ElevenLabs Sound Effects bank contains 252 short effects and 23 ambience loops. It covers different surfaces, tools, swimming, weather, shorelines, forests, caves, wildlife and both outer realms. The mixer shuffles takes and layers them with the game's own resonances and pitched chimes. Additional banks in subdirectories use the same format.

## Rebuilding a sound effects bank

`foley.ima` holds mono IMA ADPCM in 1,024-byte blocks at 32 kHz. Each row of `foley.rs` gives the byte offset, decoded length and loop flag. Its comment records the original take number, generation ID and source frame range at the indexed rate, excluding the end frame. Loop lengths account for the crossfade at the seam.

To reproduce the selection, place the original audio files in `raw/<name>-<take>.audio` under a local source directory. Use the name and take number from the index. The originals are kept outside the repository. With Python 3.10+ and FFmpeg 9, run this from the repository root.

```sh
FELLSPAR_FOLEY_INPUT=/path/to/sources python3 tools/pack-foley.py --from-index
cargo test --locked --profile fast -p fellspar audio::
```

For an expansion, set `FELLSPAR_FOLEY_PACK` to its subdirectory name. Set `FFMPEG` if the executable is outside your path. To change the selection, omit `--from-index` and supply the source lists and edit decisions described in [the packer](../../tools/pack-foley.py). Repacking works offline.
