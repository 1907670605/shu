//! Deterministic Chinese phrase search with optional offline sentence embeddings.
use super::*;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Mutex;

static WORKER: Mutex<()> = Mutex::new(());
fn paths() -> Option<(PathBuf, PathBuf)> {
    if std::env::var_os("NOVEL_DISABLE_VECTORS").is_some() {
        return None;
    }
    let root = library::project()?.join(".tools/embedding");
    let py = root.join(if cfg!(windows) {
        "runtime/Scripts/python.exe"
    } else {
        "runtime/bin/python3"
    });
    if py.is_file() && root.join("model.onnx").is_file() && root.join("tokenizer.json").is_file() {
        Some((root, py))
    } else {
        None
    }
}
pub(super) fn available() -> bool {
    paths().is_some()
}
fn encode(dir: &Path, chunks: &[String], key: &str, limit: usize, prune: bool) -> Result<V> {
    let _guard = WORKER
        .try_lock()
        .map_err(|_| anyhow::anyhow!("索引正在使用"))?;
    let (model, python) = paths().context("没有安装可选语义模型")?;
    let mut cmd = Command::new(python);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args(["-I", "-X", "utf8", "-c", include_str!("encoder.py")])
        .arg(model)
        .arg(dir.join("vectors.sqlite3"))
        .env("TOKENIZERS_PARALLELISM", "false")
        .env("HF_HUB_OFFLINE", "1")
        .env("OPENBLAS_NUM_THREADS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let input =
        serde_json::to_vec(&json!({"chunks":chunks,"query":key,"max_new":limit,"prune":prune}))?;
    let sent = child
        .stdin
        .take()
        .context("无法写入本地模型")?
        .write_all(&input);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success() && sent.is_ok(),
        "模型不可用，请检查本地推理环境"
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}
pub(crate) fn grams(t: &str) -> HashSet<String> {
    let chars: Vec<_> = t.chars().filter(|c| c.is_alphanumeric()).collect();
    if chars.len() < 2 {
        return chars.into_iter().map(|c| c.to_string()).collect();
    }
    chars.windows(2).map(|x| x.iter().collect()).collect()
}
fn similarity(text: &str, key: &str, tokens: &HashSet<String>) -> f64 {
    let lowered = text.to_lowercase();
    if lowered.contains(key) {
        return 1.0;
    }
    let intersect = tokens
        .iter()
        .filter(|g| lowered.contains(g.as_str()))
        .count();
    intersect as f64 / tokens.len().max(1) as f64 * 0.82
}
pub(super) fn search(c: &Connection, a: &V) -> Result<V> {
    let build = a["build"] == true;
    let key = if build {
        String::new()
    } else {
        req(a, "query")?.trim().to_lowercase()
    };
    ensure!(key.chars().count() <= 500, "检索词过长");
    let terms = grams(&key);
    let dir = Path::new(c.path().context("未找到作品目录")?)
        .parent()
        .context("未找到作品目录")?;
    let mut chunks = vec![];
    let mut documents = vec![];
    // Match only active source material. Stale facts and obsolete summaries are excluded.
    let mut q=c.prepare("select doc from records where (?1='' or kind=?1) and json_extract(doc,'$.archived')=0 order by pos,id")?;
    for row in q.query_map([s(a, "kind")], |r| r.get::<_, String>(0))? {
        let d: V = serde_json::from_str(&row?)?;
        if d["review"] == true && d["kind"] != "chapter" {
            continue;
        }
        let mut text = format!("{}\n{}", s(&d, "title"), s(&d, "body"));
        if d["review"] != true {
            text.push('\n');
            text.push_str(s(&d, "summary"));
            if let Some(fields) = d["fields"].as_object() {
                for v in fields.values() {
                    text.push('\n');
                    text.push_str(strv(v))
                }
            }
        }
        let start = chunks.len();
        let chars: Vec<_> = text.trim().chars().collect();
        for offset in (0..chars.len()).step_by(280) {
            let end = (offset + 320).min(chars.len());
            chunks.push(chars[offset..end].iter().collect::<String>());
            if end == chars.len() {
                break;
            }
        }
        documents.push((
            start..chunks.len(),
            json!({"id":d["id"],"kind":d["kind"],"title":d["title"],"version":d["version"]}),
        ));
    }
    // Only create new cache entries on the first page, to keep paging stable.
    let mut limit = if build { 256 } else { 48 };
    if n(a, "offset") > 0 {
        limit = 0
    }
    let encoded = encode(dir, &chunks, &key, limit, build);
    if build {
        return encoded;
    }
    let warning = encoded.as_ref().err().map(ToString::to_string);
    let report = encoded.unwrap_or_default();
    let counts = (n(&report, "indexed"), chunks.len() as i64);
    let mode = if warning.is_some() {
        "词项 + 全文".to_string()
    } else {
        format!("本地 BGE + 全文 · {}/{} 段", counts.0, counts.1)
    };
    // Relative cutoffs tolerate quantized similarity differences between books.
    let strongest = arr(&report["scores"])
        .iter()
        .filter_map(V::as_f64)
        .fold(0.0, f64::max);
    let cutoff = (strongest - 0.085).max(0.30);
    let mut hits = vec![];
    for (range, mut doc) in documents {
        let mut best = 0.0;
        let mut snippet = String::new();
        let mut exact = false;
        for i in range {
            let text = &chunks[i];
            let lex = similarity(text, &key, &terms);
            let sim = report["scores"][i].as_f64().unwrap_or(0.);
            if lex <= 0.0 && sim < cutoff {
                continue;
            }
            let score = if lex == 1.0 {
                1.0 + sim * 0.05
            } else {
                0.70 * sim.max(0.) + 0.55 * lex
            };
            if score > best {
                best = score;
                exact = lex == 1.0;
                let start = text
                    .find(&key)
                    .map(|i| text[..i].chars().count().saturating_sub(38))
                    .unwrap_or_default();
                snippet = text.chars().skip(start).take(138).collect();
            }
        }
        if best > 0.0 {
            doc["snippet"] = json!(snippet);
            doc["hit_type"] = json!(if exact {
                "原文命中"
            } else if warning.is_none() {
                "相关片段"
            } else {
                "部分匹配"
            });
            doc["score"] = json!((best * 10000.0).round() / 10000.0);
            hits.push(doc)
        }
    }
    hits.sort_by(|x, y| {
        y["score"]
            .as_f64()
            .partial_cmp(&x["score"].as_f64())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = page(hits, a);
    out["mode"] = json!(mode);
    out["warning"] = json!(warning);
    out["indexed"] = json!(counts.0);
    out["chunks"] = json!(counts.1);
    Ok(out)
}
