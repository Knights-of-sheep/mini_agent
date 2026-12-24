"""`mini_agent_sdk` 单元测试与本地二进制集成测试（纯标准库 unittest）。"""

from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

_SRC = Path(__file__).resolve().parents[1] / "src"
if str(_SRC) not in sys.path:
    sys.path.insert(0, str(_SRC))

from mini_agent_sdk import (  # noqa: E402
    ENV_BIN,
    ListToolsResult,
    MiniAgent,
    MiniAgentError,
    TurnResult,
    exe_name,
    resolve_binary,
)


class RuntimeResolutionTests(unittest.TestCase):
    def test_exe_name_matches_platform(self) -> None:
        expected = "mini_agent.exe" if os.name == "nt" else "mini_agent"
        self.assertEqual(exe_name(), expected)

    def test_explicit_path_priority_and_missing_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / exe_name()
            fake.write_bytes(b"")
            self.assertEqual(resolve_binary(fake), fake)

            missing = Path(tmp) / "does_not_exist"
            with self.assertRaises(FileNotFoundError):
                resolve_binary(missing)

    def test_env_var_override(self) -> None:
        old = os.environ.get(ENV_BIN)
        try:
            with tempfile.TemporaryDirectory() as tmp:
                fake = Path(tmp) / exe_name()
                fake.write_bytes(b"")
                os.environ[ENV_BIN] = str(fake)
                self.assertEqual(resolve_binary(), fake)
        finally:
            if old is None:
                os.environ.pop(ENV_BIN, None)
            else:
                os.environ[ENV_BIN] = old


class ModelParsingTests(unittest.TestCase):
    def test_turn_result_from_dict(self) -> None:
        result = TurnResult.from_dict(
            {
                "answer": "库存为 12 台",
                "steps": 2,
                "model": "qwen3:4b",
                "tool_invocations": [
                    {
                        "step": 1,
                        "call": {
                            "call_id": "c1",
                            "name": "lookup",
                            "arguments": {"table": "inventory", "name": "激光切割机"},
                        },
                        "output": {"call_id": "c1", "content": "库存=12"},
                    }
                ],
                "error": None,
            }
        )
        self.assertEqual(result.answer, "库存为 12 台")
        self.assertEqual(result.steps, 2)
        self.assertEqual(len(result.tool_invocations), 1)
        self.assertEqual(result.tool_invocations[0].call.name, "lookup")
        self.assertEqual(result.tool_invocations[0].output.content, "库存=12")
        self.assertIsNone(result.error)

    def test_list_tools_result_from_dict(self) -> None:
        info = ListToolsResult.from_dict(
            {
                "model": "qwen3:4b",
                "base_url": "http://127.0.0.1:11434/v1",
                "data_dir": "/data",
                "plugin_dir": "/plugins",
                "tools": [
                    {
                        "name": "echo",
                        "description": "原样回显",
                        "parameters": {"type": "object"},
                    }
                ],
            }
        )
        self.assertEqual([t.name for t in info.tools], ["echo"])
        self.assertEqual(info.tools[0].description, "原样回显")


class IntegrationTests(unittest.TestCase):
    def test_list_tools_against_built_binary(self) -> None:
        try:
            binary = resolve_binary()
        except FileNotFoundError:
            self.skipTest("尚未编译 mini_agent 二进制，跳过集成测试")

        agent = MiniAgent(bin_path=binary)
        info = agent.list_tools()
        names = [t.name for t in info.tools]
        self.assertIn("echo", names)
        self.assertIn("lookup", names)
        lookup = next(t for t in info.tools if t.name == "lookup")
        self.assertIn("inventory", lookup.description)
        self.assertIn("激光切割机", lookup.description)

    def test_error_wrapper_carries_context(self) -> None:
        err = MiniAgentError("boom", returncode=1, stderr="oops")
        self.assertEqual(err.returncode, 1)
        self.assertEqual(err.stderr, "oops")


if __name__ == "__main__":
    unittest.main()
