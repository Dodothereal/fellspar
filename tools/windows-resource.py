"""Build an ICO and a version resource using the game's own icon painter."""
import struct
import subprocess
import sys
from pathlib import Path

painter, version, folder = sys.argv[1:]
out = Path(folder)
sizes = (16, 24, 32, 48, 64, 128, 256)
images = []
for size in sizes:
    png = out / f"icon-{size}.png"
    subprocess.run([painter, "icon", png, "--size", str(size)], check=True)
    images.append(png.read_bytes())

with (out / "Fellspar.ico").open("wb") as icon:
    icon.write(struct.pack("<HHH", 0, 1, len(images)))
    offset = 6 + 16 * len(images)
    for size, data in zip(sizes, images):
        icon.write(struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset))
        offset += len(data)
    icon.write(b"".join(images))

numbers = ",".join(str(int(v)) for v in version.split(".")) + ",0"
(out / "Fellspar.rc").write_text(f"""
1 ICON "Fellspar.ico"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Fellspar"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "Fellspar.exe"
      VALUE "ProductName", "Fellspar"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
""", encoding="ascii")
