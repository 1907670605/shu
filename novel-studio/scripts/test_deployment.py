"""Offline packaging and relocation checks with synthetic files only."""
import hashlib
import json
import os
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from install_codex import install
from package_release import contents, portable_archive
from windows_icon import make_ico

EXPECTED_SKILLS = ("novel-writing", "novel-narration", "novel-emotion", "story-principles")


class DeploymentTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.workspace = Path(temp.name).resolve() / "移动 目录"
        self.project = self.workspace / "novel-studio"
        for os_name in ("Darwin", "Linux", "Windows"):
            for name in contents(os_name):
                path = self.project / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
                path.chmod(0o755)
        self.config = self.workspace / ".codex/config.toml"
        (self.project / "tauri.conf.json").write_text('{"version":"2.0.0"}')

    def test_relocation(self):
        install(self.project, "read-only")
        install(self.project, "read-only")
        self.assertIn("read-only", self.config.read_text(encoding="utf-8"))
        new = self.workspace.rename(self.workspace.with_name("新 位置"))
        install(new / "novel-studio", "read-write")
        result = (new / ".codex/config.toml").read_text(encoding="utf-8")
        self.assertIn("read-write", result)
        executable = "novel-mcp.exe" if os.name == "nt" else "novel-mcp"
        expected = new / "novel-studio/bin" / executable
        self.assertIn(json.dumps(str(expected), ensure_ascii=False), result)
        for name in EXPECTED_SKILLS:
            self.assertEqual((new / ".agents/skills" / name / "SKILL.md").read_bytes(), b"fixture")

    def test_upgrade_skills(self):
        skills = self.workspace / ".agents/skills"
        # Upgrade through the earlier releases, each adding one skill.
        for count in range(1, len(EXPECTED_SKILLS)):
            with patch("install_codex.SKILL_NAMES", EXPECTED_SKILLS[:count]):
                install(self.project, "read-only")
            self.assertEqual((skills / EXPECTED_SKILLS[count - 1] / "SKILL.md").read_bytes(), b"fixture")
            self.assertFalse((skills / EXPECTED_SKILLS[count]).exists())
        (self.project / "skills/novel-writing/SKILL.md").write_bytes(b"new edition")
        install(self.project, "read-only")
        self.assertEqual((skills / "novel-writing/SKILL.md").read_bytes(), b"new edition")
        for name in EXPECTED_SKILLS[1:]:
            self.assertEqual((skills / name / "SKILL.md").read_bytes(), b"fixture")

    def test_custom_config(self):
        self.config.parent.mkdir()
        self.config.write_bytes(b"# personal settings\n")
        with self.assertRaises(SystemExit):
            install(self.project, "read-write")
        self.assertEqual(self.config.read_bytes(), b"# personal settings\n")

    def test_custom_skill(self):
        install(self.project, "read-only")
        skill = self.workspace / ".agents/skills/novel-writing/SKILL.md"
        skill.write_bytes(b"personal writing rules")
        with self.assertRaises(SystemExit):
            install(self.project, "read-write")
        self.assertEqual(skill.read_bytes(), b"personal writing rules")
        self.assertIn("read-only", self.config.read_text(encoding="utf-8"))

    def test_custom_skill_blocks_partial_upgrade(self):
        install(self.project, "read-only")
        skills = self.workspace / ".agents/skills"
        for name in EXPECTED_SKILLS:
            (self.project / "skills" / name / "SKILL.md").write_bytes(b"new edition")
        for edited in EXPECTED_SKILLS[1:]:
            with self.subTest(edited=edited):
                custom = skills / edited / "SKILL.md"
                custom.write_bytes(b"personal rules")
                with self.assertRaisesRegex(SystemExit, edited):
                    install(self.project, "read-write")
                for name in EXPECTED_SKILLS:
                    expected = b"personal rules" if name == edited else b"fixture"
                    self.assertEqual((skills / name / "SKILL.md").read_bytes(), expected)
                self.assertIn("read-only", self.config.read_text(encoding="utf-8"))
                custom.write_bytes(b"fixture")

    def test_archives(self):
        for name in ("local-data/book/novel.db", "bin/private.bak", "novel-mcp.toml",
                     "Novel Studio.app/Contents/Resources/author.txt"):
            path = self.project / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"private")
        # Simulate a host that does not retain executable file permissions.
        (self.project / "bin/novel-mcp").chmod(0o644)
        for os_name, arch in (("Darwin", "arm64"), ("Windows", "AMD64"), ("Linux", "x86_64")):
            archive = portable_archive(self.project, os_name, arch)
            checksum = archive.with_name(archive.name + ".sha256")
            self.assertEqual(checksum.read_text().split()[0], hashlib.sha256(archive.read_bytes()).hexdigest())
            if os_name == "Windows":
                with zipfile.ZipFile(archive) as zf:
                    paths = zf.namelist()
                    self.assertIn("bin/novel-studio.exe", str(paths))
            else:
                with tarfile.open(archive) as tf:
                    paths = tf.getnames()
                    entry = next(x for x in tf if x.name.endswith("bin/novel-mcp"))
                    self.assertEqual(entry.mode & 0o777, 0o755)
                    for item in tf.getmembers():
                        executable = "/bin/" in item.name or "/MacOS/" in item.name
                        self.assertEqual(item.mode & 0o777,0o755 if executable else 0o644)
            for name in EXPECTED_SKILLS:
                self.assertTrue(any(p.endswith(f"/skills/{name}/SKILL.md") for p in paths))
            self.assertTrue(any(p.endswith("/scripts/install_codex.py") for p in paths))
            self.assertFalse(any(p.endswith((".bak", ".txt", ".db", ".toml")) for p in paths))

    def test_icon(self):
        png = Path(__file__).resolve().parents[1] / "icons/icon.png"
        ico = make_ico(png)
        self.assertEqual(ico[:6], bytes([0, 0, 1, 0, 1, 0]))
        self.assertEqual(ico[22:], png.read_bytes())


if __name__ == "__main__":
    unittest.main()
