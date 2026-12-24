# 外部 Python 插件目录（可选）

基础工具 `echo` 与 `lookup` 已迁移为 **Rust 内置实现**（见 `src/tools/builtins/`），无需 Python 即可在 Linux 与 Windows 上直接运行。

本目录保留作为**可选外部扩展入口**：

- 目录为空时，`mini_agent` 不会探测或启动 Python；
- 新增子目录 `<插件名>/`（跳过 `.` 或 `_` 开头项），放置 `spec.py` 与 `handler.py`，即可通过「子进程 + JSON」契约热插拔扩展工具；
- 宿主机可用 Python 由 `src/tools/python.rs` 跨平台解析（支持 `AGENT_PYTHON` / `--python`、随包 `runtime/python/`、Windows `python` / `py -3` / `python3`、Linux `python3` / `python`），并强制注入 `PYTHONUTF8=1` 避免中文乱码；
- 若外部插件的 `name` 与内置工具重名，会被跳过并输出告警到 `stderr`。
