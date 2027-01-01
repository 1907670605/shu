"""Install MCP and the writing skills inside the source / release workspace."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile

SKILL_NAMES = ("novel-writing", "novel-narration", "novel-emotion", "story-principles")


def digest(payload):
    return hashlib.sha256(payload).hexdigest()


def write_file(target, payload):
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as stream:
        stream.write(payload)
    temp = Path(stream.name)
    try:
        temp.replace(target)
    finally:
        temp.unlink(missing_ok=True)


def install(project, mode):
    workspace = project.parent
    config = workspace / ".codex/config.toml"
    skills_dir = workspace / ".agents/skills"
    command = project / "bin" / ("novel-mcp.exe" if os.name == "nt" else "novel-mcp")
    if not command.is_file() or not os.access(command, os.X_OK):
        raise SystemExit(f"未找到可执行服务，请先构建或解压完整发布包。{command}")

    # Refuse to follow external links into a different project or home folder.
    for directory in (config.parent, skills_dir.parent, skills_dir):
        if directory.is_symlink() or directory.resolve() != directory:
            raise SystemExit(f"配置目录为链接，请手动检查 {directory}")
    if config.is_symlink() and config.resolve() != project / "novel-mcp.toml":
        raise SystemExit(f"配置链接指向其他位置，请手动检查 {config}")

    stanza = (
        "[mcp_servers.novel-manager]\n"
        f"command = {json.dumps(str(command), ensure_ascii=False)}\n"
        f'args = ["--stdio", "--mode", "{mode}"]\n'
    )
    header = "# Novel Studio generated configuration "
    generated = (header + digest(stanza.encode()) + "\n" + stanza).encode()
    existing = config.read_bytes() if config.is_file() else b""
    same = stanza.encode() in existing
    if not same:
        first, _, rest = existing.partition(b"\n")
        managed = first == (header + digest(rest)).encode()
        if config.is_symlink() or existing and not managed:
            raise SystemExit(
                f"保留现有配置。请在 {config} 手动核对以下条目后重新执行。\n{stanza}"
            )

    # Check every skill before updating any. Preserve local edits and unrelated helpers.
    pending = []
    for name in SKILL_NAMES:
        installed = skills_dir / name
        skill = project / "skills" / name
        source = skill / "SKILL.md"
        if not source.is_file():
            raise SystemExit(f"缺少创作 Skill {source}")
        if installed.is_symlink():
            if installed.resolve() != skill:
                raise SystemExit(f"Skill 链接指向其他位置，请手动检查 {installed}")
            continue
        if installed.resolve() != installed:
            raise SystemExit(f"Skill 目录指向其他位置，请手动检查 {installed}")
        dest = installed / "SKILL.md"
        stamp = installed / ".novel-studio.sha256"
        if dest.is_symlink() or stamp.is_symlink():
            raise SystemExit("Skill 文件是链接，请手动检查")
        payload = source.read_bytes()
        previous = stamp.read_text().strip() if stamp.is_file() else ""
        if dest.is_file() and dest.read_bytes() != payload and digest(dest.read_bytes()) != previous:
            raise SystemExit(f"检测到自行编辑的 Skill，请手动合并 {dest}")
        pending.append((dest, stamp, payload))

    for dest, stamp, payload in pending:
        write_file(dest, payload)
        write_file(stamp, digest(payload).encode())

    if not same:
        write_file(config, generated)
    print(f"Novel MCP ({mode}) 和创作 Skill 已就绪。用 Codex 打开此工作区并新建会话。\n{workspace}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=["read-only", "read-write"], default="read-only")
    install(Path(__file__).resolve().parents[1], parser.parse_args().mode)
