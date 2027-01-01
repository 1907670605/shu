use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
const STEPS: [&str; 6] = ["规划", "写前核对", "正文", "审校", "提取", "复核"];
pub const KINDS: &str = "novel idea volume arc chapter scene character relation knowledge reveal item skill faction location rule event fact foreshadowing task plot issue preference";
pub const WRITES: &[&str] = &[
    "delete_novel",
    "restore_novel",
    "create_novel",
    "apply_changes",
    "commit_chapter",
    "restore_version",
];
mod library;
mod memory;
mod retrieval;
pub fn home() -> PathBuf {
    library::location()
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn uid() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
fn strv(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn s<'a>(v: &'a V, key: &str) -> &'a str {
    strv(&v[key])
}
fn req<'a>(v: &'a V, key: &str) -> Result<&'a str> {
    let x = s(v, key);
    ensure!(!x.trim().is_empty(), "INVALID_INPUT 缺少 {key}");
    Ok(x)
}
fn n(v: &V, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
fn arr(v: &V) -> &[V] {
    v.as_array().map(|a| a.as_slice()).unwrap_or_default()
}
fn character_ids(a: &V) -> Result<&[V]> {
    let Some(ids) = a.get("character_ids") else {
        return Ok(&[]);
    };
    let mut seen = HashSet::new();
    ensure!(
        ids.is_array()
            && arr(ids).iter().all(|v| {
                let id = strv(v);
                !id.is_empty() && seen.insert(id)
            }),
        "INVALID_INPUT character_ids 需要不重复的人物 ID 数组"
    );
    Ok(arr(ids))
}
fn valid(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|x| x.is_ascii_hexdigit())
}
fn db(path: &Path) -> Result<Connection> {
    ensure!(
        path.is_file() && !path.is_symlink(),
        "NOT_FOUND 作品库不存在"
    );
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    c.busy_timeout(std::time::Duration::from_secs(3))?;
    ensure!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? == 2,
        "SCHEMA_MISMATCH 格式不匹配"
    );
    Ok(c)
}
fn rev(c: &Connection) -> Result<i64> {
    Ok(c.query_row("select coalesce(max(rev),0) from commits", [], |r| r.get(0))?)
}
fn rows(c: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Vec<V>> {
    let mut q = c.prepare(sql)?;
    let it = q.query_map(p, |r| r.get::<_, String>(0))?;
    it.map(|v| Ok(serde_json::from_str(&v?)?)).collect()
}
fn get(c: &Connection, id: &str) -> Result<V> {
    rows(c, "select doc from records where id=?", [id])?
        .pop()
        .context("NOT_FOUND 找不到记录")
}
fn light(c: &Connection) -> Result<Vec<V>> {
    rows(c,"select json_remove(doc,'$.body','$.summary','$.fields','$.excerpt') from records order by pos,id",[])
}
fn init(c: &Connection) -> Result<()> {
    c.execute_batch("PRAGMA journal_mode=WAL;
 CREATE TABLE records(id TEXT PRIMARY KEY, kind TEXT NOT NULL,pos INTEGER NOT NULL,doc TEXT NOT NULL CHECK(json_valid(doc)));
 CREATE INDEX types ON records(kind,pos);
 CREATE TABLE versions(id TEXT,v INTEGER,rev INTEGER,doc TEXT,PRIMARY KEY(id,v));
 CREATE TABLE commits(rev INTEGER PRIMARY KEY,rid TEXT UNIQUE,digest TEXT,result TEXT);
 CREATE VIRTUAL TABLE search USING fts5(id UNINDEXED,content,tokenize='trigram');
 PRAGMA user_version=2;")?;
    Ok(())
}
fn receipt(c: &Connection, rid: &str, digest: Option<&str>) -> Result<Option<V>> {
    if let Some((d, r)) = c
        .query_row(
            "select digest,result from commits where rid=?",
            [rid],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    {
        if let Some(h) = digest {
            ensure!(d == h, "IDEMPOTENCY_CONFLICT 同一请求已提交不同内容")
        }
        return Ok(Some(serde_json::from_str(&r)?));
    }
    Ok(None)
}
fn store(c: &Connection, d: &V, revision: i64) -> Result<()> {
    let id = s(d, "id");
    let doc = d.to_string();
    c.execute(
        "insert into versions values(?,?,?,?)",
        params![id, n(d, "version"), revision, doc],
    )?;
    c.execute(
        "insert or replace into records values(?,?,?,?)",
        params![id, s(d, "kind"), n(d, "pos"), doc],
    )?;
    // Fresh IDs have no prior FTS row. Avoid scanning all texts on every
    // single insert in a batch of characters, facts or events.
    if n(d, "version") > 1 {
        c.execute("delete from search where id=?", [id])?;
    }
    if d["archived"] != true {
        let mut text = vec![
            s(d, "title"),
            s(d, "body"),
            s(d, "summary"),
            s(d, "excerpt"),
        ];
        if let Some(fields) = d["fields"].as_object() {
            text.extend(fields.values().filter_map(V::as_str));
        }
        c.execute(
            "insert into search values(?,?)",
            params![id, text.join("\n")],
        )?;
    }
    Ok(())
}
fn blank(id: &str, k: &str, pos: i64) -> V {
    json!({"id":id,"kind":k,"title":"","body":"","summary":"","version":0,"archived":false,"locked":false,"review":false,"status":"草稿","subject":"","viewer":"","due":"","parent":"","source":"","source_version":0,"excerpt":"","links":[],"fields":{},"pos":pos})
}
fn check_graph(ls: &[V], changed: &HashSet<String>) -> Result<()> {
    let map: HashMap<_, _> = ls.iter().map(|r| (s(r, "id"), r)).collect();
    for r in ls {
        if r["archived"] == true {
            continue;
        }
        let mut cur = r;
        let mut depth = 0;
        while !s(cur, "parent").is_empty() {
            let parent = map
                .get(s(cur, "parent"))
                .context("INVALID_REFERENCE 父节点不存在")?;
            ensure!(
                parent["archived"] != true,
                "INVALID_REFERENCE 请先移动或归档子节点"
            );
            let ok = matches!(
                (s(cur, "kind"), s(parent, "kind")),
                ("volume", "novel")
                    | ("arc", "volume" | "novel")
                    | ("chapter", "volume" | "arc" | "novel")
                    | ("scene", "chapter")
            );
            ensure!(ok && depth < 6, "INVALID_REFERENCE 目录层级不正确");
            depth += 1;
            cur = parent;
        }
        if changed.contains(s(r, "id")) {
            for key in ["subject", "viewer", "due"] {
                let id = s(r, key);
                if id.is_empty() {
                    continue;
                }
                let target = map
                    .get(id)
                    .context("INVALID_REFERENCE 记忆指向不存在的对象")?;
                let kind = s(target, "kind");
                ensure!(
                    id != s(r, "id")
                        && match key {
                            "viewer" => kind == "character",
                            "due" => kind == "chapter",
                            _ => matches!(
                                kind,
                                "character"
                                    | "item"
                                    | "location"
                                    | "faction"
                                    | "skill"
                                    | "relation"
                                    | "rule"
                            ),
                        },
                    "INVALID_REFERENCE {key} 类型错误"
                );
            }
            for link in arr(&r["links"]) {
                ensure!(
                    map.contains_key(strv(link)) && link != &r["id"],
                    "INVALID_REFERENCE 关联对象无效"
                )
            }
        }
    }
    Ok(())
}
fn write(c: &Connection, name: &str, a: &V, author: bool) -> Result<V> {
    let rid = req(a, "request_id")?;
    let digest = format!("{:x}", Sha256::digest(json!([name, a, author]).to_string()));
    if let Some(res) = receipt(c, rid, Some(&digest))? {
        return Ok(res);
    }
    let old = rev(c)?;
    let next = old + 1;
    let ts = now();
    ensure!(
        name == "create_novel" && old == 0 || a["base_rev"] == old && old > 0,
        "VERSION_CONFLICT 作品已更新，当前修订 {old}"
    );
    if old > 0 && get(c, "book")?["archived"] == true {
        ensure!(
            author
                && name == "apply_changes"
                && arr(&a["changes"]).len() == 1
                && a["changes"][0]["id"] == "book"
                && a["changes"][0]["archived"] == false,
            "LOCKED 请先恢复已归档作品"
        )
    }
    let mut changes = arr(&a["changes"]).to_vec();
    ensure!(
        a["changes"].is_null() || a["changes"].is_array(),
        "INVALID_INPUT changes"
    );
    match name {
        "create_novel" => {
            changes = vec![
                json!({"kind":"novel","title":req(a,"title")?,"body":s(a,"body"),"fields":a.get("fields").cloned().unwrap_or(json!({}))}),
            ]
        }
        "commit_chapter" => {
            changes.insert(0,json!({"id":req(a,"chapter_id")?,"expected_version":a["expected_version"],"title":req(a,"title")?,"body":req(a,"body")?,"summary":req(a,"summary")?,"status":"草稿","review":false}));
        }
        "restore_version" => {
            let id = req(a, "id")?;
            let mut v = rows(
                c,
                "select doc from versions where id=? and v=?",
                params![id, n(a, "source_version")],
            )?
            .pop()
            .context("NOT_FOUND 历史版本不存在")?;
            v["expected_version"] = a["expected_version"].clone();
            v["locked"] = json!(false);
            if v["status"] == "定稿" {
                v["status"] = json!("草稿")
            }
            v["review"] = json!(true);
            changes = vec![v];
        }
        _ => {}
    }
    ensure!(
        !changes.is_empty() && changes.len() <= 1500,
        "INVALID_INPUT 单次变更数须为 1 到 1500"
    );
    let mut aliases = HashMap::new();
    for p in &changes {
        if let Some(x) = p["local_id"].as_str() {
            ensure!(
                x.starts_with('@')
                    && s(p, "id").is_empty()
                    && aliases.insert(x.to_string(), uid()).is_none(),
                "INVALID_INPUT 局部标识重复"
            )
        }
    }
    let mut seen = HashSet::new();
    let mut result = vec![];
    let mut invalidate = HashSet::new();
    let mut summary_parents = HashSet::new();
    let mut refreshed = HashSet::new();
    let mut first_drafts = HashSet::new();
    let mut pos: i64 = c.query_row("select coalesce(max(pos),0) from records", [], |r| r.get(0))?;
    for (i, p) in changes.iter().enumerate() {
        let new = s(p, "id").is_empty();
        let mut d = if new {
            let k = req(p, "kind")?;
            ensure!(
                KINDS.split_whitespace().any(|x| x == k)
                    && (k != "novel" || name == "create_novel"),
                "INVALID_INPUT 未知类型或重复建书"
            );
            pos = pos.saturating_add(1024);
            let id = if k == "novel" {
                "book".into()
            } else {
                aliases.get(s(p, "local_id")).cloned().unwrap_or_else(uid)
            };
            blank(&id, k, pos)
        } else {
            get(c, req(p, "id")?)?
        };
        let id = s(&d, "id").to_string();
        let version = n(&d, "version");
        ensure!(seen.insert(id.clone()), "INVALID_INPUT 重复修改同一条记录");
        ensure!(
            new || p["expected_version"] == version,
            "VERSION_CONFLICT {id} 当前版本 {version}"
        );
        let unlock =
            author && p["locked"] == false && d["locked"] == true && name == "apply_changes";
        ensure!(
            d["locked"] != true || unlock,
            "LOCKED {} 已锁定",
            s(&d, "title")
        );
        if unlock {
            ensure!(
                p.as_object()
                    .unwrap()
                    .keys()
                    .all(|k| matches!(k.as_str(), "id" | "locked" | "expected_version")),
                "LOCKED 需单独解锁"
            );
            d["status"] = json!("草稿")
        }
        let chapter = d["kind"] == "chapter";
        if !author {
            ensure!(
                p["locked"] != true && p["status"] != "定稿",
                "LOCKED 只允许作者定稿"
            );
            if chapter && !(name == "commit_chapter" && i == 0 || name == "restore_version") {
                ensure!(
                    p.get("body").is_none() && p.get("summary").is_none(),
                    "INVALID_INPUT 正文必须用 commit_chapter 保存"
                )
            }
        }
        if name == "commit_chapter" && i == 0 {
            ensure!(
                chapter && d["archived"] != true,
                "INVALID_INPUT 请指定有效章节"
            )
        }
        let was = d.clone();
        for key in [
            "title", "body", "summary", "status", "parent", "source", "excerpt", "links", "fields",
            "locked", "archived", "pos", "review", "subject", "viewer", "due",
        ] {
            if let Some(x) = p.get(key) {
                d[key] = x.clone()
            }
        }
        for key in [
            "title", "body", "summary", "status", "parent", "source", "excerpt",
        ] {
            ensure!(d[key].is_string(), "INVALID_INPUT {key}")
        }
        req(&d, "title")?;
        ensure!(
            d["links"].is_array()
                && d["fields"]
                    .as_object()
                    .map(|f| f.values().all(V::is_string))
                    .unwrap_or(false)
                && d["pos"].is_i64(),
            "INVALID_INPUT 字段、顺序或链接格式"
        );
        for key in ["archived", "locked", "review"] {
            ensure!(d[key].is_boolean(), "INVALID_INPUT {key}")
        }
        if d["status"] == "定稿" {
            d["locked"] = json!(true)
        }
        for key in ["parent", "source", "subject", "viewer", "due"] {
            if d.get(key).is_none() {
                d[key] = json!("")
            }
            ensure!(d[key].is_string(), "INVALID_INPUT {key}");
            if let Some(target) = aliases.get(s(&d, key)) {
                d[key] = json!(target)
            }
        }
        for l in d["links"].as_array_mut().unwrap() {
            if let Some(target) = aliases.get(strv(l)) {
                *l = json!(target)
            }
        }
        if matches!(s(&d, "kind"), "event" | "fact") && !s(&d["fields"], "属性").trim().is_empty()
        {
            if s(&d, "subject").is_empty()
                && p.get("subject").is_none()
                && arr(&d["links"]).len() == 1
            {
                d["subject"] = d["links"][0].clone()
            }
            if name != "restore_version" {
                ensure!(
                    !s(&d, "subject").is_empty() && !s(&d["fields"], "变为").trim().is_empty(),
                    "INVALID_INPUT 状态变化需要选择一个主体并填写变为"
                )
            }
        }
        if chapter && name == "commit_chapter" && i == 0 {
            // Validate after the batch, so @local characters work too.
            for person in character_ids(a)? {
                let target = aliases
                    .get(strv(person))
                    .map(String::as_str)
                    .unwrap_or(strv(person));
                let links = d["links"].as_array_mut().unwrap();
                if !links.iter().any(|v| v == target) {
                    links.push(json!(target));
                }
            }
            if let Some(flow) = a["workflow"].as_object() {
                for (key, value) in flow {
                    ensure!(
                        STEPS.contains(&key.as_str()) && matches!(strv(value), "完成" | "待办"),
                        "INVALID_INPUT 章节工作流"
                    );
                    d["fields"][key] = value.clone();
                }
            }
            d["fields"]["正文"] = json!("完成");
        }
        if !new
            && (d["archived"] != was["archived"]
                || !chapter
                    && matches!(
                        s(&d, "kind"),
                        "fact" | "event" | "rule" | "knowledge" | "reveal" | "relation"
                    )
                    && [
                        "title", "body", "fields", "source", "viewer", "subject", "links", "status",
                    ]
                    .iter()
                    .any(|k| d[*k] != was[*k]))
        {
            invalidate.insert(id.clone());
        }
        // Summaries describe a specific set and order of chapters. Mark just
        // their ancestors, without propagating the warning down to siblings.
        if matches!(s(&d, "kind"), "chapter" | "arc")
            && (new
                || ["parent", "pos", "archived", "summary"]
                    .iter()
                    .any(|k| d[*k] != was[*k])
                || chapter && d["body"] != was["body"])
        {
            for entry in [&was, &d] {
                let parent = s(entry, "parent");
                if !parent.is_empty() && parent != "book" {
                    summary_parents.insert(parent.to_string());
                }
            }
        }
        if d["summary"] != was["summary"] && name != "restore_version" {
            refreshed.insert(id.clone());
        }
        if chapter && (d["body"] != was["body"] || d["archived"] != was["archived"]) {
            if s(&was, "body").is_empty() && d["archived"] == was["archived"] {
                first_drafts.insert(id.clone());
            } else {
                invalidate.insert(id.clone());
            }
            if !new && !s(&was, "body").is_empty() {
                for step in ["审校", "提取", "复核"] {
                    if a["workflow"].get(step).is_none() && was["fields"].get(step).is_some() {
                        d["fields"][step] = json!("待办")
                    }
                }
            }
            if author && !new && was["body"] != "" && d["summary"] == was["summary"] {
                d["review"] = json!(true)
            }
        }
        if !s(&d, "source").is_empty() {
            let source = get(c, s(&d, "source"))?;
            ensure!(
                source["kind"] == "chapter" && source["archived"] != true && source["id"] != id,
                "INVALID_REFERENCE 来源需为有效章节"
            );
            if !s(&d, "excerpt").is_empty() {
                ensure!(
                    s(&source, "body").contains(s(&d, "excerpt")),
                    "INVALID_REFERENCE 引文与来源不符"
                )
            }
            if new
                || d["source"] != was["source"]
                || p["review"] == false
                || d["excerpt"] != was["excerpt"]
            {
                d["source_version"] = source["version"].clone()
            }
        } else {
            ensure!(
                s(&d, "excerpt").is_empty(),
                "INVALID_REFERENCE 引文需选择章节"
            );
            d["source_version"] = json!(0)
        }
        d["words"] = json!(s(&d, "body").chars().filter(|x| !x.is_whitespace()).count());
        d["version"] = json!(version + 1);
        d["actor"] = json!(if author { "作者" } else { "Codex" });
        d["modified"] = json!(ts);
        d["reason"] = json!(s(a, "reason"));
        d["rev"] = json!(next);
        store(c, &d, next)?;
        result.push(json!({"id":id,"version":version+1,"words":d["words"]}));
    }
    let index = light(c)?;
    check_graph(&index, &seen)?;
    if name == "commit_chapter" && a.get("character_ids").is_some() {
        let people: HashSet<_> = index
            .iter()
            .filter(|r| {
                r["kind"] == "character"
                    && r["archived"] != true
                    && !matches!(s(r, "status"), "取消" | "废弃")
            })
            .map(|r| s(r, "id"))
            .collect();
        for id in character_ids(a)? {
            ensure!(
                people.contains(
                    aliases
                        .get(strv(id))
                        .map(String::as_str)
                        .unwrap_or(strv(id))
                ),
                "INVALID_REFERENCE 请指定有效人物"
            );
        }
    }
    let mut review = vec![];
    if !invalidate.is_empty() || !first_drafts.is_empty() || !summary_parents.is_empty() {
        let mut flagged = HashSet::new();
        // A chapter being written for the first time does not invalidate
        // its own outline, scenes or deadlines. Pre-existing evidence does.
        for r in &index {
            if first_drafts.contains(s(r, "source"))
                && r["archived"] != true
                && !seen.contains(s(r, "id"))
            {
                let id = s(r, "id").to_owned();
                flagged.insert(id.clone());
                invalidate.insert(id);
            }
        }
        for id in memory::affected(&index, &invalidate) {
            if !seen.contains(&id) {
                flagged.insert(id);
            }
        }
        let mut checked = HashSet::new();
        let mut queue: Vec<_> = summary_parents.into_iter().collect();
        while let Some(id) = queue.pop() {
            if !checked.insert(id.clone()) {
                continue;
            }
            let r = get(c, &id)?;
            if r["archived"] == true || !matches!(s(&r, "kind"), "volume" | "arc") {
                continue;
            }
            if !refreshed.contains(&id) && !s(&r, "summary").trim().is_empty() {
                flagged.insert(id);
            }
            if !s(&r, "parent").is_empty() && s(&r, "parent") != "book" {
                queue.push(s(&r, "parent").to_string());
            }
        }
        let mut ids: Vec<_> = flagged.into_iter().collect();
        ids.sort_unstable();
        for id in ids {
            c.execute(
                "update records set doc=json_set(doc,'$.review',json('true')) where id=?",
                [&id],
            )?;
            review.push(json!(id));
        }
    }
    let res = json!({"book_rev":next,"request_id":rid,"batch_id":s(a,"batch_id"),"saved":result,"created":aliases,"review_required":review});
    c.execute(
        "insert into commits values(?,?,?,?)",
        params![next, rid, digest, res.to_string()],
    )?;
    Ok(res)
}

fn chapters(ls: &[V]) -> Vec<&V> {
    // A missing parent and "book" both denote the root in the desktop tree.
    // Keep the order of the input (pos, id) across both forms.
    fn walk<'a>(parent: &str, children: &HashMap<&str, Vec<&'a V>>, out: &mut Vec<&'a V>) {
        for &r in children.get(parent).into_iter().flatten() {
            if r["kind"] == "chapter" {
                out.push(r)
            } else {
                walk(s(r, "id"), children, out)
            }
        }
    }
    let mut children: HashMap<&str, Vec<&V>> = HashMap::new();
    for r in ls
        .iter()
        .filter(|r| matches!(s(r, "kind"), "volume" | "arc" | "chapter") && r["archived"] != true)
    {
        let p = s(r, "parent");
        children
            .entry(if p.is_empty() { "book" } else { p })
            .or_default()
            .push(r);
    }
    let mut v = Vec::new();
    walk("book", &children, &mut v);
    v
}
fn page(ls: Vec<V>, a: &V) -> V {
    let start = n(a, "offset").max(0) as usize;
    let limit = a["limit"].as_u64().unwrap_or(60).clamp(1, 200) as usize;
    json!({"total":ls.len(),"items":ls.into_iter().skip(start).take(limit).collect::<Vec<_>>()})
}
fn query(c: &Connection, name: &str, a: &V) -> Result<V> {
    let id = s(a, "id");
    if let Some(at) = a["at_rev"].as_i64() {
        ensure!(rev(c)? == at, "VERSION_CONFLICT 材料已更新")
    }
    match name {
        "get_world_snapshot" | "get_writing_context" | "get_character_history" | "review_character_consistency" | "analyze_change_impact" | "audit_memory" | "get_writing_tasks" => {
            let records = rows(c,
                "select json_remove(doc,'$.body','$.summary','$.excerpt') from records order by pos,id", [])?;
            memory::query_v2(c, name, a, &records)
        }
        "hybrid_search" => {
            ensure!(a.get("build").is_none(), "INVALID_INPUT");
            retrieval::search(c,a)
        }
        "build_memory_index"=> retrieval::search(c,&json!({"build":true})),
        "get_novel"=>get(c,"book"),
        "get_commit_receipt"=>Ok(receipt(c,req(a,"request_id")?,None)?.unwrap_or(V::Null)),
        "get_records" if !id.is_empty() && n(a,"version")>0 =>
            rows(c,"select doc from versions where id=? and v=?",params![id,n(a,"version")])?
                .pop().context("NOT_FOUND"),
        "get_records" if !id.is_empty()=>get(c,id),
        "list_versions"=>Ok(page(rows(c,
            "select json_remove(doc,'$.body','$.summary','$.fields') from versions where id=? order by v desc",
            [req(a,"id")?])?,a)),
        "search_text"=>{
            let key=req(a,"query")?.trim();
            let (expr,pattern)=if key.chars().count()>=3{
                ("search match ?1",format!("\"{}\"",key.replace('"',"\"\"")))
            }else{("instr(content,?1)>0",key.to_string())};
            let sql=format!("select json_object('id',r.id,'title',json_extract(doc,'$.title'),
                'kind',r.kind,'version',json_extract(doc,'$.version'),'review',json_extract(doc,'$.review'),
                'snippet',substr(content,max(1,instr(content,?2)-35),100))
                from search join records r on r.id=search.id where {expr} and (?3='' or r.kind=?3) order by r.pos,r.id");
            Ok(page(rows(c,&sql,params![pattern,key,s(a,"kind")])?,a))
        },
        "index"=>Ok(json!(light(c)?)),
        "get_outline_tree"=> Ok(page(light(c)?.into_iter()
            .filter(|r|r["archived"]!=true && matches!(s(r,"kind"),"novel"|"volume"|"arc"|"chapter"|"scene"))
            .collect(),a)),
        "get_records"=>Ok(page(light(c)?.into_iter()
            .filter(|r|(a["include_archived"]==true||r["archived"]!=true)&&(s(a,"kind").is_empty()||s(a,"kind")==s(r,"kind")))
            .collect(),a)),
        _=>bail!("UNKNOWN_TOOL")
    }
}
fn verify(c: &Connection) -> Result<()> {
    ensure!(
        c.query_row("pragma integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "备份校验未通过"
    );
    get(c, "book")?;
    rev(c)?;
    Ok(())
}
fn backups(root: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    for item in fs::read_dir(root)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().to_string();
        if item.file_type()?.is_file() && name.ends_with(".bak") {
            files.push(name)
        }
    }
    files.sort();
    files.reverse();
    Ok(files)
}
fn backup(c: &Connection, root: &Path, auto: bool) -> Result<PathBuf> {
    let file = root.join(format!(
        "{}-{}-{}.bak",
        now(),
        if auto { "auto" } else { "manual" },
        uid()
    ));
    let tmp = file.with_extension("tmp");
    c.backup("main", &tmp, None)?;
    verify(&db(&tmp)?)?;
    fs::rename(tmp, &file)?;
    if auto {
        for old in backups(root)?
            .iter()
            .filter(|x| x.contains("-auto-"))
            .skip(7)
        {
            fs::remove_file(root.join(old))?
        }
    }
    Ok(file)
}
fn maintenance(c: &Connection, dir: &Path, name: &str, a: &V) -> Result<V> {
    match name {
        "backups" => Ok(json!(backups(dir)?)),
        "backup" => Ok(json!(backup(c, dir, false)?)),
        "restore_backup" => {
            let key = req(a, "file")?;
            ensure!(backups(dir)?.iter().any(|x| x == key), "无效备份");
            Ok(json!(library::restore(
                dir.parent().unwrap(),
                &dir.join(key),
                None
            )?))
        }
        "export" => {
            let ls = light(c)?;
            let md = a["markdown"] == true;
            let mut out = String::new();
            let mut count = 0;
            for r in chapters(&ls) {
                if a["final_only"] == true && r["status"] != "定稿"
                    || !s(a, "id").is_empty() && s(a, "id") != s(r, "id")
                {
                    continue;
                }
                let d = get(c, s(r, "id"))?;
                if s(&d, "body").is_empty() {
                    continue;
                }
                out += &format!(
                    "{}{}\n\n{}\n\n",
                    if md { "## " } else { "" },
                    s(r, "title"),
                    s(&d, "body")
                );
                count += 1;
            }
            ensure!(count > 0, "还没有符合条件的正文");
            let file = dir.join(format!(
                "{}-{}.{}",
                now(),
                count,
                if md { "md" } else { "txt" }
            ));
            fs::write(&file, out)?;
            Ok(json!(file))
        }
        _ => bail!("UNKNOWN_TOOL"),
    }
}
pub fn call(name: &str, a: &V, author: bool) -> Result<V> {
    let root = home();
    if name == "get_capabilities" {
        return Ok(
            json!({"version":concat!(env!("CARGO_PKG_VERSION_MAJOR"),".",env!("CARGO_PKG_VERSION_MINOR")),"kinds":KINDS,"local_embeddings":retrieval::available(),
                "character_consistency":true, "novel_trash":true}),
        );
    }
    let moving = matches!(name, "delete_novel" | "restore_novel");
    let _guard = library::shelf_guard(&root, moving)?;
    if moving {
        let id = req(a, "novel_id")?;
        ensure!(valid(id), "NOT_FOUND 无效作品标识");
        return library::move_book(&root, id, a, name == "delete_novel");
    }
    library::ensure_library(&root)?;
    if author && matches!(name, "transfer_info" | "import_backups") {
        return library::transfer(name, &root);
    }
    if matches!(name, "list_novels" | "list_deleted_novels") {
        let shelf = if name == "list_deleted_novels" {
            library::trash(&root)?
        } else {
            root.clone()
        };
        let mut list = vec![];
        if !shelf.try_exists()? {
            return Ok(json!(list));
        }
        for e in fs::read_dir(&shelf)? {
            let e = e?;
            let id = e.file_name().to_string_lossy().to_string();
            let file = e.path().join("novel.db");
            if valid(&id) && e.file_type()?.is_dir() && file.exists() {
                let c = db(&file)?;
                let mut book = get(&c, "book")?;
                book["body"] = json!(s(&book, "body").chars().take(80).collect::<String>());
                book["novel_id"] = json!(id);
                book["book_rev"] = json!(rev(&c)?);
                book["updated"] = json!(c.query_row(
                    "select max(json_extract(doc,'$.modified')) from records",
                    [],
                    |r| r.get::<_, i64>(0)
                )?);
                list.push(book)
            }
        }
        list.sort_by_key(|r| std::cmp::Reverse(n(r, "updated")));
        return Ok(json!(list));
    }
    let id = if name == "create_novel" {
        format!("{:x}", Sha256::digest(req(a, "request_id")?.as_bytes()))[..32].to_string()
    } else {
        req(a, "novel_id")?.to_owned()
    };
    ensure!(valid(&id), "NOT_FOUND 无效作品标识");
    ensure!(
        name != "create_novel" || !library::trash(&root)?.join(&id).try_exists()?,
        "DELETED 作品在回收站，恢复后再操作"
    );
    let dir = root.join(&id);
    ensure!(!dir.is_symlink(), "无效目录");
    let file = dir.join("novel.db");
    if name == "create_novel" && !file.exists() {
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("{}.tmp", uid()));
        {
            let mut c = Connection::open(&tmp)?;
            init(&c)?;
            let tx = c.transaction()?;
            write(&tx, name, a, author)?;
            tx.commit()?;
        }
        if let Err(err) = fs::hard_link(&tmp, &file) {
            if !file.exists() {
                return Err(err.into());
            }
        }
        fs::remove_file(tmp)?;
    }
    let mut c = db(&file)?;
    if author && matches!(name, "backup" | "backups" | "restore_backup" | "export") {
        return maintenance(&c, &dir, name, a);
    }
    let mut result = if WRITES.contains(&name) {
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let res = write(&tx, name, a, author)?;
        tx.commit()?;
        res
    } else {
        let tx = c.transaction()?;
        let value = query(&tx, name, a)?;
        json!({"book_rev":rev(&tx)?,"data":value})
    };
    result["novel_id"] = json!(id);
    if WRITES.contains(&name) {
        let due = backups(&dir)
            .unwrap_or_default()
            .into_iter()
            .find(|x| x.contains("-auto-"))
            .and_then(|x| x.split('-').next()?.parse::<i64>().ok())
            .unwrap_or(0);
        if now() - due > 86400000 {
            if let Err(err) = backup(&c, &dir, true) {
                result["warning"] = json!(format!("已保存，但自动备份失败 {err}"))
            }
        }
    }
    Ok(result)
}
