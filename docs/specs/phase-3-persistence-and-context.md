# 阶段 3（P2）：持久化、上下文与流式响应

> **阶段目标**：打破阶段 0“一次性问答、进程退出即失忆、同步干等回复”的局限，实现会话落盘续接、长对话自动压缩、SSE 流式输出与实时中断转向。
> **对齐范围**：`mini_agent_roadmap.pptx` P2；`mini_agent_codex_alignment_report.md` 阶段 2 持久化、上下文与流式部分（D3–D5、E1、E3、I1、I2）。

---

## 3.1 会话持久化与 Rollout JSONL 录放

### 需求描述

引入 `RolloutRecorder` 以追加写 JSONL（每行一条事件/消息记录）的方式持久化每次会话的完整轨迹，涵盖用户输入、模型回复、工具点单与回执。支持通过 `rollout` 文件重建历史上下文，实现进程重启后的无损续接与离线回放排障。

### 逻辑描述

```mermaid
flowchart LR
    Turn["run_turn 产生新条目"] --> Rec["RolloutRecorder (异步/缓冲追加)"]
    Rec --> File["~/.mini_agent/sessions/<date>/<session_id>.jsonl"]
    Resume["CLI --resume <session_id>"] --> Reader["RolloutReconstructor 逐行解析"]
    Reader --> Validate["跳过尾部半截损坏行 + 校验版本号"]
    Validate --> Hist["重建 history 列表交给 ContextManager"]
```

- **追加写格式**：首行写入 `SessionMeta`（`session_id`、`created_at`、`cwd`、`model`、`schema_version`），后续每条记录附带时间戳与顺序号，崩溃时最多丢失未刷盘的最后一行。
- **重建容错**：读取时自动容忍文件末尾可能出现的不完整 JSON 行，确保异常断电或强杀后仍可恢复此前全部对话。
- **Codex 对照**：对应 `codex-rs/rollout/`（`recorder.rs`、`session_index.rs`）与 `core/src/session/rollout_reconstruction.rs`。

---

## 3.2 Thread/State 元数据存储与会话管理

### 需求描述

建立轻量级本地会话索引与状态存储（SQLite 或索引文件），记录所有会话的元数据（ID、标题、创建时间、最后活跃时间、工作目录、Token 累计消耗与 Rollout 路径）。支持列出历史会话、按关键词检索及恢复最近会话，为多会话切换提供底座。

### 逻辑描述

```mermaid
flowchart TD
    Event["会话创建 / Turn 完成 / 标题更新"] --> Store["ThreadStore (SQLite state.db)"]
    Store --> Tables["threads 表 + turn_stats 表"]
    CLI["mini_agent sessions list / resume --last"] --> Query["按 updated_at / cwd 查询索引"]
    Query --> Store
    Store --> Path["返回目标 session_id 与 rollout 路径"]
    Path --> Load["加载对应 Rollout 进入续接"]
```

- **冷热分离**：高频检索的会话列表、标签、耗时统计存放在 SQLite 状态库；完整的长文本对话历史保留在 JSONL Rollout 文件中，兼顾查询速度与人类可读性。
- **Schema 迁移**：采用编号 SQL 迁移脚本（`migrations/0001_init.sql`），启动时自动检查并升级本地库结构。
- **Codex 对照**：对应 `codex-rs/thread-store/` 与 `codex-rs/state/`（SQL 迁移体系）。

---

## 3.3 ContextManager 多轮历史与 Token 预算管理

### 需求描述

将 `run_turn` 中散落的 `Vec<Value>` 历史列表封装为独立的 `ContextManager`，统一管理多轮对话历史、系统指令与实时 Token 估算。在每次组装 `Prompt` 前计算当前上下文占用比例，并对外提供安全裁剪与预算预警接口。

### 逻辑描述

```mermaid
flowchart LR
    Input["用户输入 / 模型回复 / 工具回执"] --> CM["ContextManager"]
    CM --> Est["TokenEstimator 估算历史 + 工具菜单占用"]
    Est --> Ratio{"占用率 >= 压缩阈值 (如 80%)?"}
    Ratio -- 否 --> Build["输出规范化 history 给 build_prompt"]
    Ratio -- 是 --> Signal["返回 NeedCompaction 信号"]
    Signal --> Compact["触发上下文压缩后再组装"]
```

- **原子对保护**：在维护或裁剪历史时，始终将 `assistant(tool_calls)` 与对应的 `tool(tool_call_id)` 视为不可拆分的原子组，防止出现孤立的工具回执导致模型 API 报错。
- **预算模型**：根据模型上下文窗口（`context_window`）扣除预留输出空间（`max_output_tokens`）和工具菜单开销，动态算出可用历史预算。
- **Codex 对照**：对应 `codex-rs/core/src/session/` 中的上下文管理模块。

---

## 3.4 上下文自动压缩（Compaction）与手动 `/compact`

### 需求描述

当对话历史接近模型上下文窗口阈值，或用户主动输入 `/compact` 指令时，自动调用模型将较早的多轮对话与工具调用细节提炼为结构化摘要。用摘要替换旧历史并保留最近关键轮次，使长会话能够持续推进且不丢失核心事实。

### 逻辑描述

```mermaid
flowchart TD
    Trig["预算超阈值 / 用户触发 /compact"] --> Split["切分历史: 旧段 (待压缩) + 最近保留段"]
    Split --> Summ["调用模型执行摘要 Prompt (保留决策/结论/文件路径)"]
    Summ --> Ok{"摘要成功?"}
    Ok -- 是 --> Replace["构建 [摘要消息] + 最近保留段"]
    Ok -- 否 --> Fallback["降级策略: 截断最老的非关键工具回执"]
    Replace & Fallback --> Persist["写入 Rollout Compaction 标记记录"]
    Persist --> Continue["继续当前 Turn 采样"]
```

- **摘要保真**：压缩提示词要求模型明确保留「用户目标、已确认事实、已执行变更与未完成事项」，丢弃冗长的原始查表或命令输出。
- **可追溯性**：Rollout 文件中不删除原始记录，而是追加一条 `CompactionMarker` 事件，回放重建时直接从最新压缩点向后加载。
- **Codex 对照**：对应 `codex-rs/core/src/compact*.rs` 与 `codex-rs/core/src/rollout_budget.rs`。

---

## 3.5 SSE 流式响应解析与 ResponseEvent 枚举

### 需求描述

将 `ModelClient` 的同步非流式请求（`stream: false`）升级为 SSE（Server-Sent Events）增量流式接收，并定义统一的 `ResponseEvent` 内部事件枚举。边接收模型输出边实时渲染文本增量，同时增量拼接流式分片的 `tool_calls` 参数，大幅降低首字延迟。

### 逻辑描述

```mermaid
flowchart LR
    API["模型服务 SSE 流 (data: {...})"] --> Parser["SSE 行解析器 process_sse"]
    Parser --> Events{"转换为 ResponseEvent"}
    Events --> Delta["TextDelta: 实时逐字输出到终端"]
    Events --> ToolDelta["ToolCallDelta: 按 index 累加 name/arguments"]
    Events --> Usage["UsageUpdated: 记录本圈 Token 统计"]
    Events --> Done["Completed: 拼装完整回复并交回 run_turn"]
```

- **协议事件化**：定义 `enum ResponseEvent { Created, TextDelta(String), ToolCallDelta { index, id, name, args_chunk }, Completed { message, usage } }`，屏蔽不同后端的 SSE 细微格式差异。
- **兼容回退**：保留配置开关 `stream = false`，遇到不支持 SSE 的老旧本地兼容接口时可平滑回退到一次性请求模式。
- **Codex 对照**：对应 `codex-rs/codex-api/src/sse/responses.rs`（`process_sse`）与 `codex-api/src/common.rs`（`ResponseEvent`）。

---

## 3.6 会话中断（Interrupt）与运行中转向（Steer）

### 需求描述

为正在运行的 Turn 接入可取消令牌（`CancellationToken`）与待处理输入队列，支持用户按 `Ctrl+C` 随时中断模型流式生成或耗时工具执行。同时允许在多圈工具循环间隙注入新的用户纠偏指令（Steer），让 Agent 无需重开会话即可即时调整方向。

### 逻辑描述

```mermaid
sequenceDiagram
    participant U as 用户
    participant L as run_turn 主循环
    participant M as ModelClient / ToolExecutor
    U->>L: 发送 Ctrl+C (Interrupt)
    L->>M: 触发 CancellationToken
    M-->>L: 终止流读取 / 杀掉子进程
    L-->>U: 保存已完成部分到 history 并返回中断提示
    U->>L: 运行中追加纠偏消息 (Steer)
    L->>L: 当前工具执行完毕后检查 pending_inputs
    L->>M: 将纠偏消息追加进 history 并进入下一圈采样
```

- **优雅中断**：中断发生时，已产生的完整工具回执或部分助手输出按规范收尾（补全未闭合状态），避免破坏后续续接时的消息序列合法性。
- **转向注入**：在每圈 `al_append` 之后、`al_build` 之前检查待处理输入队列，若有新指令则立刻并入 `history` 送往下一圈模型决策。
- **Codex 对照**：对应 `codex-rs/core/src/tasks/regular.rs` 与 `core/src/session/turn.rs` 的中断与 pending input 机制。
