# 阶段 5（P4）：扩展生态、交互界面与多智能体

> **阶段目标**：从“单 Agent + 本地简单脚本插件”进化为具备规范插件清单、MCP 外部工具生态、Skills 技能包、Hooks 生命周期钩子、交互式 TUI 与多智能体协作的完整智能体平台。
> **对齐范围**：`mini_agent_roadmap.pptx` P4；`mini_agent_codex_alignment_report.md` 阶段 3（C2、G1–G5、H2、I3）。

---

## 5.1 插件清单、依赖版本与扩展贡献者机制

### 需求描述

将 `tools/plugins/` 的纯目录扫描升级为基于声明式清单（`plugin.toml` / `manifest.json`）的插件管理体系，支持版本号、依赖声明、权限要求与来源安装。同时在内核引入 `ToolContributor` 扩展点，使内置工具、本地插件、MCP 与第三方扩展通过统一装配管线进入 `ToolRouter`。

### 逻辑描述

```mermaid
flowchart LR
    Local["本地插件目录 (plugin.toml)"] --> Mgr["PluginManager (校验版本/权限/依赖)"]
    Builtin["内置工具模块"] --> Plan["spec_plan 装配管线"]
    Mgr -- "impl ToolContributor" --> Plan
    MCP["MCP 客户端"] -- "impl ToolContributor" --> Plan
    Plan --> Dedupe["命名空间隔离 + 冲突检测"]
    Dedupe --> Router["生成最终 ToolRouter"]
```

- **清单规范**：每个插件目录提供 `plugin.toml` 声明 `name`、`version`、`runtime`（python/binary）、`permissions`（read/write/network）与 `entrypoint`，兼容阶段 0 的 `spec.py` + `handler.py` 约定。
- **统一装配**：所有工具来源均实现 `ToolContributor` 接口，由装配管线统一完成去重、命名空间前缀化与可见性过滤。
- **Codex 对照**：对应 `codex-rs/core-plugins/`（`manager.rs`、`manifest.rs`、`marketplace.rs`）、`ext/extension-api/src/contributors.rs`（`ToolContributor`）与 `core/src/tools/spec_plan.rs`。

---

## 5.2 多变体 ToolSpec 与内置领域工具集

### 需求描述

将 `ToolSpec` 结构体升级为支持多种工具形态的枚举（`Function`、`Namespace`、`ToolSearch`、`WebSearch`、`Freeform`），满足大规模工具按需发现与结构化/自由格式混合调用的需求。同时内置通用高频基础工具集（文件读写、补丁应用 `apply_patch`、图片查看、计划管理与向用户提问），仍保持零业务领域硬编码。

### 逻辑描述

```mermaid
flowchart TD
    Spec["enum ToolSpec"] --> Fn["Function (标准 JSON Schema 函数)"]
    Spec --> Ns["Namespace (按组聚合的工具命名空间)"]
    Spec --> Search["ToolSearch (海量工具按需检索加载)"]
    Spec --> Free["Freeform (如 apply_patch 自由文本补丁)"]
    Fn & Ns & Search & Free --> Handlers["内置基础 Handlers (fs / apply_patch / plan / ask_user)"]
    Handlers --> Router["通过 ToolRouter 接入主循环"]
```

- **按需工具发现**：当接入插件与 MCP 工具总数超过阈值时，自动启用 `ToolSearch` 工具按关键词动态展开子菜单，避免撑爆 Prompt Token 预算。
- **通用工具边界**：新增的内置工具全部属于通用开发/信息处理能力（文件、补丁、规划、人机澄清），任何具体业务领域数据与逻辑依然严格外置在 `data/` 与 `tools/plugins/`。
- **Codex 对照**：对应 `codex-rs/tools/src/tool_spec.rs`（`enum ToolSpec`）与 `core/src/tools/handlers/`（`apply_patch`、`tool_search`、`plan`、`request_user_input` 等）。

---

## 5.3 MCP 客户端与外部工具动态发现

### 需求描述

实现标准 Model Context Protocol（MCP）客户端，支持通过 stdio 或 SSE/Streamable HTTP 连接外部 MCP Server，在启动或运行期自动拉取 `tools/list` 菜单并将 `ToolCall` 代理为 `tools/call`。用户只需在 `config.toml` 中配置服务器地址，即可零代码插拔外部工具生态。

### 逻辑描述

```mermaid
sequenceDiagram
    participant Core as mini_agent Core
    participant MCP as McpClientManager
    participant Srv as 外部 MCP Server (stdio / HTTP)
    Core->>MCP: 启动时读取 config.toml [mcp_servers]
    MCP->>Srv: initialize 握手 + tools/list
    Srv-->>MCP: 返回外部工具 Schema 列表
    MCP-->>Core: 注册为 mcp__<server>__<tool> 进入 ToolRouter
    Core->>MCP: 模型点单 mcp__<server>__<tool>(args)
    MCP->>Srv: tools/call (含超时与审批检查)
    Srv-->>MCP: 返回 ToolResult (文本/结构化内容)
    MCP-->>Core: 转换为 ToolOutput 回填 history
```

- **命名空间防冲突**：来自外部 MCP Server 的工具统一冠以 `mcp__<server_id>__<tool_name>` 前缀，并纳入与本地工具一致的审批策略与超时控制。
- **连接容错**：单个 MCP Server 启动失败或断连时仅降级跳过该服务器并记录告警，不阻塞主 Agent 启动；支持按需重连。
- **Codex 对照**：对应 `codex-rs/rmcp-client/`、`codex-rs/codex-mcp/`、`core/src/mcp.rs` 与 `handlers/mcp.rs`。

---

## 5.4 Skills 技能包加载与动态注入

### 需求描述

引入可复用的 Skills 技能包机制，支持从全局与项目目录扫描 `SKILL.md`（含 YAML frontmatter 名称、触发描述与操作指南及附带脚本）。在每个 Turn 组装请求前根据用户意图匹配或按 `/skill` 显式激活对应技能，将技能指令动态注入系统提示词。

### 逻辑描述

```mermaid
flowchart LR
    Dirs["~/.mini_agent/skills & ./.mini_agent/skills"] --> Scan["SkillsLoader 扫描 SKILL.md 元数据"]
    Scan --> Index["构建轻量技能索引 (name + description)"]
    User["用户输入 / 显式触发"] --> Match{"匹配触发条件?"}
    Match -- 命中 --> Read["读取完整 SKILL.md 正文与附带脚本路径"]
    Read --> Inject["注入 Prompt 的 developer/skill instructions"]
    Match -- 未命中 --> Base["仅保留基础索引或默认指令"]
    Inject & Base --> Build["build_prompt 组装请求"]
```

- **渐进披露**：默认只在系统提示中提供极简的技能名称与一句话摘要；仅当任务命中或模型主动请求时才加载完整 `SKILL.md` 正文，节省上下文窗口。
- **目录热监听**：支持检测本地 `skills/` 目录变更并刷新技能索引，无需重启长驻服务。
- **Codex 对照**：对应 `codex-rs/skills/`、`core/src/plugins/injection.rs` 与 `app-server/src/skills_watcher.rs`。

---

## 5.5 生命周期 Hooks 运行时

### 需求描述

在会话与 Turn 的关键节点（`SessionStart`、`PreToolUse`、`PostToolUse`、`TurnComplete`、`OnError`）植入可配置的 Hooks 运行时。允许用户通过配置文件挂载外部脚本或命令钩子，实现自定义审计日志、参数改写、合规拦截与外部通知，而无需修改核心源码。

### 逻辑描述

```mermaid
flowchart TD
    Point["核心执行到达 Hook 节点 (如 PreToolUse)"] --> Match["HookRuntime 匹配 config.toml 规则"]
    Match -- 无匹配 --> Pass["继续正常执行"]
    Match -- 匹配 --> Run["以 JSON 上下文调用外部 Hook 命令 (带超时)"]
    Run --> Decision{"解析 Hook 返回结果"}
    Decision -- allow --> Pass
    Decision -- deny --> Block["拦截当前动作并注入拒绝原因"]
    Decision -- modify --> Rewrite["用修改后的参数/内容继续执行"]
    Run -- 超时/崩溃 --> Policy["按 fail_open / fail_closed 策略处理"]
```

- **安全边界**：Hook 脚本通过 stdin 接收标准 JSON 负载、通过 stdout 返回结构化决策 JSON，执行受独立超时约束，防止慢钩子卡死主循环。
- **典型场景**：支持在 `PreToolUse` 拦截敏感目录读取，在 `PostToolUse` 自动触发代码格式化或安全扫描，在 `TurnComplete` 发送桌面/Webhook 通知。
- **Codex 对照**：对应 `codex-rs/hooks/` 与 `core/src/hook_runtime.rs`。

---

## 5.6 多智能体编排与子智能体生命周期

### 需求描述

提供 `spawn_subagent`、`send_message` 与 `wait_subagent` 等编排能力，允许主 Agent 将复杂任务拆分为多个独立子任务派发给专职子智能体（如只读调研者、并行执行者）并发处理。每个子智能体拥有隔离的上下文历史、受控的工具权限与独立生命周期管理，完成后将精炼结论汇总回主 Agent。

### 逻辑描述

```mermaid
sequenceDiagram
    participant Main as 主 Agent (Coordinator)
    participant Orch as SubagentManager
    participant Sub1 as 子智能体 A (调研/只读)
    participant Sub2 as 子智能体 B (执行/受限)
    Main->>Orch: 派发并行子任务 (角色 + 权限 + 任务书)
    par 并发执行独立 run_turn
        Orch->>Sub1: 启动隔离 Session (独立 ContextManager)
        Orch->>Sub2: 启动隔离 Session (独立 ContextManager)
    end
    Sub1-->>Orch: 返回结构化结论 + 释放资源
    Sub2-->>Orch: 返回结构化结论 + 释放资源
    Orch-->>Main: 聚合为 ToolOutput 回填主历史
```

- **上下文隔离**：子智能体执行过程中的海量中间检索与试错不污染主 Agent 的上下文窗口，仅把最终摘要结果回传主会话。
- **预算与深度护栏**：限制最大嵌套深度（默认禁止子智能体无限递归派生）与并发数上限，并支持主会话中断时级联终止所有活跃子智能体。
- **Codex 对照**：对应 `codex-rs/core/src/tools/handlers/multi_agents.rs` 与子智能体生命周期管理。

---

## 5.7 交互式 TUI 终端界面

### 需求描述

基于 SQ/EQ 事件流构建富交互终端界面（TUI），提供流式 Markdown 渲染、工具调用折叠卡片、实时审批交互弹窗、历史命令补全与会话状态栏（当前模型、Token 占用率、耗时）。让终端用户获得媲美现代桌面客户端的流畅交互体验。

### 逻辑描述

```mermaid
flowchart LR
    Term["终端键盘/鼠标输入 (crossterm)"] --> App["TuiApp (ratatui 状态机)"]
    App -- "Op (UserTurn / Interrupt / Approval)" --> SQ["Core SQ"]
    EQ["Core EQ"] -- "EventMsg (Delta / ToolStatus / Usage)" --> App
    App --> Layout["分区渲染"]
    Layout --> Chat["对话流区 (流式 Markdown + 折叠工具块)"]
    Layout --> Modal["交互弹窗 (审批确认 / 会话选择)"]
    Layout --> Bar["底部输入框 + 状态栏 (模型/Token/状态)"]
```

- **零核心侵入**：TUI 仅作为标准前端接入阶段 4 建立的 SQ/EQ 协议（或连接 `app-server`），不包含任何模型调用或工具执行逻辑。
- **体验细节**：支持快捷键中断（`Esc`/`Ctrl+C`）、展开/折叠工具原始输出、以及内置 `/compact`、`/model`、`/resume`、`/clear` 斜杠命令补全。
- **Codex 对照**：对应 `codex-rs/tui/`（`app.rs`、`chatwidget.rs`、`streaming/`）。
