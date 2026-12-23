"""做法实现：echo 工具（对应 codex 的 handlers/*.rs）。

插件契约：从 stdin 读 JSON 参数，调用 handle(**kwargs)，把结果打印到 stdout。
argv[1] 为 data 目录（本插件不用）；仅用标准库，零核心依赖。
"""
import json
import sys
from typing import Any


def handle(text: str = "", **_: Any) -> str:
    return f"echo: {text}"


if __name__ == "__main__":
    args = json.loads(sys.stdin.read() or "{}")
    print(handle(**args), end="")
