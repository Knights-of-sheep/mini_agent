# 阶段 2（P1）：工具体系与安全护栏

> **阶段目标**：将工具层从“简单串行查表”升级为支持路由、并行执行、审批确认、沙箱隔离与受控进程执行的安全能力底座，贯彻“护栏早于能力”原则。
> **对齐范围**：`mini_agent_roadmap.pptx` P1；`mini_agent_codex_alignment_report.md` 阶段 2 工具与执行边界部分（F1–F5、B2）。

---

## 2.1 独立 ToolRouter 路由层与多工具扩展

### 需求描述

在 `ToolRegistry` 之上拆分出独立的 `ToolRouter` 路由层，负责向模型暴露可见工具清单（`model_visible_specs`）并将 `ToolCall` 统一路由到对应执行器。同时保持「插件目录自动发现」与「内核零领域数据」底线，支持按配置启用/禁用工具及扩展多类领域插件。

### 逻辑描述

```mermaid
flowchart LR
    Turn["run_turn"] --> Router["ToolRouter"]
    Router --> Filter["按配置过滤可见 ToolSpec"]
    Filter --> Prompt["注入 Prompt 菜单"]
    Turn -- ToolCall --> Router
    Router --> Dispatch{"按工具类型路由"}
    Dispatch -- 插件工具 --> PluginReg["ToolRegistry (Python 插件)"]
    Dispatch -- 内置系统工具 --> BuiltinReg["BuiltinHandlers (如 shell / fs)"]
    PluginReg & BuiltinReg --> Output["统一返回 ToolOutput"]
```

- **职责分离**：`ToolRegistry` 只管工具注册与底层调用；`ToolRouter` 负责工具可见性筛选、调用前护栏串联（审批/沙箱）与统一结果包装。
- **工具扩展**：在 `tools/plugins/` 下可无侵入新增如知识库检索、文档查询等工具，且可通过 `config.toml` 的 `disabled_tools` 动态屏蔽。
- **Codex 对照**：对应 `codex-rs/core/src/tools/router.rs`（`ToolRouter`）与 `registry.rs`（`ToolRegistry`）。

---

## 2.2 同圈并行工具调用

### 需求描述

将 `run_turn` 中单圈内多个 `ToolCall` 的串行 `for` 循环改造为基于并发调度的 `ToolCallRuntime`。支持只读/无副作用工具并发执行，并在全部完成后按原始 `call_id` 顺序聚合 `ToolOutput` 回填历史，显著降低多工具查询耗时。

### 逻辑描述

```mermaid
flowchart TD
    Calls["模型单圈返回 N 个 ToolCall"] --> Split{"按并发安全标记分类"}
    Split -- supports_parallel=true --> Pool["并发执行器 (多线程 / tokio JoinSet)"]
    Split -- supports_parallel=false --> Serial["互斥串行队列 (如写文件/审批)"]
    Pool --> Join["等待全部完成并按原始顺序重排"]
    Serial --> Join
    Join --> Append["依次回填 history (保持 call_id 对应)"]
```

- **并发控制**：在插件 `spec.py` 或工具元数据中声明 `supports_parallel`（默认 `true` 为只读安全，写操作或需人工审批工具设为 `false` 串行）。
- **结果保序**：无论哪个工具先返回，回填到 `history` 的 `ToolOutput` 列表均严格保持模型发出 `tool_calls` 的原始顺序，避免干扰模型上下文。
- **Codex 对照**：对应 `codex-rs/core/src/tools/parallel.rs`（`ToolCallRuntime`）。

---

## 2.3 工具审批策略与安全校验

### 需求描述

引入 `AskForApproval` 审批策略与 `SafetyCheck` 前置校验器，在执行高风险工具（如写文件、执行 Shell 命令、访问外网）前自动评估风险等级。根据策略配置决定自动放行、拒绝执行或暂停等待用户交互确认，并将拒绝理由作为回执反馈给模型。

### 逻辑描述

```mermaid
flowchart TD
    Call["ToolRouter 收到 ToolCall"] --> Check["SafetyCheck 风险评估 (只读/写盘/执行/网络)"]
    Check --> Policy{"匹配 AskForApproval 策略"}
    Policy -- Never / 低风险 --> Run["直接放行执行"]
    Policy -- OnRequest / 高风险 --> Ask["发起审批请求 (终端提示 Y/N/Always)"]
    Ask -- 允许 --> Run
    Ask -- 拒绝 --> Deny["生成 ToolOutput('用户拒绝执行该操作')"]
    Policy -- Reject --> Deny
    Run --> Out["返回工具执行结果"]
    Deny --> Out
```

- **策略枚举**：支持 `Never`（全自动）、`OnFailure`（沙箱失败时询问）、`OnRequest`（高风险必问，默认）、`Untrusted`（仅白名单只读命令免审批）四档策略。
- **会话记忆**：支持用户选择「本次会话同类操作始终允许」，写入内存审批缓存，减少重复打扰。
- **Codex 对照**：对应 `codex-rs/protocol/src/protocol.rs`（`AskForApproval`）、`core/src/safety.rs`（`SafetyCheck`）与 `tools/approvals.rs`。

---

## 2.4 沙箱执行隔离

### 需求描述

为工具和子进程执行建立 OS 级沙箱边界，限制其文件读写仅限工作区白名单目录并默认禁止或按需控制网络访问。在 Linux 环境下优先使用 namespace / bubblewrap 隔离，同时提供受限路径校验作为跨平台兜底，防止模型误操作破坏宿主机环境。

### 逻辑描述

```mermaid
flowchart LR
    Exec["待执行命令 / 插件子进程"] --> Mode{"SandboxPolicy 模式"}
    Mode -- ReadOnly --> RO["只读挂载工作区 + 禁网"]
    Mode -- WorkspaceWrite --> RW["仅工作区可写 + 其余只读 + 禁网"]
    Mode -- FullAccess --> Direct["直接宿主机执行 (需显式授权)"]
    RO & RW --> Wrapper["SandboxRunner (Linux bwrap / 受限环境变量与 cwd)"]
    Wrapper --> Child["隔离进程执行"]
    Child --> Result{"是否因权限被拒?"}
    Result -- 是 --> Escalate["触发审批升级或返回权限错误"]
    Result -- 否 --> Out["收集 stdout/stderr 返回"]
```

- **三级策略**：定义 `SandboxPolicy`（`ReadOnly`、`WorkspaceWrite`、`DangerFullAccess`），默认使用 `WorkspaceWrite` 并限制写路径在指定 `workspace_root` 与 `data_dir` 内。
- **渐进落地**：先以最小化路径规范化校验 + Linux `bwrap` 命令包装落地，保留与 Codex `sandboxing` crate 一致的接口抽象以便后续扩展。
- **Codex 对照**：对应 `codex-rs/sandboxing/`、`linux-sandbox/` 与 `bwrap/`。

---

## 2.5 统一进程执行与 Exec Policy

### 需求描述

构建统一的进程管理器（`ProcessManager`）与命令规则引擎（`ExecPolicy`），接管内置 Shell 工具与 Python 插件子进程的生命周期管理。提供单命令超时强杀、输出截断防撑爆以及基于命令前缀规则的允许/拦截判定。

### 逻辑描述

```mermaid
flowchart TD
    Cmd["命令请求 (argv, cwd, timeout)"] --> Policy["ExecPolicy 规则匹配 (allow / prompt / forbid)"]
    Policy -- forbid --> Block["直接拦截并返回安全提示"]
    Policy -- prompt --> Approve["转交审批流程"]
    Policy -- allow --> Spawn["ProcessManager 启动子进程 (独立进程组)"]
    Approve -- 通过 --> Spawn
    Spawn --> Watch["流式读取 stdout/stderr + 超时计时器"]
    Watch -- 超时 --> Kill["kill 整个进程组 + 标记超时"]
    Watch -- 正常退出 --> Trunc["超长输出按头尾截断 (防上下文爆炸)"]
    Kill & Trunc --> Out["组装 ToolOutput"]
```

- **规则配置**：支持在配置文件中声明命令前缀白名单（如 `ls`、`cat`、`git status`）与黑名单（如 `rm -rf /`、`curl | sh`），优先于通用审批生效。
- **资源上限**：强制约束子进程执行超时（默认 30s）与最大输出字节数（如 32KB，超出保留首尾并附省略提示），防止单个命令拖垮整个 Agent。
- **Codex 对照**：对应 `codex-rs/core/src/unified_exec/`、`codex-rs/execpolicy/` 与 `execpolicy-rules/`。
