# mini_agent 未来任务需求规格总览（Specs）

> **基线状态**：阶段 0 已完成（Rust 7 节点核心骨架 + Python 插件目录自动发现 + `data/` JSON 领域数据外置）。
> **编制依据**：`docs/slides/mini_agent_roadmap.pptx`（P0–P5 六阶段演进路线）、`docs/reports/mini_agent_codex_alignment_report.md`（41 项 Codex 缺失模块清单）、`docs/reports/codex-git-history-analysis.md` 与 `README.md`。
> **不回退原则**：核心零领域数据、工具只从插件/扩展机制发现、7 节点主干（`docs/diagrams/agent-loop-simple.drawio`）逐层加厚不推倒重来。

## 阶段总览

| 阶段 | 文档 | Roadmap 对应 | 覆盖对齐报告缺失项 | 需求数 | 核心交付 |
|---|---|---|---|---|---|
| 阶段 1 | [phase-1-foundation.md](./phase-1-foundation.md) | P0 地基加固 | B1、B2、B4、D5、J1、J2 | 6 | 分层 TOML 配置、Provider 抽象、错误分类、循环上限与重试、结构化日志、离线单测 |
| 阶段 2 | [phase-2-tools-and-guardrails.md](./phase-2-tools-and-guardrails.md) | P1 工具与护栏 | B2、F1–F5 | 5 | 独立 ToolRouter、同圈并行调用、审批策略、沙箱隔离、统一进程管理与 ExecPolicy |
| 阶段 3 | [phase-3-persistence-and-context.md](./phase-3-persistence-and-context.md) | P2 持久化与上下文 | D3–D5、E1、E3、I1、I2 | 6 | Rollout JSONL 录放、Thread/State 索引、ContextManager、自动压缩 Compaction、SSE 流式与中断转向 |
| 阶段 4 | [phase-4-decoupling-and-backends.md](./phase-4-decoupling-and-backends.md) | P3 解耦与多后端 | A1–A3、B4、C1、C3–C5、D1–D2、E2、E4、H1、H3 | 6 | 强类型协议与结构化输出、SQ/EQ 队列、App-Server JSON-RPC、WebSocket 双路、多后端热切、多子命令与 Exec JSONL |
| 阶段 5 | [phase-5-ecosystem-and-multi-agent.md](./phase-5-ecosystem-and-multi-agent.md) | P4 扩展生态与多智能体 | C2、G1–G5、H2、I3 | 7 | 插件清单与扩展贡献者、多变体 ToolSpec 与内置通用工具、MCP 客户端、Skills 注入、Hooks 运行时、多智能体编排、交互式 TUI |
| 阶段 6 | [phase-6-platform-and-delivery.md](./phase-6-platform-and-delivery.md) | P5 平台化与工程化 | B3、I4、J3 + 反哺主线 | 5 | OTel 遥测/成本与长期记忆、Guardian 策略与配置 Schema、领域评测 Eval、跨平台打包与容器化、反哺 Codex 主线 |
| **合计** | **6 个阶段文档** | **P0–P5** | **全覆盖 41 项** | **35 项需求** | **契约先行 · 护栏早于能力 · 一次加厚一层** |

## 文档格式约定

每个阶段文档中的每项需求均严格按以下三段结构编写：

1. **需求标题**（简短明确）
2. **需求描述**（一到两句话讲清目标与价值）
3. **逻辑描述**（Mermaid 逻辑图 + 关键流程与 Codex 对照说明）
