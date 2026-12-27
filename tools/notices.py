"""Collect notices from the exact Cargo dependency graph for a distribution."""
import json
from pathlib import Path
import subprocess
import sys

target, dest = sys.argv[1], Path(sys.argv[2])
dest.mkdir(parents=True, exist_ok=True)
packages = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target
]))["packages"]
texts = {}


def add(label, path):
    text = path.read_text(encoding="utf-8").strip()
    if not text:
        raise ValueError(f"Empty notice: {path}")
    texts.setdefault(text, []).append(label)


for font in Path("assets/fonts").glob("*/OFL.txt"):
    add(font.parent.name, font)

# Some packages have their license only at the upstream repository root.
extra = Path(__file__).parent / "notices"
apache = next(Path(p["manifest_path"]).parent / "LICENSE" for p in packages if p["name"] == "cpal")
for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
    if not p["source"]:
        continue
    root = Path(p["manifest_path"]).parent
    label = f'{p["name"]} {p["version"]} ({p["license"]})'
    notices = [f for f in sorted(root.iterdir()) if f.is_file() and
               f.name.lower().startswith(("license", "licence", "notice", "copying", "copyright"))]
    if not notices:
        if p["name"] == "dispatch" or (p["repository"] or "").endswith("/madsmtm/objc2"):
            notices = [extra / "objc2-legacy-MIT.txt", extra / "objc2-MIT.txt"]
        elif p["name"] in ("profiling", "dasp_sample", "spirv"):
            notices = [apache]
        else:
            raise ValueError(f"Check missing notices for {label}")
    for path in notices:
        add(label, path)

with (dest / "Third-party notices.txt").open("w", encoding="utf-8") as out:
    for text, labels in texts.items():
        print("\n".join(labels), text, "=" * 72, sep="\n\n", file=out)

rust_docs = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()) / "share/doc/rust"
copyright_file = rust_docs / "COPYRIGHT-library.html"
if copyright_file.exists():
    (dest / "Rust library notices.html").write_bytes(copyright_file.read_bytes())
