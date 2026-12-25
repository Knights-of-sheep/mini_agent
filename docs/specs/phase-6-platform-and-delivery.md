# 阶段 6（P5）：平台化、治理评测与反哺主线

> **阶段目标**：补齐企业级可观测、集中安全策略、自动化评测基准与跨平台打包交付能力，最终将在 `mini_agent` 上验证成熟的改造方法论反哺回 Codex 源码主线。
> **对齐范围**：`mini_agent_roadmap.pptx` P5；`mini_agent_codex_alignment_report.md` 阶段 3–4 平台与工程收尾部分（B3、I4、J3 及反哺主线）。

---

## 6.1 遥测、成本统计与长期记忆

### 需求描述

接入 OpenTelemetry（OTel）标准化链路追踪与指标上报，精确统计每个 Turn、子智能体与工具的 Token 消耗、延迟分布及估算费用。同时引入跨会话长期记忆存储（`memories`），自动提取并检索用户偏好与稳定领域事实，使 Agent 越用越懂当前工作环境。

### 逻辑描述

```mermaid
flowchart LR
    Core["Core / Subagents / Tools"] --> OTel["OTel Tracer & Metrics (Turn Cost / Tool Success Rate)"]
    OTel --> Sink["本地统计视图 / OTLP 远端收集器"]
    Core -- "Turn 结束提炼" --> MemExt["MemoryExtractor (提取长期事实/偏好)"]
    MemExt --> MemDB["Memories 存储 (SQLite + 检索索引)"]
    MemDB -- "新会话启动按需召回" --> Core
```

- **成本透明**：按模型单价表计算每次会话的输入/输出/缓存命中费用，在状态栏与会话结束摘要中展示，支持导出月度用量报表。
- **记忆可控**：长期记忆以透明可编辑的文件或表记录存储，支持用户查看、修改或一键清除单条记忆，避免错误记忆持续误导。
- **Codex 对照**：对应 `codex-rs/otel/`、`codex-rs/analytics/` 与 `codex-rs/memories/`。

---

## 6.2 Guardian 集中安全策略与配置 Schema 生成

### 需求描述

建立统一的 Guardian 安全策略引擎，将审批规则、沙箱权限、网络白名单与工具黑名单收口到集中可热刷新的策略规则中（支持高风险动作的自动审查评估）。同时为 `ConfigToml` 自动生成标准 JSON Schema，赋能编辑器自动补全与启动前配置校验。

### 逻辑描述

```mermaid
flowchart TD
    SchemaGen["schemars 自动生成 config.schema.json"] --> IDE["IDE 补全 & CI 配置校验"]
    Rules["集中策略文件 (组织/项目/用户三级要求)"] --> Guard["Guardian Policy Engine"]
    Action["工具调用 / 网络请求 / 沙箱越界"] --> Guard
    Guard --> Eval{"规则判定 + 风险审查"}
    Eval -- 明确允许 --> Allow["放行"]
    Eval -- 明确禁止 --> Deny["强制拦截 (不可被低级配置覆盖)"]
    Eval -- 需人工确认 --> Prompt["转交审批弹窗"]
```

- **不可越权要求**：支持只读的高优先级策略约束（`config_requirements`），确保下层项目配置无法私自放宽组织设定的禁网或沙箱底线。
- **Schema 同步**：通过单测校验仓库内 `config.schema.json` 与 Rust 配置结构体保持同步，杜绝文档与代码漂移。
- **Codex 对照**：对应 `codex-rs/core/src/guardian/`、`codex-rs/guardian-*`、`config/src/config_requirements.rs` 与 `codex-rs/config-schema/`。

---

## 6.3 领域评测基准（Eval）与回归闭环

### 需求描述

构建自动化领域评测框架（Eval Suite），以声明式任务集覆盖多工具查询、边界拒答、安全拦截、长对话压缩与复杂多步推理等典型场景。每次修改提示词、工具路由或更换模型后可一键跑分并输出对比报告，用量化指标防回归。

### 逻辑描述

```mermaid
flowchart LR
    Cases["eval/cases/*.json (输入 + 期望工具链 + 断言规则)"] --> Runner["EvalRunner (批量并发回放)"]
    Runner --> Agent["mini_agent exec --json"]
    Agent --> Trace["收集 JSONL 轨迹 + 最终答案 + 耗时/Token"]
    Trace --> Grader["多维评分器 (精确匹配 / 工具轨迹校验 / LLM-as-Judge)"]
    Grader --> Report["生成对比报告 (通过率 / 延迟 / 成本)"]
    Report --> Gate{"达到基线阈值?"}
    Gate -- 否 --> FailCI["阻断合并并高亮退化用例"]
    Gate -- 是 --> PassCI["更新基线记录"]
```

- **双模式评测**：支持基于 Mock 后端的确定性逻辑回归测试（毫秒级、零费用）与基于真实模型的端到端效果评测（按版本定期跑分）。
- **指标看板**：固定输出任务完成率、工具调用准确率、安全拦截召回率、平均圈数与平均 Token 成本五项核心指标。
- **Codex 对照**：对应 Codex 工程评测闭环与 `mini_agent_roadmap.pptx` P5 评测基准交付项。

---

## 6.4 跨平台构建、打包分发与容器化交付

### 需求描述

完善多平台构建与发布流水线，支持将 Rust 单二进制核心与内置插件/数据模板打包为 Linux/macOS/Windows 发行包及轻量容器镜像，并提供健康检查与自检命令。实现「开箱即用、离线可复现、一键部署」的交付形态。

### 逻辑描述

```mermaid
flowchart LR
    Code["Cargo Workspace + plugins + data 模板"] --> Build["跨平台构建矩阵 (Linux / macOS / Windows)"]
    Build --> Bin["静态/轻量发布二进制 (release profile)"]
    Bin --> Pkg["打包产物: tar.gz / 容器镜像 (Dockerfile)"]
    Pkg --> Verify["冒烟验证: mini_agent doctor + --list-tools + 健康检查"]
    Verify --> Release["版本号打标 + Checksum 发布"]
```

- **环境自检**：新增 `mini_agent doctor` 子命令，一键检查配置合法性、模型端点连通性、Python 插件运行时、沙箱可用性与本地存储权限。
- **容器交付**：提供多阶段构建 `Dockerfile` 与 `compose` 示例，支持将 `app-server` 作为无状态/挂载卷服务快速部署到团队内网。
- **Codex 对照**：对应 `codex-rs/Cargo.toml` 多 crate 组织、`scripts/` 与跨平台分发体系。

---

## 6.5 改造手法反哺 Codex 主线

### 需求描述

将阶段 1 至阶段 6 在 `mini_agent` 上反复验证的架构理解、工具扩展、协议适配与评测方法直接迁移到 `codex` 源码仓库，完成至少一项真实需求（如自定义工具/插件、协议扩展或沙箱策略增强）在 Codex 主线中的独立设计与落地。达成「以小练大、反哺主线」的最终演进目标。

### 逻辑描述

```mermaid
flowchart LR
    Exp["mini_agent 阶段 1~6 实作沉淀"] --> Map["对照映射表 (mini_agent 模块 <-> codex-rs crate)"]
    Map --> Design["在 codex 仓库编写改动方案与测试计划"]
    Design --> Impl["在 codex-rs 对应 crate 实现扩展/定制"]
    Impl --> Test["运行 codex 单元/快照/集成测试验收"]
    Test --> Doc["回写学习手册与架构对齐文档"]
```

- **精准映射**：依托 `mini_agent_codex_alignment_report.md` 建立的精确源码位置映射，将小型验证原型平滑翻译为 `codex-rs` 对应 crate 的工业级实现。
- **终验标准**：能够脱离模板指导，独立在 `<codex-repo>` 中定位修改点、完成编码并通过对应 crate 的测试套件。
- **Codex 对照**：对应 `README.md` 阶段 4「反哺主线」终验目标。
