"""Verify a real release in an independent, relocated workspace."""
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tarfile
import tempfile
import zipfile

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(PROJECT / "scripts"))
from package_release import contents


def verify(archive, temp):
    checksum = archive.with_name(archive.name + ".sha256").read_text("utf-8")
    assert checksum.strip() == hashlib.sha256(archive.read_bytes()).hexdigest() + "  " + archive.name
    name=archive.name.split(".tar.gz")[0].split(".zip")[0]
    base=temp/"01 新位置"
    prefix=name+"/novel-studio/"
    expected={prefix+item for item in contents(platform.system())}
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as handle:
            assert set(handle.namelist())==expected and len(handle.namelist())==len(expected)
            handle.extractall(base)
    else:
        with tarfile.open(archive,mode="r:gz") as handle:
            assert set(handle.getnames())==expected and len(handle.getnames())==len(expected)
            for info in handle:
                assert info.isfile()
                out = base / info.name
                out.parent.mkdir(parents=True,exist_ok=True)
                out.write_bytes(handle.extractfile(info).read())
                out.chmod(info.mode & 0o755)
    workspace=base/name
    project=workspace/"novel-studio"
    if sys.platform=="darwin":
        subprocess.run(["codesign","--verify","--strict",str(project/"Novel Studio.app")],check=True)
    env = dict(os.environ,NOVEL_HOME=str(temp/"临时 书库"), PYTHONUTF8="1")

    def configure(mode):
        subprocess.run([sys.executable,"scripts/install_codex.py","--mode",mode],
                       env=env,cwd=project,check=True)
        settings = (workspace/".codex/config.toml").read_text("utf-8")
        service = project/"bin"/("novel-mcp.exe" if os.name=="nt" else "novel-mcp")
        assert json.dumps(str(service), ensure_ascii=False) in settings
        assert mode in settings
        for skill_name in ("novel-writing", "novel-narration", "novel-emotion", "story-principles"):
            skill=f"skills/{skill_name}/SKILL.md"
            assert (workspace/".agents"/skill).read_bytes() == (PROJECT/skill).read_bytes()
        return service

    def run(tool,**args):
        raw=subprocess.check_output([str(binary),"--mode","read-write","--call",tool],
                                    env=env,cwd=temp,input=json.dumps(args).encode(),timeout=15)
        return json.loads(raw)

    binary=configure("read-only")
    assert not run("get_capabilities")["local_embeddings"]
    assert run("get_capabilities")["character_consistency"]
    assert run("list_novels")==[]
    workspace=workspace.rename(temp/"02 再次移动")
    project=workspace/"novel-studio"
    binary=configure("read-write")
    name="只作验证"
    b=run("create_novel",title=name,request_id="one")["novel_id"]
    assert run("list_novels")[0]["title"]==name
    assert run("get_novel",novel_id=b)["data"]["title"]==name
    created=run("apply_changes",novel_id=b,base_rev=1,request_id="setup",
                changes=[dict(kind="chapter",title="首章",local_id="@c"),
                         dict(kind="character",title="测试人物",fields={"人物定位":"主角","底线":"保密"})])["created"]
    report=run("review_character_consistency",novel_id=b,chapter_id=created["@c"],draft="临时草稿")
    assert report["data"]["character_count"]==1 and "保密" in str(report["data"]["materials"])
    assert report["book_rev"]==2
    assert (Path(env["NOVEL_HOME"])/b/"novel.db").is_file()
    print("PASS checksum, file allowlist, relocation, Skill, MCP and standalone library")


if __name__=="__main__":
    ext=".zip" if os.name=="nt" else ".tar.gz"
    archive=max((PROJECT/"release").glob("NovelStudio-*"+ext),key=lambda p:p.stat().st_mtime)
    with tempfile.TemporaryDirectory(prefix="novel-portable-") as d:
        verify(archive,Path(d).resolve())
