# Agent 开发常用工具命令手册（Linux / Windows）

> 适用范围：`mini_agent` 及通用 AI Agent 开发、调试、容器化与跨平台排错。
> 所有命令均按 **Linux (bash/zsh)** 与 **Windows PowerShell** 对照给出；`mini_agent` 项目相关命令默认在仓库根目录执行。

---

## 1. Cargo & Rust 工具链

### 1.1 `mini_agent` 离线常用命令

依赖已缓存于 `~/.cargo/registry`，**统一加 `--offline` 断网即可编译**。

| 命令 | 作用 |
|---|---|
| `cargo build --offline` | 编译 debug 版（Linux: `target/debug/mini_agent`；Windows: `target\debug\mini_agent.exe`） |
| `cargo build --offline --release` | 编译 release 版（优化、体积更小） |
| `cargo check --offline` | 只做类型检查，不生成二进制，最快 |
| `cargo run --offline -- <参数>` | 编译并运行；**`--` 之后的参数才传给程序** |
| `cargo test --offline` | 运行单元测试（覆盖内置工具、登记表、UTF-8 外部插件、JSON 契约） |
| `cargo clippy --offline --all-targets -- -D warnings` | 严格静态检查，零告警门禁（需安装 `clippy` 组件） |
| `cargo fmt --check` | 检查代码格式是否符合 rustfmt 规范（需安装 `rustfmt` 组件） |
| `cargo tree --offline` | 查看依赖树（仅 `ureq` / `serde` / `serde_json` 及其传递依赖） |
| `cargo metadata --offline --no-deps --format-version 1` | 输出包元数据 JSON，便于脚本读取 |
| `cargo clean` | 删除 `target/` 构建产物，下次从零重编 |

直接运行已编译的二进制（跳过 cargo 启动开销）：

```bash
# Linux / macOS
./target/debug/mini_agent --list-tools
./target/release/mini_agent --list-tools --json
```

```powershell
# Windows PowerShell
.\target\debug\mini_agent.exe --list-tools
.\target\release\mini_agent.exe --list-tools --json
```

### 1.2 工具链管理、依赖审计与提速

```bash
# 查看已安装工具链与当前默认 toolchain
rustup show
rustc --version
cargo --version

# 补齐常用检查/格式化组件（本机若缺失 rustfmt / clippy 可执行）
rustup component add rustfmt clippy

# 查看与添加交叉编译目标（纯 Rust 依赖可配合 cargo-zigbuild / cross）
rustup target list --installed
rustup target add x86_64-unknown-linux-musl

# 供应链与漏洞审计（按需安装：cargo install cargo-deny --locked）
cargo deny check advisories bans licenses
```

> **Windows 构建提速建议**：将项目 `target\` 目录加入 Windows 安全中心的「排除项」，可避免实时杀毒扫描大量中间文件（常见提速 2–5 倍）。
>
> **Windows 找不到 `gcc.exe` 时**：本机 Rust 使用 `x86_64-pc-windows-gnu` 工具链，`ring` 的构建脚本需要 MinGW 的 `gcc.exe`，来自 MSYS2 的 `ucrt64\bin` 目录（已登记在用户 PATH 首项）。
>
> **如果 `gcc.exe` 报 `ToolExecError` / 静默 exit 1**：这是 DLL 抢占，不是缺工具。`cc1.exe` 位于 `ucrt64\lib\gcc\x86_64-w64-mingw32\<ver>\`，其依赖的 `libwinpthread-1.dll` 等运行库在 `ucrt64\bin`，不在自身目录，Windows 只能回落到 PATH 查找——若 conda 环境排在前面，同名旧版 DLL 会被抢先加载，`cc1.exe` 随即崩溃。
>
> 本机已做根治处理：把 `cc1.exe` 所需的 7 个运行库（`libgmp-10.dll`、`libisl-23.dll`、`libmpc-3.dll`、`libmpfr-6.dll`、`libwinpthread-1.dll`、`libz-1.dll`、`libzstd.dll`）复制到 `cc1.exe` 同目录，Windows 优先加载同目录 DLL，从此与 PATH 顺序无关，`conda activate` 前后都能正常编译。**升级 MSYS2 的 gcc 包后需重新复制**（版本目录名会变）。
>
> ```powershell
> # 定位 MSYS2 根目录并验证 gcc 是否正常（正常应输出预处理结果并 exit 0）
> $gcc = (Get-Command gcc -ErrorAction SilentlyContinue).Source
> & $gcc -E .\tmp.c; $LASTEXITCODE
>
> # gcc 升级后重新执行固化（把 <ver> 换成实际版本号）
> $gccDir = Split-Path (Split-Path $gcc)   # ...\ucrt64\bin
> $dst = Join-Path (Split-Path $gccDir) "lib\gcc\x86_64-w64-mingw32\<ver>"
> 'libgmp-10.dll','libisl-23.dll','libmpc-3.dll','libmpfr-6.dll','libwinpthread-1.dll','libz-1.dll','libzstd.dll' |
>   ForEach-Object { Copy-Item (Join-Path $gccDir $_) (Join-Path $dst $_) -Force }
> ```
>
> **若误切到 MSVC 工具链**：本机未安装 Visual Studio，`x86_64-pc-windows-msvc` 缺少 `link.exe` 与 Windows SDK，会退化命中 MSYS2 `usr\bin` 下的 coreutils `link.exe` 而报 `link: extra operand`。切回即可：
>
> ```powershell
> rustup default stable-x86_64-pc-windows-gnu
> rustup show            # 确认 active-toolchain 为 stable-x86_64-pc-windows-gnu
> ```

### 1.3 运行场景速查（按场景选命令）

`mini_agent` 的可执行文件为 Linux `target/debug/mini_agent`（或 `target/release/mini_agent`）、Windows `target\debug\mini_agent.exe`（或 `target\release\mini_agent.exe`）。**用 `cargo run` 时 `--` 之后的参数才传给程序**；已编译好的二进制可直接运行，省去 cargo 启动开销。

| 场景 | Linux / macOS | Windows PowerShell | 要点 |
|---|---|---|---|
| 自检：看模型、目录与已加载工具 | `cargo run --offline -- --list-tools` | `.\target\debug\mini_agent.exe --list-tools` | 不连模型，先确认配置与工具装配 |
| 自检：结构化工具清单 | `cargo run --offline -- --list-tools --json` | `.\target\debug\mini_agent.exe --list-tools --json \| python -m json.tool` | 输出 `ListToolsResult`，供脚本解析 |
| 日常问答（人类可读） | `cargo run --offline -- "激光切割机的库存是多少？"` | `.\target\release\mini_agent.exe "激光切割机的库存是多少？"` | 过程日志与最终答案均打印到控制台 |
| 脚本 / SDK 集成（JSON 契约） | `cargo run --offline -- --json "库存是多少？" 2>/dev/null \| jq -r '.answer'` | `.\target\release\mini_agent.exe --json "库存是多少？" 2>$null \| python -c "import sys,json;print(json.load(sys.stdin)['answer'])"` | `--json` 时过程日志写 `stderr`，`stdout` 只有纯 UTF-8 JSON（`TurnResult`） |
| 临时换模型或系统指令 | `cargo run --offline -- --model qwen3:4b-instruct --instructions "只用英文回答" "你好"` | `.\target\release\mini_agent.exe --model qwen3:4b-instruct --instructions "只用英文回答" "你好"` | `--model` / `--instructions` 优先于环境变量与默认值 |
| 换 OpenAI 兼容后端（vLLM / 远程 API） | `AGENT_BASE_URL=http://127.0.0.1:8000/v1 AGENT_MODEL=my-model cargo run --offline -- "你好"` | `$env:AGENT_BASE_URL="http://127.0.0.1:8000/v1"; $env:AGENT_MODEL="my-model"; .\target\release\mini_agent.exe "你好"` | 端点发 `/chat/completions`，无需改代码重编译 |
| 换领域数据 / 指定外部插件与 Python | `cargo run --offline -- --data-dir ./data_other --plugin-dir ./plugins --python "$(command -v python3)" "你好"` | `.\target\release\mini_agent.exe --data-dir .\data_other --plugin-dir .\plugins --python (Get-Command python).Source "你好"` | 内置 `echo`/`lookup` 不依赖 Python；仅当 `--plugin-dir` 非空时才探测解释器；路径均相对项目根目录 |
| 调大请求超时（长思考 / 慢后端） | `AGENT_TIMEOUT=300 cargo run --offline -- "复杂问题"` | `$env:AGENT_TIMEOUT="300"; .\target\release\mini_agent.exe "复杂问题"` | 默认 `120` 秒 |
| 查看全部参数 | `cargo run --offline -- --help` | `.\target\release\mini_agent.exe --help` | 列出 `--model` / `--instructions` / `--data-dir` / `--plugin-dir` / `--python` / `--list-tools` / `--json` |

补充场景：

```bash
# 单独看某个测试的输出（调试内置工具 / JSON 契约时很有用）
cargo test --offline -- --nocapture

# 只列出全部单元测试名称
cargo test --offline -- --list
```

```powershell
# Windows PowerShell：让 CLI 输出与外部插件中文不乱码（与 §4.2 一致）
$env:PYTHONUTF8 = "1"
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()
```

> **目录搬迁后**：`src/config.rs` 按 `AGENT_DATA_DIR` / `AGENT_PLUGIN_DIR` → 可执行文件向上两级 → 编译期 `CARGO_MANIFEST_DIR` 的顺序定位资源；把二进制与 `data/`、`tools/plugins/` 一起拷走即可直接运行，无需重编译。

---

## 2. Ollama 本地模型管理与调试

### 2.1 模型生命周期命令

```bash
ollama list                                 # 查看本地已下载模型
ollama pull qwen3:4b-instruct               # 拉取 mini_agent 默认推荐模型（无长思考链）
ollama show qwen3:4b-instruct               # 查看模型参数、模板与上下文长度
ollama ps                                   # 查看当前加载进显存/内存的模型与 GPU 占比
ollama run qwen3:4b-instruct "只回复 OK"     # 交互或单次快速测试
ollama stop qwen3:4b-instruct               # 立即卸载模型、释放显存
ollama rm qwen3:4b                          # 删除不再需要的本地模型
```

### 2.2 常用环境变量

| 变量 | 示例值 | 作用 |
|---|---|---|
| `OLLAMA_MODELS` | `<模型目录绝对路径>`（如 Windows 的 `D:\OllamaModels`、Linux 的 `/data/ollama`） | 指定模型权重存放目录；此项是 Ollama 自身的配置，与项目目录无关 |
| `OLLAMA_HOST` | `127.0.0.1:11434` 或 `0.0.0.0:11434` | 服务监听地址（局域网/容器访问需改为 `0.0.0.0`） |
| `OLLAMA_KEEP_ALIVE` | `5m` / `30m` / `0` | 模型驻留显存时长（`0` 为用完立即卸载） |
| `OLLAMA_NUM_PARALLEL` | `1` / `2` | 并发推理槽位数（小显存显卡建议保持 `1`） |

> **Ollama 未启动导致 `请求模型失败：io: Connection refused`**：`ollama` 命令是客户端，模型服务需独立进程在监听 `11434`。
>
> ```powershell
> # 检查服务是否在监听（应输出 LocalAddress/LocalPort/OwningProcess）
> Get-NetTCPConnection -LocalPort 11434 -State Listen
>
> # 前台启动服务（调试用；Ctrl+C 停止）
> & "D:\Ollama\ollama.exe" serve
>
> # 后台启动服务
> Start-Process -FilePath "D:\Ollama\ollama.exe" -ArgumentList "serve" -WindowStyle Hidden
> ```
>
> Windows 版 `ollama serve` 无 `install` 子命令，可用注册表 Run 项实现登录自启（当前用户级，免管理员权限）：
>
> ```powershell
> $rk = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("SOFTWARE\Microsoft\Windows\CurrentVersion\Run", $true)
> $rk.SetValue("Ollama", '"D:\Ollama\ollama.exe" serve', [Microsoft.Win32.RegistryValueKind]::String)
> $rk.Close()
> ```
>
> 注意 `OLLAMA_MODELS` 必须对服务进程可见：写入用户环境变量后需重新登录（或重启服务）才会生效。

### 2.3 API 连通性与思考模式调试

```bash
# Linux / macOS：查看本地模型列表与当前运行状态
curl -s http://127.0.0.1:11434/api/tags
curl -s http://127.0.0.1:11434/api/ps

# 调试带思考链的 Qwen3 模型时，可在提示词中加入 /no_think 跳过长推理
ollama run qwen3:4b "你好 /no_think"
```

```powershell
# Windows PowerShell
Invoke-RestMethod http://127.0.0.1:11434/api/tags | ConvertTo-Json -Depth 4
Invoke-RestMethod http://127.0.0.1:11434/api/ps | ConvertTo-Json -Depth 4
```

---

## 3. Docker 容器化与 Agent 沙箱

### 3.1 镜像与容器常用命令

```bash
docker version                              # 检查客户端与守护进程
docker images                               # 查看本地镜像
docker build -t mini-agent:dev .            # 构建镜像
docker run --rm -it mini-agent:dev          # 前台交互运行，退出即清理
docker run -d --name agent-svc -p 8080:8080 mini-agent:dev   # 后台运行并映射端口

docker ps                                   # 查看运行中容器
docker ps -a                                # 查看全部容器（含已退出）
docker logs -f agent-svc                    # 实时跟踪日志
docker exec -it agent-svc sh                # 进入容器调试
docker stats                                # 实时查看 CPU / 内存占用
docker stop agent-svc && docker rm agent-svc
docker system prune -f                      # 清理悬空镜像与已停止容器
```

### 3.2 访问宿主机 Ollama 与 GPU 透传

```bash
# Linux 容器内访问宿主机 11434 端口（宿主机 Ollama 需监听 0.0.0.0:11434）
docker run --rm -it \
  --add-host=host.docker.internal:host-gateway \
  -e AGENT_BASE_URL=http://host.docker.internal:11434/v1 \
  mini-agent:dev

# 透传 NVIDIA GPU（需安装 nvidia-container-toolkit）
docker run --rm --gpus all nvidia/cuda:12.4.1-base-ubuntu22.04 nvidia-smi
```

### 3.3 Agent 工具执行最小权限沙箱参考

隔离运行不可信命令或插件脚本时，可参考以下最小权限参数：

```bash
docker run --rm \
  --read-only \
  --tmpfs /tmp:size=64m \
  --network none \
  --memory 512m \
  --cpus 1.0 \
  --pids-limit 64 \
  -v "$(pwd)/data:/data:ro" \
  python:3.12-slim python /sandbox/script.py
```

### 3.4 Docker Compose

```bash
docker compose up -d                        # 后台启动多服务（如 Agent + Qdrant + Postgres）
docker compose ps                           # 查看服务状态
docker compose logs -f                      # 聚合查看日志
docker compose down                         # 停止并移除容器与网络
```

---

## 4. Python / uv / Conda（SDK 与外部插件）

### 4.1 `mini_agent` Python SDK 运行与测试

```bash
# Linux / macOS（若系统只有 python3 请替换 python）
python3 sdk/python/examples/quickstart.py --list-tools
python3 -m unittest discover -s sdk/python/tests -v
PYTHONPATH=sdk/python/src python3 -c "from mini_agent_sdk import MiniAgent; print(MiniAgent().list_tools().tools[0].name)"
```

```powershell
# Windows PowerShell
python sdk/python/examples/quickstart.py --list-tools
python -m unittest discover -s sdk/python/tests -v
$env:PYTHONPATH = "sdk/python/src"; python -c "from mini_agent_sdk import MiniAgent; print(MiniAgent().list_tools().tools[0].name)"

# 指向 release 二进制（SDK 通过 --json 子进程调用它，默认探测 debug 产物）
# 在项目根目录执行，用相对路径即可
$env:MINI_AGENT_BIN = ".\target\release\mini_agent.exe"
python sdk/python/examples/quickstart.py --list-tools
```

### 4.2 强制 UTF-8（Windows 防乱码必备）

```powershell
$env:PYTHONUTF8 = "1"
$env:PYTHONIOENCODING = "utf-8"
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()
```

### 4.3 `uv` 与 Conda 常用命令

```bash
# uv（推荐的现代 Python 包与脚本管理）
uv --version
uv venv .venv                               # 创建轻量虚拟环境
uv pip install pytest ruff                  # 极速安装包
uv run --script my_plugin.py                # 运行带 PEP 723 内联依赖的单文件脚本

# Conda 环境查看与切换
conda env list
conda activate base
```

定位真实解释器路径（用于排查 `AGENT_PYTHON`）：

```bash
# Linux / macOS
which python3 && python3 -c "import sys; print(sys.executable, sys.version)"
```

```powershell
# Windows PowerShell
Get-Command python, python3, py -ErrorAction SilentlyContinue | Format-Table Name, Source -AutoSize
python -c "import sys; print(sys.executable, sys.version)"
```

---

## 5. HTTP / JSON / SSE 接口联调

### 5.1 `curl` 调 OpenAI 兼容接口与 SSE 流式

```bash
# Linux / macOS（Windows PowerShell 请使用 curl.exe 避免触发 Invoke-WebRequest 别名）
curl -s http://127.0.0.1:11434/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"qwen3:4b-instruct","messages":[{"role":"user","content":"只回复OK"}],"stream":false}'

# SSE 流式调试（加 -N 关闭输出缓冲）
curl -N -s http://127.0.0.1:11434/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"qwen3:4b-instruct","messages":[{"role":"user","content":"数到5"}],"stream":true}'
```

### 5.2 Windows PowerShell 原生 UTF-8 请求

```powershell
$body = '{"model":"qwen3:4b-instruct","messages":[{"role":"user","content":"只回复OK"}],"stream":false}'
$bytes = [System.Text.Encoding]::UTF8.GetBytes($body)
$resp = Invoke-RestMethod -Uri 'http://127.0.0.1:11434/v1/chat/completions' `
  -Method Post -ContentType 'application/json; charset=utf-8' -Body $bytes -TimeoutSec 30
$resp.choices[0].message.content
```

### 5.3 校验与提取 `mini_agent --json` 输出

```bash
# 使用 jq 提取工具名（Linux / 已装 jq 的 Windows）
cargo run --offline -- --list-tools --json | jq '.tools[].name'

# 无 jq 时使用 Python 标准库格式化
cargo run --offline -- --list-tools --json | python -m json.tool

# 过程日志写 stderr、纯 JSON 写 stdout：提取最终答案与工具调用轨迹
cargo run --offline -- --json "激光切割机的库存是多少？" 2>/dev/null | jq -r '.answer'
cargo run --offline -- --json "激光切割机的库存是多少？" 2>/dev/null | jq '.steps, .tool_invocations'
```

```powershell
# Windows PowerShell：单独保留过程日志，stdout 只做 JSON 解析
.\target\release\mini_agent.exe --json "激光切割机的库存是多少？" 2>agent.log | python -c "import sys,json;d=json.load(sys.stdin);print(d['answer'])"
Get-Content agent.log
```

---

## 6. GPU、端口与进程排查

### 6.1 NVIDIA GPU 监控

```bash
nvidia-smi                                  # 查看显卡、显存与运行进程
nvidia-smi -l 1                             # 每秒刷新一次
nvidia-smi --query-gpu=name,memory.total,memory.used,utilization.gpu --format=csv
```

### 6.2 端口占用与进程清理

```bash
# Linux / macOS
ss -tulpn | grep 11434
lsof -i :11434
ps aux | grep -E 'ollama|mini_agent'
kill <PID>                                  # 强制结束用 kill -9 <PID>
```

```powershell
# Windows PowerShell
Get-NetTCPConnection -LocalPort 11434 -ErrorAction SilentlyContinue | Select-Object LocalAddress, LocalPort, State, OwningProcess
Get-Process -Name ollama, mini_agent -ErrorAction SilentlyContinue | Format-Table Id, ProcessName, WorkingSet64 -AutoSize
Stop-Process -Id <PID> -Force
```

---

## 7. Git 跨平台协作常用命令

```bash
git status -s                               # 精简状态视图
git diff                                    # 查看工作区改动
git diff --stat                             # 只看改动文件统计
git switch -c feat/my-change                # 创建并切换新分支
git stash push -m "wip" && git stash pop    # 暂存/恢复未提交改动

# 跨平台中文文件名与行尾规范排查
git config --global core.quotepath false    # 让 git status 正常显示中文路径
git check-attr -a README.md                 # 查看 .gitattributes 生效的行尾策略
```
