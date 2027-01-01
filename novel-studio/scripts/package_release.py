"""Package only the runtime, instructions, and project-local Codex installer."""
import hashlib
import json
import platform
from pathlib import Path
import re
import tarfile
import zipfile

if __package__:
    from .install_codex import SKILL_NAMES
else:
    from install_codex import SKILL_NAMES


def contents(system):
    common = [
        "scripts/install_codex.py",
        "scripts/vectors_setup.py",
        *(f"skills/{name}/SKILL.md" for name in SKILL_NAMES),
        "docs/部署.md",
    ]
    if system == "Darwin":
        app = "Novel Studio.app/Contents/"
        return common + [
            "bin/novel-mcp",
            app + "MacOS/novel-studio",
            app + "Info.plist",
            app + "Resources/icon.icns",
            app + "_CodeSignature/CodeResources",
        ]
    suffix = ".exe" if system == "Windows" else ""
    return common + ["bin/novel-studio" + suffix, "bin/novel-mcp" + suffix]


def portable_archive(project, system, machine):
    versions = json.loads((project / "tauri.conf.json").read_text(encoding="utf-8"))
    version = versions["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Invalid release version")
    os_name = {"Darwin": "macOS", "Linux": "Linux", "Windows": "Windows"}[system]
    arch = {"aarch64": "arm64", "arm64": "arm64", "amd64": "x64", "x86_64": "x64"}[machine.lower()]
    files = contents(system)
    for name in files:
        source = project / name
        if not source.is_file() or source.resolve() != source:
            raise ValueError(f"Missing or linked release input: {name}")
    stem = f"NovelStudio-{version}-{os_name}-{arch}"
    output = project / "release"
    output.mkdir(exist_ok=True)
    prefix = stem + "/novel-studio/"
    if system == "Windows":
        archive = output / (stem + ".zip")
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for name in files:
                zf.write(project / name, prefix + name)
    else:
        archive = output / (stem + ".tar.gz")
        with tarfile.open(archive, "w:gz") as tf:
            for name in files:
                info = tf.gettarinfo(str(project / name), prefix + name)
                # Windows filesystems do not report Unix executable bits.
                # Set target permissions explicitly, even when cross-testing.
                info.mode = 0o755 if name.startswith("bin/") or "/MacOS/" in name else 0o644
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                with (project / name).open("rb") as source:
                    tf.addfile(info, source)
    checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
    (output / (archive.name + ".sha256")).write_bytes(f"{checksum}  {archive.name}\n".encode())
    return archive


if __name__ == "__main__":
    project = Path(__file__).resolve().parents[1]
    print(portable_archive(project, platform.system(), platform.machine()))
