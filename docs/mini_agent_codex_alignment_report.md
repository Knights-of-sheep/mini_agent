# mini_agent 与 Codex 源码架构对齐报告

> **对比对象**：`/home/guojifang/Documents/experiment/mini_agent/`（阶段 0；本报告生成于语言替换前的 Python 版，Rust 核心 + Python 插件版见同目录 README）
> **参照基线**：`codex-rs/` Workspace `v0.173.0`（Rust Edition 2024，173 个 crate，约 247 万行 Rust 代码）
> **仓库根**：`/home/guojifang/Documents/experiment/github-agent/codex`（下文 `codex-rs/...` 为仓库相对路径）
> **生成时间**：2026-12-23
> **定位声明**：mini_agent 是**阶段性 demo**，对齐的是 codex 的**骨架语义与分层职责**，不是文件/类型一一对应；所有「缺失」均按 README「后期发展方向」分阶段补齐，非阶段 0 缺陷。

---

## 一、执行摘要

1. **对齐结论（三档）**
   - **主干对齐**：`agent-loop-simple.drawio` 的 7 个节点与 codex `core/src/session/turn.rs:227 run_turn` 的真实调用链**语义一致**——这是「参考对齐 codex」的实质。
   - **分层对齐**：demo 的 6 层（入口/配置/契约/客户端/大脑/工具）与 codex 的 crate 划分**职责对应**，但实现规模与机制差异极大。
   - **机制不对齐**：类型系统、线协议、工具装配方式、执行边界、周边生态均**刻意未做**，属于 demo 边界。
2. **缺失清单总览**：按 10 大类盘点了 **41 项** codex 具备而 demo 缺失的模块/功能（详见第三节），并映射到阶段 1–4 的补齐顺序。
3. **关键校正**：现有学习手册/README 中有 6 处映射与真实源码名字不符（如 `build_prompt` 实际在 `turn.rs` 而非 `client_common.rs`，`ToolSpec` 是 enum、`ToolOutput` 是 trait），已在第二节 2.4 列出。

---

## 二、架构对应关系

### 2.1 主干流程：7 节点逐一对齐（真正对齐的部分）

| 图节点 | mini_agent 位置 | codex 真实位置 | 对齐程度 |
|---|---|---|---|
| `al_start` 收到输入、初始化 history | `core/loop.py` `run_turn()` 开头 | `core/src/tasks/regular.rs:140 run_turns` → `core/src/session/turn.rs:227 run_turn`（`:573 loop`） | 概念同；codex 历史由 `ContextManager` 管理 |
| `al_build` 组装请求 | `core/prompt.py::build_prompt` | `turn.rs:2051 build_prompt` → `core/src/client_common.rs:25 Prompt` | 形状同（history + 菜单 + 指令） |
| `al_model` 请求模型 | `client/model_client.py::stream` | `core/src/client.rs:2855 open_model_response`（`:2828 stream` 为薄封装）→ `codex-api/src/common.rs:408 ResponsesApiRequest` → `codex-api/src/sse/responses.rs:591 process_sse` | 概念同；线协议不同（见 2.3） |
| `al_decision` 有工具调用吗 | `core/loop.py::_parse_tool_calls` | `turn.rs:3409 ResponseEvent::OutputItemDone` → `:3529 handle_output_item_done` → `:2430 SamplingRequestResult.needs_follow_up` | 判断点相同 |
| `al_exec` 执行工具 | `tools/registry.py::dispatch` | `core/src/tools/router.rs:380 dispatch_tool_call_with_state` → `registry.rs:793 dispatch_any_with_state` → `handlers/*.rs` 的 `CoreToolRuntime` | 名称与职责近似 |
| `al_append` 回填 history | `core/loop.py` `history.append(tool 回执)` | `codex-rs/tools/src/tool_output.rs:14 ToolOutput::to_response_item` → `protocol/src/models.rs:1269 ResponseItem::FunctionCallOutput` | 语义完全一致 |
| `al_end` 返回最终答案 | `core/loop.py` 无点单 → `return content` | `core/src/rollout_budget/work_gate.rs:51 is_finished` + `needs_follow_up` + `EventMsg::TurnComplete` | 语义同 |

**codex 一次 turn 的真实调用链**（8 步，均为真实文件）：

1. `cli/src/main.rs:1046 main` → `:1069 dispatch_cli` → `:1136 match subcommand`，配置由 `config/src/loader/mod.rs` + `core/src/config/mod.rs:650 Config` 加载。
2. `protocol/src/protocol.rs:739 Op` → `core/src/codex_thread.rs`（`tx_sub`）→ `core/src/session/submission.rs:59 Submission` → `core/src/session/handlers.rs:537 submission_loop`。
3. `core/src/tasks/regular.rs:140 run_turns` → `core/src/session/turn.rs:227 run_turn`（`:573 loop`），期间 `turn.rs:1465 build_skills_and_plugins`。
4. 工具装配：`core/src/tools/spec_plan.rs:122 build_tool_router` → `:371 finalize_tool_router` → `:630 build_model_visible_specs` → `registry.rs:469 ToolRegistry` → `router.rs:99 ToolRouter`。
5. 请求组装：`turn.rs:2100 run_sampling_request` → `:2168` 调 `:2051 build_prompt` → `client_common.rs:25 Prompt` → `turn.rs:3090 try_run_sampling_request`。
6. 客户端：`turn.rs:3162 open_model_response` → `core/src/client.rs:2855`（或 `:2828 stream`）→ `codex-api/src/common.rs:408 ResponsesApiRequest` → `codex-api/src/endpoint/responses.rs:65 stream_request`（HTTP/SSE）或 `responses_websocket.rs:505`（WS）→ `sse/responses.rs:591 process_sse` → `common.rs:200 ResponseEvent`。
7. 事件消费与工具执行：`turn.rs:3409 OutputItemDone` → `:3529 handle_output_item_done` → `core/src/tools/parallel.rs:54 ToolCallRuntime` → `router.rs:380` → `registry.rs:793` → `handlers/*.rs` → `tools/src/tool_output.rs:14 to_response_item` → `ResponseItem::FunctionCallOutput`（`protocol/src/models.rs:1269`）回填 history。
8. 循环/收尾：`turn.rs:3547 needs_follow_up |= ...` → `:2430 SamplingRequestResult` → `run_turn` 据 `needs_follow_up` / `WorkCheckpoint::is_finished` 决定再采样或结束，发 `EventMsg::TurnComplete`。

### 2.2 分层与文件对应

| mini_agent | codex 对应 | 关键差异 |
|---|---|---|
| `main.py` | `codex-rs/cli/src/main.rs:1069 dispatch_cli`（`:1136 match subcommand`） | argparse vs 多子命令 + `arg0` 单二进制多态 + `app-server` |
| `config.py` | `config/src/config_toml.rs:177 ConfigToml` + `core/src/config/mod.rs:650 Config` | 环境变量 vs 多层 TOML + profile + requirements |
| `protocol/types.py` | `codex-rs/tools/src/{tool_spec,tool_call,tool_output}.rs` + `codex-api/src/common.rs` | 教学用 dataclass vs enum/trait + Responses API 线协议 |
| `client/model_client.py` | `core/src/client.rs` + `codex-api/src/endpoint/responses.rs` | 单次 POST vs HTTP/WS 双路 + SSE 增量事件 |
| `core/prompt.py`、`core/loop.py` | `core/src/session/turn.rs`（`build_prompt`/`run_turn`/`run_sampling_request` 集中在一文件） | demo 拆两文件，codex 集中于 turn.rs |
| `tools/loader.py` | `core/src/tools/spec_plan.rs:122 build_tool_router` + `core-plugins/src/manager.rs` | **装配方式根本不同**：运行时扫目录 vs 编译期 Rust 模块 + 静态装配 |
| `tools/registry.py` | `core/src/tools/registry.rs:469` + `router.rs:99 ToolRouter` | demo 合并登记与路由 |
| `tools/plugins/*/{spec.py,handler.py}` | `core/src/tools/handlers/mod.rs` 成对 `xxx_spec.rs` / `xxx.rs` | 成对菜单/做法约定**真实存在**，值得保留 |

### 2.3 契约类型：名字像，实体不同

| demo | codex 真实定义 |
|---|---|
| `ToolSpec` dataclass | `codex-rs/tools/src/tool_spec.rs:21 enum ToolSpec`（`Function`/`Namespace`/`ToolSearch`/`WebSearch`/`Freeform` 五变体） |
| `ToolCall` dataclass | `codex-rs/tools/src/tool_call.rs:148 struct ToolCall<'call>`；另有 `core/src/tools/router.rs:49` 同名派发型；线协议上是 `protocol/src/models.rs:1218 ResponseItem::FunctionCall` |
| `ToolOutput` dataclass | `codex-rs/tools/src/tool_output.rs:14 trait ToolOutput`（`:49 to_response_item`、`:151 JsonToolOutput`）；线协议上是 `ResponseItem::FunctionCallOutput` |
| `Prompt(input, tools, base_instructions)` | `client_common.rs:25 Prompt` 8 字段，`base_instructions` 为 `protocol/src/models.rs:1829 BaseInstructions` 结构体（带 provenance），另有 `output_schema`、`parallel_tool_calls` |
| `list[dict]` Chat Completions 消息 | `ResponseItem` / `ResponseInputItem` 枚举 + Responses API |

### 2.4 现有文档映射校正清单（6 处）

| 现有说法 | 真实情况 |
|---|---|
| `build_prompt` 在 `client_common.rs` | 在 `core/src/session/turn.rs:2051`；`client_common.rs` 只定义 `Prompt` |
| `is_finished()` / `needs_follow_up` 是 turn.rs 的函数 | `is_finished()` 定义在 `core/src/rollout_budget/work_gate.rs:51`；`needs_follow_up` 是 `SamplingRequestResult`（`:2430`）的布尔字段，非函数 |
| 有 `core/src/tools/spec.rs` | 不存在；装配入口是 `spec_plan.rs`，另有 `hosted_spec.rs`、`handlers/shell_spec.rs` |
| 审批策略叫 `ApprovalPolicy` | 主名是 `AskForApproval`（`protocol/src/protocol.rs:1206`）；`ApprovalPolicy` 仅见于 `cloud-client/src/activation.rs:166` |
| 有顶层 `plugins` crate / 独立 `unified-exec` crate | 分别是 `codex-rs/core-plugins/` + `core/src/plugins/`，以及 `core/src/unified_exec/`（core 内模块） |
| `ConfigToml` 有 `base_instructions` 字段 | 无；只有 `instructions`/`developer_instructions`/`model_instructions_file`；`base_instructions` 是解析后 `Config`（`core/src/config/mod.rs:742`）的字段 |

---

## 三、当前 demo 缺少的模块与功能清单（41 项）

> 说明：以下均为 codex 真实存在、mini_agent 阶段 0 **没有**的模块/功能。每项给出 codex 真实路径、demo 现状、补齐阶段。阶段定义见 `/home/guojifang/Documents/experiment/mini_agent/README.md`「后期发展方向」。

### A. 入口与分发层（3 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| A1 | 多子命令分发与 `arg0` 单二进制多态 | `cli/src/main.rs:1136 match subcommand`、`codex-rs/arg0` | 仅 `argparse` 单入口 + `--list-tools` | 2 |
| A2 | app-server JSON-RPC 服务 | `app-server/src/message_processor.rs:690 process_request`、`request_processors/turn_processor.rs` | 无 | 2–3 |
| A3 | 非交互 exec 批处理模式 | `codex-rs/exec/`、`exec-server/`、`exec-server-protocol/` | 无（只有一次性问答） | 2 |

### B. 配置层（4 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| B1 | 多层 `config.toml` 加载 | `config/src/loader/mod.rs:95,127-145`（system/user/profile/cwd/tree/repo） | 仅环境变量覆盖 | 1 |
| B2 | Profile / 配置要求 / 权限配置 | `config/src/profile_toml.rs`、`config_requirements.rs:1221`、`permissions_toml.rs` | 无 | 1–2 |
| B3 | 配置 Schema 生成 | `config/src/schema.rs`、`codex-rs/config-schema/` | 无 | 3 |
| B4 | 模型提供方抽象与默认注入 | `codex-rs/model-provider-info/src/lib.rs`、`config/src/model_provider_defaults.rs` | 仅 `AGENT_BASE_URL` + `MODEL` | 1–2 |

### C. 协议与契约层（5 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| C1 | `ResponseItem`/`ResponseInputItem` 强类型枚举 | `protocol/src/models.rs:1141,917` | `list[dict]` 裸字典 | 2 |
| C2 | 多变体 `ToolSpec`（Namespace/ToolSearch/WebSearch/Freeform） | `codex-rs/tools/src/tool_spec.rs:21` | 只有 `name`/`description`/`parameters` 的 dataclass | 3 |
| C3 | `ToolOutput` trait 与 `to_response_item` 契约 | `codex-rs/tools/src/tool_output.rs:14,49` | 只有 `ToolOutput` dataclass | 2–3 |
| C4 | `BaseInstructions` 结构体（文本 + provenance） | `protocol/src/models.rs:1829` | 纯 `str` | 2 |
| C5 | `output_schema` / 结构化输出约束 | `core/src/client_common.rs:25`（`output_schema`/`output_schema_strict`） | 无 | 2 |

### D. 会话与上下文管理（5 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| D1 | SQ/EQ 提交/事件队列 | `protocol/src/protocol.rs:3`、`core/src/session/handlers.rs:537 submission_loop` | 无（直接函数调用） | 2 |
| D2 | `Op` / `Event` / `EventMsg` 协议 | `protocol/src/protocol.rs:739,1557,1575` | 无 | 2 |
| D3 | `ContextManager` 多轮历史与 token 预算 | `core/src/session/`（上下文管理） | 单轮内存 `list[dict]`，进程退出即丢 | 2 |
| D4 | 上下文压缩 compaction | `core/src/compact*.rs`、`core/src/rollout_budget.rs` | 无 | 2–3 |
| D5 | 会话中断 / steer / 待处理输入 | `core/src/tasks/regular.rs:140`、`turn.rs:573 loop` | 无（无最大圈数、`while True`） | 1 |

### E. 客户端与流式通信（4 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| E1 | SSE 增量流解析 | `codex-api/src/sse/responses.rs:591 process_sse`、`process_responses_event:400` | `stream: False` 一次取完整消息 | 2 |
| E2 | WebSocket 传输与 HTTP 回退 | `codex-api/src/endpoint/responses_websocket.rs:505`、`core/src/client.rs:2855 open_model_response` | 仅 HTTP POST | 2–3 |
| E3 | `ResponseEvent` 事件枚举 | `codex-api/src/common.rs:200` | 无 | 2 |
| E4 | turn 级粘性会话（`x-codex-turn-state`） | `core/src/client.rs:373-387 ModelClientSession` | 无状态客户端 | 2 |

### F. 工具层与执行边界（5 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| F1 | 独立 `ToolRouter` 路由层 | `core/src/tools/router.rs:99`（`model_visible_specs`、`dispatch_tool_call_with_state`） | `ToolRegistry` 合并登记与路由 | 2 |
| F2 | 并行工具执行 | `core/src/tools/parallel.rs:54 ToolCallRuntime` | 串行 `for call in calls` | 2 |
| F3 | 审批策略 | `protocol/src/protocol.rs:1206 AskForApproval`、`core/src/safety.rs:19 SafetyCheck`、`tools/approvals.rs`、`network_approval.rs` | 无 | 2 |
| F4 | 沙箱隔离 | `codex-rs/sandboxing/`、`linux-sandbox/`、`bwrap/`、`mxc-sandbox/`、`windows.rs` | 无 | 2–3 |
| F5 | 统一进程执行与 exec policy | `core/src/unified_exec/`、`codex-rs/execpolicy/`、`execpolicy-rules/` | 无（工具只有纯函数查表/回显） | 2–3 |

### G. 插件 / 扩展 / 生态（5 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| G1 | 插件管理器与清单/市场 | `codex-rs/core-plugins/`（`manager.rs`/`loader.rs`/`manifest.rs`/`marketplace.rs`）、`core/src/plugins/` | 仅本地目录扫 `spec.py`+`handler.py` | 3 |
| G2 | MCP 客户端 | `codex-rs/rmcp-client/`、`codex-rs/codex-mcp/`、`core/src/mcp.rs`、`handlers/mcp.rs` | 无 | 3 |
| G3 | Skills 加载/解析/选择与注入 | `codex-rs/skills/`、`core/src/plugins/injection.rs`、`app-server/src/skills_watcher.rs` | 无 | 3 |
| G4 | 扩展贡献者机制 | `codex-rs/ext/extension-api/src/contributors.rs:417 ToolContributor`、`spec_plan.rs:1619 append_extension_tool_executors` | 无 | 3 |
| G5 | 内置领域工具集 | `core/src/tools/handlers/`：`apply_patch`/`view_image`/`multi_agents`/`tool_search`/`plan`/`request_user_input` 等 | 仅 `echo` + `lookup` 两个 demo 工具 | 3 |

### H. 事件流与界面（3 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| H1 | 事件映射与流式事件工具 | `core/src/event_mapping.rs`、`stream_events_utils.rs`、`tools/events.rs` | `print` 日志 | 2 |
| H2 | TUI 交互界面 | `codex-rs/tui/`（`app.rs`/`chatwidget.rs`/`streaming/`） | 无（命令行单次问答） | 3 |
| H3 | JSONL 事件输出 | `codex-rs/exec/src/event_processor_with_jsonl_output.rs:61` | 无 | 2 |

### I. 持久化与可观测性（4 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| I1 | Rollout 记录/检索/索引/压缩 | `codex-rs/rollout/`（`recorder.rs`/`state_db.rs`/`session_index.rs`/`compression.rs`）、`core/src/session/rollout_reconstruction.rs` | 无 | 2 |
| I2 | Thread/State 存储 | `codex-rs/thread-store/`、`codex-rs/state/` | 无 | 2 |
| I3 | Hooks 运行时 | `codex-rs/hooks/`、`core/src/hook_runtime.rs` | 无 | 3 |
| I4 | 记忆/分析/遥测/审阅 | `codex-rs/memories/`、`analytics/`、`otel/`、`guardian-*/`、`core/src/guardian/` | 无 | 3–4 |

### J. 工程质量（3 项）

| # | 模块/功能 | codex 真实路径 | demo 现状 | 阶段 |
|---|---|---|---|---|
| J1 | 自动化测试体系 | 各 crate 单元/集成测试（如 `spec_plan.rs:296 build_core_tool_registry` `#[cfg(test)]`） | 无，靠 `--list-tools` 与实跑验收 | 1 |
| J2 | 工程化运行底线（最大圈数/超时/结构化日志/错误分类/重试） | `core/src/session/turn.rs`、`core/src/rollout_budget/work_gate.rs` | `while True` + `print` + 简单异常回执 | 1 |
| J3 | 构建与跨平台分发 | `Cargo.toml`（173 crate）、`bazel/`、`scripts/`（Dotslash/npm/Winget） | 源码直跑，无打包 | 4 |

### 3.1 缺失项按阶段汇总

按「目标阶段列起点」归类（跨阶段条目如 `2–3` 计入起点阶段 2，实际落地时可顺延）：

| 阶段 | 主题 | 覆盖的缺失项 | 数量 |
|---|---|---|---|
| 阶段 1 | 工程化底线 | B1、B2、B4、D5、J1、J2 | 6 |
| 阶段 2 | 能力扩展 | A1、A2、A3、C1、C3、C4、C5、D1–D4、E1–E4、F1–F5、H1、H3、I1、I2 | 24 |
| 阶段 3 | 对齐真实机制 | B3、C2、G1–G5、H2、I3、I4 | 10 |
| 阶段 4 | 反哺主线 | J3（并将练出的手法用于 codex 本身） | 1 |
| **合计** | | | **41** |

---

## 四、demo 已具备的能力（避免把已有项误当缺失）

| 能力 | mini_agent 实现 |
|---|---|
| 7 节点 agent loop 主干 | `core/loop.py` `run_turn` |
| 契约三份单据 + 请求对象 | `protocol/types.py`：`ToolSpec`/`ToolCall`/`ToolOutput`/`Prompt`，均带 `pretty()` 与 `__str__` |
| 插件目录 + 菜单/做法成对 + 运行时自动发现 | `tools/loader.py`、`tools/plugins/*/{spec.py,handler.py}` |
| 工具发现（菜单即发现） | `table_lookup/spec.py` 运行时扫描 `data/` 把表名与记录名写进工具描述 |
| 数据与代码分离 | `data/inventory.json`，`AGENT_DATA_DIR` 可覆盖 |
| 换引擎不换车身 | `client/model_client.py` + `config.py` 环境变量 |
| 薄入口层 | `main.py`：`question`/`--model`/`--instructions`/`--list-tools` |
| 工具失败不拖垮 agent | `registry.py::dispatch` 将未知工具/参数错误/异常转成回执 |

---

## 五、结论与建议

1. **定位准确**：mini_agent 已用最少代码把 codex 的**核心闭环**跑通，且通过「插件 + 数据外置」实现了通用性，这是阶段 0 的目标达成。
2. **对应关系的正确读法**：不是「mini_agent 是 codex 的缩小版」，而是「mini_agent 用 Python 复刻了 codex 一次 turn 的骨架语义，供逐层加厚练手」。
3. **补齐顺序**：严格按 README「后期发展方向」阶段 1 → 4 推进，**一次只加厚一层**，每步配可验收实作；先补阶段 1 的工程化底线（J2 循环上限/日志/错误分类、J1 测试、B1 分层配置），再进入阶段 2 的会话/事件/流式/审批，最后阶段 3–4 才考虑对齐 Rust/TS 机制与反哺 codex。
4. **不回退的底线**：核心零领域数据、工具只从 `tools/plugins/` 发现、领域数据只在 `data/`——这三条在任何阶段都保留；7 节点主干不推倒重来。

---

## 附：主要参考文件

- `/home/guojifang/Documents/experiment/mini_agent/README.md`（分层、demo 边界、后期发展方向、排错）
- `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-minimal-architecture/学习手册.md` 第 7 章（骨架落地、通用化改造、7 节点对照）
- `agent-loop-simple.drawio`（最小 Agent Loop 流程图，本目录副本）
- `codex-directory-architecture-analysis.md`（codex 仓库目录架构深度分析报告，本目录副本）
