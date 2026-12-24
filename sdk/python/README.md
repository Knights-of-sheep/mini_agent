# mini_agent Python SDK（雏形）

对标 `codex` 的 `sdk/python` 分层，通过 `mini_agent --json` 稳定契约调用 Rust 核心。纯标准库实现（Python >= 3.10，零第三方依赖），同时支持 **Linux** 与 **Windows**。

## 快速运行

先在仓库根目录构建 Rust 二进制：

```bash
cargo build --offline
```

然后运行示例（Windows 与 Linux 命令通用，Linux 若无 `python` 请用 `python3`）：

```bash
python sdk/python/examples/quickstart.py --list-tools
python sdk/python/examples/quickstart.py "激光切割机的库存是多少？"
```

## 二进制查找优先级

1. 显式传入 `MiniAgent(bin_path=...)`
2. 环境变量 `MINI_AGENT_BIN`
3. 预留随包目录 `mini_agent_sdk/bin/{mini_agent|mini_agent.exe}`（未来对齐 codex `python-runtime`）
4. 源码仓库构建产物 `target/release/` → `target/debug/`
5. 系统 `PATH` 中的 `mini_agent`

## 运行测试

```bash
python -m unittest discover -s sdk/python/tests -v
```

> 说明：当前为契约先行的极薄雏形（单轮 `run()` + `list_tools()`）；后续阶段 2/3 引入多轮 `thread/turn` 与事件流后，再平滑扩展为对齐 codex 的完整 SDK。
