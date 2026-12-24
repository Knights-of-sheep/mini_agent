# Codex 开源项目编程语言与模块分布分析报告

> 分析对象：本仓库（openai/codex）主分支 `origin/main`
> 分析日期：2026-12-23
> 数据来源：`git ls-files` + `wc -l` 实测，命令见文末附录
> 用途：厘清多语言协作格局，为 `mini_agent` 扩展的选型与分层提供参考

---

## 0. 口径说明

- 统计范围：git 已跟踪文件（`git ls-files`），不含未跟踪的本地学习/实验目录。
- 行数口径：`wc -l` 累计各扩展名文件行数（含空行与注释，反映体量量级）。
- `codex-rs/` 是主代码树，含 129 个 crate；`sdk/` 是官方多语言 SDK；`.github/`、`scripts/` 为工程化脚本。

---

## 1. 总览：多语言协作格局

| 语言 | 文件数 | 代码行数 | 定位 |
|---|---|---|---|
| **Rust** `.rs` | 6,151 | ~175,746 | 核心主体（99% 功能代码，129 个 crate） |
| **Python** `.py` | 205 | ~66,344 | SDK + CI/发布脚本 + skills 示例 |
| **TypeScript** `.ts` | 828 | ~12,542 | 协议类型生成 + TS SDK |
| **C** `.c` / `.h` | 7 + 5 | ~6,272 | 内嵌 Linux 沙箱（bubblewrap） |
| **Shell** `.sh` | 36 | ~5,335 | 构建/测试/发布脚本 |
| **SQL** `.sql` | 81 | ~945 | 状态持久化 schema 迁移 |
| **Protobuf** `.proto` | 3 | — | gRPC 服务接口 |

> 另有 1,844 个 `.snap`（Rust insta 快照测试，文件数第二，属测试资产非独立语言）、388 `.json`、201 `.toml`、222 `.bazel` + 30 `.bzl`（Bazel/Starlark 构建）、63 `.yml/.yaml`、9 `.ps1`（PowerShell）、35 `.patch` 等配置与数据文件。

**一句话概括**：
> **Rust 造产品，TypeScript/Python 做对外 SDK 与协议绑定，C 补 Linux 沙箱底层，SQL 管持久化，Protobuf 连内部服务，Shell/Bazel/Nix 管构建发布，SBPL/tmTheme 管平台策略与主题。**

---

## 2. 顶层目录分布

| 顶层目录 | 文件数 | 角色 |
|---|---|---|
| `codex-rs/` | 9,953 | Rust 主代码树（129 crate）+ 内嵌协议/脚本/主题/沙箱 |
| `.github/` | 129 | CI 工作流与发布脚本（Python/Shell） |
| `sdk/` | 125 | 官方多语言 SDK（`python`、`python-runtime`、`typescript`） |
| `third_party/` | 94 | 第三方依赖（含 V8 链接探针） |
| `scripts/` | 58 | 工程脚本 |
| `patches/` | 33 | 依赖补丁 |
| `tools/` | 31 | 辅助工具（含 Rust 工具） |
| `bazel/` | 28 | 构建规则 |
| `docs/` | 15 | 文档 |
| `codex-cli/` | 9 | CLI 相关脚本 |

---

## 3. 各语言功能与所在模块

### 3.1 Rust —— 整个产品主体

- **模块**：`codex-rs/` 下 129 个 crate，覆盖全部架构分层。
- **用途与分层映射**：

| 架构层 | 代表 crate |
|---|---|
| 入口 | `cli` |
| 前端 | `tui`、`exec`、`tui2` |
| 服务层 | `app-server` |
| 契约 | `protocol`、`app-server-protocol`、`tools`、`codex-api` |
| 大脑 | `core`（循环/客户端/工具编排）、`codex-client` |
| 护栏 | `sandboxing`、`windows-sandbox-rs` |
| 持久化 | `state`、`thread-store`、`rollout` |
| 扩展 | `core-plugins`、`hooks`、`skills`、`codex-mcp`、`rmcp-client` |
| 执行后端 | `exec-server`、`unified-exec` |

- **为什么选它**：性能、内存安全、跨平台系统级能力（进程管理、沙箱、网络）。

### 3.2 TypeScript —— 协议契约 + 外部 SDK

用途完全分两块：

1. **自动生成的协议类型**（804 个中 802 个）：`codex-rs/app-server-protocol/schema/typescript/*.ts`（如 `AgentMessageInputContent.ts`、`ApplyPatchApprovalParams.ts`），由 Rust 协议定义生成，供外部客户端（IDE 插件、Web 前端）按类型对接 app-server 的 JSON-RPC 事件。
2. **官方 TS SDK**：`sdk/typescript/src/`（`codex.ts`、`codexOptions.ts`、`events.ts`、`exec.ts`、`index.ts`）+ `samples/`，供 JS/TS 开发者嵌入 Codex。

> 另各有 1 个 `.ts` 位于 `codex-rs/tui/tests` 与 `codex-rs/skills/src`（测试/技能资源）。

### 3.3 Python —— SDK、工程脚本、技能示例

三块职责：

1. **官方 Python SDK**（`sdk/python/src/openai_codex/`，21 个源文件）：`client.py`、`async_client.py`、`api.py`、`_run.py`、`_sandbox.py`、`_approval_mode.py` 等，是 Rust 核心的 Python 绑定；另有 `sdk/python-runtime/`（打包运行时）与 `sdk/python/examples/`（32 个示例）。
2. **CI / 发布 / 运维脚本**：`.github/scripts/`（36 个，含 `releases.py`、`run_bazel.py`、`macos-signing/*`、`rusty_v8_bazel.py`、`publish_r2_release.py`）+ `scripts/`（38 个）。
3. **skills 内置示例脚本**：`codex-rs/skills/src/assets/samples/` 下如 `image_gen.py`、`remove_chroma_key.py`、`init_skill.py`、`quick_validate.py`、`statusline.py`、`install-skill-from-github.py`——技能包自带的可执行工具；以及 `windows-sandbox-rs/sandbox_smoketests.py` 沙箱冒烟测试。

### 3.4 C —— 内嵌的 Linux 沙箱实现

- **模块**：`codex-rs/vendor/bubblewrap/*.c`（`bubblewrap.c`、`bind-mount.c`、`network.c`、`utils.c`、测试工具）+ `codex-rs/bwrap/config.h`
- **用途**：Linux 下基于用户命名空间（user namespace）与 seccomp 的容器化沙箱底层；Rust `sandboxing` crate 通过 FFI 调用它隔离命令执行。
- 另 1 个 `third_party/v8/native_windows_link_probe.c` 为 Windows 链接探针。

### 3.5 SQL —— 状态持久化的数据库迁移

- **模块**：`codex-rs/state/migrations/`（64 个）+ `thread_history_migrations`(9) / `queue_migrations`(2) / `memory_migrations`(2) / `logs_migrations`(2) / `goals_migrations`(2)
- **用途**：SQLite 表结构与版本迁移，支撑会话历史、队列、记忆、日志、目标等持久化（对应 `state` crate）。

### 3.6 Protobuf —— 内部 gRPC 服务接口

| 文件 | 用途 |
|---|---|
| `codex-rs/code-mode-protocol/src/grpc/codex.code_mode.v1.proto` | code-mode 协议 |
| `codex-rs/config/src/thread_config/proto/codex.thread_config.v1.proto` | 线程配置 |
| `codex-rs/exec-server/src/proto/codex.exec_server.relay.v1.proto` | exec-server relay |

### 3.7 Shell / PowerShell —— 构建、测试、发布

- **模块**：`codex-rs/`、`scripts/`、`.github/`、`codex-cli/`
- **用途**：编译打包、测试启动器、CI 流程、安装脚本；`.ps1`（9 个）用于 Windows 侧。

---

## 4. 领域特定语言与配置（非通用编程语言，但承担关键功能）

| 类型 | 模块 | 用途 |
|---|---|---|
| **Seatbelt 策略** `.sbpl`（4） | `sandboxing/src/seatbelt_*_policy.sbpl` | macOS 沙箱策略（文件读写、网络、偏好） |
| **tmTheme** `.tmTheme`（6） | `tui/assets/themes/`（`ada`/`babbage`/`curie`/`cushman`/`dali`/`davinci`） | TUI 语法高亮配色主题 |
| **Bazel/Starlark** `.bazel`/`.bzl`（252） | `codex-rs/`（182 个 BUILD）、`bazel/`、`third_party/` | 大规模可复现构建 |
| **Nix** `.nix`（2） | `flake.nix`、`codex-rs/default.nix` | 声明式构建环境 |

---

## 5. 结论与对 `mini_agent` 扩展的启发

1. **单一主语言 + 受限辅助语言**：Rust 承载全部核心逻辑，其它语言只做「对外绑定（TS/Python SDK）、系统底层（C 沙箱）、数据（SQL）、接口（Protobuf）、工程化（Shell/Bazel/Nix）」，边界清晰。
2. **契约驱动的多语言一致性**：`app-server-protocol` 用 Rust 定义、生成 800+ TypeScript 类型，保证跨语言客户端与服务端类型一致——对应我们 roadmap 的「契约先行」原则。
3. **沙箱是跨语言重投入区**：Linux 用 C（bubblewrap）、macOS 用 SBPL、Windows 用 `windows-sandbox-rs`，说明强隔离需要深入各平台原生机制（对应 roadmap P1 护栏）。
4. **对 mini_agent 的映射**：
   - 核心循环/工具/客户端继续用 Python（对应 Rust 主体）即可；
   - P3 服务化时可借鉴「先定契约、再生成多语言 SDK」思路；
   - P1 若要 Linux 强隔离，本质与 codex 用 C/bubblewrap 解决的是同一问题。

---

## 附录：核心采集命令

```bash
cd /home/guojifang/Documents/experiment/github-agent/codex
git ls-files | sed -n 's/.*\.\([^./]*\)$/\1/p' | sort | uniq -c | sort -rn | head -40
git ls-files | awk -F/ '{print $1}' | sort | uniq -c | sort -rn | head -20
for ext in rs ts py c h sh sql; do
  git ls-files "*.${ext}" | xargs -r wc -l | tail -1
done
git ls-files "codex-rs/*.ts" | awk -F/ '{print $2"/"$3}' | sort | uniq -c | sort -rn
git ls-files "*.c" "*.h" "*.proto" "*.sql" "*.sbpl" "*.tmTheme" "*.nix"
```
