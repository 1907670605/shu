use novel_studio::{call, KINDS, WRITES};
use serde_json::{json, Value as V};
use std::io::{self, BufRead};
fn tools(rw: bool) -> Vec<V> {
    let mut out = vec![];
    for (name,desc,keys) in [
 ("get_capabilities","读取版本、模式及可用记录类型",""),
 ("list_novels","本地书架，返回 novel_id 和 book_rev",""),
 ("list_deleted_novels","查看书架回收站，返回可恢复作品的 novel_id、title 与 book_rev",""),
 ("delete_novel","仅在用户明确委托删除作品时使用。按书架中的准确书名、ID 和当前修订将整本书移入可恢复的回收站。","novel_id title base_rev"),
 ("restore_novel","按回收站中的准确书名、ID 和修订恢复整本书，保留原有归档状态和版本。","novel_id title base_rev"),
 ("get_novel","书籍、大纲、目标与设置","novel_id"),
 ("get_outline_tree","按 parent 和 pos 组织的卷、单元、章和场景目录","novel_id offset? limit?"),
 ("get_records","按 ID 读完整正文和字段，或按 kind 列索引。指定 version 需带 id","novel_id id? version? kind? offset? limit? include_archived?"),
 ("get_writing_tasks","连续进度、下一章、未解决任务、伏笔、问题及已启动但未完成的章节流程","novel_id offset? limit?"),
 ("get_writing_context","读章首材料。viewer_id 为 author、reader 或人物 ID。作者自动带入人物档案和以往选择，可用 character_ids 补充人物。核对 complete_for_required、遗漏和待复核记录，不能泄露作者参考","novel_id chapter_id viewer_id? character_ids? recent_count? budget_chars? omitted_offset?"),
 ("get_character_history","供作者按人物 id 回查章首以前有来源的行为。query 可填情境、行动或标签，按相关度和章序排列。仅参与的事件不能证明本人做了选择。","novel_id chapter_id id query? offset? limit?"),
 ("review_character_consistency","供作者复核本章草稿与人物设定、当前处境、既往行为。可传未提交的 draft 和补充 character_ids。仅返回有出处的材料和核查提示，需结合原文判断。","novel_id chapter_id draft? character_ids? budget_chars? omitted_offset?"),
 ("get_world_snapshot","按章序查看历史和已记录的属性变化。可选 id 限定人物或物品，boundary 为 start 或 end","novel_id chapter_id id? boundary? offset? limit?"),
 ("audit_memory","只读检查状态断点、引用失效、待复核、缺失知情者和来源的记录","novel_id offset? limit?"),
 ("hybrid_search","按词项和本机可用向量查找相关原文，返回作者参考，不是事实断言","novel_id query kind? offset? limit?"),
 ("search_text","全文检索，返回来源、版本及原文片段","novel_id query kind? offset? limit?"),
 ("analyze_change_impact","只读检查递归影响路径和来源引用","novel_id id depth? offset? limit?"),
 ("list_versions","列出该对象历史版本，取正文用 get_records","novel_id id offset? limit?"),
 ("get_commit_receipt","按 request_id 查询写入结果","novel_id request_id"),
 ("create_novel","创建私人作品。fields 可用题材、目标章节、目标字数","title request_id body? fields?"),
 ("apply_changes","事务更新资料、计划或创建空章节。changes 每项新建指定 kind/title，更新指定 id/expected_version，字段 links 为 ID 数组，fields 为字符串映射，parent 指向上级，source 指向已存在章节，excerpt 为原文短引。subject 表示唯一变化主体，viewer 表示知情人物，due 表示到期章节。局部 ID 如 @a。禁止在此写章节正文。","novel_id base_rev request_id changes"),
 ("commit_chapter","原子保存已有章的工作稿、摘要和关联资料。character_ids 追加确认出场的人物关联，保留原链接。变化可含人物、事件、事实、任务等，source 填实际章节 ID。workflow 按规划、写前核对、正文、审校、提取、复核标记完成或待办。","novel_id chapter_id expected_version base_rev request_id title body summary workflow? changes? character_ids?"),
 ("restore_version","恢复成新的待复核版本。须有明确委托","novel_id base_rev request_id id expected_version source_version")
 ]{
 let write=WRITES.contains(&name);
 if write&&!rw{continue}
 let mut props=json!({});let mut required=vec![];
 for key in keys.split_whitespace(){
 let k=key.trim_end_matches('?');if k==key{required.push(k)}
 props[k]=match k{
 "offset"|"omitted_offset"|"depth"|"version"|"limit"|"base_rev"|"expected_version"|"source_version"|"budget_chars"|"recent_count"=>json!({"type":"integer"}),
 "include_archived"=>json!({"type":"boolean"}),
 "character_ids"=>json!({"type":"array","items":{"type":"string"},"uniqueItems":true}),
 "fields"|"workflow"=>json!({"type":"object","additionalProperties":{"type":"string"}}),
 "changes"=>json!({"type":"array","items":{"type":"object","properties":{
 "kind":{"type":"string","enum":KINDS.split_whitespace().collect::<Vec<_>>()},"local_id":{"type":"string"},"id":{"type":"string"},"expected_version":{"type":"integer"},"title":{"type":"string"},"body":{"type":"string"},"summary":{"type":"string"},"fields":{"type":"object","additionalProperties":{"type":"string"}},"subject":{"type":"string"},"viewer":{"type":"string"},"due":{"type":"string"},"parent":{"type":"string"},"links":{"type":"array","items":{"type":"string"}},"source":{"type":"string"},"excerpt":{"type":"string"},"pos":{"type":"integer"},"status":{"type":"string"},"review":{"type":"boolean"},"archived":{"type":"boolean"}},"additionalProperties":false}}),
 _=>json!({"type":"string"})
 }
 }
 if write && !matches!(name,"delete_novel"|"restore_novel"){props["batch_id"]=json!({"type":"string"});props["reason"]=json!({"type":"string"})}
 else if !write && keys.contains("novel_id"){props["at_rev"]=json!({"type":"integer"})}
 out.push(json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false},"annotations":{"readOnlyHint":!write,"openWorldHint":false}}));
 }
    out
}
fn execute(t: &[V], name: &str, a: &V, rw: bool) -> anyhow::Result<V> {
    let rule = t
        .iter()
        .find(|x| x["name"] == name)
        .ok_or_else(|| anyhow::anyhow!("READ_ONLY 或未知工具"))?;
    let schema = &rule["inputSchema"];
    for k in schema["required"].as_array().unwrap() {
        anyhow::ensure!(a.get(k.as_str().unwrap()).is_some(), "缺少 {k}")
    }
    for (k, v) in a.as_object().ok_or_else(|| anyhow::anyhow!("无效参数"))? {
        let typ = &schema["properties"][k]["type"];
        anyhow::ensure!(
            match typ.as_str() {
                Some("string") => v.is_string(),
                Some("integer") => v.is_i64(),
                Some("array") => v.is_array(),
                Some("object") => v.is_object(),
                Some("boolean") => v.is_boolean(),
                _ => false,
            },
            "INVALID_INPUT {k}"
        );
    }
    let mut r = call(name, a, false)?;
    if name == "get_capabilities" {
        r["writable"] = json!(rw)
    }
    Ok(r)
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let rw = args.windows(2).any(|x| x == ["--mode", "read-write"]);
    let tools = tools(rw);
    if let Some(i) = args.iter().position(|x| x == "--call") {
        let a: V = serde_json::from_reader(io::stdin()).expect("JSON input");
        match execute(&tools, &args[i + 1], &a, rw) {
            Ok(x) => println!("{x}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        };
        return;
    }
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(r) = serde_json::from_str::<V>(&line) else {
            println!(
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            );
            continue;
        };
        if r.get("id").is_none() {
            continue;
        }
        let p = &r["params"];
        let result = match r["method"].as_str().unwrap_or("") {
            "initialize" => {
                json!({"protocolVersion":p["protocolVersion"].as_str().filter(|x|matches!(*x,"2024-11-05"|"2025-03-26"|"2025-06-18"|"2025-11-25")).unwrap_or("2025-06-18"),"serverInfo":{"name":"novel-manager","version":env!("CARGO_PKG_VERSION")},"capabilities":{"tools":{}}})
            }
            "tools/list" => json!({"tools":tools}),
            "ping" => json!({}),
            "tools/call" => match execute(
                &tools,
                p["name"].as_str().unwrap_or(""),
                p.get("arguments").unwrap_or(&json!({})),
                rw,
            ) {
                Ok(v) => json!({"content":[{"type":"text","text":v.to_string()}]}),
                Err(e) => json!({"isError":true,"content":[{"type":"text","text":e.to_string()}]}),
            },
            _ => {
                println!(
                    "{}",
                    json!({"jsonrpc":"2.0","id":r["id"],"error":{"code":-32601,"message":"Method not found"}})
                );
                continue;
            }
        };
        println!("{}", json!({"jsonrpc":"2.0","id":r["id"],"result":result}))
    }
}
