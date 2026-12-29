# 04 · Novel MCP 接口设计

v0.1 设计提案 · [数据库约定](03-数据库设计.md) · [Skill 使用流程](06-Skill创作规范设计.md)

## 1. 接入与契约

本地服务名建议为 `novel-manager`。Codex 启动本机可执行文件，通过 stdio 完成 MCP 初始化、能力协商、工具发现与调用。使用兼容版本的 SDK 处理消息封装。本文只列应用层工具名、参数和结构化结果。未生成二进制或修改 Codex 配置。

未来构建完成后的本地配置示意如下，路径须替换为实际绝对路径。首次验证在测试书上进行。

```toml
[mcp_servers.novel-manager]
command = "/absolute/path/to/novel-mcp"
args = ["--stdio", "--mode", "read-only"]
```

- 建议使用 `read-only` 和 `read-write` 两种启动模式，默认只读。可重复提供 `--allow-book <novel_id>` 缩小范围，指定白名单时不允许新增白名单外的书。建书需要可写且允许管理书架。桌面维护授权范围，最终取交集。
- 只读发现隐藏写工具，服务端仍逐次校验。授权针对工具与作品，作者的具体委托范围另由 Skill 遵守。工具无路径、SQL、脚本执行、解锁定稿或硬删除参数。
- 工具使用 JSON Schema 描述输入与输出，拒绝未声明字段。协议握手和结构错误遵循 MCP。领域错误返回 `isError=true` 与结构化错误，输出同时提供短文本摘要。标准错误流仅写脱敏诊断。
- 应用契约版本 `1.0` 与 MCP 协议版本独立。兼容更新只加可选字段。发现不兼容主版本时停止写入。日期为 UTC 毫秒，正文为 UTF-8，版本号为非负整数，标识为不透明字符串。

## 2. 通用字段

| 字段 | 要求 |
| --- | --- |
| `novel_id` | 除服务能力、列书和建书外必填。工具不得选中“最近一本”代替作者指定目标 |
| `at_rev` | 选填的读基线。只校验当前修订是否相等，变化时需重新取数。查旧稿另用 `version` |
| `limit / cursor` | 默认 20 项，建议上限 100。游标绑定作品、修订、排序和过滤条件。翻页失效时从首屏重新查询 |
| `request_id` | 写入必填，创建新逻辑动作时分配。超时重试复用原请求，保持参数完全相同 |
| `base_rev` | 除建书外写入必填，等于读到的 `book_rev`。单章提交可能改变多条记录，只增加一次 |
| `expected_version` | 每个变更对象的当前版本。新对象为 0。计划中已有的空章节也有版本，不能按新建处理 |
| `batch_id` | 可选，同批多章或修订的关联标识，查询进度时可用 |
| `reason` | 写入说明，用于版本历史。不得把完整对话或模型输入放进日志 |

成功返回 `ok、novel_id、book_rev、data`，必要时带 `warnings、next_cursor`。全局工具可省略作品标识和修订号。业务失败返回 `ok=false、error`。未授权结果不泄漏书名、路径和原文。

## 3. 工具清单

01 中列出的工具名是能力示例。首版将同构资料操作合并成下表的通用工具，保留长篇创作高频的专用工具。以下参数省略第 2 节公共字段，带问号的字段为可选。

### 3.1 只读工具

| 名称 | 主要参数 | 返回内容 |
| --- | --- | --- |
| `get_capabilities` | 无 | 契约版本、读写模式、输入限额、可用种类、是否可建书 |
| `list_novels` | query?、include_archived? | 可访问书的 ID、标题、状态和最近更新时间 |
| `get_novel` | include? | 简介、目标、当前生效偏好及来源、字数与进度统计 |
| `get_outline_tree` | root_id?、depth? | 子树、稳定 ID、父子顺序、锁和完成情况，默认只给目录 |
| `get_records` | ids 或 kind，另可选 query、filters、fields、version | 获取计划、设定、人物、任务等。支持别名和状态过滤。单个 ID 才可查指定版本 |
| `get_chapters` | chapter_ids、fields?、version? | 顺序返回标题、正文、摘要及出处。单次建议最多 10 章，指定版本时一次一章 |
| `list_versions` | id、compare? | 版本、时间、操作方、变更原因。compare 指定两个版本时返回差异或续查入口 |
| `search_text` | query、kinds?、chapter_range?、scope? | 默认当前有效版本，历史须显式指定。返回原句、位置、对象 ID、来源版本 |
| `get_relations` | id、direction、rels? | 关联人物、事件前因后果、物品流转、来源与反向引用 |
| `get_world_snapshot` | chapter_id、boundary、subject_ids?、axis?、story_tick?、viewer_id? | start 或 end 时的状态和证据。axis 取 narrative 或 story，世界时间查询同时提供 story_tick |
| `get_writing_tasks` | batch_id?、through_chapter_id? | 连续完成位置、下一章、缺口、到期伏笔、未闭合任务、冲突及批次结果 |
| `get_writing_context` | chapter_id、recent_count?、budget_chars?、viewpoint_id? | 分组创作材料、目标版本、未带回部分和引用 |
| `analyze_change_impact` | ids、proposal?、depth? | 已记录的引用和依赖、锁、影响原因、可定位证据。P0 深度为 1，可继续逐层查 |
| `get_commit_receipt` | request_id | 该书已提交的操作和原回执，或明确未查到。服务异常不能解释为未写入 |

`get_records` 的 filters 允许按 stage、related_id、chapter_id、review_state 和 due_before_chapter_id 过滤。`get_relations` 的 direction 取 in、out、both。人物知识使用 knowledge 及其 holder 边，读者知识使用 reveal。历史状态以快照为准，角色档案里的最新摘要不能覆盖历史结果。

### 3.2 写工具

| 名称 | 输入 | 约束和结果 |
| --- | --- | --- |
| `create_novel` | request_id、title、profile?、reason | 本地受控目录建书，返回 novel_id、根对象 ID 和修订号。响应丢失后用相同请求重试建书 |
| `apply_changes` | changes、reason | 一次校验并应用一组资料、目录、计划、任务或偏好变更。返回局部 ID 映射和每个对象的新版本 |
| `commit_chapter` | chapter_id、expected_version、title、body、summary、changes、reason | 对已有章提交一份工作稿，自动建立摘要版本和来源关系。正文和关联记录同成同败 |
| `restore_version` | id、source_version、expected_version、reason | 把历史内容恢复成新的当前版本，返回新版本及待核验项。禁止直接覆盖锁定对象 |

**changes 语义**。每项具有 `op` 和 `expected_version`。create 使用 `local_id、kind、value`，update 使用 `id、patch`，move 使用 `id、parent_id、before_id`，归档或恢复使用 `archive/unarchive` 与 id。局部标识以 @ 开头，仅在本次提交中使用，`@chapter` 专指本次新正文版本。服务端先解析后统一验证。patch 未出现的字段原样保留，数组显式提供时整体替换。缺值、空值和清空必须区分。

`apply_changes` 可新建空章节、调整目录和阶段计划，不能借此替换章节正文、绕过保护、修改日志或写入派生索引。`commit_chapter` 只允许关联本章的摘要之外的资料变化。摘要由 summary 字段唯一提供。归档和恢复使用显式委托。锁定与最终定稿由作者在桌面处理。

## 4. 贯穿示例：第 236 章续写

示例展示同一次操作的应用层载荷，使用缩短的测试正文。章节已建空壳，当前版本为 3，书修订为 81。

### 4.1 获取上下文

```json
{
  "novel_id": "n1",
  "chapter_id": "c236",
  "recent_count": 3,
  "budget_chars": 16000,
  "viewpoint_id": "p1"
}
```

```json
{
  "ok": true,
  "novel_id": "n1",
  "book_rev": 81,
  "data": {
    "chapter": {"id": "c236", "version": 3, "stage": "planned"},
    "constraints": ["禁止揭晓守墓人身份"],
    "author_only": ["守墓人认识碑文"],
    "viewpoint": {"id": "p1", "known": ["墓碑昨夜被移动过"]},
    "tasks": [{"id": "t9", "version": 1, "goal": "发现碑后的刻痕"}],
    "recent": [{"id": "c235", "version": 2, "summary": "林安循脚印回到墓前。"}],
    "complete_for_required": true,
    "omitted": [{"reason": "budget", "ids": ["c233", "c234"], "fetch": "get_chapters"}]
  }
}
```

预算按返回内容的 Unicode 码点估算，独立于模型 token。优先顺序为锁和禁写、当前任务、相关状态与依据、必要前章、远期参考。硬约束遗漏时 `complete_for_required=false`，先补查或缩小范围，不能据残缺上下文自动续写。补查须携带 `at_rev=81`。实际返回还可包括规则、卷目标、角色、物品和伏笔。

### 4.2 提交正文和相关任务

```json
{
  "novel_id": "n1",
  "chapter_id": "c236",
  "base_rev": 81,
  "expected_version": 3,
  "request_id": "r-236-01",
  "batch_id": "b-236-240",
  "title": "碑后",
  "body": "林安绕到碑后。石面上有三道新刻痕。",
  "summary": "林安在碑后发现三道新刻痕。",
  "reason": "按已选计划提交第236章工作稿",
  "changes": [
    {
      "op": "create",
      "kind": "fact",
      "local_id": "@f",
      "expected_version": 0,
      "value": {
        "title": "碑后有三道新刻痕",
        "stage": "verified",
        "evidence": [{"source": "@chapter", "start_cp": 7, "end_cp": 17, "excerpt": "石面上有三道新刻痕。"}]
      }
    },
    {
      "op": "update",
      "id": "t9",
      "expected_version": 1,
      "patch": {"stage": "done", "evidence": [{"source": "@chapter"}]}
    }
  ]
}
```

```json
{
  "ok": true,
  "novel_id": "n1",
  "book_rev": 82,
  "data": {
    "request_id": "r-236-01",
    "batch_id": "b-236-240",
    "chapter": {"id": "c236", "version": 4, "stage": "draft", "char_count": 17},
    "created": {"@f": "f19"},
    "versions": {"c236": 4, "t9": 2, "f19": 1, "s236": 1},
    "review_required": []
  }
}
```

输入中的 `@chapter` 解析为 c236 第 4 版。s236 是自动生成的摘要记录。字数按正文非空白码点计算，计标点。续写第 237 章前重新获取上下文，避免遗漏新的事实。

### 4.3 另一种结果：作者先保存了第 236 章

```json
{
  "ok": false,
  "error": {
    "code": "VERSION_CONFLICT",
    "retryable": false,
    "current_rev": 82,
    "objects": [{"id": "c236", "expected_version": 3, "current_version": 4}],
    "message": "作者已保存新版本，请重新读取后比较。"
  }
}
```

## 5. 出错与恢复

| 错误或异常 | 下一步 |
| --- | --- |
| `NOT_FOUND / AMBIGUOUS` | 重新检索候选，区分缺失和同名，不能按序号猜测 |
| `READ_ONLY / FORBIDDEN / LOCKED` | 保留讨论草案，说明受限对象，不私自切换模式 |
| `VERSION_CONFLICT / STALE_CURSOR` | 重读差异和上下文，保留作者手改。若需改变原委托则暂停受影响项 |
| `INVALID_INPUT / INVALID_REFERENCE` | 检查字段路径、对象类型和证据坐标，整次未写入 |
| `IDEMPOTENCY_CONFLICT` | 同一 ID 携带不同内容，核对原回执。新动作分配新 ID |
| `DB_BUSY` | 短暂退避后原样重试，建议最多两次，仍忙则保留待提交结果 |
| `DISK_FULL / SCHEMA_MISMATCH` | 停止写入，说明恢复条件，不自动迁移或删除内容 |
| 连接中断或响应超时 | 恢复连接，先查回执。若查不到，用相同 ID 和相同载荷重试。无法恢复原载荷时先核对实际章节与批次进度 |

测试应断言只读会话拒写、书白名单隔离、目录移动失效、证据偏移错误回滚、多个对象只增一次书修订、响应丢失不重复入库、修改历史查询不增加修订号。批次中断交给 [06 Skill 设计](06-Skill创作规范设计.md) 中的恢复流程。
