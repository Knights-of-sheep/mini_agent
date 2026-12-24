"""跨平台定位 `mini_agent` 可执行文件（镜像 codex `codex_cli_bin` 思路）。"""

from __future__ import annotations

import os
import shutil
from pathlib import Path

ENV_BIN = "MINI_AGENT_BIN"


def exe_name() -> str:
    return "mini_agent.exe" if os.name == "nt" else "mini_agent"


def _search_repo_targets(start: Path, name: str) -> Path | None:
    """从给定目录向上查找 `target/release/<bin>` 或 `target/debug/<bin>`。"""
    resolved = start.resolve()
    candidates = [resolved, *resolved.parents]
    for base in candidates[:6]:
        for profile in ("release", "debug"):
            candidate = base / "target" / profile / name
            if candidate.is_file():
                return candidate
    return None


def resolve_binary(bin_path: str | Path | None = None) -> Path:
    """按优先级解析 `mini_agent` 二进制路径：

    1. 显式传入的 `bin_path`
    2. 环境变量 `MINI_AGENT_BIN`
    3. 预留随包目录 `<package_dir>/bin/<exe_name>`（对齐 codex `python-runtime`）
    4. 源码仓库构建产物 `target/release/<exe_name>` → `target/debug/<exe_name>`
    5. 系统 `PATH` 中的 `mini_agent`
    """
    name = exe_name()

    if bin_path is not None:
        explicit = Path(bin_path)
        if explicit.is_file():
            return explicit
        raise FileNotFoundError(f"显式指定的 mini_agent 可执行文件不存在：{explicit}")

    env_val = os.environ.get(ENV_BIN, "").strip()
    if env_val:
        env_path = Path(env_val)
        if env_path.is_file():
            return env_path
        raise FileNotFoundError(
            f"环境变量 {ENV_BIN} 指向的 mini_agent 可执行文件不存在：{env_path}"
        )

    package_dir = Path(__file__).resolve().parent
    bundled = package_dir / "bin" / name
    if bundled.is_file():
        return bundled

    for anchor in (package_dir, Path.cwd()):
        found = _search_repo_targets(anchor, name)
        if found is not None:
            return found

    which_path = shutil.which("mini_agent")
    if which_path is not None:
        return Path(which_path)

    raise FileNotFoundError(
        f"未找到可执行文件 {name}。请先在仓库根目录运行 `cargo build --offline`，"
        f"或通过参数 bin_path / 环境变量 {ENV_BIN} 指定路径。"
    )
