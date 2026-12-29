"""Construct the PNG-backed single-image ICO required by tauri-build."""
from pathlib import Path
import struct


def make_ico(icon: Path) -> bytes:
    png = icon.read_bytes()
    width, height = struct.unpack(">II", png[16:24])
    if not (png.startswith(b"\x89PNG\r\n\x1a\n") and 0 < width == height <= 256):
        raise ValueError("Expected a square PNG up to 256 px")
    entry = struct.pack(
        "<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(png), 22
    )
    return struct.pack("<HHH", 0, 1, 1) + entry + png


if __name__ == "__main__":
    icons = Path(__file__).resolve().parents[1] / "icons"
    (icons / "icon.ico").write_bytes(make_ico(icons / "icon.png"))
