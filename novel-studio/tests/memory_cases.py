"""Exercise V2 memory through the production tool binary in a disposable library."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from uuid import uuid4


PROGRAM = Path(__file__).resolve().parents[1] / "bin" / ("novel-mcp.exe" if os.name == "nt" else "novel-mcp")


class MemoryCases(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.env = dict(os.environ, NOVEL_HOME=root.name)
        self.book = self.run_tool("create_novel", title="测试书", request_id=str(uuid4()))["novel_id"]
        rows = [dict(kind="chapter", title=f"第{i}章", local_id=f"@c{i}") for i in range(1, 6)]
        rows.extend([
            dict(kind="character", title="林安", local_id="@lin", body="第四章才知道的未来身份"),
            dict(kind="character", title="师妹", local_id="@mei"),
            dict(kind="item", title="铜钱", local_id="@coin"),
        ])
        ids = self.apply(*rows)
        self.ch = [""] + [ids[f"@c{i}"] for i in range(1, 6)]
        self.lin, self.mei, self.coin = ids["@lin"], ids["@mei"], ids["@coin"]

    def run_tool(self, tool, **args):
        if hasattr(self, "book"):
            args["novel_id"] = self.book
        result = subprocess.run(
            [str(PROGRAM), "--mode", "read-write", "--call", tool],
            input=json.dumps(args).encode(), env=self.env, capture_output=True, timeout=20,
        )
        self.assertEqual(result.returncode, 0, (tool, result.stderr.decode()))
        response = json.loads(result.stdout)
        self.rev = response["book_rev"]
        return response

    def read(self, tool, **args):
        before = self.rev
        response = self.run_tool(tool, **args)
        self.assertEqual(self.rev, before, "read-only query advanced book revision")
        return response["data"]

    def apply(self, *changes):
        return self.run_tool(
            "apply_changes", base_rev=self.rev, request_id=str(uuid4()), changes=list(changes)
        )["created"]

    def write(self, i, body, *changes):
        current = self.read("get_records", id=self.ch[i])
        return self.run_tool(
            "commit_chapter", chapter_id=self.ch[i], title=current["title"],
            body=body, summary="私密摘要", request_id=str(uuid4()), base_rev=self.rev,
            expected_version=current["version"], changes=list(changes),
        )

    def context(self, i, **kw):
        return self.read("get_writing_context", chapter_id=self.ch[i], **kw)

    def snapshot(self, i, **kw):
        return self.read("get_world_snapshot", chapter_id=self.ch[i], **kw)

    def review(self, i, **kw):
        return self.read("review_character_consistency", chapter_id=self.ch[i], **kw)

    def decisions(self, i, **kw):
        return self.read("get_character_history", chapter_id=self.ch[i], id=self.lin, **kw)

    def test_cast_is_author_only_and_scoped_to_outline(self):
        self.write(1, "师妹第一次见到林安。")
        self.write(4, "后文的变故。")
        ids = self.apply(
            dict(id=self.lin, expected_version=1, fields={"人物定位":"主角","价值观":"不占人便宜",
                "初始身份":"学徒","身份":"后文身份","私密备注":"隐藏消息","别名":"后文称号"}),
            dict(id=self.mei, expected_version=1, fields={"别名":"小鱼、阿鱼","口吻":"不敢直呼其名"}),
            dict(kind="character", local_id="@future", title="吴七", source=self.ch[4], fields={"性格":"后文才有"}),
            dict(kind="character", local_id="@a", title="掌柜甲", fields={"别名":"掌柜"}),
            dict(kind="character", local_id="@b", title="掌柜乙", fields={"别名":"掌柜"}),
            dict(kind="character", local_id="@single", title="丁"),
            dict(kind="scene", title="初访", parent=self.ch[2], body="阿鱼向掌柜问起吴七和丁。"),
            dict(kind="relation", title="师兄妹", links=[self.lin,self.mei], source=self.ch[1], body="师妹敬重师兄"),
            dict(kind="fact", title="入门", subject=self.lin, source=self.ch[1], fields={"属性":"身份","变为":"正式弟子"}),
            dict(kind="fact", title="晋升", subject=self.lin, source=self.ch[4], fields={"属性":"身份","变为":"掌门"}),
        )
        ctx = self.context(2)
        self.assertEqual(ctx["character_count"],2)
        self.assertEqual(ctx["ambiguous_names"],1)
        profiles = {m["record"]["id"]:m for m in ctx["materials"] if "selected_by" in m["record"]}
        self.assertEqual(set(profiles),{self.lin,self.mei})
        self.assertTrue(all(m["required"] for m in profiles.values()))
        self.assertEqual(profiles[self.lin]["record"]["selected_by"],"主角")
        for item in ["不占人便宜","不敢直呼其名","学徒","正式弟子","师妹敬重师兄"]:
            self.assertIn(item, str(ctx))
        for item in ["后文身份","第四章才知道","隐藏消息","后文称号","后文才有","掌门"]:
            self.assertNotIn(item, str(ctx))
        for viewer in ["reader",self.lin,self.mei]:
            scope=self.context(2,viewer_id=viewer)
            self.assertNotIn("character_count",scope)
            self.assertNotIn("不占人便宜",str(scope))
        self.assertEqual(self.context(2,character_ids=[ids["@a"],ids["@single"]])["character_count"],4)
        self.assertEqual(self.read("get_records",id=self.ch[2])["links"],[])
        self.assertIn(self.lin,self.review(2,budget_chars=1)["omitted_required"])
        self.assertIn("掌门",str(self.context(5)))

    def test_behavior_ranking_ownership_and_stale_quotes(self):
        self.write(1, "林安只取一块饼。",
            dict(kind="event", title="谢绝厚礼", source=self.ch[1], excerpt="只取一块饼",
                 subject=self.lin, links=[self.mei], fields={"情境":"乡亲答谢","行为":"只够一餐","标签":"馈赠、谢礼"}),
            dict(kind="event", title="旁人选择", source=self.ch[1], subject=self.mei, links=[self.lin]),
            dict(kind="event", title="多人同场", source=self.ch[1], links=[self.lin,self.mei]),
            dict(kind="event", title="尚未发生", source=self.ch[1], subject=self.lin, status="计划中"),
            dict(kind="event", title="旧档", source=self.ch[1], links=[self.lin]))
        self.write(2, "林安进门。",
            dict(kind="event", title="进门", source=self.ch[2], subject=self.lin, fields={"行为":"拜师"}))
        self.write(3, "离开。", dict(kind="event",title="未来选择",source=self.ch[3],subject=self.lin))
        self.assertEqual(self.decisions(1)["total"],0)
        history=self.decisions(3)
        self.assertEqual([d["title"] for d in history["items"]],["进门","旧档","谢绝厚礼"])
        self.assertEqual(history["items"][1]["attribution"],"仅关联")
        self.assertEqual(self.decisions(3,offset=2,limit=1)["items"][0]["chapter_number"],1)
        self.assertEqual(self.decisions(3,query="乡亲馈赠")["items"][0]["excerpt"],"只取一块饼")
        self.assertEqual(self.decisions(3,query="荒山")["total"],0)
        ctx=self.review(3, draft="林安再遇馈赠。")
        matches=[m["record"]["title"] for m in ctx["materials"] if m["group"]=="人物以往选择"]
        self.assertEqual(matches,["谢绝厚礼","进门"])
        self.assertNotIn("未来选择",str(ctx))
        self.assertNotIn("尚未发生",str(ctx))
        self.write(1,"一切都改了。")
        self.assertEqual(self.decisions(3,query="馈赠")["total"],0)
        self.assertGreater(self.decisions(3)["excluded_unverified"],0)
        self.assertNotIn("谢绝厚礼",str(self.review(3,character_ids=[self.lin])))

    def test_review_draft_is_read_only_and_never_a_verdict(self):
        self.write(2, "已保存的旧稿。")
        self.apply(dict(id=self.lin, expected_version=1, fields={"行为原则":"只取所需","复核词":"收下、供奉"}))
        ctx=self.review(2,draft="🍵林安没收下，师妹收下了。")
        self.assertEqual(ctx["assessment"],"待结合原文判断")
        self.assertNotIn("已保存的旧稿",str(ctx))
        self.assertNotIn("私密摘要",str(ctx))
        people={m["record"]["id"]:m["record"] for m in ctx["materials"] if "check" in m["record"]}
        self.assertEqual(set(people),{self.lin,self.mei})
        self.assertEqual(people[self.lin]["check"]["match_count"],2)
        self.assertEqual(people[self.lin]["check"]["matches"][0]["position"],5)
        self.assertIn("缺少取舍依据",str(people[self.mei]))
        self.assertNotIn("check",str(self.context(2)))
        self.assertEqual(self.read("get_records",id=self.ch[2])["body"],"已保存的旧稿。")
        self.assertLessEqual(ctx["used_chars"],ctx["budget_chars"])
        self.assertEqual(sum(len(json.dumps(m,ensure_ascii=False,separators=(",",":"))) for m in ctx["materials"]),ctx["used_chars"])

    def test_unlinked_legacy_cast_and_repeated_choices(self):
        for i in (1,2):
            self.write(i,"林安谢绝礼物。",*[
                dict(kind="event", title=f"礼物{n}", subject=self.lin, source=self.ch[i],
                     fields={"标签":"馈赠", "行为":"婉拒"}) for n in range(2)])
        # Replace the current chapter body, leaving only one prior mention.
        self.assertEqual(self.review(2,draft="")["character_count"],0)
        self.assertEqual(self.context(2)["character_count"],1)
        ctx=self.context(3)
        self.assertEqual(ctx["character_count"],1)
        self.assertIn("近章常见，需确认",str(ctx))
        self.assertEqual(self.read("get_records",id=self.ch[3])["links"],[])
        report=self.review(3,draft="又有人馈赠。")
        profile=next(m["record"] for m in report["materials"] if m["record"]["id"]==self.lin)
        self.assertEqual(profile["check"]["repeated"],[{"tag":"馈赠","chapters":2}])
        self.assertEqual(profile["check"]["history_count"],4)
        self.apply(dict(id=self.ch[3],expected_version=1,fields={"视角":"师妹"}))
        profiles=[m["record"] for m in self.context(3)["materials"] if "selected_by" in m["record"]]
        self.assertEqual([r["id"] for r in profiles],[self.mei])

    def test_unresolved_character_issue_follows_the_person(self):
        self.write(2, "林安答应了。")
        issue = self.apply(dict(kind="issue", local_id="@issue", title="为何破例",
            source=self.ch[2], links=[self.lin], excerpt="答应了"))["@issue"]
        self.assertNotIn("为何破例", str(self.review(1,character_ids=[self.lin])))
        for chapter in [2,3]:
            ctx=self.review(chapter,character_ids=[self.lin])
            self.assertTrue(any(m["record"]["id"]==issue and m["required"] for m in ctx["materials"]))
        self.apply(dict(id=issue,expected_version=1,status="完成"))
        for chapter in [2,3]:
            self.assertNotIn("为何破例",str(self.review(chapter,character_ids=[self.lin])))

    def test_atomic_links_and_reordered_history(self):
        self.apply(dict(id=self.ch[1],expected_version=1,links=[self.coin,self.lin]))
        result=self.run_tool("commit_chapter",chapter_id=self.ch[1],expected_version=2,title="第一章",
            request_id=str(uuid4()),base_rev=self.rev,body="林安留下。",summary="选择",
            character_ids=[self.lin,self.mei,"@a"],changes=[
                dict(kind="character",title="阿文",local_id="@a"),
                dict(kind="event",subject=self.lin,source=self.ch[1],title="留下")])
        self.assertEqual(self.read("get_records",id=self.ch[1])["links"],[self.coin,self.lin,self.mei,result["created"]["@a"]])
        self.assertEqual(self.decisions(2)["total"],1)
        self.apply(dict(id=self.ch[1],expected_version=3,pos=999999))
        self.assertEqual(self.decisions(2)["total"],0)
        for ids in ([self.coin],[self.lin,self.lin],[123],["bad-id"]):
            with self.assertRaisesRegex(AssertionError,"INVALID_"):
                self.run_tool("commit_chapter",chapter_id=self.ch[2],expected_version=1,title="第二章",
                    request_id=str(uuid4()),base_rev=self.rev,body="不能写入",summary="不能写入",character_ids=ids)
        self.assertEqual(self.read("get_records",id=self.ch[2])["version"],1)
        with self.assertRaisesRegex(AssertionError,"INVALID_INPUT"):
            self.context(2,viewer_id="reader",character_ids=[self.lin])
        with self.assertRaisesRegex(AssertionError,"VERSION_CONFLICT"):
            self.review(2,at_rev=self.rev-1)

    def test_subject_ownership_and_continuity(self):
        self.write(1, "林安收下铜钱。",
                   dict(kind="event", title="收下铜钱", source=self.ch[1], subject=self.coin,
                        links=[self.coin, self.lin, self.mei], fields={"属性": "持有人", "变为": "林安"}))
        key = self.coin + " / 持有人"
        self.assertEqual(self.snapshot(1, boundary="start")["state"], {})
        first = self.snapshot(1)
        self.assertEqual(set(first["state"]), {key})
        self.assertEqual(first["state"][key]["value"], "林安")
        self.assertEqual(self.snapshot(1, id=self.lin)["state"], {})
        self.write(2, "师妹收下铜钱。",
                   dict(kind="event", title="转赠", source=self.ch[2], subject=self.coin,
                        fields={"属性": "持有人", "原值": "林安", "变为": "师妹"}))
        self.assertEqual(self.snapshot(2, boundary="start")["state"][key]["value"], "林安")
        self.assertEqual(self.snapshot(2)["state"][key]["value"], "师妹")
        self.write(3, "老人把铜钱交还林安。",
                   dict(kind="event", title="错误交还", source=self.ch[3], subject=self.coin,
                        fields={"属性": "持有人", "原值": "老人", "变为": "林安"}))
        self.write(4, "林安再次赠出铜钱。",
                   dict(kind="fact", title="断点后续", source=self.ch[4], subject=self.coin,
                        fields={"属性": "持有人", "原值": "林安", "变为": "师妹"}))
        self.assertTrue(self.snapshot(3)["state"][key]["unknown"])
        broken = self.snapshot(4)
        self.assertTrue(broken["state"][key]["unknown"])
        self.assertGreaterEqual(len(broken["issues"]), 2)
        audit = self.read("audit_memory")
        self.assertEqual(audit["total"], 2)
        self.assertIn("原值与前一次变化不符",audit["items"][0]["reasons"])

    def test_perspective_and_future_exclusion(self):
        self.write(1, "读者看见灯亮了。",
                   dict(kind="knowledge", title="钥匙", source=self.ch[1], viewer=self.lin,
                        body="钥匙在井底", fields={"备注": "仅作者附注"}),
                   dict(kind="knowledge", title="钱庄", source=self.ch[1], viewer=self.mei,
                        body="账本在钱庄"),
                   dict(kind="reveal", title="露面", source=self.ch[1],
                        body="门外站着守墓人", fields={"备注": "仅作者附注"}))
        self.write(4, "第四章的消息。",
                   dict(kind="knowledge", title="来历", body="师父是宗主", viewer=self.lin, source=self.ch[4]))
        self.apply(dict(id=self.ch[2], expected_version=1, links=[self.lin]))
        encode = lambda value: json.dumps(value, ensure_ascii=False)
        author = encode(self.context(2))
        self.assertNotIn("第四章才知道的未来身份", author)
        self.assertNotIn("师父是宗主", author)
        character = encode(self.context(2, viewer_id=self.lin))
        self.assertIn("钥匙在井底", character)
        for hidden in ["师父是宗主", "账本在钱庄", "读者看见灯亮了", "仅作者附注", "私密摘要"]:
            self.assertNotIn(hidden, character)
        self.assertIn("师父是宗主", encode(self.context(5, viewer_id=self.lin)))
        reader = encode(self.context(2, viewer_id="reader"))
        self.assertIn("门外站着守墓人", reader)
        self.assertIn("读者看见灯亮了", reader)
        for hidden in ["钥匙在井底", "账本在钱庄", "私密摘要", "仅作者附注", "第四章的消息"]:
            self.assertNotIn(hidden, reader)

    def test_group_recap_revision_and_scope(self):
        ids = self.apply(
            dict(kind="volume", title="旧城", local_id="@v", pos=-2, parent="book", body="后续规划不得当作回顾"),
            dict(kind="arc", title="入城", local_id="@a", parent="@v"),
            dict(id=self.ch[1], expected_version=1, parent="@a"),
            dict(id=self.ch[2], expected_version=1, parent="@a"),
        )
        self.write(1, "夜里，城门紧闭。")
        def recap():
            self.apply(*[
                dict(id=ids[key],expected_version=self.read("get_records",id=ids[key])["version"],
                     summary=summary,review=False) for key,summary in
                (("@a","破门而入"),("@v","城门已被攻破"))])
        recap()
        # No recap while one of the two chapters is still blank.
        self.assertFalse(any(m["group"]=="前卷回顾" for m in self.context(3)["materials"]))
        self.write(2, "大军攻破城门。")
        recap()
        ctx = self.context(3, recent_count=0)
        summaries = {m["group"]: m["record"]["summary"] for m in ctx["materials"]
                     if m["group"].endswith("回顾")}
        self.assertEqual(summaries, {"前卷回顾":"城门已被攻破","前期剧情回顾":"破门而入"})
        self.assertNotIn("后续规划",str(ctx))
        self.assertNotIn("城门已被攻破",str(self.context(3,viewer_id="reader")))
        self.assertNotIn("破门而入",str(self.context(3,viewer_id=self.lin)))
        self.assertEqual(self.read("get_writing_tasks")["continuous"],2)
        change = self.write(2, "大军决定绕城而过。")
        self.assertEqual(set(change["review_required"]), {ids["@a"], ids["@v"]})
        changed = self.context(3)
        self.assertNotIn("城门已被攻破",str(changed))
        self.assertNotIn("破门而入",str(changed))
        self.assertEqual(set(changed["review_required"]),{ids["@a"],ids["@v"]})
        recap()
        self.apply(dict(id=self.ch[1], expected_version=self.read("get_records",id=self.ch[1])["version"],pos=999999))
        self.assertNotIn("城门已被攻破",str(self.context(3)))

    def test_first_draft_keeps_deadline_live(self):
        task = self.apply(dict(kind="task", title="抵达渡口", due=self.ch[1],local_id="@t"))["@t"]
        self.write(1,"天黑前，客船未到。")
        self.assertFalse(self.read("get_records",id=task)["review"])
        self.assertIn(task, [m["record"]["id"] for m in self.context(2)["materials"] if m["required"]])

    def test_due_items_and_budget(self):
        self.write(1, "北境的海。")
        ids = self.apply(
            dict(kind="foreshadowing", title="看海", local_id="@sea",
                 source=self.ch[1], due=self.ch[4]),
            dict(kind="task", title="归还", local_id="@legacy",
                 fields={"期限": "第4章"}),
            dict(kind="task", title="已履行的约定", local_id="@done",
                 due=self.ch[4], status="完成"),
            *[dict(kind="rule", title=f"其他规则{i}", body="远方的山。" * 90) for i in range(60)]
        )
        due = {ids["@sea"], ids["@legacy"]}
        ctx = self.context(4, budget_chars=5000)
        required = {m["record"]["id"] for m in ctx["materials"] if m["required"]}
        self.assertTrue(due <= required)
        self.assertNotIn(ids["@done"], required)
        self.assertTrue(ctx["complete_for_required"])
        self.assertTrue(ctx["omitted"])
        self.assertLessEqual(ctx["used_chars"], 5000)
        small = self.context(4, budget_chars=96)
        self.assertFalse(small["complete_for_required"])
        self.assertTrue(due <= set(small["omitted_required"]))

    def test_transitive_dependencies_and_stale_states(self):
        key = self.coin + " / 持有人"
        self.write(1, "林安获赠铜钱。")
        ids = self.apply(
            dict(kind="event", title="获赠", source=self.ch[1], links=[self.coin], local_id="@a",
                 fields={"属性": "持有人", "变为": "林安"}),
            dict(kind="event", title="进入山门", links=["@a"], local_id="@b"),
            dict(kind="task", title="取回遗物", links=["@b"], local_id="@c"),
        )
        path = [self.ch[1], ids["@a"], ids["@b"], ids["@c"]]
        self.assertEqual(self.snapshot(1)["state"][key]["value"], "林安")
        truncated = self.read("analyze_change_impact", id=self.ch[1], depth=1)
        self.assertEqual(truncated["total"], 1)
        full = self.read("analyze_change_impact", id=self.ch[1])
        self.assertEqual(full["items"][-1]["path"], path)
        self.assertEqual(full["items"][-1]["depth"], 3)
        self.write(2, "林安把铜钱交给师妹。",
                   dict(kind="event", title="转交", source=self.ch[2], subject=self.coin,
                        fields={"属性": "持有人", "原值": "林安", "变为": "师妹"}))
        changed = self.write(1, "老人将铜钱沉入井底。")
        self.assertTrue(set(path[1:]) <= set(changed["review_required"]))
        self.assertTrue(self.snapshot(2)["state"][key]["unknown"])
        ctx = self.context(3)
        self.assertIn(ids["@a"], ctx["review_required"])
        self.assertNotIn(ids["@a"], [row["record"]["id"] for row in ctx["materials"]])


if __name__ == "__main__":
    unittest.main(verbosity=2)
