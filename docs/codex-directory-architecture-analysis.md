# OpenAI Codex 仓库目录架构深度分析报告

> **分析范围**：`/home/guojifang/Documents/experiment/github-agent/codex` 全量源码与工程目录（已按要求排除本地学习目录 `my_learning/` 与 `AA-for-study/`，并剔除 `.git/`、`target/`、`node_modules/` 等构建缓存）
> **仓库基线版本**：`codex-rs` Workspace `v0.173.0`（Rust Edition `2024`，`Apache-2.0` 许可）
> **生成时间**：2026-12-23

---

## 一、执行摘要（Executive Summary）

当前 **Codex** 仓库是一个**以 Rust 为绝对核心、多语言分发包装（Node.js / TypeScript / Python）、Cargo + Bazel 双构建体系驱动**的大型智能体单体仓库（Monorepo）：

1. **规模体量高度集中在 `codex-rs/`**：除构建产物与个人学习目录外，全仓约 **1.05 万个源码与工程文件**、约 **256.6 万行文本/代码**；其中 `codex-rs/` 占据 **9,953 个文件（6,186 个 `.rs` 文件，2,472,240 行 Rust 代码）**，占比超过 **96%**。
2. **高内聚、细粒度的 Workspace 拆分**：`codex-rs/Cargo.toml` 共注册了 **173 个 Workspace 成员 crate**（含 **22 个带可执行入口的二进制 crate** 与 **151 个纯库 crate**），其中仅 `core`（55.0 万行）、`tui`（54.1 万行）、`app-server`（22.5 万行）三大核心包就占了 Rust 代码总量的 **53.3%**。
3. **清晰的四层运行时与分发闭环**：
   - **跨语言薄壳分发层**：`codex-cli/`（npm `@openai/codex` 启动器）与 `sdk/`（Python `openai-codex` / TypeScript `@openai/codex-sdk`）均不重复实现 Agent 逻辑，而是通过子进程或嵌入式运行时驱动原生 Rust 二进制。
   - **单二进制多态入口层**：`codex-rs/cli` 配合 `codex-rs/arg0` 将交互式终端（`tui`）、非交互批处理（`exec`）、JSON-RPC 服务（`app-server`）、执行服务（`exec-server`）及沙箱辅助程序打包进单一 `codex` 可执行文件。
   - **智能体大脑与扩展层**：`codex-rs/core` 承载回合循环（`session/turn.rs`）、模型流式通信（`client.rs`）、上下文压缩与工具路由，并通过 `codex-rs/ext/*`（18 个扩展 crate）与 `code-mode*`（V8 脚本编排）解耦垂直业务特性。
   - **跨平台执行与沙箱隔离层**：通过 `exec-server`（支持本地/远端 Noise 加密中继与 AWS SigV4）以及 Linux Bubblewrap/Landlock、macOS Seatbelt、Windows Restricted Token/Service 实现命令执行与安全边界隔离。

---

## 二、仓库顶层目录全景与量化统计

### 2.1 顶层目录树

```text
codex/
├── codex-rs/           # 【绝对核心】Rust Workspace（173 个成员 crate，247 万行 Rust 代码）
├── codex-cli/          # npm 命令行分发包（@openai/codex），按平台拉取并拉起原生 codex 二进制
├── sdk/                # 官方多语言 SDK
│   ├── python/         #   PyPI 包 openai-codex（管理 Thread/Turn、流式事件、登录）
│   ├── python-runtime/ #   PyPI 平台二进制轮子包 openai-codex-cli-bin（wheel-only）
│   └── typescript/     #   npm 包 @openai/codex-sdk（通过 stdin/stdout JSONL 封装 CLI）
├── bazel/              # Bazel Bzlmod 自定义规则、交叉编译平台、工具链与构建元数据
├── third_party/        # 原生 C/C++ 与跨平台运行时构建定义（v8, openssl, sqlite, voice, wezterm, wine 等）
├── patches/            # 针对 Bazel 规则与底层 C/Rust 依赖（ring, protobuf, bzip2 等）的跨平台补丁
├── scripts/            # 打包发布（Dotslash/npm/Winget）、安装脚本（install.sh/ps1）与 MCP 合规测试套件
├── tools/              # 仓库级工程质量工具（buildifier、argument-comment-lint）
├── docs/               # 开源治理文档（CLA、contributing、install）及官方文档站点跳转索引
├── .github/            # CI/CD 工作流（Bazel RBE、安全审计、SDK 发布、Issue 自动化）与 Dotslash 配置
├── .cargo/             # 顶层 Cargo 辅助配置
├── .vscode/            # 编辑器推荐工作区配置
├── MODULE.bazel / BUILD.bazel / defs.bzl / rbe.bzl / .bazelrc  # Bazel 根构建与远程执行（RBE）配置
├── package.json / pnpm-workspace.yaml                          # Node/TS Monorepo 工作区定义
├── flake.nix / flake.lock                                      # Nix 可复现开发环境定义
└── justfile                                                    # 开发者日常快捷命令集合
```

### 2.2 顶层目录体量分布

| 顶层目录 | 文件总数 | 代码/配置/文档行数 | 核心语言 / 技术栈 | 架构定位 |
| :--- | ---: | ---: | :--- | :--- |
| `codex-rs/` | 9,953 | 2,473,205 | Rust (Edition 2024) | 核心引擎、TUI、App-Server、沙箱、工具与协议全集 |
| `sdk/` | 125 | 34,573 | Python / TypeScript | 面向外部应用嵌入的官方 Python & TS SDK |
| `scripts/` | 58 | 21,266 | Python / Shell / PowerShell | 跨平台发布打包、安装器与 MCP 协议一致性测试 |
| `.github/` | 129 | 19,810 | YAML / JS / JSON | GitHub Actions CI/CD、发布流水线与仓库自动化 |
| `third_party/` | 94 | 11,280 | Starlark (Bazel) / C | V8、SQLite、OpenSSL、Opus 语音、Wine 测试环境封装 |
| `bazel/` | 28 | 2,223 | Starlark (Bazel) | 跨平台交叉编译约束（musl / MSVC / gnullvm / darwin） |
| `tools/` | 31 | 1,815 | Rust / Shell | 参数注释静态检查器（`argument-comment-lint`）与格式化 |
| `codex-cli/` | 9 | 1,119 | JavaScript (ESM) | `@openai/codex` npm 全局入口包装器 |
| `docs/` | 15 | 206 | Markdown | 贡献指南、本地构建说明、CLA 与文档外链 |
| `patches/` | 33 | 34 (+ `.patch`) | Unified Diff / Bazel | Windows ARM64/MSVC、交叉编译与规则库补丁集 |

---

## 三、宏观系统架构与跨目录协作关系

```mermaid
flowchart TB
    subgraph Dist["1. 跨语言接入与分发层 (sdk/ & codex-cli/)"]
        NPM["codex-cli<br/>(@openai/codex)"]
        TSSDK["sdk/typescript<br/>(@openai/codex-sdk)"]
        PYSDK["sdk/python + python-runtime<br/>(openai-codex)"]
        IDE["IDE 插件 / 桌面 App 客户端"]
    end

    subgraph Entry["2. 单二进制多态入口与前端层 (codex-rs)"]
        CLI["cli + arg0<br/>多态二进制总入口"]
        TUI["tui<br/>交互式终端界面 (54.1万行)"]
        EXEC["exec<br/>非交互批处理 / JSONL 模式"]
    end

    subgraph Control["3. 服务与控制面层 (codex-rs/app-server*)"]
        APPSRV["app-server + app-server-daemon<br/>JSON-RPC 会话/审批/搜索服务 (22.5万行)"]
        APPPROTO["app-server-protocol + transport"]
    end

    subgraph Brain["4. 智能体内核与扩展层 (codex-rs/core & ext/*)"]
        CORE["core<br/>Turn 循环 / 模型流 / 压缩 / 工具编排 (55.0万行)"]
        EXT["ext/extension-api + 17 个 ext/* 扩展<br/>Skills / Guardian / Memories / Goal / Queue"]
        CODEMODE["code-mode* + third_party/v8<br/>V8 嵌入式代码工具编排"]
    end

    subgraph Contract["5. 横贯契约与状态基座 (codex-rs)"]
        PROTO["protocol (82 crate 依赖) + tools<br/>SQ/EQ 消息信封与 ToolSpec/ToolCall/ToolOutput"]
        STATE["config + state (SQLite) + thread-store + rollout + history"]
        MODEL["codex-api + http/ws-client + login + codex-mcp + rmcp-client"]
    end

    subgraph Exec["6. 执行引擎与跨平台沙箱层 (codex-rs)"]
        EXECSRV["exec-server + exec-server-protocol<br/>本地 PTY / 远端 Noise 中继 / AWS SigV4 (7.5万行)"]
        SANDBOX["sandboxing + linux-sandbox(bwrap) + windows-sandbox* + mxc-sandbox + network-proxy"]
        FS["apply-patch + execpolicy + file-system + git-utils + worktree"]
    end

    NPM --> CLI
    TSSDK -->|stdin/stdout JSONL| CLI
    PYSDK -->|绑定 wheel 二进制| CLI
    IDE -->|JSON-RPC / WS / Stdio| APPSRV

    CLI --> TUI
    CLI --> EXEC
    CLI --> APPSRV
    CLI --> EXECSRV

    TUI --> APPSRV
    TUI --> CORE
    EXEC --> CORE
    APPSRV --> APPPROTO
    APPSRV --> CORE

    CORE --> EXT
    CORE --> CODEMODE
    CORE --> PROTO
    CORE --> STATE
    CORE --> MODEL
    CORE --> EXECSRV
    CORE --> SANDBOX
    CORE --> FS
    EXECSRV --> SANDBOX
```

---

## 四、`codex-rs/` 核心工作区八大领域分层详解

`codex-rs/Cargo.toml` 中的 **173 个成员 crate** 并非扁平堆砌，而是围绕**职责隔离、编译增量速度与类型契约下沉**划分为 8 个清晰的架构层次：

### 4.1 第 1 层：分发入口与终端前端层（Entrypoints & Frontends）
负责命令行解析、单二进制多角色切换（`arg0` 技巧）以及终端渲染交互。
- **核心 crate**：
  - `cli`（46,118 行，依赖内部 51 个 crate，被依赖数为 `0`）：纯粹的顶层总装配入口，将子命令分发至 `tui`、`exec`、`app-server`、`exec-server`、`login`、`mcp` 等。
  - `arg0`：多调用二进制（Multi-call binary）分发器。同一份二进制通过 `argv[0]`（如 `codex-linux-sandbox`）或特殊首参（`--codex-run-as-sandbox-launcher`、`--codex-run-as-apply-patch`）在内部切换为沙箱发射器或虚拟 `apply_patch` 工具，避免分发多个零散可执行文件。
  - `tui`（541,340 行，1,304 个 `.rs` 文件）：全仓第二大 crate，基于 Ratatui 构建的高交互终端界面（支持流式 Markdown/Diff/Mermaid 渲染、斜杠命令、多面板审批与工作树切换）。
  - `exec`：无头（Headless）非交互执行器，供 CI 脚本及 TypeScript/Python SDK 通过管道消费结构化事件流。
  - **终端辅助**：`ansi-escape`、`mermaid`、`terminal-detection`。

### 4.2 第 2 层：应用服务与控制面层（App-Server Control Plane）
将 Codex 的会话生命周期暴露为标准化 JSON-RPC 服务，支撑桌面端 App、IDE 插件及守护进程模式。
- **核心 crate**：
  - `app-server`（225,304 行，依赖内部 68 个 crate）：全仓第三大 crate，管理 Thread 启停/恢复/分叉、流式搜索（`thread/search/stream`）、已读回执（`readState`）、人工命令审批检查点、MCP App UI 资源转发及网络策略热加载。
  - `app-server-protocol`（38,945 行）：定义外部客户端与 `app-server` 交互的 JSON-RPC 请求/通知 Schema，并支持生成 TypeScript 类型定义与 JSON Schema。
  - **传输与客户端配套**：`app-server-transport`、`app-server-daemon`（后台常驻守护）、`app-server-client`、`app-server-remote-client`、`app-server-test-client`、`app-server-protocol-noop-macros`。

### 4.3 第 3 层：智能体内核、内部扩展与代码模式层（Agent Core, `ext/*` & Code-Mode）
这是 Codex 的“大脑”，负责多轮推理闭环与能力编排。
- **核心引擎**：
  - `core`（549,741 行，1,005 个 `.rs` 文件，依赖内部 73 个 crate）：全仓第一大 crate（内部子目录拆解见第五节）。
  - `core-api`、`prompts`、`context-fragments`、`hooks`（生命周期钩子与 Schema 生成）、`guardian-context`（安全审查上下文裁剪与证据预算管理）。
- **`ext/*` 内部扩展体系（共 18 个 crate）**：
  - `ext/extension-api`（被 21 个 crate 依赖）：定义内核扩展契约（`contributors` 上下文注入、`turn_admission` 准入控制、`tool_policy` 工具策略、`session_isolation`、`model_request` 拦截），使新特性无需继续膨胀 `core`。
  - **17 个特性扩展 crate**：`ext/skills`（31.6K 行，技能发现与提示词注入）、`ext/guardian-v2`（20.5K 行）与 `ext/guardian-v3` / `ext/guardian-reviewer`（自动安全审查）、`ext/memories`、`ext/mcp`、`ext/connectors`、`ext/web-search`、`ext/image-generation`、`ext/agent`、`ext/agent-message-board`、`ext/goal`、`ext/queue`、`ext/history-notes`、`ext/git-attribution`、`ext/multi-env-copy-file`、`ext/items`。
- **Code-Mode（V8 脚本化工具编排）**：
  - `code-mode`、`code-mode-host`（独立宿主进程二进制）、`code-mode-protocol`、`code-mode-runtime`、`v8-poc`：允许模型通过受控的嵌入式 V8 运行时批量编排嵌套工具调用。
- **多智能体与消息板（Multi-Agent Swarm / Board）**：
  - `agent-roles`、`agent-graph-store`、`agent-message-board-client`、`agent-message-board-host`、`message-board`、`message-board-mcp`。

### 4.4 第 4 层：协议契约与工具模型层（Protocol Contracts & Tool Abstractions）
刻意保持**极少外部依赖、零运行态业务逻辑**的纯契约层，打通前后端与工具边界。
- `protocol`（35,071 行，**被 82 个内部 crate 依赖，全仓被依赖度第 1**）：定义 SQ/EQ（Submission Queue `Op` / Event Queue `Event` & `EventMsg`）异步通信信封、模型历史条目 `ResponseItem`、配置枚举与审批载荷。
- `tools`（包名 `codex-tools`，8,492 行，被 15 个 crate 依赖）：从 `core` 剥离出的宿主侧工具公共模型，包含 `ToolSpec`、`ConfiguredToolSpec`、`ToolCall`、`ToolOutput`、`ToolExecutor`、工具暴露面 `ToolExposures`（`DIRECT` / `DEFERRED` / `CODE_MODE`）及 Schema 净化适配。
- `user-input`、`direct-tool-timing`。

### 4.5 第 5 层：执行服务、跨平台沙箱与安全策略层（Execution, Sandboxing & Policy）
Codex 的“双手与护栏”，支持本地受限执行与跨网络远端环境执行。
- **执行服务（Harness ↔ Environment 解耦关键点）**：
  - `exec-server`（74,893 行，全仓第四大 crate）、`exec-server-protocol`、`exec-server-cli`：提供进程（PTY）与文件系统的 JSON-RPC 执行后端。支持三种传输形态：① 本地 WebSocket/Stdio；② AWS SigV4 直连 WebSocket；③ 基于 Noise 协议加密与 Protobuf 分片重传（`RelayMessageFrame`）的远端云环境中继。
- **多平台沙箱与网络管控**：
  - `sandboxing`（跨平台沙箱策略解析）、`linux-sandbox` + `bwrap`（Linux Landlock 与内置/系统 Bubblewrap 命名空间隔离）、`windows-sandbox-rs` + `windows-sandbox-service`（Windows 受限令牌与提权沙箱服务）、`mxc-sandbox`、`process-hardening`（进程自保护，防 core dump/ptrace 泄密）。
  - `network-proxy`（36,461 行，受管出站网络代理，配合沙箱网络命名空间执行域名/策略白名单控制）、`tcp-tunnel`、`uds`（Unix Domain Socket）。
- **命令审批策略与工作区操作**：
  - `execpolicy` + `execpolicy-rules`（命令前缀规则匹配与放行/询问/拒绝判定）、`shell-command`、`apply-patch`（补丁解析与应用引擎）、`file-system`、`file-search`（高速模糊文件检索）、`file-watcher`、`git-utils`、`worktree`。

### 4.6 第 6 层：模型接入、认证、云端与外部生态层（Models, Auth, Cloud, Plugins & MCP）
消化不同模型后端、认证体系、MCP 服务器与插件生态的协议差异。
- **模型 API 与底层传输**：
  - `codex-api`（21,384 行，定义 `ResponsesApiRequest` 与流式 `ResponseEvent`）、`codex-client`、`http-client`（被 47 个 crate 依赖）、`http-headers-helper`、`websocket-client`、`websocket-auth`、`responses-api-proxy`（含 npm 包装包）、`codex-backend-openapi-models`、`backend-client`。
  - **多模型提供商支持**：`model-provider`、`model-provider-info`、`models-manager`（模型目录与 ETag 热刷新）、`ollama`、`lmstudio`。
- **身份认证与密钥安全**：
  - `login`（27,842 行，ChatGPT OAuth / Device Code / API Key 登录，被 28 个 crate 依赖）、`aws-auth`、`agent-identity`、`runtime-agent-instance`（运行时动态签名断言）、`workload-identity`、`keyring-store`、`secrets`、`user-verification`（原生生物识别/Touch ID 校验）。
- **云端协同、插件、MCP 与实时语音**：
  - **云端**：`cloud-client`、`cloud-config`、`cloud-tasks`、`cloud-tasks-client`、`cloud-tasks-mock-client`。
  - **MCP & 插件 & 技能**：`codex-mcp`（33,981 行）、`rmcp-client`（44,982 行，MCP 客户端实现）、`core-plugins`（53,224 行，全仓第五大 crate）、`core-plugin-common`、`plugin`、`plugin-host`、`connectors`、`skills`、`collaboration-mode-templates`、`external-agent-migration`。
  - **实时语音**：`realtime-webrtc`、`voice-host`。

### 4.7 第 7 层：配置、会话持久化与记忆存储层（Config, State & Persistence）
- **配置管理**：`config`（35,854 行，多层 `config.toml` / `requirements.toml` 叠加合并，被 28 个 crate 依赖）、`config-schema`（导出配置 JSON Schema）、`codex-home`、`features`（特性开关集中注册表，被 26 个 crate 依赖）、`install-context`。
- **持久化、历史与长期记忆**：`thread-store`（42,366 行，本地会话线程索引、分页检索与生命周期存储）、`state`（30,806 行，本地 SQLite 状态数据库）、`rollout`（20,056 行，会话轨迹 JSONL 落盘与恢复）、`history`、`thread-context-ids`、`attachment-store`、`memories/read` 与 `memories/write`（跨会话长期记忆读写）。
- **目录内保留的非 Workspace 历史/辅助子目录**：`chatgpt/`、`message-history/`、`vendor/`（内置 `bubblewrap` 源码）、`docs/`、`scripts/`。

### 4.8 第 8 层：可观测性、基础工具库 `utils/*` 与测试支撑层（Observability & Foundation）
- **遥测与追踪**：`otel`（OpenTelemetry 指标与 Span，被 25 个 crate 依赖）、`otel-trace-websocket`、`analytics`（19,632 行，结构化事件上报）、`rollout-trace`、`diagnostics`、`feedback`、`response-debug-context`、`build-info`。
- **`utils/*` 原子工具库簇（共 30 个微型 crate）**：每个 crate 只解决单一横切问题，最大化并行编译效率：
  - 路径与 URI：`utils/absolute-path`（**被 56 个 crate 依赖，全仓第 2**）、`utils/path-uri`（被 35 个 crate 依赖）、`utils/path-utils`、`utils/home-dir`。
  - 流与输出处理：`utils/stream-parser`（流式计划标签与引用剥离）、`utils/output-truncation`、`utils/head-tail-buffer`、`utils/string`、`utils/fuzzy-match`、`utils/template`、`utils/json-to-toml`。
  - 进程与终端：`utils/pty`、`utils/process`、`utils/cli`、`utils/cargo-bin`、`utils/readiness`、`utils/sleep-inhibitor`、`utils/elapsed`、`utils/critical-path`。
  - 安全、多媒体与杂项：`utils/redacted-string`、`utils/rustls-provider`、`utils/approval-presets`、`utils/sandbox-summary`、`utils/image`、`utils/audio`、`utils/cache`、`utils/git-discovery`、`utils/model-facing-id`、`utils/oss`、`utils/plugins`。
- **宏与测试基建**：`codex-experimental-api-macros`、`async-utils`、`test-binary-support`、`thread-manager-sample` 以及多个 `*/tests/support` 支撑包。

---

## 五、`codex-rs/core/src/` 内核目录微架构拆解

作为占据 55 万行代码的系统心脏，`codex-rs/core/src/` 内部采用**“24 个领域子目录 + 顶层模块文件 + 同级 `*_tests.rs` 测试分离”**的组织范式：

| 子模块 / 文件簇 | 核心职责 |
| :--- | :--- |
| `session/` | **回合控制中心**：包含 `turn.rs`（`run_turn` 主循环、流式采样与并行工具收集）、`session.rs`、`turn_context.rs`、`step_context.rs`、`async_compaction.rs`、`daemon_recovery.rs`、`sampling_interrupt.rs` 等 |
| `client.rs` & `client/` & `client_common.rs` | **模型通信客户端**：封装 `Prompt` 构建、HTTP SSE 与 WebSocket 双通道采样、流错误退避重试及运行时认证签名 |
| `tools/` | **工具编排与处理器**：包含 `registry.rs`（`ToolRegistry`）、`router.rs`（`ToolRouter`）、`spec_plan.rs`（工具集装配）、`parallel.rs`（并发调用运行时）、`approvals.rs`、`sandboxing.rs` 以及 `handlers/`（各内置工具的 `*_spec.rs` + `*.rs` 成对实现） |
| `unified_exec/` | **统一命令执行引擎**：管理一次性命令（`oneshot.rs`）与交互式持久终端会话（`command_sessions.rs`、`process_manager.rs`、`async_watcher.rs`） |
| `compact*.rs` 文件簇 | **多策略上下文压缩**：涵盖本地摘要压缩（`compact.rs`）、远端 V2 后台/前台压缩（`compact_remote_v2*.rs`）与 Token 预算重置（`compact_token_budget.rs`） |
| `context/` & `context_manager/` | **上下文组装**：管理会话历史快照、系统/环境提示词片段、AGENTS.md 指令合并及多模态图片/音频附件确认状态 |
| `thread_manager/` & `codex_thread.rs` | **多线程会话生命周期**：管理根会话线程与子智能体（Sub-agent / Review / Guardian）线程的创建、委托与通信 |
| `agent/` & `agent_communication.rs` | **多智能体协同**：子 Agent 派生、角色委派与跨线程邮箱（Mailbox）抢占投递 |
| `environment_selection/` | **执行环境路由**：在本地工作区与一个或多个远端 `exec-server` 环境之间选择并维护快照 |
| `exec_policy/` & `sandboxing/` & `windows_sandbox*.rs` | **内核侧安全护栏桥接**：将配置层与审批策略转化为具体平台的沙箱执行参数 |
| `guardian/` | **内建安全审查器**：对高风险动作或外部不可信上下文触发隔离的 Guardian 模型审查与熔断 |
| `hook_runtime/` | **钩子运行时**：在 SessionStart、UserPrompt、Sampling、Stop、AfterAgent 等阶段执行同步/异步用户钩子 |
| `mcp_tool_call/` & `plugins/` & `apps/` & `connectors.rs` | **外部能力集成**：将 MCP 工具、插件市场与连接器（Connectors/Apps）动态注入当前 Turn |
| `realtime_conversation/` & `realtime_history/` | **实时多模态会话**：对接 WebRTC 实时语音对话与文本 Turn 之间的无缝交接（Handoff） |
| `rollout_budget/` & `turn_timing/` & `state/` & `tasks/` | **预算、计时与后台任务**：控制单轮步数/Token 预算、阶段耗时剖析与异步后台任务托管 |

---

## 六、依赖拓扑特征与关键工程基础设施

### 6.1 “哑铃型（Hub-and-Spoke）”内部依赖拓扑

对 `codex-rs` 全部 173 个 crate 的 `Cargo.toml` 依赖图进行静态统计，呈现出鲜明的**底层高扇入（Fan-in）、顶层高扇出（Fan-out）**结构：

| 维度 | Top 代表 Crate | 内部依赖指标 | 架构含义 |
| :--- | :--- | :--- | :--- |
| **底层基座中心**<br>（高被依赖 / 低依赖） | `protocol`<br>`utils/absolute-path`<br>`http-client`<br>`utils/path-uri`<br>`config` / `login` | 被 **82** 个 crate 依赖（仅依赖 11 个）<br>被 **56** 个 crate 依赖<br>被 **47** 个 crate 依赖<br>被 **35** 个 crate 依赖<br>各被 **28** 个 crate 依赖 | 类型契约、安全路径表示、HTTP 栈、配置与认证是全仓最稳定的公共底座；修改 `protocol` 会触发最大范围重编译，因此刻意禁止放入业务逻辑。 |
| **高层编排聚合器**<br>（高对外依赖 / 低被依赖） | `core`<br>`app-server`<br>`tui`<br>`cli` | 依赖 **73** 个内部 crate（被 26 个依赖）<br>依赖 **68** 个内部 crate（被 3 个依赖）<br>依赖 **54** 个内部 crate（被 2 个依赖）<br>依赖 **51** 个内部 crate（被 **0** 个依赖） | 越靠近用户交互与顶层分发，越表现为“组装器”；`cli` 被依赖数为 0，保证了依赖树严格单向无环。 |

### 6.2 多语言 SDK 与 CLI 分发架构（`codex-cli/` & `sdk/`）

仓库在原生 Rust 之上设计了极薄的多语言包装层，避免在 JS/Python 中维护第二套 Agent 状态机：

1. **`codex-cli/`（npm `@openai/codex`）**：
   - `bin/codex.js` 根据当前 OS 与 CPU 架构（`linux-musl` / `apple-darwin` / `pc-windows-msvc` 的 `x64` 与 `arm64` 共 6 个目标三元组），动态解析对应的可选平台 npm 包（如 `@openai/codex-linux-x64`）中的 `vendor/<triple>/bin/codex` 原生二进制并拉起子进程，透传信号与退出码。
2. **`sdk/typescript/`（npm `@openai/codex-sdk`）**：
   - 在 Node.js 18+ 中启动 `codex` CLI 子进程，通过 `stdin/stdout` 交换 JSONL 事件流，向上提供 `startThread()`、`resumeThread()`、`thread.run()`、`thread.runStreamed()` 以及基于 JSON Schema / Zod 的结构化输出能力。
3. **`sdk/python/` 与 `sdk/python-runtime/`**：
   - 采用**“逻辑包 + 二进制轮子包分离”**设计：`sdk/python-runtime`（`openai-codex-cli-bin`）仅在发布阶段打包平台特定 wheel，不在 Git 仓库中签入大体积二进制；`sdk/python`（`openai-codex`）依赖该运行时包并提供 Pythonic 的上下文管理器 API。

### 6.3 双构建系统与跨平台测试工程（`bazel/`、`third_party/`、`patches/`、`scripts/`）

- **Cargo + Bazel 双轨并行**：
  - 本地常规 Rust 开发可直接用 `cargo` / `justfile` 快速迭代。
  - 大规模 CI、远程构建执行（`rbe.bzl`）、C/C++ 混合静态链接（`third_party/v8`、`openssl`、`sqlite`、`voice`）以及跨平台发布产物构建由 **Bazel Bzlmod**（`MODULE.bazel` + `defs.bzl`）统一接管。
  - `third_party/wine` 配合 `bazel test //codex-rs/core:core-all-wine-exec-test` 支持**在 x86_64 Linux 机器上直接针对 Windows `exec-server` 运行完整集成测试**，极大降低了跨平台沙箱与进程管理的验证成本。
- **工程防线（`tools/` & `scripts/` & `.github/`）**：
  - `tools/argument-comment-lint`：强制检查 Rust 调用点处的布尔/裸字面量参数注释（如 `/*before_user_prompt*/ true`），提升百万行代码的可读性。
  - `scripts/mcp_conformance`：专门针对 MCP 协议官方规范与回归基线的自动化合规测试套件。
  - `scripts/codex_package`：统一封装原生归档、Dotslash 按需可执行清单、符号剥离、内置 `rg`（ripgrep）与 `bwrap` 资源打包。

---

## 七、架构演进特征与二次开发启示

1. **正在进行中的“去 `core` 巨石化”演进**：
   - `codex-core` 目前仍有约 55 万行代码，但仓库已经展现出两条非常清晰的解耦路线：
     - **向下抽离纯模型与适配器**：如 `codex-tools`（逐步剥离 `core/src/tools/spec.rs` 中的宿主工具模型与转换逻辑）、`codex-history`、`codex-rollout`、`codex-thread-store`。
     - **横向插件化垂直特性**：通过 `ext/extension-api` 将 Skills、Guardian 审查、Memories、WebSearch、ImageGeneration 等拆成独立的 `ext/*` crate。
2. **代码与测试同级分文件规范（`foo.rs` + `foo_tests.rs`）**：
   - 在 `core`、`tools` 等模块中，普遍采用在 `foo.rs` 末尾通过 `#[cfg(test)] #[path = "foo_tests.rs"] mod tests;` 挂载同目录测试文件的约定。这样既能让单元测试访问私有项，又避免单文件膨胀到上万行。
3. **二次开发 / 定制改造定位速查**：
   - **新增内置工具**：声明与适配器看 `codex-rs/tools/src/` 与 `codex-rs/core/src/tools/handlers/*_spec.rs`，执行逻辑与注册看 `core/src/tools/handlers/*.rs` 与 `core/src/tools/spec_plan.rs`。
   - **新增可选业务扩展（拦截输入/注入上下文/限制工具）**：优先实现 `codex-rs/ext/extension-api` 定义的 Trait，并在 `codex-rs/ext/` 下新增独立扩展 crate。
   - **对接私有模型网关或新推理协议**：关注 `codex-rs/codex-api`、`codex-rs/model-provider*` 与 `codex-rs/core/src/client.rs`，保持向 `turn.rs` 输出标准 `ResponseEvent` 即可复用完整 Agent Loop。
   - **定制远程沙箱或云容器执行环境**：只需实现或对接 `codex-rs/exec-server-protocol`（约定的 JSON-RPC 进程与文件系统接口），无需改动上层 `core` 推理逻辑。
