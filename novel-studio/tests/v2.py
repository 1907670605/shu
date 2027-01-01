"""Isolated integration tests for migration, export, validation and memory recovery."""
from pathlib import Path
import json
import os
import sqlite3
import subprocess
import tempfile
import unittest
import uuid

BASE = Path(__file__).resolve().parents[1]
EXT = ".exe" if os.name == "nt" else ""
HOST = BASE / "target" / "release" / "examples" / ("ui_test_host" + EXT)
MCP = BASE / "bin" / ("novel-mcp" + EXT)


class Upgrade(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="studio-ui-v2-")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.env = dict(os.environ, NOVEL_HOME=tmp.name)
        self.book = self.run_tool("create_novel", title="未寄出的信", request_id="news")["novel_id"]

    def run_tool(self, name, desktop=False, **params):
        if hasattr(self, "book") and name not in ("list_novels","get_capabilities","list_deleted_novels","create_novel"):
            params["novel_id"] = self.book
        invoke = [str(HOST)] if desktop else [str(MCP), "--mode", "read-write", "--call", name]
        arguments = {"name": name, "args": params} if desktop else params
        res = subprocess.run(invoke, input=json.dumps(arguments).encode(), capture_output=True,
                             env=self.env, timeout=45)
        self.assertEqual(res.returncode, 0, res.stderr.decode())
        return json.loads(res.stdout)

    def update(self, rev, *changes):
        return self.run_tool("apply_changes", request_id=uuid.uuid4().hex, base_rev=rev,
                             changes=changes)["saved"]

    def test_move_whole_book_and_restore(self):
        chapter=self.update(1,dict(kind="chapter",title="回程"))[0]["id"]
        self.run_tool("commit_chapter",base_rev=2,chapter_id=chapter,expected_version=1,
            title="回程",body="原稿仍在。",summary="回家",request_id="draft")
        info=dict(title="未寄出的信",base_rev=3)
        other=self.run_tool("create_novel",title=info["title"],request_id="other")["novel_id"]
        before=self.root/self.book
        files={p.name for p in before.iterdir()}
        for invalid in [dict(info,title="错误书名"),dict(info,base_rev=1)]:
            with self.assertRaisesRegex(AssertionError,"VERSION_CONFLICT"):
                self.run_tool("delete_novel",**invalid)
        self.assertTrue(self.run_tool("delete_novel",**info)["deleted"])
        self.assertFalse(before.exists())
        self.assertTrue(files <= {p.name for p in (self.root/"Trash"/self.book).iterdir()})
        self.assertEqual([r["novel_id"] for r in self.run_tool("list_novels")],[other])
        self.assertEqual(self.run_tool("list_deleted_novels")[0]["novel_id"],self.book)
        with self.assertRaisesRegex(AssertionError,"NOT_FOUND"):
            self.run_tool("get_novel")
        with self.assertRaisesRegex(AssertionError,"DELETED"):
            self.run_tool("create_novel",title=info["title"],request_id="news")
        before.mkdir()
        with self.assertRaisesRegex(AssertionError,"CONFLICT"):
            self.run_tool("restore_novel",**info)
        before.rmdir()
        self.assertFalse(self.run_tool("restore_novel",**info)["deleted"])
        self.assertEqual(self.run_tool("list_deleted_novels"),[])
        self.assertEqual(self.run_tool("get_records",id=chapter)["data"]["body"],"原稿仍在。")
        self.assertEqual(self.run_tool("list_versions",id=chapter)["data"]["total"],2)
        self.assertEqual(self.run_tool("get_novel")["book_rev"],3)

    def test_old_backup_is_upgraded_as_new_book(self):
        saved = self.update(1, dict(kind="chapter", title="渡口", local_id="@c"),
                            dict(kind="item", title="信",local_id="@i"),
                            dict(kind="character", title="甲", local_id="@p"),
                            dict(kind="fact", title="获得信", subject="@i", links=["@i","@p"],
                                 source="@c", fields={"属性":"持有人","变为":"甲"}))
        self.update(2, dict(id=saved[0]["id"], expected_version=1, title="重写后"))
        transfer = self.run_tool("transfer_info", desktop=True)
        inbox = Path(transfer["inbox"])
        src = Path(self.run_tool("backup", desktop=True))
        old = inbox / "old.bak"
        old.write_bytes(src.read_bytes())
        with sqlite3.connect(str(old)) as conn:
            conn.execute("pragma user_version=1")
            conn.execute("update records set doc=json_remove(doc, '$.subject','$.viewer','$.due')")
        conn.close()
        original = old.read_bytes()
        (inbox / "broken.bak").write_bytes(b"not a database")
        result = self.run_tool("import_backups", desktop=True)
        self.assertEqual(len(result["errors"]), 1, result)
        self.assertEqual(len(result["imported"]), 1, result)
        self.assertEqual(old.read_bytes(), original)
        self.assertFalse(self.run_tool("import_backups", desktop=True)["imported"])
        self.assertEqual(len(self.run_tool("list_novels")), 2)
        self.book = result["imported"][0]
        self.assertEqual(self.run_tool("get_records", id=saved[0]["id"],version=1)["data"]["title"],"渡口")
        fact = self.run_tool("get_records",id=saved[3]["id"])["data"]
        self.assertTrue(fact["review"])
        self.assertFalse(fact.get("subject"))
        self.assertEqual(self.run_tool("get_world_snapshot",chapter_id=saved[0]["id"])["data"]["state"],{})
        self.assertEqual(self.run_tool("audit_memory")["data"]["total"],1)

    def test_chapter_and_recovery(self):
        c = self.update(1,dict(kind="chapter",title="归途"))[0]["id"]
        self.run_tool("commit_chapter",chapter_id=c,title="归途",body="人已走远。",summary="离别",
                      workflow={"规划":"完成","写前核对":"完成"},expected_version=1,
                      request_id="ch",base_rev=2,batch_id="part1")
        tasks = self.run_tool("get_writing_tasks")["data"]
        self.assertEqual(tasks["unfinished_workflows"]["items"][0]["next_step"],"审校")
        self.assertEqual(self.run_tool("get_commit_receipt",request_id="ch")["data"]["batch_id"],"part1")
        self.assertEqual(self.run_tool("get_records",id=c)["data"]["fields"]["正文"],"完成")

    def test_five_chapter_resume_after_author_lock(self):
        chapters = [x["id"] for x in self.update(
            1, *[dict(kind="chapter",title=f"卷首 {i}") for i in range(1,6)])]

        def lock(value):
            result = self.run_tool("apply_changes", desktop=True, request_id=uuid.uuid4().hex,
                base_rev=self.run_tool("get_novel")["book_rev"],
                changes=[dict(id=chapters[2],expected_version=1 if value else 2, locked=value)])
            return result["book_rev"]

        def draft(index):
            chapter = chapters[index]
            record = self.run_tool("get_records",id=chapter)
            return dict(chapter_id=chapter,expected_version=record["data"]["version"],
                base_rev=record["book_rev"],title=record["data"]["title"],
                batch_id="five",request_id=f"draft-{index}",body=f"第{index+1}夜，远山落雪。",
                summary="山中又落雪。",workflow={"规划":"完成","写前核对":"完成"},
                changes=[dict(kind="event",title="落雪",source=chapter,excerpt="远山落雪。")])

        lock(True)
        for i in range(2):
            self.run_tool("commit_chapter",**draft(i))
        with self.assertRaisesRegex(AssertionError,"LOCKED"):
            self.run_tool("commit_chapter",**draft(2))
        self.assertIsNone(self.run_tool("get_commit_receipt",request_id="draft-2")["data"])
        self.assertEqual(self.run_tool("get_records",kind="event")["data"]["total"],2)
        progress=self.run_tool("get_writing_tasks")["data"]
        self.assertEqual(progress["continuous"],2)
        self.assertEqual(progress["next"]["id"],chapters[2])
        self.assertEqual(self.run_tool("get_commit_receipt",request_id="draft-1")["data"]["batch_id"],"five")
        lock(False)
        for i in range(progress["continuous"],len(chapters)):
            self.run_tool("commit_chapter",**draft(i))
        self.assertEqual(self.run_tool("get_writing_tasks")["data"]["continuous"],5)
        self.assertEqual(self.run_tool("get_records",kind="event")["data"]["total"],5)
        self.assertEqual(self.run_tool("get_records",id=chapters[0])["data"]["version"],2)
        self.assertEqual(self.run_tool("audit_memory")["data"]["total"],0)

    def test_search_offline(self):
        first, other = self.update(1,
              dict(kind="event",title="病榻",body="弥留之际，老人拉着少年的手说，等你到了北境，替我去看一看大海。少年含泪点头。"),
              dict(kind="event",title="集市",body="掌柜抬头看了看米价，又搬来几袋新粮。"))
        key="临终的嘱托和未完成的遗愿"
        if self.run_tool("get_capabilities")["local_embeddings"]:
            result=self.run_tool("hybrid_search",query=key,kind="event")["data"]
            self.assertIn("BGE",result["mode"],result.get("warning"))
            self.assertEqual(result["items"][0]["id"],first["id"],result)
            print("Offline semantic match",result["mode"],result["items"][0]["score"])
            self.assertEqual(self.run_tool("get_novel")["book_rev"],2)
            self.update(2,dict(id=first["id"],expected_version=1,archived=True))
            self.assertNotIn(first["id"],[x["id"] for x in self.run_tool("hybrid_search",query=key)["data"]["items"]])
        self.env["NOVEL_DISABLE_VECTORS"]="1"
        res=self.run_tool("hybrid_search", query="米价")["data"]
        self.assertEqual(res["items"][0]["id"],other["id"])
        self.assertNotIn("BGE",res["mode"])


if __name__=="__main__":
    unittest.main(verbosity=2)
