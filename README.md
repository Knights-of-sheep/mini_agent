# mini_agent：通用 Agent Demo（阶段性形态）

一个**最小但通用**的 Agent 实现：核心只有一条 agent loop 主干，工具来自插件目录，领域数据来自 `data/` 目录。用来对照理解 codex 的分层与运行骨架，而不是复刻 codex 的工程化机制。

> **当前 demo 状态是暂时的**，它是演进路线的**阶段 0**，不是最终形态。刻意只做骨架，是为了先把「输入 → 模型决策 → 调工具 → 回填 → 再决策 → 输出」这条主干吃透；随着语言与源码学习推进，会按「后期发展方向」逐层加厚，但骨架不推倒重来。

- **工具通用**：加工具 = 在 `tools/plugins/` 下加一个目录，不改任何核心代码。
- **数据通用**：核心与插件里都没有硬编码领域数据，换领域只改 `data/*.json`。
- **骨架对齐**：`docs/agent-loop-simple.drawio` 的 7 个节点（见「核心循环」）。
- **语言对标 codex**：Rust 写核心主体、Python 写插件脚本、JSON 管数据与契约（见「语言分工」）。

环境：`rustc/cargo`（实测 1.95）、`python3`（仅标准库，插件用）、`~/.cargo` 离线 crate 缓存；后端为任意 OpenAI 兼容的 Chat Completions API，默认本地 Ollama `qwen3:4b-instruct`。原 Python 版已备份至 `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-minimal-architecture/archive/mini_agent_py_v0/`。

---

## 语言分工（对标 codex 的多语言使用场景）

参照 `docs/codex-language-analysis.md`，codex 的分工是「Rust 造产品主体，Python 做脚本/SDK，JSON/TOML 管数据与配置」。本 demo 只做**语言替换、不新增模块**，把同样的分工映射到现有 3 类文件：

| 职责 | codex 语言场景 | mini_agent 语言 | 文件 |
|---|---|---|---|
| 入口 / 配置 / 契约 / 客户端 / 大脑循环 / 工具装配 | Rust 主体（`codex-rs/`） | **Rust** | `src/*.rs`、`Cargo.toml` |
| 工具菜单与做法（运行时加载的脚本） | Python skills 示例脚本 / SDK | **Python**（仅标准库） | `tools/plugins/*/{spec.py,handler.py}` |
| 领域数据与工具契约 | JSON 数据 / JSON-RPC | **JSON** | `data/*.json`、子进程 stdin/stdout |

Rust 核心与 Python 插件通过**子进程 + JSON** 通信（边界与 codex 的跨语言契约一致）：`spec.py` 打印菜单 JSON，`handler.py` 从 stdin 读参数 JSON、打印回执字符串。核心不 import 任何 Python 模块，插件也不 import 核心——双方只认 JSON 契约。

> **注意**：本次仅替换语言，行为与目录职责与 Python 版完全等价；TOML 配置、TypeScript 类型、C 沙箱、SQL 持久化等仍是后期方向，未引入。

---

## 快速开始

在 **`mini_agent/` 目录**下执行：

```bash
cd /home/guojifang/Documents/experiment/mini_agent

cargo run --offline -- --list-tools
cargo run --offline -- "激光切割机和工业相机的库存分别是多少？单价各是多少？"
```

`--list-tools` 输出示例：

```
模型：qwen3:4b-instruct @ http://127.0.0.1:11434/v1
插件目录：.../mini_agent/tools/plugins
已加载工具：echo, lookup
  - echo: 原样回显传入的文本。用于验证工具调用链路是否通畅。
  - lookup: ... 当前可用数据表：inventory。下表列出每张表里的记录名 ...
- inventory：激光切割机、工业相机、伺服电机
```

提问输出示例：

```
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

## Cargo 常用命令

均在本目录（`mini_agent/`）下执行。本项目依赖已缓存于 `~/.cargo/registry`，**统一加 `--offline` 断网即可编译**。

| 命令 | 作用 |
|---|---|
| `cargo build --offline` | 编译 debug 版，产物 `target/debug/mini_agent` |
| `cargo build --offline --release` | 编译 release 版（优化、体积更小），产物 `target/release/mini_agent` |
| `cargo check --offline` | 只做类型检查，不生成二进制，最快 |
| `cargo run --offline -- <参数>` | 编译并运行；**`--` 之后的参数才传给程序**（如 `cargo run --offline -- --list-tools`） |
| `cargo test --offline` | 运行单元测试（当前阶段 0 尚未写测试，会显示 `0 passed`） |
| `cargo clippy --offline` | Rust 静态检查（lint），发现常见写法问题 |
| `cargo fmt` | 按 rustfmt 规范格式化 `src/*.rs` |
| `cargo fmt --check` | 只检查格式是否符合规范，不改动文件 |
| `cargo tree --offline` | 查看依赖树（本项目仅 `ureq` / `serde` / `serde_json` 及其传递依赖） |
| `cargo metadata --offline --no-deps --format-version 1` | 输出包元数据 JSON（脚本化读取包名/版本/目标） |
| `cargo clean` | 删除 `target/` 构建产物，下次从零重编 |
| `cargo --version` / `rustc --version` | 查看工具链版本 |

直接运行已编译的二进制（跳过 cargo 启动开销）：

```bash
./target/debug/mini_agent --list-tools
./target/release/mini_agent "激光切割机的库存是多少？"
```

几个本项目特有的注意点：

- **`--` 不能省**：`cargo run --offline --list-tools` 会把 `--list-tools` 当成 cargo 自己的参数而报错；正确写法是 `cargo run --offline -- --list-tools`。
- **移动目录后要触发重编译**：`src/config.rs` 用 `env!("CARGO_MANIFEST_DIR")` 在**编译期**固化插件/数据目录路径。若整个文件夹被移动，`cargo build` 可能因源码未变而沿用旧路径，此时先 `touch src/main.rs` 再 `cargo build --offline` 刷新该常量（否则会报「已加载工具：（无）」）。
- **换后端可用环境变量**，不必改代码或重新编译：`AGENT_BASE_URL=... AGENT_MODEL=... cargo run --offline -- "你好"`。

---

## 命令行与配置

CLI 参数：

| 参数                             | 作用                                    |
| -------------------------------- | --------------------------------------- |
| `question`（位置参数，可多段） | 要问的问题；省略时可用 `--list-tools` |
| `--model`                      | 覆盖模型名                              |
| `--instructions`               | 覆盖系统指令（`base_instructions`）   |
| `--list-tools`                 | 打印已加载工具及其描述后退出，不连模型  |

环境变量（`src/config.rs::Config::default()` 读取）：

| 变量                   | 默认值                        | 作用                                |
| ---------------------- | ----------------------------- | ----------------------------------- |
| `AGENT_BASE_URL`     | `http://127.0.0.1:11434/v1` | 模型端点，发 `/chat/completions`  |
| `AGENT_MODEL`        | `qwen3:4b-instruct`         | 模型名（`--model` 优先）          |
| `AGENT_TIMEOUT`      | `120`                       | 请求超时秒数                        |
| `AGENT_INSTRUCTIONS` | 通用中文助理                  | 系统指令（`--instructions` 优先） |
| `AGENT_PLUGIN_DIR`   | `mini_agent/tools/plugins`  | 插件目录                            |
| `AGENT_DATA_DIR`     | `mini_agent/data`           | 领域数据目录（随包自包含）          |

换后端示例：

```bash
AGENT_BASE_URL=http://localhost:8000/v1 AGENT_MODEL=my-model cargo run --offline -- "你好"
```

---

## 目录结构与分层

```
mini_agent/
├── Cargo.toml / Cargo.lock   Rust 包清单（ureq + serde + serde_json，离线可编译）
├── README.md                 本文档
├── src/                      【Rust 核心主体，对标 codex-rs/】
│   ├── main.rs               入口层：解析参数 → 装配依赖 → run_turn（对应 cli/src/main.rs）
│   ├── config.rs             配置层：模型、目录、系统指令（对应 config crate）
│   ├── protocol.rs           契约层：ToolSpec / ToolCall / ToolOutput / Prompt + Display
│   ├── client.rs             客户端层：Prompt → 请求 → 响应（对应 core/src/client.rs）
│   ├── prompt.rs             大脑层：build_prompt 组装请求
│   ├── loop_.rs              大脑层：run_turn 主循环（对应 session/turn.rs）
│   └── tools/
│       ├── mod.rs
│       ├── loader.rs         插件发现与装配（对应 spec_plan.rs + core-plugins）
│       └── registry.rs       ToolRegistry：specs() 给菜单、dispatch() 执行点单
├── data/
│   └── inventory.json        简单测试数据：文件名即数据表名
└── tools/plugins/            【Python 脚本插件，对标 codex 的 Python skills 脚本】
    ├── echo/                 spec.py（菜单）+ handler.py（做法）：链路自检
    └── table_lookup/         spec.py + handler.py：通用查表，零领域数据
```

分层原则：每层只做一件事，**换模型只动客户端层，加工具只动插件目录，换领域只动 `data/`**。

`data/` 放在包内是为让 demo 自包含（拷走 `mini_agent/` 整个目录即可运行）；它仍是与代码分离的纯 JSON 数据，`AGENT_DATA_DIR` 可随时指向别处。

---

## 核心循环：对齐 `agent-loop-simple.drawio`

`src/loop_.rs` 的注释里逐节点标了图上的 id：

| 图节点          | 代码                                           | 做什么                                         |
| --------------- | ---------------------------------------------- | ---------------------------------------------- |
| `al_start`    | `run_turn()` 开头 `history = [用户问题]`   | 收到输入，初始化 history                       |
| `al_build`    | `src/prompt.rs::build_prompt()`              | history + 菜单(ToolSpec) → Prompt             |
| `al_model`    | `src/client.rs::ModelClient::stream()`       | 请求模型，消费响应                             |
| `al_decision` | `src/loop_.rs::parse_tool_calls()`           | 响应里有工具调用吗                             |
| `al_exec`     | `src/tools/registry.rs::dispatch()`          | 点单 → 执行 → 回执（ToolCall → ToolOutput） |
| `al_append`   | `src/loop_.rs` `history.push(tool 回执)`     | 回填历史 → 再转一圈                           |
| `al_end`      | `src/loop_.rs` `return reply["content"]`     | 无点单 → 返回最终答案                         |

一句话直觉：**工具执行完不等于任务结束**，回执必须先回填 history 再送模型看一次，模型才决定「继续点单」还是「给最终答案」——这就是 `loop` 循环存在的原因。

三份单据（`src/protocol.rs`，均实现 `Display` 格式化打印，对应 Python 版 `pretty()`）：

| 类型           | 类比   | 关键字段                                                                      |
| -------------- | ------ | ----------------------------------------------------------------------------- |
| `ToolSpec`   | 菜单   | `name` / `description` / `parameters`，`to_openai()` 转 function 定义 |
| `ToolCall`   | 点单   | `call_id` / `name` / `arguments`                                        |
| `ToolOutput` | 回执   | `call_id` / `content`                                                     |
| `Prompt`     | 订货单 | `input`（history）/ `tools` / `base_instructions`                       |

---

## 加一个工具（不改核心代码）

插件约定：**一个子目录 = 一个工具**，含两个 Python 脚本（仅标准库，不 import 核心）：

- `spec.py` 提供 `create_tool() -> dict`，`__main__` 把菜单 JSON 打印到 stdout（对应 codex 的 `handlers/*_spec.rs`）
- `handler.py` 提供 `handle(**kwargs) -> str`，`__main__` 从 stdin 读参数 JSON、把回执打印到 stdout（对应 `handlers/*.rs`）
- 两者都从 `sys.argv[1]` 接收 `data` 目录（`table_lookup` 用它扫表，`echo` 可忽略）

例：加一个 `now` 工具。

```bash
mkdir -p mini_agent/tools/plugins/now
```

`mini_agent/tools/plugins/now/spec.py`：

```python
import json


def create_tool() -> dict:
    return {
        "name": "now",
        "description": "获取当前日期与时间。当用户问现在几点时调用。",
        "parameters": {"type": "object", "properties": {}},
    }


if __name__ == "__main__":
    print(json.dumps(create_tool(), ensure_ascii=False))
```

`mini_agent/tools/plugins/now/handler.py`：

```python
import json
import sys
from datetime import datetime


def handle(**_: object) -> str:
    return datetime.now().strftime("%Y-%m-%d %H:%M:%S")


if __name__ == "__main__":
    args = json.loads(sys.stdin.read() or "{}")
    print(handle(**args), end="")
```

然后验证（不改核心代码；每次启动都会重新扫描插件目录）：

```bash
cargo run --offline -- --list-tools
cargo run --offline -- "现在几点？"
```

细节：

- 发现规则：`src/tools/loader.rs` 扫描 `AGENT_PLUGIN_DIR` 下所有子目录，跳过以 `.` 或 `_` 开头的；用 `python3 <插件>/spec.py <data_dir>` 取菜单 JSON。
- 单个插件出错只打印 `[plugin] 跳过 <路径>：<原因>`，不影响整体启动。
- `dispatch()` 对未知工具名、执行异常都转成 `ToolOutput` 回执给模型，不让 agent 崩掉。
- 工具名请勿重复：目录按名字排序加载，`specs()` 里会出现两个同名菜单，实际执行的是先匹配到的 `handler`。

---

## 换一个领域（只改数据）

`data/` 下每个 `.json` 是一张表，**文件名即表名**，内容形如 `{记录名: {字段: 值}}`：

```json
{
  "激光切割机": {"库存": 12, "单价(万)": 28.5, "仓库": "A"},
  "工业相机": {"库存": 47, "单价(万)": 1.2, "仓库": "B"}
}
```

换成设备台账、图书目录或任何别的领域，只要替换/新增 JSON 文件即可，`lookup` 工具的代码一个字都不用改。

### 菜单即发现

模型不知道磁盘上有什么，因此不能让它猜参数。`tools/plugins/table_lookup/spec.py` 的 `create_tool(data_dir)` 在**运行时扫描 `data/`**（data 目录由 Rust 核心经 `argv[1]` 传入），把可用表名和记录名直接写进工具自己的 `description`（菜单本来就发给模型），并要求 `name` 逐字一致、不要翻译。兜底：记录未命中且表很小时（记录数不超过 5），`handler.py` 回执整张表让模型自己认；表不存在时回执可用表名列表。

这样「有哪些表、表里有哪些记录」这类信息属于**运行时发现的能力描述**，不是硬编码在核心里的领域数据。

---

## 当前阶段边界：暂时不做什么

对齐的是**骨架**，不是 codex 的机制全集。以下是**暂时不做**，不是永远不做（放宽时机见「后期发展方向」）：

- 权限审批、沙箱、unified_exec 之类的执行边界
- 会话持久化、多轮 thread / turn 管理、事件流、TUI
- 流式增量渲染（请求发 `stream: False`，一次拿完整 assistant 消息）
- 插件的工具发现通道、MCP、Skills、多 Agent
- 循环最大圈数限制（当前是 `while True`，靠模型不再点单来结束）
- 自动化测试与工程化配置（当前靠 `--list-tools` 与实跑验收）

现阶段的改造请守住这个边界：新需求尽量在**插件目录**或**数据目录**解决，别往核心加通道。边界只在相应能力学到、且能给出可验收实作时才放宽。

---

## 后期发展方向

最终目标是**能独立改造/扩展 codex 与 mini_agent**；mini_agent 是沿途的练手靶子，会随 `codex-languages` 的 28 单元 A 档学习路线一起长大（目前 3/28，下一步 U4）。

| 阶段                          | 触发条件                                            | 演进内容                                                                                                                            | 对应 codex 概念                                                       |
| ----------------------------- | --------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| **阶段 0（当前）**      | 已达成                                              | 最小闭环：7 节点骨架 + 插件工具 + `data/` 外置；**核心已 Rust 化、插件 Python、数据 JSON（对标 codex 语言分工）**；实跑验收          | `agent-loop-simple.drawio`、`run_turn`、`codex-rs/` 多语言格局     |
| **阶段 1 工程化底线**   | Rust / Python 单元（U4 起 + U17b）                  | `loop` 改为最大圈数与总超时；结构化日志替代 println；错误分类与重试；单元测试覆盖 loader/registry/loop；环境变量升级为 `config.toml` | `config` crate、测试与 CI                                           |
| **阶段 2 能力扩展**     | 协议与数据格式单元（JSON/JSONL、JSON-RPC、TS 类型） | 多轮会话与 history 持久化；事件流替代 println 日志；`stream: True` 流式响应；工具审批与权限边界；插件依赖与版本约定                 | `thread`/`turn`、`SQ`/`EQ`、`ResponseEvent`、`sandboxing` |
| **阶段 3 对齐真实机制** | Rust / TypeScript / Bazel 单元（U17b / U19 / U22）  | 契约层加 schema 校验与显式类型；插件机制对齐 `core-plugins`/`spec_plan.rs`；MCP、Skills；引入 TS 类型 / C 沙箱 / SQL 持久化对照       | codex-rs 各 crate、Cargo/Bazel                                        |
| **阶段 4 反哺主线**     | 终验考核                                            | 把在 mini_agent 上练出的改造手法直接用到 codex 本身                                                                                 | 独立改造/扩展 codex                                                   |

演进原则（防止长歪）：

1. **主干不变**：drawio 的 7 个节点是稳定骨架，逐层加厚，不推倒重来；每个阶段都能继续用「组装请求 → 调模型 → 点单 → 回执 → 回填 → 再判断」解释运行过程。
2. **通用化底线不回退**：核心零领域数据、工具只从插件目录发现、领域数据只在 `data/` —— 这三条在任何阶段都保留。
3. **一次一层**：每次只加厚一层，且必须配可验收实作（跑通 + 自测/实作记录），同步更新 `学习手册.md`（见文末「相关文档」）与本 README。
4. **边界随能力放宽**：不为了「像 codex」而提前抄机制（曾把工具发现做成 5 层通道又删掉的教训见学习手册第 7 章）。

---

## 排错

| 现象                                                | 原因与处理                                                                  |
| --------------------------------------------------- | --------------------------------------------------------------------------- |
| `已加载工具：（无）`                              | `AGENT_PLUGIN_DIR` 指错，或插件目录名以 `_`/`.` 开头被跳过            |
| `[plugin] 跳过 xxx：spec.py 输出不是合法 JSON`   | 插件 `spec.py` 未打印菜单 JSON，或 `create_tool()` 契约不符           |
| 回执 `数据表不存在：xxx（当前可用表：inventory）` | 模型猜错表名；确认 `--list-tools` 打印的菜单里已列出正确表名              |
| 回执 `本表全部记录：...`                          | 模型把记录名翻译成英文或用别名；菜单已要求逐字一致，全表回执是兜底          |
| `请求模型失败` / 超时                             | 本地 Ollama 未启动，或改 `AGENT_BASE_URL`、`AGENT_TIMEOUT`              |
| 一直转圈不结束                                      | demo 无最大圈数；检查系统指令或换更强的模型                                 |

---

## 相关文档

本目录自带的副本（`docs/`）：

- `docs/agent-loop-simple.drawio`：最小 Agent Loop 流程图
- `docs/turn_flow.drawio`：turn 完整流程图
- `docs/codex-language-analysis.md`：codex 语言使用场景分析（本次语言对标的依据）
- `docs/mini_agent_codex_alignment_report.md`：mini_agent 与 codex 架构对齐及缺失清单
- `docs/codex-directory-architecture-analysis.md`、`docs/codex-git-history-analysis.md`、`docs/mini_agent_roadmap.pptx`：其它分析与路线图

以下位于 codex 仓库（mini_agent 已移出仓库，用绝对路径引用）：

- `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-minimal-architecture/学习手册.md` 第 7 章：最小骨架落地、通用化改造、demo 级边界、7 节点对照与实测记录
- `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-minimal-architecture/archive/mini_agent_py_v0/`：语言替换前的纯 Python 版完整备份
- `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-minimal-architecture/state.json`：该主题的学习状态
- `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-languages/学习方案.md`：28 单元 A 档学习路线（决定「后期发展方向」各阶段的推进节奏）
- `/home/guojifang/Documents/experiment/github-agent/codex/my_learning/codex-languages/state.json`：语言学习进度（当前 3/28，下一步 U4）
