# 阶段 1（P0）：地基加固与工程化底线

> **阶段目标**：不急于堆叠高级能力，先将阶段 0 已跑通的 7 节点骨架升级为可配置、可观测、有运行护栏、可离线测试的工程化基线。
> **对齐范围**：`mini_agent_roadmap.pptx` P0；`mini_agent_codex_alignment_report.md` 阶段 1（B1、B2、B4、D5、J1、J2）。

---

## 1.1 多层 TOML 配置与 Profile 管理

### 需求描述

将当前纯环境变量配置升级为多层 `config.toml` 加载机制，并支持通过 `profile` 命名配置组一键切换模型、端点与工具开关。配置按「系统默认 → 全局文件 → 项目目录文件 → Profile → 环境变量 → CLI 参数」优先级合并，确保不同环境可复现运行。

### 逻辑描述

```mermaid
flowchart LR
    A["内置默认 Config"] --> M["ConfigLoader 分层合并"]
    B["用户级 ~/.mini_agent/config.toml"] --> M
    C["项目级 ./.mini_agent/config.toml"] --> M
    D["指定 --profile 片段"] --> M
    E["环境变量 AGENT_*"] --> M
    F["CLI 参数 --model 等"] --> M
    M --> V{"配置校验"}
    V -- 通过 --> Out["冻结 ResolvedConfig"]
    V -- 失败 --> Err["输出字段级错误并退出"]
```

- **分层加载**：在 `src/config.rs` 引入 `ConfigToml`（反序列化层）与 `Config`（解析后只读配置），依次读取默认配置、用户目录与当前工作目录的 `config.toml`。
- **Profile 覆盖**：支持在 `config.toml` 中声明 `[profiles.<name>]`，通过 `--profile <name>` 或 `AGENT_PROFILE` 覆盖 `model`、`base_url`、`timeout_secs`、禁用工具列表等字段。
- **Codex 对照**：对应 `codex-rs/config/src/loader/mod.rs`、`profile_toml.rs` 与 `core/src/config/mod.rs`。

---

## 1.2 模型提供方抽象与默认注入

### 需求描述

抽象 `ModelProviderInfo` 配置结构，把模型后端的 Base URL、鉴权方式（如 API Key 环境变量名）、请求头及协议类型从硬编码中解耦。内置 Ollama、OpenAI 等常见提供方默认模板，使切换模型服务无需反复拼接完整 URL。

### 逻辑描述

```mermaid
flowchart TD
    In["Config 指定 provider 名称"] --> Lookup["查找内置 Provider 表 / config.toml 自定义表"]
    Lookup --> Found{"找到定义?"}
    Found -- 是 --> Auth["读取对应 env_key 获取 API Key"]
    Found -- 否 --> Err["报错：未知 provider"]
    Auth --> Inject["注入 base_url / headers / wire_api"]
    Inject --> Client["构造 ModelClient"]
```

- **提供方注册表**：定义 `ModelProviderInfo { id, base_url, env_key, default_headers, wire_api }`，内置 `ollama`（免鉴权本地端点）与 `openai`（读取 `OPENAI_API_KEY`）预设。
- **按需覆写**：用户可在 `config.toml` 的 `[model_providers.<id>]` 新增私有兼容端点，并与 `AGENT_BASE_URL` 保持向后兼容。
- **Codex 对照**：对应 `codex-rs/model-provider-info/src/lib.rs` 与 `config/src/model_provider_defaults.rs`。

---

## 1.3 契约类型增强与错误分类

### 需求描述

为 `src/protocol.rs` 补全 `TokenUsage`、结构化错误枚举 `AgentError` 与基础消息包装类型，替换当前以裸 `String` 传递错误的做法。通过明确的错误分类区分「可重试网络/限流错误」与「不可重试配置/协议错误」，为后续重试与事件上报奠定契约基础。

### 逻辑描述

```mermaid
flowchart LR
    Raw["HTTP 响应 / 插件输出 / 配置解析"] --> Classify{"错误分类器 AgentError"}
    Classify --> Retriable["TransientError: 超时 / 429 / 5xx"]
    Classify --> Fatal["FatalError: 401 / 400 / 配置非法"]
    Classify --> ToolErr["ToolError: 未知工具 / 参数错误 / 执行异常"]
    Retriable --> Retry["交给循环/客户端重试"]
    Fatal --> Abort["立即终止当前 Turn 并回报"]
    ToolErr --> Feedback["转为 ToolOutput 回填模型"]
```

- **错误枚举**：定义 `AgentError`（`Config` / `HttpTransient` / `HttpFatal` / `ProtocolParse` / `ToolExecution` / `BudgetExceeded`），实现 `is_retriable()` 方法。
- **用量统计**：在响应解析时提取 `TokenUsage { prompt_tokens, completion_tokens, total_tokens }`，随每圈采样结果向上透传。
- **Codex 对照**：对应 `codex-rs/protocol/src/models.rs` 与 `codex-api/src/error.rs`。

---

## 1.4 循环保护底线（最大圈数、总超时与退避重试）

### 需求描述

改造 `src/loop_.rs` 中无限制的 `loop` 循环，增加单次 Turn 最大迭代圈数（`max_steps`）、总耗时预算（`turn_timeout_secs`）与模型调用指数退避重试机制。当模型陷入死循环或后端瞬断时，Agent 能自动恢复或优雅终止，避免无限消耗算力。

### 逻辑描述

```mermaid
flowchart TD
    Start["进入 run_turn (step=0, start_time=now)"] --> Check{"step < max_steps 且 elapsed < turn_timeout?"}
    Check -- 否 --> Stop["返回 BudgetExceeded 终止说明"]
    Check -- 是 --> Call["调用 ModelClient (含指数退避重试)"]
    Call --> Ok{"调用成功?"}
    Ok -- 瞬态失败且未达重试上限 --> Backoff["等待 backoff + jitter 后重试"] --> Call
    Ok -- 致命失败或重试耗尽 --> Fail["返回错误并退出"]
    Ok -- 成功 --> Parse{"存在 ToolCall?"}
    Parse -- 否 --> Done["返回最终答案"]
    Parse -- 是 --> Exec["执行工具并回填 history"] --> Inc["step += 1"] --> Check
```

- **双闸门保护**：每圈采样前检查 `step < config.max_steps`（默认 12）和 `start.elapsed() < config.turn_timeout`（默认 300s），超限时立即停止并输出已收集的摘要或错误原因。
- **指数退避**：仅对 `AgentError::is_retriable()` 为真的网络抖动/429/5xx 触发重试（最多 3 次，间隔 1s/2s/4s 加随机抖动），避免雪崩。
- **Codex 对照**：对应 `codex-rs/core/src/session/turn.rs` 与 `core/src/rollout_budget/work_gate.rs`。

---

## 1.5 结构化日志与基础可观测

### 需求描述

使用结构化日志系统替换核心代码中的裸 `println!`，按 `trace_id`、`turn_id`、`step` 维度记录每圈耗时、Token 用量与工具调用链路。支持通过环境变量或配置控制日志级别与输出格式（人类可读文本 / JSON 行），便于排障与性能分析。

### 逻辑描述

```mermaid
flowchart LR
    Loop["run_turn / ModelClient / ToolRegistry"] --> Span["携带 turn_id + step 上下文记录事件"]
    Span --> Filter{"日志级别过滤 (RUST_LOG / config)"}
    Filter --> Fmt{"输出格式"}
    Fmt -- pretty --> Stderr["stderr 彩色可读日志"]
    Fmt -- json --> File["stderr 或日志文件 JSONL"]
    Loop --> Stdout["stdout 仅输出最终答案"]
```

- **通道分离**：运行轨迹日志统一写往 `stderr`（或指定日志文件），`stdout` 保持纯净只输出最终结果，方便管道组合与脚本集成。
- **关键埋点**：固定记录 `turn_start`、`model_request_done(latency_ms, tokens)`、`tool_call_done(name, ok, latency_ms)`、`turn_end(steps, total_ms)` 四个核心事件。
- **Codex 对照**：对应 `codex-rs/core` 的 `tracing` 体系与 `otel` 前置埋点。

---

## 1.6 离线自动化测试体系

### 需求描述

引入面向 `ModelClient` 的 Trait 抽象与 Mock 实现，建立不依赖外部 Ollama 服务的离线单元测试与集成测试套件。覆盖配置分层、契约序列化、插件加载、工具分发及「点单 → 回填 → 最终答案」完整闭环，确保 `cargo test --offline` 一键全绿。

### 逻辑描述

```mermaid
flowchart LR
    Trait["trait ModelBackend"] --> Real["HttpModelClient (真实后端)"]
    Trait --> Mock["MockModelClient (预设响应队列)"]
    Mock --> LoopTest["run_turn 闭环测试: 多圈点单/超圈保护/重试"]
    Fixture["临时插件目录 + 测试 data/"] --> LoaderTest["loader & registry 异常/正常测试"]
    TomlFixture["多层临时 config.toml"] --> ConfigTest["config 优先级合并测试"]
    LoopTest & LoaderTest & ConfigTest --> CI["cargo test --offline 全绿验收"]
```

- **解耦依赖**：在 `src/client.rs` 抽出 `trait ModelBackend`，`run_turn` 面向 Trait 编程，测试中注入 `MockModelClient` 返回脚本化回复序列。
- **用例覆盖**：至少包含正常多轮工具调用、未知工具容错、坏 JSON 插件跳过、达到 `max_steps` 熔断、瞬态错误重试成功 5 类核心场景。
- **Codex 对照**：对应 `codex-rs/core/src/tools/spec_plan.rs` 等各 crate 的 `#[cfg(test)]` 离线单测体系。
