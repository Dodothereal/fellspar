#!/usr/bin/env python3
"""Build the embedded Fellspar bank from the local ElevenLabs originals.

Run python3 tools/pack-foley.py from the checkout. Requires Python 3.10+ and
FFmpeg (use FFMPEG to specify its path). No network access.
Use FELLSPAR_FOLEY_RATE=24000 for a smaller bank. Default is 32000 Hz.
Use FELLSPAR_FOLEY_PACK to select a named bank below assets/audio/.
Reads .cache/sunshafts/audio/takes*.json and raw/{id}-{take}.audio.
Use FELLSPAR_FOLEY_INPUT for a different source folder. With --from-index,
only raw/ is needed. The checked-in index supplies all selections and trims.
Optional .cache/sunshafts/audio/edits.json, keyed by source filename stem:
    {"wood-2": {"exclude": true}, "chip-1": {"start": 0.05, "end": 0.4}}
Times in seconds from the original start replace automatic trim on that side.
Remaining takes are packed by name and numeric take, without gaps.
"""
import argparse
from array import array
from concurrent.futures import ThreadPoolExecutor
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
INPUT = Path(os.getenv("FELLSPAR_FOLEY_INPUT", ROOT / ".cache/sunshafts/audio"))
OUTPUT = ROOT / "assets/audio"
if pack_name := os.getenv("FELLSPAR_FOLEY_PACK"):
    if not re.fullmatch(r"[a-z0-9_-]+", pack_name):
        raise ValueError("invalid sound pack name")
    OUTPUT /= pack_name
FFMPEG = os.getenv("FFMPEG") or shutil.which("ffmpeg") or (
    ROOT / ".cache/rework/capture/tools/imageio_ffmpeg/binaries/ffmpeg-macos-aarch64-v9.0"
)
RATE = int(os.getenv("FELLSPAR_FOLEY_RATE", "32000"))
if RATE not in (24000, 32000):
    raise ValueError("use 24000 or 32000 Hz")
BLOCK = 1024
FRAMES = 1 + (BLOCK - 4) * 2
FLOAT = "f32le" if sys.byteorder == "little" else "f32be"


def ffmpeg(*args, data=None):
    return subprocess.check_output(
        [FFMPEG, "-nostdin", "-v", "error", "-threads", "1", *args, "pipe:1"],
        input=data,
    )


def levels(x, size):
    return [math.sqrt(sum(v * v for v in x[i:i+size]) / size)
            for i in range(0, len(x), size)]


def trim(x, edit):
    # Keep a little pre-roll before the first attack and let quiet tails decay.
    hop = RATE // 250
    env = levels(x, hop)
    loud = max(env)
    if not loud > 1e-6:
        raise ValueError("silent source")
    first = next(i for i, v in enumerate(env) if v >= loud * 0.04)
    last = next(i for i, v in enumerate(reversed(env)) if v >= loud * 0.01)
    start = max(0, (first - 2) * hop)
    end = min(len(x), (len(env) - last + 8) * hop)
    if "start" in edit:
        start = round(edit["start"] * RATE)
    if "end" in edit:
        end = round(edit["end"] * RATE)
    if not 0 <= start < end <= len(x) or end - start < RATE // 40:
        raise ValueError("invalid or too short trim")
    return x[start:end], start, end


def crossfade(x):
    # Equal power for unrelated ambience. The wrap is now inside continuous
    # material. Put it at a quiet crossing to minimize ADPCM prediction error.
    n = min(RATE, len(x) // 6)
    for i in range(n):
        angle = math.pi * 0.5 * i / (n - 1)
        x[i - n] = x[i - n] * math.cos(angle) + x[i] * math.sin(angle)
    x = x[n:]
    cut = min(range(2, min(len(x) - 1, RATE // 2)),
              key=lambda i: sum(map(abs, x[i-2:i+2])))
    return x[cut:] + x[:cut]


def active_rms(x, threshold):
    env = levels(x, RATE // 50)
    gate = max(env) * threshold
    active = [v for v in env if v >= gate]
    return math.sqrt(sum(v * v for v in active) / len(active))


def master(x, loop, name):
    if loop:
        x = crossfade(x)
    else:
        # Preserve the attack of struck iron. Fine grains have a slow
        # release, with no abrupt hiss at the end of the contact.
        fades = {
            "ironhit": (0.5, 24), "ironset": (4, 25), "pane": (2, 20),
            "linen": (4, 25), "bramblehart": (5, 32),
            "grit": (12, 110), "powder": (12, 110),
        }
        attack, release = (min(round(RATE * ms / 1000), len(x) // 2)
                           for ms in fades.get(name, (2, 12.5)))
        for i in range(attack):
            x[i] *= math.sin(math.pi * 0.5 * i / attack) ** 2
        for i in range(release):
            x[-1-i] *= math.sin(math.pi * 0.5 * i / release) ** 2

    # Ignore silence when setting gain. A soft knee preserves the body of
    # short, high-crest-factor impacts without hard clipping their transients.
    gain = 0.10 / active_rms(x, 0.03 if loop else 0.08)
    for i, v in enumerate(x):
        v *= gain
        if abs(v) > 0.42:
            v = math.copysign(0.42 + 0.18 * math.tanh((abs(v) - 0.42) / 0.18), v)
        x[i] = v
    # Re-measure after compression. Keep headroom for the ADPCM encoder.
    correction = min(0.10 / active_rms(x, 0.08), 0.60 / max(map(abs, x)))
    if abs(correction - 1) > 0.01:
        x = array("f", (v * correction for v in x))
    return x


def encode(x, loop):
    # Prime the adaptive step with one complete block preceding the loop.
    if loop:
        x = (x * math.ceil(FRAMES / len(x)))[-FRAMES:] + x
    wav = ffmpeg("-f", FLOAT, "-ar", str(RATE), "-ac", "1", "-i", "pipe:0",
                 "-c:a", "adpcm_ima_wav", "-block_size", str(BLOCK), "-trellis", "4",
                 "-bitexact", "-f", "wav", data=x.tobytes())
    payload = wav[wav.index(b"data") + 8:]
    if len(payload) != math.ceil(len(x) / FRAMES) * BLOCK:
        raise ValueError("unexpected IMA block layout")
    return payload[BLOCK:] if loop else payload


def pack(job):
    row, edit = job
    stem = f"{row['id']}-{row['take']}"
    try:
        x = array("f")
        filters = "highpass=f=32:p=2"
        if row["id"] in {"grit", "powder"}:
            filters += ",lowpass=f=4400:p=2"
        x.frombytes(ffmpeg("-i", INPUT / "raw" / (stem + ".audio"), "-ac", "1",
                           "-af", filters, "-ar", str(RATE), "-f", FLOAT))
        x, start, end = trim(x, edit)
        x = master(x, row["loop"], row["id"])
        return row, start, end, len(x), encode(x, row["loop"])
    except Exception as exc:
        raise ValueError(f"{stem}: {exc}") from exc


def jobs():
    edits = INPUT / "edits.json"
    edits = json.loads(edits.read_text()) if edits.exists() else {}
    rows = {}
    for path in sorted(INPUT.glob("takes*.json")):
        for row in json.loads(path.read_text()):
            name, take = row["id"], row["take"]
            if not (re.fullmatch(r"[a-zA-Z0-9_-]+", name) and isinstance(take, int)
                    and isinstance(row["loop"], bool) and re.fullmatch(r"[a-zA-Z0-9_-]+", row["gen"])):
                raise ValueError(f"invalid source in {path}: {row}")
            if rows.setdefault((name, take), row) != row:
                raise ValueError(f"conflicting take: {name}-{take}")
    result = []
    for (name, take), row in sorted(rows.items()):
        edit = edits.pop(f"{name}-{take}", {})
        if set(edit) - {"exclude", "start", "end"}:
            raise ValueError(f"invalid edit: {edit}")
        if not edit.get("exclude", False):
            result.append((row, edit))
    if edits or not result:
        raise ValueError(f"unused edits or empty bank: {list(edits)}")
    return result


def indexed_jobs():
    """Rebuild the approved selection from the original audio files alone."""
    data = (OUTPUT / "foley.rs").read_text()
    rate = int(re.search(r"const RATE: usize = (\d+);", data)[1])
    pattern = re.compile(
        r'    Clip \{ name: "([a-zA-Z0-9_-]+)", offset: \d+, frames: \d+, looped: (true|false) \}, '
        r'// (\d+) ([a-zA-Z0-9_-]+) (\d+)\.\.(\d+)'
    )
    result = []
    for line in data.splitlines():
        if not line.lstrip().startswith("Clip {"):
            continue
        match = pattern.fullmatch(line)
        if not match:
            raise ValueError(f"unrecognised clip in index: {line}")
        name, loop, take, gen, start, end = match.groups()
        row = dict(id=name, loop=loop == "true", take=int(take), gen=gen)
        result.append((row, dict(start=int(start) / rate, end=int(end) / rate)))
    if not result:
        raise ValueError("empty clip index")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--from-index", action="store_true", help="reuse the checked-in selections and cuts")
    sources = indexed_jobs() if parser.parse_args().from_index else jobs()
    bank = bytearray()
    index = [
        "// Generated by tools/pack-foley.py from original ElevenLabs sound effects.",
        "// Each comment gives source take, generation ID and source frame range (end exclusive).",
        f"const RATE: usize = {RATE};",
        f"const BLOCK: usize = {BLOCK};",
        "const CLIPS: &[Clip] = &[",
    ]
    with ThreadPoolExecutor(max_workers=4) as pool:
        for row, start, end, frames, data in pool.map(pack, sources):
            index.append(
                f'    Clip {{ name: "{row["id"]}", offset: {len(bank)}, frames: {frames}, '
                f'looped: {str(row["loop"]).lower()} }}, // {row["take"]} {row["gen"]} {start}..{end}'
            )
            bank.extend(data)
    index.append("];\n")
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for filename, contents in [("foley.ima", bank), ("foley.rs", "\n".join(index).encode())]:
        path = OUTPUT / filename
        if not path.exists() or path.read_bytes() != contents:
            temp = path.with_suffix(path.suffix + ".tmp")
            temp.write_bytes(contents)
            temp.replace(path)
    print(f"{len(sources)} takes, {len(bank):,} bytes at {RATE} Hz")


if __name__ == "__main__":
    main()
