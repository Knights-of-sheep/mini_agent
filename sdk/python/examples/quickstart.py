"""mini_agent Python SDK 最小示例（支持 Linux 与 Windows）。

运行：
    python sdk/python/examples/quickstart.py --list-tools
    python sdk/python/examples/quickstart.py "激光切割机的库存是多少？"
"""

from __future__ import annotations

import sys
from pathlib import Path

_SRC = Path(__file__).resolve().parents[1] / "src"
if str(_SRC) not in sys.path:
    sys.path.insert(0, str(_SRC))

from mini_agent_sdk import MiniAgent  # noqa: E402


def main(argv: list[str]) -> int:
    with MiniAgent() as agent:
        if not argv or argv[0] == "--list-tools":
            info = agent.list_tools()
            print(f"二进制：{agent.binary}")
            print(f"模型：{info.model} @ {info.base_url}")
            print(f"数据目录：{info.data_dir}")
            print(f"插件目录：{info.plugin_dir}")
            print("已加载工具：" + ", ".join(t.name for t in info.tools))
            for tool in info.tools:
                print(f"  - {tool.name}: {tool.description}")
            return 0

        question = " ".join(argv)
        result = agent.run(question)
        print(f"模型：{result.model}（共 {result.steps} 圈）")
        for inv in result.tool_invocations:
            print(f"  [第 {inv.step} 圈] {inv.call.name}({inv.call.arguments}) -> {inv.output.content}")
        print("\n最终答案：")
        print(result.answer)
        return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
