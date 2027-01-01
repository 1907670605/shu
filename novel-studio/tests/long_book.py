"""Optional V2 long-book exercise with synthetic history and memory.
Run after building ui_test_host. All disk use is isolated in a temporary directory.
"""
import argparse
import json
import math
import os
from pathlib import Path
import random
import subprocess
import tempfile
import time

HOST = Path(__file__).resolve().parents[1] / "target" / "release" / "examples" / (
    "ui_test_host.exe" if os.name == "nt" else "ui_test_host"
)


def exercise(root, samples):
    rev = 0
    book = None
    rng = random.Random(24359)
    env = dict(os.environ, NOVEL_HOME=str(root))
    start = time.monotonic()

    def report(*values):
        print(round(time.monotonic() - start, 2), *values, flush=True)

    def invoke(tool, **args):
        nonlocal rev
        if book and tool != "create_novel":
            args.setdefault("novel_id", book)
        if tool in ("commit_chapter", "apply_changes"):
            args.update(request_id=str(rev), base_rev=rev)
        reply = json.loads(subprocess.check_output(
            [str(HOST)], env=env,
            input=json.dumps(dict(name=tool, args=args),ensure_ascii=False).encode(),
        ))
        if isinstance(reply, dict) and "book_rev" in reply:
            rev = reply["book_rev"]
        return reply.get("data",reply) if isinstance(reply,dict) else reply

    def insert(items, label):
        ids = []
        for i in range(0,len(items),1450):
            ids.extend(r["id"] for r in invoke("apply_changes",changes=items[i:i+1450])["saved"])
        report(label, len(ids))
        return ids

    def text(i, v):
        opening = f"第{i+1}封家书（第{v}稿）。"
        return (opening + "".join(rng.choices((
            "大雪封山，渡口从清晨就不再开船。","林安推开院门，抖落肩上的雪。",
            "路过钱庄时，他想起师父当年留下的一句话。","木屋里有盏灯。",
            "这一年，城里的人都搬到了高处。","远山如黛，河上依稀有一叶小舟。"
        ), k=500)))[:3500]

    book = invoke("create_novel",request_id="long",title="雪夜")["novel_id"]
    volumes = insert([dict(kind="volume",title=f"第{i+1}卷") for i in range(10)], "volumes")
    chapters = insert([dict(kind="chapter",parent=volumes[i//100],title=f"第{i+1}章",body=text(i,1),
                            summary=f"林安收到第{i+1}封家书。") for i in range(1000)], "chapters")
    for v in range(2,6):
        insert([dict(id=cid,expected_version=v-1,body=text(i,v),
                     summary=f"林安收到第{i+1}封家书，版本{v}。") for i,cid in enumerate(chapters)], f"draft {v}")
    people = insert([dict(kind="character",title=f"旅人{i+1}",
                     fields={"人物定位":"主角","行为原则":"先安置同行者","复核词":"渡口"} if i==0 else {})
                     for i in range(3000)], "people")
    insert([dict(kind="event",title=f"通行{i+1}",source=chapters[i//20],links=[people[i%3000]],
                 subject=people[0] if i%20==0 else "",
                 fields={"行为":"安排渡船","标签":"渡口"} if i%20==0 else {},
                 body=f"旅人{i%3000+1}走过城门。") for i in range(20000)], "events")
    insert([dict(kind="fact",title=f"移居{i+1}",source=chapters[i//30],subject=people[i%3000],
                 fields={"属性":"地点","变为":f"城{i//3000}","原值":f"城{i//3000-1}" if i>=3000 else ""})
            for i in range(30000)], "state changes")
    insert([dict(kind="foreshadowing",title=f"锦囊{i+1}",source=chapters[i//2],
                 due=chapters[min(i//2+1,999)],status="已回收" if i<1996 else "草稿")
            for i in range(2000)], "threads")
    db = root / book / "novel.db"
    report("db MiB",round(db.stat().st_size/2**20,2))
    assert invoke("get_writing_tasks")["words"] == 3_500_000
    assert invoke("list_versions",id=chapters[0])["total"]==5
    assert invoke("audit_memory")["total"]==0
    ctx = invoke("get_writing_context",chapter_id=chapters[-1])
    assert ctx["complete_for_required"] and ctx["omitted_total"] > 49000
    assert len(ctx["omitted"]) == 200
    page = invoke("get_writing_context",chapter_id=chapters[-1],omitted_offset=200)
    assert not set(ctx["omitted"]).intersection(page["omitted"])
    report("context chars",ctx["used_chars"],"omitted",ctx["omitted_total"])
    assert ctx["character_count"]==1
    review=invoke("review_character_consistency",chapter_id=chapters[-1])
    checks=[m["record"]["check"] for m in review["materials"] if "check" in m["record"]]
    assert len(checks)==1 and checks[0]["history_count"]==999 and checks[0]["match_count"]>0
    assert review["complete_for_required"] and review["used_chars"]<=24000
    hits=invoke("get_character_history",chapter_id=chapters[-1],id=people[0],query="渡口",limit=3)
    assert hits["total"]==999 and hits["items"][0]["chapter_number"]==999
    report("character review, 999 prior decisions and source order passed")
    snap = invoke("get_world_snapshot",chapter_id=chapters[-1])
    assert not snap["issues"] and len(snap["state"])==3000
    assert snap["state"][people[0]+" / 地点"]["value"]=="城9"
    assert len(invoke("index"))==56011
    report("audit, paging, snapshot and catalog passed")
    backup = Path(invoke("backup"))
    report("backup MiB",round(backup.stat().st_size/2**20,2))
    other = invoke("create_novel",request_id="peer",title="雪夜")["novel_id"]
    assert other!=book
    assert invoke("search_text",novel_id=other,query="家书")["total"]==0
    invoke("get_novel")

    def measure(label,fn):
        times=[]
        for i in range(samples+1):
            start=time.monotonic()
            fn(i)
            if i:
                times.append((time.monotonic()-start)*1000)
        times.sort()
        report(label,"ms p50/p95/max",*[round(times[math.ceil(len(times)*p)-1],1) for p in (.5,.95,1)])

    measure("chapter",lambda i:invoke("get_records",id=rng.choice(chapters)))
    measure("character",lambda i:invoke("get_records",id=rng.choice(people)))
    measure("search",lambda i:invoke("search_text",query=["雪","家书","大雪封山","海底王宫"][i%4]))
    measure("context",lambda i:invoke("get_writing_context",chapter_id=rng.choice(chapters[500:])))
    def save(i):
        # Preserve the underlying text while attaching new evidence per chapter.
        j=i%1000
        d=invoke("get_records",id=chapters[j])
        invoke("commit_chapter",chapter_id=d["id"],expected_version=d["version"],title=d["title"],
               body=d["body"]+"灯灭了。",summary=d["summary"]+"灯灭。",
               changes=[dict(kind="event",title=f"熄灯{i}",source=d["id"],excerpt="灯灭了。",
                             subject=people[j],fields={"属性":"灯光","变为":"暗"})])
    measure("chapter read and commit",save)
    report("PASS",samples,"samples per operation")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples",type=int,default=5)
    options=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="studio-ui-scale-") as directory:
        exercise(Path(directory),max(1,options.samples))
