"""菜单声明：echo 工具（对应 codex 的 handlers/*_spec.rs）。

插件契约：作为子进程运行时把 create_tool() 的 JSON 打印到 stdout（菜单），
由 Rust 核心通过 subprocess + JSON 装配。仅用标准库，零核心依赖。
"""
import json


def create_tool() -> dict:
    return {
        "name": "echo",
        "description": "原样回显传入的文本。用于验证工具调用链路是否通畅。",
        "parameters": {
            "type": "object",
            "properties": {"text": {"type": "string", "description": "要回显的文本"}},
            "required": ["text"],
        },
    }


if __name__ == "__main__":
    print(json.dumps(create_tool(), ensure_ascii=False))
