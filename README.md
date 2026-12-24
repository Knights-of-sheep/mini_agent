# mini_agent：通用 Agent Demo（跨平台演进形态）

一个**最小但通用**的 Agent 实现：核心只有一条 agent loop 主干，基础工具内置于 Rust，外部工具可从插件目录按需扩展，领域数据来自 `data/` 目录，并提供极薄的 Python SDK 雏形。项目用于对照理解 codex 的分层与运行骨架，而非复刻 codex 的全部工程化机制。

> **当前仍处在早期演进阶段**：先把「输入 → 模型决策 → 调工具 → 回填 → 再决策 → 输出」这条主干打扎实，并补齐 **Linux + Windows 双平台适配**、**`--json` 结构化契约**、**离线单元测试**与 **Python SDK 雏形**；后续按「后期发展方向」逐层加厚，骨架不推倒重来。

- **基础工具内置 Rust**：`echo`、`lookup` 已迁入 `src/tools/builtins/`，零 Python 依赖、零子进程开销，Linux 与 Windows 行为完全一致。
- **插件扩展保留**：`tools/plugins/` 仍保留作为可选外部 Python 插件目录（目录为空时不探测 Python，新增插件无需改核心代码）。
- **数据通用**：核心与插件均不硬编码领域数据，换领域只改 `data/*.json`。
- **骨架对齐**：整体分层见 [docs/diagrams/project-architecture.drawio](docs/diagrams/project-architecture.drawio)，目录结构见 [docs/diagrams/directory-hierarchy.drawio](docs/diagrams/directory-hierarchy.drawio)，主循环对齐 [docs/diagrams/agent-loop-simple.drawio](docs/diagrams/agent-loop-simple.drawio) 的 7 个节点。
- **契约先行**：CLI 支持 `--json` 模式（过程日志走 `stderr`，最终结果走 `stdout`），支撑 `sdk/python/` 薄客户端调用。

运行环境：`rustc/cargo`（实测 1.95，`ureq` + `serde` + `serde_json` 离线缓存，无 C 依赖）；内置工具不依赖 Python，Python SDK 需 Python `>= 3.10`（纯标准库），可选外部插件需 Python `>= 3.8`（纯标准库）；模型后端为任意 OpenAI 兼容的 Chat Completions API（默认本地 Ollama：`qwen3:4b-instruct`，Linux / Windows 一致）。

---

## 快速开始

在 **`mini_agent/` 目录**下执行（Linux / Windows 通用）：

```bash
# 查看已加载工具（不连模型）
cargo run --offline -- --list-tools
cargo run --offline -- --list-tools --json

# 向本地模型提问
cargo run --offline -- "激光切割机和工业相机的库存分别是多少？单价各是多少？"

# 通过 Python SDK 雏形调用（Linux 若无 python 请改用 python3）
python sdk/python/examples/quickstart.py --list-tools
```

`--list-tools` 输出示例（Windows 下路径分隔符已统一）：

```text
模型：qwen3:4b-instruct @ http://127.0.0.1:11434/v1
数据目录：E:\AGENT\mini_agent\data
插件目录：E:\AGENT\mini_agent\tools\plugins
已加载工具：echo, lookup
  - echo: 原样回显传入的文本。用于验证工具调用链路是否通畅。
  - lookup: 按名称查询数据表中的记录。数据表来自 data/ 目录下的 JSON 文件（文件名即表名）。当前可用数据表：inventory。下表列出每张表里的记录名，name 参数必须与记录名逐字一致（保持原样，不要翻译成英文）：
- inventory：伺服电机、工业相机、激光切割机
```

提问输出示例：

```text
[第 1 圈] 组装请求 → 调模型 (history 1 条, 菜单 2 个)
[第 1 圈] 点单 ToolCall: lookup({"name":"激光切割机","table":"inventory"})
[第 1 圈] 回执 ToolOutput: 库存=12；单价(万)=28.5；仓库=A
[第 1 圈] 点单 ToolCall: lookup({"name":"工业相机","table":"inventory"})
[第 1 圈] 回执 ToolOutput: 库存=47；单价(万)=1.2；仓库=B
[第 2 圈] 组装请求 → 调模型 (history 4 条, 菜单 2 个)
[第 2 圈] 无工具调用 → 返回最终答案
========== 最终答案 ==========
- 激光切割机：库存为12台，单价为28.5万元，仓库位于A。
- 工业相机：库存为47台，单价为1.2万元，仓库位于B。
```

---

## 架构与目录分层

### 语言分工（对标 codex）

参照 [docs/reports/codex-language-analysis.md](docs/reports/codex-language-analysis.md)，codex 的分工是「Rust 造产品主体与内置工具，Python/TS 做对外 SDK 与扩展脚本，JSON/TOML 管数据与契约」。本项目已对齐这一核心分工：

| 职责 | codex 语言场景 | mini_agent 语言 | 文件 |
|---|---|---|---|
| 入口 / 配置 / 契约 / 客户端 / 大脑循环 / 工具登记表 | Rust 主体（`codex-rs/`） | **Rust** | `src/*.rs`、`src/tools/{mod,registry,loader,python}.rs`、`Cargo.toml` |
| 基础高频工具（`echo`、`lookup`） | Rust 内置 handlers | **Rust** | `src/tools/builtins/*.rs` |
| 可选外部工具插件（运行时加载脚本） | Python skills 示例脚本 | **Python**（仅标准库） | `tools/plugins/<插件名>/{spec.py,handler.py}` |
| 对外 Python SDK（雏形） | `sdk/python/`（`openai-codex`） | **Python**（仅标准库） | `sdk/python/` |
| 领域数据与跨语言契约 | JSON 数据 / JSON-RPC | **JSON** | `data/*.json`、CLI `--json`、插件 stdin/stdout |

两条跨语言边界保持彻底解耦：

1. **SDK → Rust 核心**：`sdk/python/` 通过子进程调用 `mini_agent --json`（`shell=False`），过程日志走 `stderr`，最终 `TurnResult` / `ListToolsResult` 以纯 UTF-8 JSON 输出到 `stdout`。
2. **Rust 核心 → 可选外部 Python 插件**：仅当 `tools/plugins/` 非空时，`src/tools/python.rs` 才跨平台探测 Python（优先 `AGENT_PYTHON` / 随包 `runtime/python/`，Windows 探测 `python` → `py -3` → `python3`，Linux 探测 `python3` → `python`，探活校验 `>= 3.8` 并归一化为 `sys.executable`，强制注入 `PYTHONUTF8=1` 避免中文乱码）。

### 目录结构与分层

```text
mini_agent/
├── Cargo.toml / Cargo.lock      Rust 包清单（ureq + serde + serde_json，离线可编译）
├── .gitattributes               跨平台行尾规范（仓库统一存 LF）
├── README.md                    本文档
├── src/                         【Rust 核心主体，对标 codex-rs/】
│   ├── lib.rs                   库入口：核心逻辑与 CLI 解耦
│   ├── main.rs                  入口层：解析参数 → 装配依赖 → 输出文本或 --json
│   ├── config.rs                配置层：跨平台目录定位与环境变量
│   ├── protocol.rs              契约层：ToolSpec / ToolCall / ToolOutput / Prompt / TurnResult / ListToolsResult
│   ├── client.rs                客户端层：Prompt → HTTP 请求 → 响应
│   ├── prompt.rs                大脑层：build_prompt 组装请求
│   ├── loop_.rs                 大脑层：run_turn_detailed 主循环（支持 stderr 日志分离）
│   └── tools/
│       ├── mod.rs
│       ├── builtins/            【Rust 内置基础工具】
│       │   ├── mod.rs           BuiltinTool trait 与 default_builtins()
│       │   ├── echo.rs          echo 工具（含单测）
│       │   └── table_lookup.rs  通用查表工具（含单测与路径穿越校验）
│       ├── python.rs            跨平台 Python 解释器探测与 UTF-8 命令构造
│       ├── loader.rs            可选外部 Python 插件发现与加载
│       └── registry.rs          ToolRegistry：内置 + 插件双源装配与 dispatch
├── data/
│   └── inventory.json           简单测试数据：文件名即数据表名
├── tools/plugins/               【可选外部 Python 插件目录，默认为空】
│   └── README.md                插件说明与契约
├── sdk/python/                  【极薄跨平台 Python SDK 雏形，对标 codex sdk/python】
│   ├── pyproject.toml
│   ├── README.md
│   ├── src/mini_agent_sdk/      client.py / models.py / runtime.py / __init__.py
│   ├── examples/quickstart.py
│   └── tests/test_sdk.py
└── docs/                        【按类型分类的文档与架构图】
    ├── diagrams/                架构与流程图（.drawio）
    │   ├── project-architecture.drawio
    │   ├── directory-hierarchy.drawio
    │   ├── agent-loop-simple.drawio
    │   └── turn_flow.drawio
    ├── reports/                 调研与分析报告（.md）
    │   └── *.md
    ├── guides/                  命令与操作手册（.md）
    │   └── dev-tools-commands.md
    └── slides/                  演示文稿（.pptx）
        └── mini_agent_roadmap.pptx
```

分层原则：每层只做一件事，**换模型只动客户端层，加基础工具进 `src/tools/builtins/`，加外部脚本工具进 `tools/plugins/`，换领域只动 `data/`**。

> **维护规则**：每次调整目录或文件层级（新增、移动、删除目录或模块）时，必须同步更新 [docs/diagrams/project-architecture.drawio](docs/diagrams/project-architecture.drawio)、[docs/diagrams/directory-hierarchy.drawio](docs/diagrams/directory-hierarchy.drawio) 以及本节目录树，保持图、文、代码一致。

### 核心循环（对齐 `agent-loop-simple.drawio`）

`src/loop_.rs` 的注释里逐节点标了图上的 id：

| 图节点 | 代码 | 做什么 |
|---|---|---|
| `al_start` | `run_turn_detailed()` 开头 `history = [用户问题]` | 收到输入，初始化 history |
| `al_build` | `src/prompt.rs::build_prompt()` | history + 菜单（`ToolSpec`）→ `Prompt` |
| `al_model` | `src/client.rs::ModelClient::stream()` | 请求模型，消费响应 |
| `al_decision` | `src/loop_.rs::parse_tool_calls()` | 响应里有工具调用吗 |
| `al_exec` | `src/tools/registry.rs::dispatch()` | 点单 → 执行 → 回执（`ToolCall` → `ToolOutput`） |
| `al_append` | `src/loop_.rs` `history.push(tool 回执)` | 回填历史 → 再转一圈 |
| `al_end` | `src/loop_.rs` 返回 `TurnResult` | 无点单 → 返回最终答案 |

核心类型（3 份单据 + `Prompt`）与 `--json` 输出契约（`src/protocol.rs`）：

| 类型 | 用途 | 关键字段 |
|---|---|---|
| `ToolSpec` | 菜单 | `name` / `description` / `parameters`，`to_openai()` 转 function 定义 |
| `ToolCall` | 点单 | `call_id` / `name` / `arguments` |
| `ToolOutput` | 回执 | `call_id` / `content` |
| `Prompt` | 订货单 | `input`（history）/ `tools` / `base_instructions` |
| `TurnResult` | `--json` 对话输出 | `answer` / `steps` / `model` / `tool_invocations`（含 `ToolInvocation`）/ `error` |
| `ListToolsResult` | `--list-tools --json` 输出 | `model` / `base_url` / `data_dir` / `plugin_dir` / `tools` |

---

## 开发与配置参考

### 常用工具命令手册

Cargo 离线构建/测试/检查、Ollama 模型调试、Docker 容器与沙箱、Python / `uv` / Conda、HTTP / JSON / SSE 联调、GPU / 端口排查及 Git 跨平台协作命令，已统一沉淀至 [docs/guides/dev-tools-commands.md](docs/guides/dev-tools-commands.md)。

### 命令行与配置

CLI 参数：

| 参数 | 作用 |
|---|---|
| `question`（位置参数，可多段） | 要问的问题；省略时可用 `--list-tools` |
| `--model <名>` | 覆盖模型名 |
| `--instructions <文本>` | 覆盖系统指令（`base_instructions`） |
| `--data-dir <路径>` | 覆盖领域数据目录 |
| `--plugin-dir <路径>` | 覆盖外部 Python 插件目录 |
| `--python <路径>` | 显式指定外部插件使用的 Python 解释器 |
| `--list-tools` | 打印已加载工具及其描述后退出，不连模型 |
| `--json` | 机器可读输出模式：过程日志写往 `stderr`，纯 UTF-8 JSON 写往 `stdout` |

环境变量：

| 变量 | 默认值 | 作用 |
|---|---|---|
| `AGENT_BASE_URL` | `http://127.0.0.1:11434/v1` | 模型端点，发 `/chat/completions` |
| `AGENT_MODEL` | `qwen3:4b-instruct` | 模型名（`--model` 优先；Linux / Windows 一致） |
| `AGENT_TIMEOUT` | `120` | 请求超时秒数 |
| `AGENT_INSTRUCTIONS` | 内置通用中文助理提示词 | 系统指令（`--instructions` 优先） |
| `AGENT_DATA_DIR` | 自动探测 `data/` | 领域数据目录（`--data-dir` 优先） |
| `AGENT_PLUGIN_DIR` | 自动探测 `tools/plugins/` | 外部 Python 插件目录（`--plugin-dir` 优先） |
| `AGENT_PYTHON` | 自动探测系统或随包 Python | 外部插件 Python 解释器（`--python` 优先） |
| `MINI_AGENT_BIN` | 自动探测构建产物或 `PATH` | 供 `sdk/python/` 覆盖 `mini_agent` 可执行文件路径 |

> **目录搬迁说明**：`src/config.rs` 优先按 `AGENT_DATA_DIR` / `AGENT_PLUGIN_DIR` 环境变量查找，其次从**当前可执行文件所在目录向上最多查找两级**（覆盖分发目录与 `target/<profile>/`），最后才回退到编译期 `CARGO_MANIFEST_DIR`。把编译产物与 `data/`、`tools/plugins/` 一起拷走后，在 Linux / Windows 上均可直接运行。

### Python SDK 使用说明

`sdk/python/` 提供纯标准库（Python `>= 3.10`、零第三方依赖）的薄客户端，通过 `--json` 契约调用 Rust 二进制，自动适配 `mini_agent` / `mini_agent.exe`，强制 UTF-8 解码与 `shell=False`。

```bash
# 1. 构建 Rust 二进制
cargo build --offline

# 2. 运行示例（脚本内自动将 sdk/python/src 加入 sys.path）
python sdk/python/examples/quickstart.py --list-tools
python sdk/python/examples/quickstart.py "激光切割机的库存是多少？"

# 3. 运行 SDK 单测与本地二进制集成测试
python -m unittest discover -s sdk/python/tests -v
```

在自己的脚本中直接导入（未安装为包时需设置 `PYTHONPATH=sdk/python/src`，或参考 `quickstart.py`）：

```python
from mini_agent_sdk import MiniAgent

with MiniAgent() as agent:
    tools = agent.list_tools()
    result = agent.run("激光切割机的库存是多少？")
    print(result.answer)
```

详见 [sdk/python/README.md](sdk/python/README.md)。

---

## 扩展指南

### 加一个工具

有两种方式，按需求选择：

1. **内置 Rust 工具（推荐用于高频基础工具）**：在 `src/tools/builtins/` 下实现 `BuiltinTool` trait，并在 `default_builtins()` 中注册；零外部运行时依赖，Linux 与 Windows 性能与行为完全一致。
2. **外部 Python 插件（适合快速试验或领域脚本，不改核心代码）**：在 `tools/plugins/<插件名>/` 下放置 `spec.py` 与 `handler.py`（仅标准库，不 import 核心），详见 [tools/plugins/README.md](tools/plugins/README.md)：
   - `spec.py` 把菜单 JSON 打印到 `stdout`（`argv[1]` 为 `data_dir`）；
   - `handler.py` 从 `stdin` 读参数 JSON、把回执打印到 `stdout`；
   - 仅当目录非空时核心才会按跨平台规则探测 Python，并强制注入 `PYTHONUTF8=1`；
   - 若外部插件 `name` 与内置工具重名，会被跳过并输出告警到 `stderr`。

### 换一个领域（只改数据）

`data/` 下每个 `.json` 是一张表，**文件名即表名**，内容形如 `{记录名: {字段: 值}}`：

```json
{
  "激光切割机": {"库存": 12, "单价(万)": 28.5, "仓库": "A"},
  "工业相机": {"库存": 47, "单价(万)": 1.2, "仓库": "B"}
}
```

换成设备台账、图书目录或任何别的领域，只需替换或新增 JSON 文件，Rust 内置 `lookup` 工具无需改动。它会在运行时扫描 `data/`，把可用表名和记录名写入工具描述（菜单即发现）；当表较小（记录数 `<= 5`）且未命中时，会回执整张表兜底。

---

## 演进与排错

### 当前阶段边界（暂时不做）

- 权限审批、沙箱、`unified_exec` 等执行边界
- 会话持久化、多轮 `thread` / `turn` 管理、`app-server` JSON-RPC 事件流、TUI
- 流式增量渲染（当前请求发 `stream: false`，一次获取完整 assistant 消息）
- MCP、Skills、多 Agent
- 循环最大圈数限制（当前为 `loop`，靠模型不再点单来结束）
- 自动打包分发 `mini_agent` 二进制到 Python wheel（`sdk/python/` 已预留 `bin/` 路径，后续按需对齐 `openai-codex-cli-bin`）

### 后期发展方向

| 阶段 | 演进内容 | 对应 codex 概念 |
|---|---|---|
| **阶段 0（已完成）** | 最小闭环：7 节点骨架 + `data/` 外置 + Rust 核心化 | `agent-loop-simple.drawio`、`run_turn` |
| **阶段 1 工程化底线（推进中）** | **已完成**：基础工具内置 Rust、跨平台 Linux/Windows 路径与 Python 解析、`--json` 契约、`src/lib.rs` 拆分、核心单测、`sdk/python/` 极薄雏形。<br>**待补齐**：`max_turns` 与总超时、结构化日志、错误分类与重试、`config.toml`、CI 门禁 | `config` crate、测试与 CI |
| **阶段 2 能力扩展** | 多轮会话与 history 持久化；`SQ/EQ` 事件流；`stream: true` 流式响应；工具审批与权限边界 | `thread`/`turn`、`ResponseEvent`、`sandboxing` |
| **阶段 3 对齐真实机制** | `app-server` JSON-RPC + 自动生成 SDK 类型；按平台打包 runtime wheel；MCP / Skills / 沙箱 | codex-rs 各 crate、`sdk/python-runtime` |
| **阶段 4 反哺主线** | 把在 `mini_agent` 上练出的改造手法直接用到 codex 本身 | 独立改造/扩展 codex |

### 排错

| 现象 | 原因与处理 |
|---|---|
| `[plugin] 跳过全部外部 Python 插件：未找到可用的 Python >= 3.8` | 仅当 `tools/plugins/` 非空且需要运行外部 Python 插件时出现；内置 `echo`/`lookup` 不受影响。设置 `AGENT_PYTHON` 或传 `--python <路径>` |
| Windows 下外部插件或 SDK 中文乱码 | 核心调用外部插件已注入 `PYTHONUTF8=1`；SDK 调用二进制已强制 UTF-8 解码。请确认自定义脚本本身以 UTF-8 保存 |
| `未找到可执行文件 mini_agent`（SDK 报错） | 先执行 `cargo build --offline`，或设置 `MINI_AGENT_BIN` 指向可执行文件 |
| 回执 `数据表不存在：xxx（当前可用表：inventory）` | 模型猜错表名；确认 `--list-tools` 中已列出正确表名 |
| 回执 `非法数据表名：...` | 内置 `lookup` 已拦截含 `/`、`\` 或 `..` 的路径穿越表名 |
| `请求模型失败` / 超时 | 本地 Ollama 未启动，或检查 `AGENT_BASE_URL`、`AGENT_MODEL`、`AGENT_TIMEOUT` |
| 一直转圈不结束 | 当前尚无最大圈数限制；检查系统指令或更换更强的模型 |

---

## 相关文档

**架构图与流程图（`docs/diagrams/`）**：

- [docs/diagrams/project-architecture.drawio](docs/diagrams/project-architecture.drawio)：项目整体架构图（**调整目录或文件层级时须同步更新**）
- [docs/diagrams/directory-hierarchy.drawio](docs/diagrams/directory-hierarchy.drawio)：目录层级架构图（**调整目录或文件层级时须同步更新**）
- [docs/diagrams/agent-loop-simple.drawio](docs/diagrams/agent-loop-simple.drawio)：最小 Agent Loop 流程图
- [docs/diagrams/turn_flow.drawio](docs/diagrams/turn_flow.drawio)：turn 完整流程图

**命令手册与操作指南（`docs/guides/`）**：

- [docs/guides/dev-tools-commands.md](docs/guides/dev-tools-commands.md)：Agent 开发常用工具命令手册（Cargo / Ollama / Docker / Python & `uv` / HTTP / GPU / Git，Linux & Windows 对照）

**调研、分析报告（`docs/reports/`）、演示文稿（`docs/slides/`）与子目录说明**：

- [docs/reports/codex-language-analysis.md](docs/reports/codex-language-analysis.md)：codex 语言使用场景分析
- [docs/reports/rust-agent-advantage-research.md](docs/reports/rust-agent-advantage-research.md)：Rust 作为 Agent 核心语言的优势与分阶段选型调研
- [docs/reports/mini_agent_codex_alignment_report.md](docs/reports/mini_agent_codex_alignment_report.md)：mini_agent 与 codex 架构对齐及缺失清单
- [docs/reports/codex-directory-architecture-analysis.md](docs/reports/codex-directory-architecture-analysis.md)、[docs/reports/codex-git-history-analysis.md](docs/reports/codex-git-history-analysis.md)：其它分析报告
- [docs/slides/mini_agent_roadmap.pptx](docs/slides/mini_agent_roadmap.pptx)：路线图演示文稿
- [sdk/python/README.md](sdk/python/README.md)：Python SDK 雏形使用说明
- [tools/plugins/README.md](tools/plugins/README.md)：外部 Python 插件目录说明与契约
