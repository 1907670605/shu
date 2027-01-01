//! Queries over one revision of the book. All ordering comes from the outline,
//! never from wall-clock times or lexical comparisons of chapter IDs.
use super::*;
use std::collections::VecDeque;
mod characters;

#[derive(Clone, Copy)]
struct Hop<'a> {
    from: &'a str,
    to: &'a V,
    via: &'static str,
    depth: usize,
}

// Keep one shortest explanation per impacted object. Predecessors cost O(V),
// even for a thousand-event chain. Materialize paths only for the requested page.
fn traverse<'a>(ls: &'a [V], roots: &[&'a str], depth: usize) -> Vec<Hop<'a>> {
    let mut edges: HashMap<&str, Vec<(&V, &'static str)>> = HashMap::new();
    for r in ls.iter().filter(|r| r["archived"] != true) {
        for key in ["source", "parent", "subject", "viewer", "due"] {
            let target = s(r, key);
            if !target.is_empty() {
                edges.entry(target).or_default().push((r, key));
            }
        }
        for target in arr(&r["links"]).iter().filter_map(V::as_str) {
            edges.entry(target).or_default().push((r, "links"));
        }
    }
    let mut seen: HashSet<_> = roots.iter().copied().collect();
    let mut queue: VecDeque<_> = roots.iter().map(|&id| (id, 0usize)).collect();
    let mut result = Vec::new();
    while let Some((from, at)) = queue.pop_front() {
        if at >= depth {
            continue;
        }
        for (to, via) in edges.remove(from).unwrap_or_default() {
            let id = s(to, "id");
            if seen.insert(id) {
                result.push(Hop {
                    from,
                    to,
                    via,
                    depth: at + 1,
                });
                queue.push_back((id, at + 1));
            }
        }
    }
    result
}

pub(super) fn affected(ls: &[V], roots: &HashSet<String>) -> Vec<String> {
    if roots.is_empty() {
        return vec![];
    }
    let mut ids: Vec<_> = roots.iter().map(String::as_str).collect();
    ids.sort_unstable();
    traverse(ls, &ids, usize::MAX)
        .into_iter()
        .map(|h| s(h.to, "id").to_owned())
        .collect()
}

fn impact(ls: &[V], a: &V) -> Result<V> {
    let id = req(a, "id")?;
    ensure!(
        ls.iter().any(|r| s(r, "id") == id),
        "NOT_FOUND 找不到影响分析对象"
    );
    let depth = a["depth"].as_i64().unwrap_or(i64::MAX);
    ensure!(depth > 0, "INVALID_INPUT depth 必须大于零");
    let hops = traverse(ls, &[id], depth as usize);
    let previous: HashMap<_, _> = hops.iter().map(|h| (s(h.to, "id"), h.from)).collect();
    let items: Vec<_> = hops
        .iter()
        .skip(n(a, "offset").max(0) as usize)
        .take(a["limit"].as_u64().unwrap_or(60).clamp(1, 200) as usize)
        .map(|hop| {
            let mut path = vec![s(hop.to, "id")];
            while let Some(from) = previous.get(path.last().unwrap()) {
                path.push(*from)
            }
            path.reverse();
            let mut r = hop.to.clone();
            r["path"] = json!(path);
            r["depth"] = json!(hop.depth);
            r["via"] = json!(hop.via);
            r
        })
        .collect();
    Ok(json!({"total":hops.len(),"items":items,"direct":hops.iter().filter(|h|h.depth==1).count()}))
}

fn change(r: &V) -> bool {
    matches!(s(r, "kind"), "event" | "fact") && !s(&r["fields"], "属性").trim().is_empty()
}

// V1 wrote links without roles. Only a single unambiguous link can stand in
// for the subject. Multi-participant changes need an explicit subject.
fn subject(r: &V) -> Option<&str> {
    if !s(r, "subject").is_empty() {
        return Some(s(r, "subject"));
    }
    match arr(&r["links"]) {
        [only] => only.as_str(),
        _ => None,
    }
}

fn active(r: &V) -> bool {
    r["archived"] != true && !matches!(s(r, "status"), "取消" | "废弃")
}

fn uncertain(r: &V) -> bool {
    r["review"] == true
        || matches!(
            s(r, "status"),
            "待复核" | "待核实" | "计划中" | "推断" | "假设"
        )
}

fn references(r: &V, id: &str) -> bool {
    !id.is_empty()
        && (["subject", "viewer", "source", "due", "parent"]
            .iter()
            .any(|k| s(r, k) == id)
            || arr(&r["links"]).iter().any(|v| v == id))
}

type Index<'a> = HashMap<&'a str, &'a V>;
type Order<'a> = HashMap<&'a str, usize>;

fn history<'a>(ls: &'a [V], order: &Order<'_>, until: usize, id: &str) -> Vec<&'a V> {
    let mut rows: Vec<_> = ls
        .iter()
        .filter(|r| {
            active(r)
                && order.get(s(r, "source")).is_some_and(|&idx| idx < until)
                && (id.is_empty() || references(r, id))
        })
        .collect();
    rows.sort_by_key(|r| (order[s(r, "source")], n(r, "pos")));
    rows
}

#[derive(Default)]
struct Replay {
    state: serde_json::Map<String, V>,
    issues: Vec<V>,
}

fn replay(rows: &[&V], map: &Index<'_>) -> Replay {
    let mut result = Replay::default();
    for r in rows.iter().copied().filter(|r| change(r)) {
        let fields = &r["fields"];
        let id = s(r, "id");
        let Some(entity) = subject(r) else {
            result
                .issues
                .push(json!({"id":id,"reason":"需明确状态主体，参与者不会自动继承这项变化"}));
            continue;
        };
        let key = format!("{} / {}", entity, s(fields, "属性").trim());
        let previous = result.state.get(&key);
        let expected = s(fields, "原值").trim();
        let value = s(fields, "变为").trim();
        let problem = if !map.contains_key(entity) {
            Some("变化主体不存在或已归档")
        } else if uncertain(r) {
            Some("记录待复核或尚未发生")
        } else if value.is_empty() {
            Some("变化后的值缺失")
        } else if previous.is_some_and(|v| v["unknown"] == true) {
            Some("此前有未解决的状态断点，请从前一条记录开始复核")
        } else if !expected.is_empty() && previous.is_some_and(|v| s(v, "value") != expected) {
            Some("原值与前一次变化不符")
        } else {
            None
        };
        let mut entry = json!({"record":id,"source":r["source"],"subject":entity,"source_version":r["source_version"]});
        if let Some(reason) = problem {
            result
                .issues
                .push(json!({"id":id,"reason":reason,"previous":previous.map(|v|&v["record"])}));
            entry["unknown"] = json!(true);
        } else {
            entry["value"] = json!(value);
        }
        result.state.insert(key, entry);
    }
    result
}

fn snapshot(
    c: &Connection,
    a: &V,
    ls: &[V],
    map: &Index<'_>,
    order: &Order<'_>,
    index: usize,
) -> Result<V> {
    let boundary = s(a, "boundary");
    ensure!(
        matches!(boundary, "" | "start" | "end"),
        "INVALID_INPUT boundary 必须是 start 或 end"
    );
    let hist = history(
        ls,
        order,
        index + usize::from(boundary != "start"),
        s(a, "id"),
    );
    let mut playback = replay(&hist, map);
    // Restrict state to the requested subject even when they participated in
    // an event that changed another object. Preserve the participation history.
    if !s(a, "id").is_empty() {
        playback
            .state
            .retain(|_, entry| entry["subject"] == a["id"]);
    }
    let items: Vec<_> = hist
        .iter()
        .skip(n(a, "offset").max(0) as usize)
        .take(a["limit"].as_u64().unwrap_or(60).clamp(1, 200) as usize)
        .map(|r| get(c, s(r, "id")))
        .collect::<Result<_>>()?;
    Ok(json!({"state":playback.state,"issues":playback.issues,
        "history":{"total":hist.len(),"items":items}}))
}

// Deadlines saved with stable chapter IDs survive inserted or moved chapters.
// V1 text fallback accepts “第 800 章”, “800章” or a bare chapter number.
fn deadline(r: &V, order: &Order<'_>) -> Option<usize> {
    if !s(r, "due").is_empty() {
        return order.get(s(r, "due")).copied();
    }
    ["预计回收", "期限"].iter().find_map(|k| {
        let raw = s(&r["fields"], k).trim().trim_start_matches('第').trim();
        let text = raw.split('章').next()?.trim();
        text.parse::<usize>().ok()?.checked_sub(1)
    })
}

fn pending(r: &V) -> bool {
    matches!(s(r, "kind"), "foreshadowing" | "task" | "issue")
        && !matches!(s(r, "status"), "完成" | "已回收" | "取消" | "废弃")
}

struct Candidate<'a> {
    row: &'a V,
    group: &'static str,
    priority: u8,
    required: bool,
    // Reference entries never inject an undated current biography into the past.
    projection: Projection,
}
#[derive(Clone, Copy, PartialEq)]
enum Projection {
    Full,
    Profile,
    Reference,
    Summary,
    PriorText,
    Known,
}

fn material(
    c: &Connection,
    entry: &Candidate<'_>,
    cast: &characters::Cast<'_>,
    draft: Option<&str>,
) -> Result<V> {
    let r = entry.row;
    let mut record = if entry.projection == Projection::Profile {
        cast.profiles[s(r, "id")].clone()
    } else if entry.projection == Projection::Reference {
        json!({"id":r["id"],"kind":r["kind"],"version":r["version"],"title":r["title"],"reference_only":true})
    } else {
        let mut d = get(c, s(r, "id"))?;
        if r["kind"] == "chapter" && entry.projection == Projection::Full {
            if let Some(text) = draft {
                d["body"] = json!(text);
                d["words"] = json!(text.chars().filter(|ch| !ch.is_whitespace()).count());
                d["summary"] = json!("");
                d["unsaved_draft"] = json!(true);
            }
        }
        match entry.projection {
            Projection::Known | Projection::PriorText => json!({
                "id":d["id"],"version":d["version"],"kind":d["kind"],"title":d["title"],
                "body":d["body"],"source":d["source"],"source_version":d["source_version"]
            }),
            Projection::Summary => json!({"id":d["id"],"kind":d["kind"],"version":d["version"],
                "title":d["title"],"summary":d["summary"]}),
            _ => d,
        }
    };
    if r["review"] == true {
        record["review"] = json!(true);
        record["summary"] = json!("")
    }
    Ok(json!({"group":entry.group,"required":entry.required,"record":record}))
}

// A group is eligible only after all its live chapters have body text.
fn prior_groups<'a>(ch: &[&'a V], map: &Index<'a>, index: usize) -> Vec<&'a V> {
    let mut unfinished = HashSet::new();
    let mut groups = vec![];
    let mut seen = HashSet::new();
    for (i, chapter) in ch.iter().enumerate().rev() {
        let mut parent = s(chapter, "parent");
        for _ in 0..2 {
            let Some(&group) = map.get(parent) else { break };
            if !matches!(s(group, "kind"), "volume" | "arc") {
                break;
            }
            if i >= index || n(chapter, "words") == 0 || chapter["review"] == true {
                unfinished.insert(parent);
            }
            if seen.insert(parent) {
                groups.push(group);
            }
            parent = s(group, "parent");
        }
    }
    groups.retain(|r| !unfinished.contains(s(r, "id")));
    groups
}

#[derive(Clone, Copy)]
struct ChapterScope<'a, 'b> {
    ls: &'a [V],
    map: &'b Index<'a>,
    order: &'b Order<'a>,
    ch: &'b [&'a V],
    index: usize,
}

fn context<'a>(c: &Connection, a: &V, scope: ChapterScope<'a, '_>, checking: bool) -> Result<V> {
    let ChapterScope {
        ls,
        map,
        order,
        ch,
        index,
    } = scope;
    let cid = req(a, "chapter_id")?;
    let viewer = s(a, "viewer_id");
    let author = viewer.is_empty() || viewer == "author";
    let reader = viewer == "reader";
    ensure!(
        author || !checking && a.get("character_ids").is_none(),
        "INVALID_INPUT 仅作者可指定人物或复核草稿"
    );
    ensure!(
        author || reader || map.get(viewer).is_some_and(|r| r["kind"] == "character"),
        "INVALID_INPUT viewer_id 必须为角色 ID、reader 或 author"
    );
    let mut picks = Vec::new();
    let mut review = Vec::new();
    let mut required_review = Vec::new();
    let mut selected = HashSet::new();
    let mut push =
        |r: &'a V, group: &'static str, priority: u8, required: bool, projection: Projection| {
            let id = s(r, "id");
            if !selected.insert(id.to_owned()) {
                return;
            }
            if r["review"] == true || projection == Projection::Profile && uncertain(r) {
                review.push(id.to_owned());
                if projection == Projection::Summary {
                    return;
                }
                if required {
                    required_review.push(id.to_owned())
                }
                if !matches!(s(r, "kind"), "chapter" | "volume" | "arc" | "novel") {
                    return;
                }
            }
            picks.push(Candidate {
                row: r,
                group,
                priority,
                required,
                projection,
            });
        };
    let prior = |r: &V| order.get(s(r, "source")).is_some_and(|&i| i < index);
    let before = history(ls, order, index, "");
    let playback = replay(&before, map);
    let broken: HashSet<_> = playback.issues.iter().map(|e| s(e, "id")).collect();
    let last: HashSet<_> = playback.state.values().map(|e| s(e, "record")).collect();
    let mut related = HashSet::new();
    let mut ancestry = HashSet::new();
    let mut cast = characters::Cast::default();
    if author {
        let mut current = cid;
        while let Some(&r) = map.get(current) {
            if !ancestry.insert(current) {
                break;
            }
            push(r, "本章与上级规划", 0, true, Projection::Full);
            related.extend(arr(&r["links"]).iter().map(strv));
            current = s(r, "parent");
        }
        if let Some(&book) = map.get("book") {
            push(book, "全书设定", 0, true, Projection::Full)
        }
        for r in ls.iter().filter(|r| {
            active(r)
                && (s(r, "parent") == cid
                    || pending(r) && deadline(r, order).is_some_and(|d| d <= index))
        }) {
            if s(r, "source").is_empty() || prior(r) {
                related.extend(arr(&r["links"]).iter().map(strv));
            }
        }
        cast = characters::Cast::collect(c, a, scope, &before, &broken, &related, checking)?;
        related.extend(cast.profiles.keys().copied());
        // Follow only the relationship itself, never the entire social graph.
        for r in ls.iter().filter(|r| {
            r["kind"] == "relation"
                && active(r)
                && (s(r, "source").is_empty() || prior(r))
                && arr(&r["links"])
                    .iter()
                    .filter(|v| cast.profiles.contains_key(strv(v)))
                    .take(2)
                    .count()
                    == 2
        }) {
            related.insert(s(r, "id"));
        }
    }
    for r in ls.iter().filter(|r| active(r)) {
        let k = s(r, "kind");
        let id = s(r, "id");
        if !author {
            if !prior(r) || uncertain(r) {
                continue;
            }
            if reader && k == "reveal" {
                push(r, "读者已知", 2, false, Projection::Known);
            }
            if !reader && k == "knowledge" && s(r, "viewer") == viewer {
                push(r, "角色认知", 2, false, Projection::Known);
            }
            continue;
        }
        if k == "issue" && !pending(r) {
            continue;
        }
        if k == "issue" && s(r, "source") == cid {
            push(r, "本章待解决问题", 1, true, Projection::Full);
            continue;
        }
        if !s(r, "source").is_empty() && !prior(r) {
            continue;
        }
        let direct = related.contains(id)
            || (references(r, cid)
                && (!matches!(k, "task" | "foreshadowing" | "issue") || pending(r)));
        let participant = related.contains(s(r, "subject"))
            || related.contains(s(r, "viewer"))
            || arr(&r["links"]).iter().any(|v| related.contains(strv(v)));
        // Tentative events must not re-enter the context as generic history
        // after being excluded from a character's verified decisions.
        if matches!(k, "event" | "fact" | "knowledge" | "reveal")
            && r["review"] != true
            && (uncertain(r) || !prior(r))
        {
            continue;
        }
        if s(r, "parent") == cid && k == "scene" {
            push(r, "本章场景", 0, true, Projection::Full);
        } else if k == "preference" || k == "rule" && r["locked"] == true {
            push(r, "偏好与锁定规则", 0, true, Projection::Full);
        } else if pending(r) && deadline(r, order).is_some_and(|d| d <= index) {
            push(r, "到期任务与伏笔", 1, true, Projection::Full);
        } else if pending(r) && (direct || participant) {
            push(r, "相关未完成事项", 1, true, Projection::Full);
        } else if cast.profiles.contains_key(id) {
            push(r, "人物档案与行事分寸", 1, true, Projection::Profile);
        } else if k == "relation" && direct && prior(r) && !uncertain(r) {
            push(r, "章前人物关系", 2, true, Projection::Full);
        } else if last.contains(id) && participant && !broken.contains(id) {
            push(r, "章首状态", 2, true, Projection::Full);
        } else if let Some(&rank) = cast.decisions.get(id) {
            push(
                r,
                "人物以往选择",
                if rank == 0 { 2 } else { 3 },
                direct || checking && rank == 0,
                Projection::Full,
            );
        } else if k == "knowledge"
            && cast.profiles.contains_key(s(r, "viewer"))
            && prior(r)
            && !uncertain(r)
        {
            push(r, "相关人物认知", 3, direct, Projection::Full);
        } else if matches!(k, "chapter" | "volume" | "arc" | "scene" | "novel" | "idea")
            || broken.contains(id)
        {
            continue;
        } else if matches!(
            k,
            "character" | "item" | "faction" | "location" | "relation" | "skill"
        ) {
            if direct || participant {
                push(
                    r,
                    "关联索引（当前档案须核实时间）",
                    2,
                    direct,
                    Projection::Reference,
                );
            }
        } else if direct {
            push(r, "直接关联与必要状态", 2, true, Projection::Full);
        } else if participant {
            push(r, "相关经历", 4, false, Projection::Full);
        } else if checking {
            // The review is scoped to this cast. Whole-book material belongs
            // in the normal writing context.
            continue;
        } else if pending(r) {
            push(r, "未完成事项", 5, false, Projection::Full);
        } else if prior(r) || matches!(k, "rule" | "plot") {
            let g = match k {
                "knowledge" => "人物认知",
                "reveal" => "读者已知",
                "event" | "fact" => "历史记录",
                _ => "作者参考",
            };
            push(r, g, 7, false, Projection::Full);
        }
    }
    if author && !checking {
        for group in prior_groups(ch, map, index) {
            let title = if group["kind"] == "volume" {
                "前卷回顾"
            } else {
                "前期剧情回顾"
            };
            push(group, title, 4, false, Projection::Summary);
        }
    }
    if !checking && (author || reader) {
        let recent = a["recent_count"].as_u64().unwrap_or(3).min(10) as usize;
        for (i, r) in ch[..index]
            .iter()
            .rev()
            .take(if author { recent + 5 } else { recent })
            .enumerate()
        {
            if i < recent {
                push(r, "前文", 3, false, Projection::PriorText)
            } else if r["review"] != true && n(r, "words") > 0 {
                push(r, "阶段摘要", 6, false, Projection::Summary)
            }
        }
    }
    if author {
        for issue in &playback.issues {
            let id = s(issue, "id");
            review.push(id.to_owned());
            if map.get(id).is_some_and(|r| {
                related.contains(id)
                    || related.contains(s(r, "subject"))
                    || arr(&r["links"]).iter().any(|v| related.contains(strv(v)))
            }) {
                required_review.push(id.to_owned())
            }
        }
    }
    // Stable sort preserves priority order among recent chapters.
    picks.sort_by_key(|p| {
        (
            p.priority,
            !p.required,
            cast.decisions.get(s(p.row, "id")).copied().unwrap_or(0),
            std::cmp::Reverse(*order.get(s(p.row, "source")).unwrap_or(&0)),
        )
    });
    let limit = a["budget_chars"].as_u64().unwrap_or(24000).clamp(1, 100000) as usize;
    let mut used = 0usize;
    let mut materials = Vec::new();
    let mut omitted = Vec::new();
    let mut omitted_required = Vec::new();
    let mut omitted_total = 0;
    let offset = n(a, "omitted_offset").max(0) as usize;
    for item in picks {
        let id = s(item.row, "id");
        if used + 80 <= limit {
            let value = material(
                c,
                &item,
                &cast,
                if checking { a["draft"].as_str() } else { None },
            )?;
            let size = value.to_string().chars().count();
            if used + size <= limit {
                if item.projection != Projection::Summary
                    || !s(&value["record"], "summary").is_empty()
                {
                    used += size;
                    materials.push(value);
                }
                continue;
            }
        }
        if omitted_total >= offset && omitted.len() < 200 {
            omitted.push(id);
        }
        omitted_total += 1;
        if item.required {
            omitted_required.push(id);
        }
    }
    review.sort_unstable();
    review.dedup();
    let mut result = json!({"chapter_id":cid,"viewer_id":viewer,"materials":materials,
        "complete_for_required":omitted_required.is_empty() && required_review.is_empty(),
        "omitted":omitted,"omitted_total":omitted_total,"omitted_offset":offset,"omitted_required":omitted_required,"review_required":review,
        "blocked_by_review":required_review,"budget_chars":limit,"used_chars":used});
    if author {
        result["character_count"] = json!(cast.profiles.len());
        result["ambiguous_names"] = json!(cast.ambiguous);
    }
    if checking {
        result["assessment"] = json!("待结合原文判断");
        result["draft_source"] = json!(if a.get("draft").is_some() {
            "临时草稿"
        } else {
            "已保存正文"
        });
    }
    Ok(result)
}

fn tasks(ls: &[V], ch: &[&V], a: &V) -> V {
    let completed = ch.iter().take_while(|r| n(r, "words") > 0).count();
    let pending_items = ls
        .iter()
        .filter(|r| r["archived"] != true && (r["review"] == true || pending(r)))
        .cloned()
        .collect();
    let mut progress = vec![];
    for r in ch {
        let f = &r["fields"];
        if STEPS.iter().any(|key| f.get(*key).is_some()) {
            if let Some(stage) = STEPS.iter().find(|key| f[**key] != "完成") {
                progress.push(json!({"id":r["id"],"title":r["title"],"next_step":stage}))
            }
        }
    }
    json!({"unfinished_workflows":page(progress,a),"chapters":ch.len(),"continuous":completed,
           "next":ch.get(completed),"pending":page(pending_items,a),
           "words":ch.iter().map(|r|n(r,"words")).sum::<i64>()})
}

fn audit(c: &Connection, a: &V, ls: &[V], map: &Index<'_>, order: &Order<'_>) -> Result<V> {
    let playback = replay(&history(ls, order, order.len(), ""), map);
    let problems: HashMap<_, _> = playback
        .issues
        .iter()
        .map(|p| (s(p, "id"), s(p, "reason")))
        .collect();
    // A workflow checkbox or title edit does not invalidate the quote.
    let mut query = c.prepare(
        "select r.id from records r join records src on src.id=json_extract(r.doc,'$.source')
        where instr(json_extract(src.doc,'$.body'),json_extract(r.doc,'$.excerpt'))=0",
    )?;
    let broken = query
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<HashSet<String>>>()?;
    let mut issues = vec![];
    for r in ls.iter().filter(|r| r["archived"] != true) {
        let id = s(r, "id");
        let source = s(r, "source");
        let kind = s(r, "kind");
        let mut reasons = vec![];
        if r["review"] == true {
            reasons.push(if matches!(kind, "volume" | "arc") {
                "分卷或剧情摘要待复核"
            } else {
                "关联已变更"
            })
        }
        if source.is_empty() && matches!(kind, "event" | "fact" | "knowledge" | "reveal") {
            reasons.push("缺少来源章节")
        }
        if kind == "knowledge" && s(r, "viewer").is_empty() {
            reasons.push("缺少知情角色")
        }
        if !source.is_empty() && !order.contains_key(source) {
            reasons.push("来源已归档或不存在")
        }
        if broken.contains(id) {
            reasons.push("原文证据已失效")
        }
        if let Some(&reason) = problems.get(id) {
            reasons.push(reason)
        }
        if ["viewer", "due", "subject"]
            .iter()
            .any(|k| !s(r, k).is_empty() && !map.contains_key(s(r, k)))
            || arr(&r["links"])
                .iter()
                .any(|target| !map.contains_key(strv(target)))
        {
            reasons.push("有关联对象已归档或不存在")
        }
        if !reasons.is_empty() {
            issues.push(json!({"id":id,"title":r["title"],"reasons":reasons,
                "version":r["version"],"source":source}))
        }
    }
    Ok(page(issues, a))
}

pub(super) fn query_v2(c: &Connection, name: &str, a: &V, ls: &[V]) -> Result<V> {
    if name == "analyze_change_impact" {
        return impact(ls, a);
    }
    let ch = chapters(ls);
    if name == "get_writing_tasks" {
        return Ok(tasks(ls, &ch, a));
    }
    let order: Order<'_> = ch
        .iter()
        .enumerate()
        .map(|(i, r)| (s(r, "id"), i))
        .collect();
    let map: Index<'_> = ls
        .iter()
        .filter(|r| r["archived"] != true)
        .map(|r| (s(r, "id"), r))
        .collect();
    if name == "audit_memory" {
        return audit(c, a, ls, &map, &order);
    }
    let cid = req(a, "chapter_id")?;
    let index = *order.get(cid).context("NOT_FOUND 章节不存在或已归档")?;
    match name {
        "get_world_snapshot" => snapshot(c, a, ls, &map, &order, index),
        "get_character_history" => characters::history_page(c, a, ls, &map, &order, index),
        "get_writing_context" | "review_character_consistency" => context(
            c,
            a,
            ChapterScope {
                ls,
                map: &map,
                order: &order,
                ch: &ch,
                index,
            },
            name == "review_character_consistency",
        ),
        _ => bail!("UNKNOWN_TOOL"),
    }
}
