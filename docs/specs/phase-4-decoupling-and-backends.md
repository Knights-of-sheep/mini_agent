# 阶段 4（P3）：服务化架构、协议解耦与多后端

> **阶段目标**：将前端交互与核心大脑通过显式异步协议彻底解耦，升级强类型契约与双传输通道，支持多模型后端热切换及 CLI / Exec / Web 等多前端接入同一服务。
> **对齐范围**：`mini_agent_roadmap.pptx` P3；`mini_agent_codex_alignment_report.md` 阶段 2 服务化、协议、传输与入口部分（A1–A3、B4、C1、C3–C5、D1–D2、E2、E4、H1、H3）。

---

## 4.1 强类型消息协议与结构化输出契约

### 需求描述

将 `src/protocol.rs` 中裸 `serde_json::Value` 历史消息升级为强类型 `ResponseItem` / `ResponseInputItem` 枚举，并将 `ToolOutput` 抽象为带 `to_response_item()` 的 Trait。同时引入带来源标注的 `BaseInstructions` 结构体与 `output_schema` 结构化输出约束，全面对齐 Codex 契约层语义。

### 逻辑描述

```mermaid
flowchart LR
    Tool["各类工具返回值"] -- "impl ToolOutput" --> ToItem["to_response_item()"]
    ToItem --> Item["enum ResponseItem (Message / FunctionCall / FunctionCallOutput / Reasoning)"]
    Instr["BaseInstructions (text + provenance)"] --> Prompt["强类型 Prompt (含 output_schema / parallel_tool_calls)"]
    Item --> Prompt
    Prompt --> Wire["协议适配器: 转 Responses API 或 Chat Completions JSON"]
```

- **类型安全**：消除核心循环中对 `msg["role"]`、`raw["function"]["arguments"]` 等弱类型字典索引的依赖，编译期保证消息结构合法。
- **结构化输出**：在 `Prompt` 上增加 `output_schema` 与 `output_schema_strict` 字段，支持调用方要求模型严格按 JSON Schema 返回最终答案。
- **Codex 对照**：对应 `codex-rs/protocol/src/models.rs`（`ResponseItem`、`BaseInstructions`）、`codex-rs/tools/src/tool_output.rs`（`ToolOutput` trait）与 `core/src/client_common.rs`。

---

## 4.2 SQ/EQ 异步队列与 Op/Event 协议

### 需求描述

引入提交队列（Submission Queue, SQ）与事件队列（Event Queue, EQ），将前端请求封装为 `Op` 枚举、将核心运行状态封装为 `Event` / `EventMsg` 枚举。核心循环不再直接打印终端文本，而是作为纯异步事件流驱动的状态机运行，实现界面与大脑的完全解耦。

### 逻辑描述

```mermaid
flowchart LR
    FE["前端 (CLI / TUI / App-Server)"] -- "Op (UserTurn / Interrupt / ExecApproval)" --> SQ["Submission Queue (mpsc)"]
    SQ --> SubLoop["submission_loop 调度器"]
    SubLoop --> Turn["run_turn 核心循环"]
    Turn -- "EventMsg (AgentMessageDelta / ToolCallBegin / TurnComplete)" --> EQ["Event Queue (broadcast/mpsc)"]
    EQ --> Mapper["event_mapping 事件映射"]
    Mapper --> FE
```

- **双向解耦**：前端只管往 SQ 推入 `Op` 并从 EQ 消费 `Event`；`run_turn` 只管读取 SQ 状态并向 EQ 发射结构化 `EventMsg`，彻底消除核心对终端 I/O 的耦合。
- **审批闭环**：工具审批请求也以 `EventMsg::ExecApprovalRequest` 发出，前端通过 `Op::ExecApproval` 回传决策，统一 CLI 与远程前端的交互模型。
- **Codex 对照**：对应 `codex-rs/protocol/src/protocol.rs`（`Op`、`Event`、`EventMsg`）、`core/src/session/handlers.rs`（`submission_loop`）与 `core/src/event_mapping.rs`。

---

## 4.3 App-Server JSON-RPC 服务化

### 需求描述

在核心之上新增 `app-server` 服务层，以标准 JSON-RPC 2.0 协议（支持 stdio 或本地 HTTP/WS）对外暴露会话创建、Turn 执行、审批响应与流式事件推送接口。使桌面端、Web UI 或 IDE 插件都能作为独立客户端连接同一个 Agent 核心，且协议层零业务代码。

### 逻辑描述

```mermaid
sequenceDiagram
    participant C as 外部客户端 (Web / IDE / CLI)
    participant S as App-Server (MessageProcessor)
    participant Core as Core Session (SQ / EQ)
    C->>S: JSON-RPC Request (thread/start, turn/start)
    S->>Core: 转换为 Op::UserTurn 投递 SQ
    loop 实时流式推送
        Core-->>S: 从 EQ 收到 EventMsg
        S-->>C: JSON-RPC Notification (item/delta, turn/completed)
    end
    Core-->>S: EventMsg::ExecApprovalRequest
    S-->>C: JSON-RPC Server Request (approval/request)
    C->>S: JSON-RPC Response (allow / deny)
    S->>Core: 投递 Op::ExecApproval
```

- **请求路由**：`MessageProcessor` 负责解析 JSON-RPC 方法名并路由至 `ThreadProcessor` / `TurnProcessor`，管理多客户端连接与会话句柄映射。
- **跨语言契约**：保留导出 JSON Schema / TypeScript 类型定义的接口，便于未来 Web 或 TS 客户端类型安全接入。
- **Codex 对照**：对应 `codex-rs/app-server/src/message_processor.rs`、`request_processors/turn_processor.rs` 与 `app-server-protocol`。

---

## 4.4 WebSocket 双向传输与 Turn 级粘性会话

### 需求描述

在 HTTP SSE 传输之外新增 WebSocket 双向长连接客户端，并支持握手失败或断连时自动平滑回退到 HTTP SSE。同时引入 `ModelClientSession` 维护 Turn 级粘性状态（如 `x-codex-turn-state` 会话头），降低多圈连续采样时的连接建立与服务端状态重建开销。

### 逻辑描述

```mermaid
flowchart TD
    Req["Turn 发起 open_model_response"] --> Check{"Provider 支持 WebSocket?"}
    Check -- 是 --> WS["尝试复用/建立 WebSocket 长连接"]
    WS --> WSOk{"连接成功?"}
    WSOk -- 是 --> SendWS["发送 ResponsesApiRequest 并持续收 ResponseEvent"]
    WSOk -- 否 --> Fallback["降级回退到 HTTP SSE"]
    Check -- 否 --> Fallback
    Fallback --> SendHTTP["HTTP POST + 携带 turn-state 粘性头"]
    SendWS & SendHTTP --> Update["更新 ModelClientSession 粘性状态"]
```

- **双路统一**：WebSocket 与 HTTP SSE 在 `ModelClient` 内部均产出完全相同的 `ResponseEvent` 异步流，上层 `run_turn` 对底层传输无感知。
- **粘性保持**：同一 Turn 内的多次工具循环复用同一个 `ModelClientSession` 实例，自动透传服务端下发的粘性路由标识，提升服务端前缀缓存命中率。
- **Codex 对照**：对应 `codex-rs/codex-api/src/endpoint/responses_websocket.rs` 与 `core/src/client.rs`（`ModelClientSession`、`open_model_response`）。

---

## 4.5 多模型后端适配与热切换

### 需求描述

将模型调用层拆分为「统一语义层（`Prompt` / `ResponseEvent`）」与「协议适配层（Adapter）」，内置支持 OpenAI Responses API、OpenAI Chat Completions 兼容接口（Ollama/vLLM）及自建领域模型接口。支持在运行期按配置或命令热切换后端模型，换引擎不换车身。

### 逻辑描述

```mermaid
flowchart LR
    Core["run_turn (只认 Prompt & ResponseEvent)"] --> Client["ModelClient"]
    Client --> Dispatch{"wire_api 协议类型"}
    Dispatch -- responses --> RespAdapter["Responses API 适配器 (/v1/responses)"]
    Dispatch -- chat --> ChatAdapter["Chat Completions 适配器 (/v1/chat/completions)"]
    Dispatch -- custom --> CustomAdapter["自定义/私有模型适配器"]
    RespAdapter & ChatAdapter & CustomAdapter --> Norm["统一输出 ResponseEvent 流"]
```

- **能力协商**：每个提供方声明自身能力矩阵（是否支持流式、是否支持并行 ToolCall、是否支持 `output_schema`、上下文窗口大小），适配器按能力自动降级处理。
- **热切换**：在交互会话中支持 `/model <provider>/<model>` 切换当前模型，即时重建 `ModelClient` 而保留当前会话历史。
- **Codex 对照**：对应 `codex-rs/codex-api/src/endpoint/` 与 `codex-rs/model-provider-info/`。

---

## 4.6 多子命令 CLI、非交互 Exec 与 JSONL 事件流

### 需求描述

将当前手写参数解析的单入口 CLI 升级为多子命令结构（如交互模式、`exec` 非交互批处理模式、`resume`、`serve`、`tools`），并支持 `exec --json` 以纯 JSONL 事件流输出运行轨迹。便于在 CI 流水线、自动化脚本与其他程序中进行无头调用和机器解析。

### 逻辑描述

```mermaid
flowchart TD
    Main["mini_agent main() -> dispatch_cli"] --> Sub{"匹配子命令"}
    Sub -- 默认 / chat --> Interactive["交互式会话模式"]
    Sub -- exec --> Headless["非交互批处理模式 (读参数/stdin)"]
    Sub -- resume --> Resume["恢复指定或最近历史会话"]
    Sub -- serve --> Server["启动 app-server JSON-RPC 服务"]
    Sub -- tools --> ToolsCmd["列出/检查已加载插件与 MCP 工具"]
    Headless --> OutFmt{"--json 开关?"}
    OutFmt -- 是 --> Jsonl["stdout 逐行输出 JSONL Event"]
    OutFmt -- 否 --> Plain["stdout 输出最终文本答案"]
```

- **无头批处理**：`exec` 模式禁用交互式审批弹窗（按配置自动放行或直接拒绝），执行完单次任务即以规范退出码（0 成功 / 非 0 对应错误类）退出。
- **结构化消费**：开启 `--json` 后，所有 `EventMsg` 按行序列化为 JSONL 输出到 `stdout`，上游脚本可用 `jq` 或程序流式消费进度与结果。
- **Codex 对照**：对应 `codex-rs/cli/src/main.rs`（`dispatch_cli`）、`codex-rs/exec/src/event_processor_with_jsonl_output.rs` 与 `codex-rs/arg0`。
