//! Author-only character evidence. Reading never creates a link or a verdict.
use super::*;
use std::sync::OnceLock;

fn fields() -> &'static HashSet<String> {
    static KEYS: OnceLock<HashSet<String>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let groups: Vec<V> =
            serde_json::from_str(include_str!("../../frontend/character.json")).unwrap();
        groups
            .iter()
            .flat_map(|g| g["fields"].as_object().unwrap().keys().cloned())
            .collect()
    })
}

fn terms(text: &str) -> impl Iterator<Item = &str> {
    text.split(['、', ',', '，', ';', '；', '|', '/', '\n'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

fn names(r: &V) -> impl Iterator<Item = &str> {
    std::iter::once(s(r, "title").trim()).chain(terms(s(&r["fields"], "别名")))
}

fn lead(r: &V) -> bool {
    let f = &r["fields"];
    ["人物定位", "角色定位", "定位"].iter().any(|key| {
        matches!(
            s(f, key).trim(),
            "主角" | "男主" | "女主" | "男主角" | "女主角" | "主人公"
        )
    })
}

fn available(r: &V, order: &Order<'_>, index: usize) -> bool {
    active(r)
        && (s(r, "source").is_empty() || order.get(s(r, "source")).is_some_and(|i| *i < index))
}

// Only stable and explicitly initial fields. Undated free text, aliases,
// legacy 身份/动机 and custom fields can describe a much later chapter.
fn profile(r: &V, reason: &str) -> V {
    let mut f = json!({});
    for key in fields() {
        let v = s(&r["fields"], key).trim();
        if !v.is_empty() {
            f[key] = json!(v);
        }
    }
    json!({"id":r["id"],"version":r["version"],"kind":"character","title":r["title"],
        "source":r["source"],"source_version":r["source_version"],"fields":f,"selected_by":reason})
}

fn review(profile: &mut V, draft: &str, choices: &[(usize, &V)]) {
    let f = &profile["fields"];
    let mut prompts = vec![];
    if ["行为原则", "底线", "价值观"]
        .iter()
        .all(|k| s(f, k).is_empty())
    {
        prompts.push("缺少取舍依据，核对作者要求与前文实际选择");
    }
    if choices.is_empty() {
        prompts.push("尚无可核实的本人行为记录，需回看前文");
    }
    // Count distinct source chapters, not duplicated notes about a single
    // scene. Repetition is a cue to examine cumulative impressions.
    let mut repeats: HashMap<&str, HashSet<&str>> = HashMap::new();
    for (_, r) in choices {
        for tag in terms(s(&r["fields"], "标签")).filter(|tag| draft.contains(*tag)) {
            repeats.entry(tag).or_default().insert(s(r, "source"));
        }
    }
    let mut repeated: Vec<_> = repeats
        .into_iter()
        .filter(|(_, chapters)| chapters.len() > 1)
        .map(|(tag, chapters)| (tag, chapters.len()))
        .collect();
    repeated.sort_by_key(|(tag, total)| (std::cmp::Reverse(*total), *tag));
    if !repeated.is_empty() {
        prompts.push("与多个前章出现相同情境词，连看几次选择给读者留下的印象");
    }
    let parallels: Vec<_> = repeated
        .into_iter()
        .take(5)
        .map(|(tag, total)| json!({"tag":tag,"chapters":total}))
        .collect();
    let mut hits = vec![];
    let mut total = 0;
    for term in terms(s(f, "复核词")) {
        for (offset, _) in draft.match_indices(term) {
            total += 1;
            if hits.len() >= 6 {
                continue;
            }
            let prefix: String = draft[..offset]
                .chars()
                .rev()
                .take(32)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let tail: String = draft[offset + term.len()..].chars().take(32).collect();
            hits.push(
                json!({"term":term,"excerpt":format!("{prefix}{term}{tail}"),
                "position": draft[..offset].chars().count()+1}),
            );
        }
    }
    if total > 0 {
        prompts.push("核对命中处是谁做了什么、实际得失及破例原因，留意否定、转述与他人行为");
    }
    profile["check"] = json!({"prompts":prompts,"matches":hits,"match_count":total,"history_count":choices.len(),"repeated":parallels});
}

// A legacy single link may identify a participant rather than the decision maker.
// Keep that distinction explicit and never attribute a multi-party event by guess.
fn actor(r: &V) -> Option<&str> {
    let explicit = !s(r, "subject").is_empty();
    let action = !s(&r["fields"], "行为").trim().is_empty();
    if (r["kind"] == "event" && !change(r) || action && matches!(s(r, "kind"), "event" | "fact"))
        && (explicit || !change(r))
    {
        subject(r)
    } else {
        None
    }
}

fn trusted(r: &V, map: &Index<'_>, broken: &HashSet<&str>) -> bool {
    !uncertain(r)
        && !broken.contains(s(r, "id"))
        && map
            .get(s(r, "source"))
            .is_some_and(|src| active(src) && !uncertain(src) && n(src, "words") > 0)
}

// Score only this person's records, inside the outline boundary. A shared
// situation tag is more informative than a common two-character phrase.
fn relevance(r: &V, key: &str, grams: &HashSet<String>) -> usize {
    if key.is_empty() {
        return 0;
    }
    let f = &r["fields"];
    let tags = terms(s(f, "标签")).filter(|t| key.contains(*t)).count();
    let evidence = [
        s(f, "情境"),
        s(f, "行为"),
        s(f, "取舍"),
        s(f, "标签"),
        s(f, "动机"),
        s(f, "代价"),
        s(r, "title"),
        s(r, "excerpt"),
        s(r, "body"),
    ]
    .join("\n");
    let overlap = crate::retrieval::grams(&evidence)
        .intersection(grams)
        .count();
    tags * 100 + usize::from(evidence.contains(key)) * 50 + overlap.min(40)
}

pub(super) fn history_page(
    c: &Connection,
    a: &V,
    ls: &[V],
    map: &Index<'_>,
    order: &Order<'_>,
    index: usize,
) -> Result<V> {
    let id = req(a, "id")?;
    ensure!(
        map.get(id)
            .is_some_and(|r| r["kind"] == "character" && available(r, order, index)),
        "INVALID_REFERENCE 该时点没有可用的人物"
    );
    let key = s(a, "query").trim();
    ensure!(key.chars().count() <= 500, "INVALID_INPUT 检索词过长");
    let grams = crate::retrieval::grams(key);
    let before = history(ls, order, index, id);
    let playback = replay(&before, map);
    let broken: HashSet<_> = playback.issues.iter().map(|v| s(v, "id")).collect();
    let mut result = vec![];
    let mut excluded = 0;
    for r in before.into_iter().rev().filter(|r| actor(r) == Some(id)) {
        if !trusted(r, map, &broken) {
            excluded += 1;
            continue;
        }
        let score = if key.is_empty() {
            0
        } else {
            relevance(&get(c, s(r, "id"))?, key, &grams)
        };
        if !key.is_empty() && score == 0 {
            continue;
        }
        result.push((score, r))
    }
    result.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let total = result.len();
    let mut items = vec![];
    for (score, r) in result
        .into_iter()
        .skip(n(a, "offset").max(0) as usize)
        .take(a["limit"].as_u64().unwrap_or(60).clamp(1, 200) as usize)
    {
        let mut d = get(c, s(r, "id"))?;
        d["attribution"] = json!(if s(r, "subject").is_empty() {
            "仅关联"
        } else {
            "本人"
        });
        d["chapter_number"] = json!(order[s(r, "source")] + 1);
        d["score"] = json!(score);
        items.push(d)
    }
    Ok(json!({"items":items,"total":total,"excluded_unverified":excluded}))
}

#[derive(Default)]
pub(super) struct Cast<'a> {
    pub profiles: HashMap<&'a str, V>,
    pub decisions: HashMap<&'a str, usize>,
    pub ambiguous: usize,
}

impl<'a> Cast<'a> {
    pub fn collect(
        c: &Connection,
        a: &V,
        scope: ChapterScope<'a, '_>,
        before: &[&'a V],
        broken: &HashSet<&str>,
        related: &HashSet<&str>,
        checking: bool,
    ) -> Result<Self> {
        let ChapterScope {
            ls,
            map,
            order,
            ch,
            index,
        } = scope;
        let mut cast = Self::default();
        let cid = s(a, "chapter_id");
        let chapter = get(c, cid)?;
        let draft = a["draft"].as_str().unwrap_or(s(&chapter, "body"));
        let pov = s(&chapter["fields"], "视角").trim();
        let mut plan = String::new();
        for r in std::iter::once(&chapter).chain(
            ls.iter()
                .filter(|r| {
                    r["kind"] == "scene"
                        && s(r, "parent") == cid
                        && available(r, order, index)
                        && r["review"] != true
                })
                .map(|r| get(c, s(r, "id")))
                .collect::<Result<Vec<_>>>()?
                .iter(),
        ) {
            for v in std::iter::once(s(r, "title")).chain(
                r["fields"]
                    .as_object()
                    .into_iter()
                    .flat_map(|f| f.values().map(strv)),
            ) {
                plan.push_str(v);
                plan.push('\n');
            }
            if r["kind"] == "scene" {
                plan.push_str(s(r, "body"));
                plan.push('\n')
            }
        }
        plan.push_str(draft);
        let mut explicit = HashSet::new();
        for id in character_ids(a)? {
            ensure!(
                map.get(strv(id))
                    .is_some_and(|r| r["kind"] == "character" && available(r, order, index)),
                "INVALID_REFERENCE 该时点没有可用的人物"
            );
            explicit.insert(strv(id));
        }
        let people: Vec<_> = ls
            .iter()
            .filter(|r| r["kind"] == "character" && available(r, order, index))
            .collect();
        let mut owners = HashMap::new();
        for &r in &people {
            for name in names(r) {
                owners
                    .entry(name)
                    .and_modify(|owner| {
                        if *owner != s(r, "id") {
                            *owner = ""
                        }
                    })
                    .or_insert(s(r, "id"));
            }
        }
        cast.ambiguous = owners
            .iter()
            .filter(|(t, id)| {
                id.is_empty() && (pov == **t || t.chars().count() >= 2 && plan.contains(**t))
            })
            .count();
        let grams = crate::retrieval::grams(&plan);
        let mut choices: HashMap<&str, Vec<(usize, &V)>> = HashMap::new();
        for &r in &people {
            let id = s(r, "id");
            let reason = if explicit.contains(id) {
                "指定人物"
            } else if related.contains(id) || references(r, cid) {
                "已关联"
            } else if lead(r) {
                "主角"
            } else if pov == id || names(r).any(|t| owners[t] == id && t == pov) {
                "本章视角"
            } else if !uncertain(r)
                && names(r).any(|t| owners[t] == id && t.chars().count() >= 2 && plan.contains(t))
            {
                "名称匹配，需确认"
            } else {
                continue;
            };
            cast.profiles.insert(id, profile(r, reason));
        }
        // Older books often have neither roles nor chapter links. Only use
        // recurring names when the current plan is silent. No links are saved.
        if cast.profiles.is_empty() && !people.is_empty() && index >= 2 {
            let recent = ch[index.saturating_sub(3)..index]
                .iter()
                .filter(|r| active(r) && !uncertain(r) && n(r, "words") > 0)
                .map(|r| get(c, s(r, "id")))
                .collect::<Result<Vec<_>>>()?;
            let mut recurring = vec![];
            for r in people.into_iter().filter(|r| !uncertain(r)) {
                let hits = recent
                    .iter()
                    .filter(|d| {
                        names(r).any(|t| {
                            owners[t] == s(r, "id")
                                && t.chars().count() >= 2
                                && s(d, "body").contains(t)
                        })
                    })
                    .count();
                if hits >= 2 {
                    recurring.push((hits, r))
                }
            }
            recurring.sort_by_key(|(hits, _)| std::cmp::Reverse(*hits));
            for (_, r) in recurring.into_iter().take(3) {
                cast.profiles
                    .insert(s(r, "id"), profile(r, "近章常见，需确认"));
            }
        }
        for &r in before.iter().rev() {
            let Some(id) = actor(r) else { continue };
            if !cast.profiles.contains_key(id)
                || s(r, "subject").is_empty()
                || !trusted(r, map, broken)
            {
                continue;
            }
            choices
                .entry(id)
                .or_default()
                .push((relevance(r, &plan, &grams), r));
        }
        for (id, profile) in &mut cast.profiles {
            let list = choices.entry(id).or_default();
            list.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            if checking {
                review(profile, draft, list)
            }
            for (rank, (_, r)) in list.iter().take(3).enumerate() {
                cast.decisions.insert(s(r, "id"), rank);
            }
        }
        Ok(cast)
    }
}
