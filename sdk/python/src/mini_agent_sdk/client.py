"""`MiniAgent` 薄客户端封装：通过 `--json` 子进程契约调用 Rust 核心（跨 Linux / Windows）。"""

from __future__ import annotations

import json
import os
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .models import ListToolsResult, MiniAgentError, TurnResult
from .runtime import resolve_binary


@dataclass(slots=True)
class MiniAgentConfig:
    bin_path: str | Path | None = None
    model: str | None = None
    base_url: str | None = None
    instructions: str | None = None
    data_dir: str | Path | None = None
    plugin_dir: str | Path | None = None
    python_bin: str | Path | None = None
    timeout_secs: float | None = None


class MiniAgent:
    """调用 `mini_agent` Rust 核心的轻量 Python 客户端（纯标准库）。"""

    def __init__(
        self,
        config: MiniAgentConfig | None = None,
        *,
        bin_path: str | Path | None = None,
        model: str | None = None,
        base_url: str | None = None,
        instructions: str | None = None,
        data_dir: str | Path | None = None,
        plugin_dir: str | Path | None = None,
        python_bin: str | Path | None = None,
        timeout_secs: float | None = None,
    ) -> None:
        base = config or MiniAgentConfig()
        self.config = MiniAgentConfig(
            bin_path=bin_path if bin_path is not None else base.bin_path,
            model=model if model is not None else base.model,
            base_url=base_url if base_url is not None else base.base_url,
            instructions=instructions if instructions is not None else base.instructions,
            data_dir=data_dir if data_dir is not None else base.data_dir,
            plugin_dir=plugin_dir if plugin_dir is not None else base.plugin_dir,
            python_bin=python_bin if python_bin is not None else base.python_bin,
            timeout_secs=timeout_secs if timeout_secs is not None else base.timeout_secs,
        )
        self.binary: Path = resolve_binary(self.config.bin_path)

    def __enter__(self) -> MiniAgent:
        return self

    def __exit__(self, *_: object) -> None:
        return None

    def _build_env(self) -> dict[str, str]:
        env = os.environ.copy()
        if self.config.base_url:
            env["AGENT_BASE_URL"] = self.config.base_url
        if self.config.timeout_secs is not None:
            env["AGENT_TIMEOUT"] = str(int(self.config.timeout_secs))
        return env

    def _common_args(
        self,
        *,
        model: str | None = None,
        instructions: str | None = None,
    ) -> list[str]:
        args: list[str] = []
        selected_model = model if model is not None else self.config.model
        selected_instructions = (
            instructions if instructions is not None else self.config.instructions
        )
        if selected_model:
            args.extend(["--model", selected_model])
        if selected_instructions:
            args.extend(["--instructions", selected_instructions])
        if self.config.data_dir is not None:
            args.extend(["--data-dir", str(self.config.data_dir)])
        if self.config.plugin_dir is not None:
            args.extend(["--plugin-dir", str(self.config.plugin_dir)])
        if self.config.python_bin is not None:
            args.extend(["--python", str(self.config.python_bin)])
        return args

    def _invoke_json(
        self,
        argv: list[str],
    ) -> tuple[dict[str, Any], subprocess.CompletedProcess[str]]:
        proc = subprocess.run(
            argv,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            shell=False,
            env=self._build_env(),
            timeout=self.config.timeout_secs,
            check=False,
        )
        stdout = (proc.stdout or "").strip()
        if not stdout:
            raise MiniAgentError(
                f"mini_agent 未返回 JSON 输出（exit={proc.returncode}）：{proc.stderr.strip()}",
                returncode=proc.returncode,
                stderr=proc.stderr,
            )
        try:
            payload = json.loads(stdout)
        except json.JSONDecodeError as exc:
            raise MiniAgentError(
                f"无法解析 mini_agent 输出为 JSON：{exc}",
                returncode=proc.returncode,
                stderr=proc.stderr,
            ) from exc
        if not isinstance(payload, dict):
            raise MiniAgentError(
                f"期望 JSON 对象，实际得到 {type(payload).__name__}",
                returncode=proc.returncode,
                stderr=proc.stderr,
            )
        return payload, proc

    def list_tools(self) -> ListToolsResult:
        """获取当前已加载工具列表（不连接模型后端）。"""
        argv = [str(self.binary), "--list-tools", "--json", *self._common_args()]
        payload, proc = self._invoke_json(argv)
        if proc.returncode != 0:
            raise MiniAgentError(
                f"获取工具列表失败（exit={proc.returncode}）：{proc.stderr.strip()}",
                returncode=proc.returncode,
                stderr=proc.stderr,
            )
        return ListToolsResult.from_dict(payload)

    def run(
        self,
        question: str,
        *,
        model: str | None = None,
        instructions: str | None = None,
    ) -> TurnResult:
        """执行一轮对话，返回结构化 `TurnResult`。"""
        # 注意：mini_agent 当前的 CLI 解析器将未知参数直接拼进 question，
        # 因此不传 "--" 分隔符，避免把 "--" 当成问题文本。
        argv = [
            str(self.binary),
            "--json",
            *self._common_args(model=model, instructions=instructions),
            question,
        ]
        payload, proc = self._invoke_json(argv)
        result = TurnResult.from_dict(payload)
        if proc.returncode != 0 or result.error is not None:
            message = result.error or proc.stderr.strip() or f"exit={proc.returncode}"
            raise MiniAgentError(
                f"mini_agent 执行失败：{message}",
                returncode=proc.returncode,
                stderr=proc.stderr,
                result=result,
            )
        return result
