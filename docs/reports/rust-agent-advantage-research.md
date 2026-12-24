# Rust 近两年走红原因与作为 Agent 核心语言的优势调研报告

> 调研日期：2026-12-25
> 数据来源：TIOBE（2026-12）、Stack Overflow Developer Survey 2026、JetBrains State of Developer Ecosystem 2026、GitHub 生态报告、State of Rust 2025、Google / GitHub / Discord / Astral 等公开工程报告，以及本仓库 `docs/reports/codex-language-analysis.md`
> 用途：解释 Rust 近两年热度上升的动因，评估以 Rust 作为 Agent 核心语言相对其他语言的具体收益与代价，为 `mini_agent` 的后续分层与选型提供依据

---

## 0. 口径说明与结论先行

- 文中"热度"指标（TIOBE、Stack Overflow）反映的是**搜索热度或问卷使用率**，不等于代码份额或岗位份额；跨年问卷样本量不同（Stack Overflow 语言题 2025 年 31,771 份 vs 2026 年 14,099 份），比较时需谨慎。
- 性能数据来自公开基准与工程复盘，其中若干基准使用 mock 上游或 no-op 节点（见第 5 节），**真实 Agent 的端到端瓶颈通常在 LLM 推理等待，而非框架开销**。
- 本项目语境：对照 `docs/reports/codex-language-analysis.md`，codex 主代码树是 129 个 Rust crate、约 175,746 行 Rust（99% 功能代码），Python 做 SDK 与脚本，TypeScript 做协议与 SDK，C 补 Linux 沙箱；`mini_agent` 当前采用「Rust 核心 + Python 插件 + JSON 契约」的阶段性分工（详见 `README.md`）。注：`docs/reports/codex-language-analysis.md` 第 5 节第 4 点仍保留了 Rust 化前的旧建议（核心留在 Python），阅读时应以仓库现状为准。

**一句话结论**：
> Rust 这一轮走红不是因为"语法更优雅"，而是**内存安全成为合规要求、标杆工具重写拿到可量化收益、AI 编程让严格编译器变成廉价的自动化验证闸门**三件事同时到位；用于 Agent 核心时，它最硬的收益是**毫秒级冷启动 / 极低常驻内存 / 单文件零运行时 / 可嵌入多语言 SDK / 编译期把关 AI 生成代码**，但代价是编译时间税、学习曲线与生态摩擦——并非所有 Agent 场景都应当选 Rust。

---

## 1. 近两年走红的量化证据

| 指标 | 数值 | 口径 / 时间 |
|---|---|---|
| TIOBE 排名 | 2026 年 12 月第 **9** 位（历史最高），2025 年 12 月第 17；评分 1.69%（+0.39pp） | 搜索热度指标，非代码/岗位份额 |
| Stack Overflow 使用率 | 2026 年 **18.0%** 过去一年大量使用 Rust，2025 年 14.8%；使用排名第 12 | 2026 年语言题 14,099 份 |
| 开发者留存与期望 | 67.4% 的 Rust 用户想继续用；26.3% 受访者希望下一年使用，期望语言第 6 | Stack Overflow 2026 |
| GitHub 生态活跃度 | Rust 仓库月度参与账号 2025-09 → 2026-09 增长 **162%**，对比语言中最快 | GitHub 报告；计账号非人数，可能含自动化 |
| 组织落地 | 48.8% 受访者称所在组织已实质使用 Rust（两年前 38.7%）；84.8% 表示达成目标 | State of Rust 2025，7,156 份 |
| 采用意向 | 10% 受访者计划 6 个月内采用 Rust | JetBrains 2026，198 国 28,945 人 |
| crate 生态 | 约 41.9 万个 crate，累计下载约 6,484 亿次 | crates.io，2026-12 |

同时存在降温信号：Stack Overflow 中"希望继续使用 Rust"的比例较早年有所下降；招聘仍相对专门；**编译时间与调试是开发者最主要痛点**（Rust 2025 编译器性能调查构建满意度均值 6/10）。热度上升是结构性迁移（内核、云基础设施、工具链、CLI），不是全行业通用化。

---

## 2. 走红的五个驱动力

### 2.1 内存安全从「最佳实践」升级为「合规要求」

- 美国 NSA（2022）、白宫（2024）相继推动内存安全语言，2026 年起要求存量产品给出内存安全路线图（无强制力但形成采购与审计压力）。
- 微软称约 **70% 的 CVE** 本可被内存安全语言阻止；Google 估计 Android 中 Rust 代码的内存安全漏洞密度相比历史 C/C++ 数据**降低超过 1000 倍**，中大型 Rust 变更回滚率约为 C++ 的 **1/4**；Android 内存安全漏洞占比由 2019 年 76% 降至 2024 年 24%（2025 年首次低于 20%）。
- 操作系统层面落地：Linux 7.0 正式摘掉 Rust 的实验性标签（2026）；Ubuntu 26.04 LTS 默认改用 `sudo-rs` 与 Rust 版 coreutils；Windows 把 DirectWriteCore 字体解析移植为 15.4 万行 Rust。

### 2.2 标杆级重写拿到可量化的工程收益

| 项目 | 改动 | 实测收益 |
|---|---|---|
| **GitHub Copilot 运行时**（2026-08） | CLI / App / SDK 运行时从 TypeScript + Node.js 迁到 Rust，替换 80 万+ 行生产代码；约 14.5 周、128 个 PR、期间发 135 个版本 | 客户端启动 + 会话创建 + 单轮场景 **5.25 s → 292 ms**；去掉 Node/V8 跨进程边界，每客户端约 100 MB 工作集消失；可通过 C ABI 内嵌宿主，SDK 覆盖 TS/Python/Go/.NET/Java/Rust |
| **Discord Read States**（2020-02） | 早期 Go 版本 → Rust | 消除早期 Go 运行时 `forcegcperiod` 在超大常驻 LRU 缓存下每 2 分钟触发 GC 造成的固定延迟尖峰，CPU/内存下降（非现代 Go 典型场景） |
| **Discord 桌面端 Phoenix**（2026-11） | 弃用 Electron 改用 Rust 重构 | 内存约 607 MB → 58 MB，CPU 1.1% → 0.1% |
| **Cloudflare Pingora**（2022 投产 / 2024 开源） | 自研 Rust 代理替代 NGINX | 日处理超 1 万亿请求，同等流量 CPU -70%、内存 -67% |
| **Astral Ruff / uv** | Rust 重写 Python lint 与包管理 | Ruff 比 Flake8/Black 快 10–100 倍；Ruff 近一月约 4.54 亿次下载、uv 约 2.09 亿次；团队 2026-03 被 OpenAI 收购并入 Codex |
| **前端工具链** | Turbopack（Next.js 16 默认）、Rolldown（Vite 8 默认） | Vite 官方称构建提速 10–30 倍 |

这套「找一个人人都在用的慢工具 → 用 Rust 重写 → 快一个数量级」的路径被反复验证，形成了强示范效应。Google 工程总监 Lars Bergstrom 公开数据也支撑"Rust 并不慢"：Go → Rust 团队规模与时间基本相同（生产效率不降）且内存与缺陷率略降；C++ → Rust 构建 + 维护 + 更新工作量降到**一半以内**，代码更易审查。

### 2.3 AI 编程重构了成本结构：编译器成为验收闸门

过去学 Rust 的最大成本是所有权、生命周期、trait 约束、`async` 的 `Send`/`'static`——需要工程师在脑中建立完整模型。AI 编码把这项成本从「理解」降级为「验收」：不必自己推演全部借用关系，只需判断编译器报错后 AI 给出的下一版是否可接受。

当代码生成成本趋近于零，瓶颈从"写"转移到"低成本验证、隔离、运行"。Rust 的类型系统 + 借用检查器 + `cargo check/clippy/test` 把大量工程约束变成**机器可反复执行的检查**；在 AI 让 Agent 一次改几十个文件的场景里，改字段名、改异步性、改错误类型的影响面会在编译期全部暴露，而动态语言往往只能靠 grep 或等冷门分支在运行时崩。GitHub 的 83 万行迁移主要由一名工程师借助 Copilot 在 14.5 周内完成，是这一成本结构变化的标志性案例；2026 年 CI 门禁也出现了 `cargo clippy -- -D warnings`、`CARGO_BUILD_WARNINGS=deny` 等成熟做法。

### 2.4 工程底座与工具链成熟

- 语言版本：1.85 稳定 2024 Edition，1.100.0 于 2026-11 稳定；文档、报错信息对人和模型都更友好。
- 基础设施：Rust 基金会 2025 年把 CI 迁到 GitHub 标准 runner 使成本降 75%；crates.io 上线 Trusted Publishing（OIDC，免长期 API token）；后端完成 async/await 迁移，部分查询提速 10,000 倍；基金会加入 C++ 标准委员会 WG21 并资助 BorrowSanitizer。

### 2.5 Agent 协议层生态在 2026 年补齐

不再需要从零手写 MCP 等协议：

- `rmcp`：MCP 官方 Rust SDK，基于 tokio，含过程宏生成工具实现、子进程 transport（`TokioChildProcess`）及 `rmcp-openapi`（把 OpenAPI 端点转成 MCP 工具）。
- `rust-mcp-sdk` v1.1.0：完整实现 MCP **2025-11-25** 规范，通过 100% 官方一致性测试，支持 Stdio / Streamable HTTP / SSE、多客户端并发、Tasks、OAuth、DNS rebinding 防护。
- 另有 `ADK-Rust`（1.3M+ 下载，typed runtime / 实时语音 / 多 Agent 工作流）、`agents-sdk`（子 Agent、持久状态、流式事件、token/成本追踪）、`juncture`（状态机与 work-stealing 调度）等。

---

## 3. 作为 Agent 核心语言：相对其他语言的具体好处

### 3.1 冷启动与常驻开销（CLI/Agent 工具最硬的一项）

| 场景 | 对照结果 | 说明 |
|---|---|---|
| 完整 Agent CLI（同一 SSE fixture、8 回合 256 chunk） | 启动到 capabilities：Node **573.2 ms** → Rust **8.2 ms（-98.6%）**；空闲 RSS **408.8 MiB → 11.2 MiB（-97.3%）**；8 回合累计 CPU **0.78 s → 0.10 s（-87.2%）** | ZCode-rs 2026-09-23 同条件 5 次中位数 |
| 80 条命令目录的 CLI（p50 version） | Node 打包 JS 20.5 ms（需 Node）；Bun 单文件 11.3 ms / 62.2 MB；Go 2.6 ms / 5.7 MB；**Rust 1.6 ms / 0.8 MB** | 2026-12-04 独立实验，M4/macOS |
| 五语言天气 CLI | Rust 4.8 ms / 3.8 MB（需 LTO+strip）；Go 5.2 ms / 6.2 MB；Node 82 ms / ~100 MB 运行时 | M3/macOS，本地 mock server |

**限定条件**：Agent 自己调一次工具动辄数秒，毫秒级启动差异对"模型决策"本身意义不大；它被放大的三个地方是**人的 Tab 补全与交互手感、脚本里循环调用几百次、云端沙箱/CI/远程分发的安装体积与内存密度**。

### 3.2 单文件、零运行时、可嵌入与多语言 SDK 底座

Rust 产物是原生二进制，不依赖 V8、解释器或虚拟环境；同一核心既可作为独立进程，也能通过 C ABI / FFI 嵌进 Python、Node、Swift、Kotlin、Go 宿主，或编译到 Wasm。GitHub Copilot 的迁移正是把 Rust 做成 agent 运行时公共底座、六种语言 SDK 只做薄接口；`mini_agent` 采用的「Rust 核心 ↔ 子进程 + JSON ↔ Python 插件」本质上也是语言无关的契约边界，核心无需 import 插件语言。

### 3.3 编译期安全 = AI 时代免费的自动化验证闸门

- 所有权与借用检查在无 GC 前提下保证内存安全与无数据竞争；uutils（Rust 版 coreutils）审计发现的 44 个 CVE 中**内存安全缺陷为零**。
- 对 AI 生成代码：类型/生命周期/错误传播约束把"看似能跑、边界条件崩"的问题尽量前置到 `cargo check`；`clippy -- -D warnings` 与测试可直接作为 CI 门禁。
- 强类型与可读编译器报错还反过来提高模型写对 Rust 的概率（State of Rust 2025 引述：Rust 的内置文档、表达力强的类型系统与清晰报错，为 Agent 提供了有效工作所需上下文）。

### 3.4 无 GC 停顿与并发延迟可预测性

无 GC 意味着没有 STW 停顿；tokio 多线程 work-stealing 调度让 I/O 与 CPU 并行。Discord Read States 从早期 Go 迁到 Rust（2020-02）的直接动机就是数百万缓存对象常驻堆下每 2 分钟一次的 GC 延迟尖峰（现代 Go 常规场景的 STW 停顿已大幅缩短，但 Rust 零 GC 的确定性在超大常驻堆与严格尾延迟预算下仍有优势）；LiteLLM 网关 Rust 化的案例报告每请求延迟 7.5 ms → 0.05 ms、50 并发吞吐 453 → 6,782 req/s、峰值内存 358.9 MB → 31.7 MB（**注意该基准用 mock upstream，仅测网关转发，不代表 LLM 侧体感**）。有 Python AI 服务 Rust 化案例给出 P99 120 ms → 8.5 ms、吞吐 6.1 倍、内存 5.25 倍，同时明确 3 人月 Python 服务重写需 5–6 人月，QPS < 1000 时不划算。

### 3.5 资源纪律与权限/能力边界的工程契合度

Agent 要接管本地文件、Shell、网络与生产系统，"能给出可审查的权限与资源边界"比裸性能更关键。Rust 的确定性内存释放、类型化的能力约束，配合静态/运行时能力分析工具（如 Capslock 一类思路）、DNS rebinding 防护，以及可嵌入的沙箱边界（codex 在 Linux 侧通过 FFI 复用成熟的 C 实现 `bubblewrap`，在 Windows 侧直接用纯 Rust 实现 `windows-sandbox-rs`——Linux 用 C 属组件复用，而非 Rust 能力受限），更容易把"允许做什么"写成机器可检查的约束，而不是靠提示词自觉。

### 3.6 与 `mini_agent` 现有分工的对应（含冷启动与分发悖论）

`docs/reports/codex-language-analysis.md` 已给出对标：codex 用 129 个 Rust crate 承担入口、配置、协议、客户端、agent loop、工具装配，Python/TS 做 SDK 与脚本，JSON/TOML/Protobuf 管数据契约。`mini_agent` 的「Rust 核心 + Python 插件 + JSON 契约」正是这一分工的最小实现：核心负责循环与调度，插件脚本可替换而不动核心，未来加厚（TOML 配置、SQL 持久化、MCP、沙箱）时 Rust 能继续承担主干而不必推倒重来。

但对照 `README.md` 与 `Cargo.toml`，必须正视阶段 0 的**冷启动与分发悖论**：当前 `mini_agent` 使用同步轻量核心（`ureq` + `serde` + `serde_json`，无 `tokio`），每次启动扫描插件都要 `spawn` 一次 `python3 <插件>/spec.py`，每次工具调用又要 `spawn` 一次 `python3 <插件>/handler.py`。这意味着：

- **冷启动收益被子进程吃光**：Rust 核心省下的数十至数百毫秒，会被拉起 N 个 Python 子进程（单次约 50–140 ms）抵消；
- **"零运行时分发"暂不成立**：目标环境仍强依赖 `python3`。

这在阶段 0 是**有意识的权衡——用运行开销换教学解耦与插件语言无关性**。后续若性能或分发成为真实瓶颈，可按需沿三条路径演进：

1. 将高频基础工具（如查表、文件与 Shell 操作）下沉为 Rust 内置实现；
2. 将长尾 Python 插件升级为**常驻子进程（JSON-RPC over stdio / MCP）**，摊销解释器启动开销；
3. 仅当确实需要单文件零运行时分发时，再评估 Wasm/WASI 插件机制。

---

## 4. 逐语言对照（Agent / CLI 场景）

| 维度 | Rust | Go | TypeScript / Bun | Python | C++ |
|---|---|---|---|---|---|
| 冷启动 | ~1.6–8 ms | ~2.6–5 ms | Node 20–600 ms；Bun 单文件 ~11 ms | 50–140 ms | ~1 ms |
| 分发形态 | 单文件 0.8–4 MB，零运行时 | 单文件 5.7–6.2 MB，零运行时 | 需 Node，或 Bun 编译 ~62 MB | 需解释器 / venv | 单文件，但需处理 libc/ABI |
| 内存安全 | 安全子集内编译期保证，无 UB/数据竞争 | GC 兜底，无 UB | GC 兜底 | GC 兜底 | 无，靠人与工具 |
| 并发 | tokio 多线程 work-stealing，真并行 | goroutine，现代版本 STW < 100µs（超大常驻堆仍有扫描压力） | 单线程事件循环 + worker | asyncio 单线程；Agent 多为 I/O 密集，GIL 通常非主瓶颈（3.13/3.14 free-threaded 推进中），真实开销多在子进程与内存 | 手动线程/原子 |
| AI 库生态 | Candle、Burn、tch-rs 崛起，仍不及 Python | 弱 | 中 | **绝对主导**（PyTorch / HF / LangChain） | 中，绑定能力强 |
| 工具复用生态 | crates.io（协议/CLI/系统类齐备） | 标准库覆盖 HTTP/JSON/加密，几乎零依赖 | **npm 是"可执行工具集"**，coding agent 调工具最顺 | PyPI（数据/ML 最全） | 需自行搭建 |
| 编译 / 迭代反馈 | 慢：小 CLI 首次 release 可达 ~28 s（reqwest+tokio 引入百余依赖），中大型多 crate 项目可达分钟级；日常体感瓶颈在增量 check/test 与 workspace 拆包 | 秒级 | 直接运行 | 直接运行 | 中，模板报错难读 |
| AI 单遍正确率 | 单遍无反馈低（CRUST-Bench 13–22% 测的是跨文件 C→安全 Rust 转译，不等同于带 cargo check 闭环迭代写业务 Rust 的成功率） | 高（标准库内打转） | 高，但类型混淆常见 | 中，易幻觉不存在的库 | 低 |
| 运行性能 | ≈ C/C++（差距多在 5% 内） | CPU 密集约慢 1.5–4 倍 | 依赖 V8 JIT | 慢 10–100 倍 | ≈ Rust，互有胜负 |

### 4.1 按 Agent 形态的选型矩阵

| Agent 形态 | 核心诉求 | 首选语言 | 备注 |
|---|---|---|---|
| **本地 CLI / Coding Agent / 多语言 SDK 底座** | 毫秒级冷启动、低常驻内存、跨语言嵌入、本地隔离与权限边界 | **Rust** | 次选 Go（若生态与迭代速度优先于极致体积/零 GC） |
| **服务端多租户编排 / 轻量工具链 / 高频业务迭代** | 快速交付、标准库齐备、编译迭代快、团队易招聘 | **Go / TypeScript** | 极高密度核心网关/代理层可局部采用 Rust |
| **算法实验 / 垂直领域 RAG / 重 PyPI & PyTorch 工作流** | 直接复用模型、数据处理与科研生态 | **Python** | 仅在实测确认热路径瓶颈后按需 Rust 化 |

---

## 5. 反例、代价与风险（必须一并计入）

1. **已有 Rust → Go 的回退案例**：Brokk 的 Mjolnir 从 Rust 迁回 Go，在 110 万行真实代码库的 17 组配对任务上，Go 在 16/17 或 17/17（两份来源表述略异）更快：净交付中位约 54 min vs 97 min（1.82 倍），构建+测试 12.6 vs 48.5 min（3.26 倍），token 消耗低约 41%（840M vs 1,417M）；质量评判 Go 11:6 领先但**统计不显著（p=0.3323）**，且样本仅 17 个任务、单一环境，可能受 Cargo 缓存争用影响，不构成通用语言排名。
2. **头部团队也并非一律选 Rust**：微软 TypeScript 7 编译器选择 Go 而非 Rust（需要按所有权模型重做代价过高）；Cloudflare 曾因一行 Rust 的 `unwrap()` 引发全球宕机——内存安全不等于业务逻辑安全。
3. **编译时间税与体积调优**：五语言 CLI 实测中 Rust 首次 `cargo build --release` 28 s（reqwest + tokio 引入百余传递依赖），默认产物 8.4 MB，需显式配置 `[profile.release] lto = true; strip = true` 才压到 3.8 MB；对"给 Agent 加一个小工具"这类短平快需求，Go 往往 10 分钟即可交付。更需注意的是，一旦向 codex 一类的多 crate Agent 核心演进（引入 `tokio`、MCP SDK 等），真正影响日常开发体感的是**增量 `cargo check`/`test` 耗时与依赖树膨胀**，这也正是 `mini_agent` 在早期应保持最小依赖面的原因。
4. **语言本身的未解难题**：借用检查学习曲线仍居 Rust 官方挑战清单前列（Polonius 2026-08 才在 nightly 进入 alpha）；`async` 生态碎片化（AFIT + dyn 组合、运行时二选一）到 2026 年仍是悬案；单态化导致二进制膨胀与 CI 编译时长上升。
5. **AI 写 Rust 的"逃向 clone/unsafe"**：遇难点时模型容易用大量 `.clone()` 或 `unsafe` 绕过借用检查；约 23% 的 Rust CVE 源于 `unsafe`（kobzol 2026 分析）。对 AI 生成的 Rust，应把 `clone()`、`Arc<Mutex<...>>`、`unsafe` 块列为重点审查对象。
6. **供应链风险未随内存安全消失**：2026-08-20 `arrayref` 等三个 crate 被同一账户注入恶意版本（历史 2.45 亿下载、403 个 crate 依赖），在线仅 86 分钟，载荷藏在 `build.rs`、`cargo build` 即触发。需配合 Trusted Publishing（OIDC）、TUF（2026 起实验性部署）、`cargo deny` 做治理。
7. **性能基准的适用边界**：LiteLLM 网关、Juncture 框架、Python→Rust Embedding 服务等案例多为 mock 上游或 no-op 节点，真实瓶颈在 LLM 侧；HotStorage '26 对匹配的 C/Rust 存储驱动对照中，Rust 类型系统只消除了 11 个历史 CWE 分类修复中的 2 个，18 个 fio 用例全部退化、中位 IOPS 降 14.4%——迁移要按每个场景取证据，不能靠信仰。

---

## 6. 对 `mini_agent` 的结论与可执行建议

**结论**：维持并按阶段加厚「Rust 核心 + Python 插件 + JSON 契约」是合理选择，与 codex 的分层一致；但不建议为了"用 Rust"而把领域脚本、数据实验或快速原型全部 Rust 化，也不应在阶段 0/1 提前背上重异步依赖。

### 分层分工与量化原则

1. **留在 Rust 核心的部分**：agent loop、会话/上下文预算与压缩、工具装配与权限门禁、协议层、缓存与并发调度、以及未来需要单文件分发的 CLI/SDK 底座。
2. **留在 Python / JSON 的部分**：领域工具脚本（`tools/plugins/*/{spec.py,handler.py}`）、数据准备与实验、需要复用 PyPI/PyTorch 生态的工作；子进程 + JSON 的边界保证核心与插件语言无关，替换任何一侧都不破坏契约。
3. **先量化再迁移**：按"调用频次 × 单次启动开销""内存峰值 × 节点数""真实 LLM 延迟占比"算账；瓶颈在 LLM 推理、数据库或外部 API 等待时，换 Rust 不会让慢请求变快。

### 分阶段落地路线（对齐 `README.md` 阶段 1–3）

| 阶段 | 建议落地的动作 | 刻意克制不做 |
|---|---|---|
| **阶段 1：工程化底线（近期）** | 1. 保持 `ureq` + `serde` + `serde_json` 同步轻量底座，享受秒级编译；<br>2. 在 CI 固定 `cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test`；<br>3. 对 AI 生成代码设编译期红线（如 `#![deny(unsafe_code)]`，重点审查 `clone()`、`Arc<Mutex<...>>` 与 `unwrap()`/`expect()`）；<br>4. 补齐 `max_turns`、错误分类与单元测试，按需启用 `[profile.release]`（`lto = true; strip = true`） | 暂不引入 `tokio`、`rmcp`/`rust-mcp-sdk` 或 crates.io 发布流程 |
| **阶段 2：流式与并发（按需演进）** | 1. 实现 `stream: true`、并发工具调用或事件流（SQ/EQ）时，再引入最小 features 的 `tokio`；<br>2. 实测冷启动与工具调用延迟分布，据此决定是否将高频基础工具下沉 Rust，或把长尾 Python 插件改为常驻 stdio 进程 | 不凭直觉全面重写现有 Python 插件 |
| **阶段 3：协议与护栏（对齐真实机制）** | 1. 接入 MCP 时直接使用 `rmcp` 或 `rust-mcp-sdk`，避免手写 Streamable HTTP / OAuth / DNS rebinding 防护；<br>2. 引入 `cargo deny` 审查依赖树、许可证与已知漏洞（仅在未来作为公开 crate 发布到 crates.io 时，才启用 Trusted Publishing / OIDC）；<br>3. 参考 codex 的平台方案补齐沙箱隔离（而非依赖提示词自觉） | 不自研 MCP 传输/鉴权细节，不跳过依赖审计 |

---

## 7. 主要参考资料

> 说明：以下区分**一手来源**（官方调查、论文、官方仓库、原始报告）与**二手汇总/解读**；对外引用关键数字时，建议回查一手出处复核口径。

### 一手来源与仓库文档

1. Rust Project, *2025 State of Rust Survey Results*（2026-03-02，7,156 份有效样本）— https://blog.rust-lang.org/2026/03/02/2025-state-of-rust-survey-results/
2. Anirudh Khatry et al., *CRUST-Bench: A Comprehensive Benchmark for C-to-safe-Rust Transpilation*（arXiv:2504.15254）— https://arxiv.org/abs/2504.15254 ；代码库 https://github.com/anirudhkhatry/CRUST-bench
3. Model Context Protocol, *Official Rust SDK (`rmcp`)* — https://github.com/modelcontextprotocol/rust-sdk
4. rust-mcp-stack, *`rust-mcp-sdk`* — https://github.com/rust-mcp-stack/rust-mcp-sdk
5. ZCode-rs, *Node.js 与 Rust CLI 资源和功能对照*（2026-09-23）— https://github.com/Madin-H23/ZCode-rs/blob/main/docs/reports/rust-node-resource-parity-2026-09-23.md
6. ohmygame-next, *实验：CLI 客户端用什么写*（2026-12-04）— https://github.com/dogxii/ohmygame-next/blob/main/experiments/cli-runtime/RESULT.md
7. 本仓库 `docs/reports/codex-language-analysis.md`（codex 主分支语言分布实测）

### 二手汇总与行业解读

8. Serokell, *100+ Rust Statistics for 2027: Adoption, Jobs, and Trends*（TIOBE 2026-12、Stack Overflow 2026、GitHub、JetBrains 2026 汇总）— https://serokell.io/blog/100-rust-statistics-for-2027-adoption-jobs-and-trends
9. InfoQ, *GitHub Migrates Copilot Runtime to Rust with AI-Assisted Rewrite*（2026-10）— https://www.infoq.com/news/2026/10/github-copilot-rust-migration/
10. RexAI, *AI 工具调用，Rust 居然不是最优解？*（复现 Sarath S 五语言 CLI 评测，2026-08-25）— http://rexai.top/posts/2026-08-25-ai-tool-calling-language
11. 六鱼味, *Rust 为什么越来越火？Discord、Linux、GitHub 纷纷转向 Rust 的原因与反例*（2026-11-12）— https://blog.6yuwei.com/zh-cn/2026/11/12/why-rust-is-popular-2026
12. RustCC, *Google Rust 开发者的生产力两倍于 C++*（Lars Bergstrom, Rust Nation UK）— https://rustcc.cn/article?id=5ab2482f-073b-4e9a-85b9-80ceff94ab80
13. Xsinews, *智能体写代码之后，Rust 的九成是否还能被 Scala Native 顶上*（借用检查/unsafe/async 成本梳理）— https://xsinews.com/reads/d1a9bb8a-98c5-4133-8695-d3171941596d
