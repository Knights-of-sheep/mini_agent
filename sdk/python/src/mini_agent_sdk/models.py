"""与 Rust `src/protocol.rs` `--json` 契约严格对应的轻量数据模型（零第三方依赖）。"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any


class MiniAgentError(RuntimeError):
    """调用 `mini_agent` 二进制失败或返回错误 JSON 时抛出。"""

    def __init__(
        self,
        message: str,
        *,
        returncode: int | None = None,
        stderr: str = "",
        result: TurnResult | None = None,
    ) -> None:
        super().__init__(message)
        self.returncode = returncode
        self.stderr = stderr
        self.result = result


@dataclass(slots=True)
class ToolSpec:
    name: str
    description: str
    parameters: dict[str, Any] = field(default_factory=dict)

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ToolSpec:
        return cls(
            name=str(data.get("name", "")),
            description=str(data.get("description", "")),
            parameters=dict(data.get("parameters") or {}),
        )


@dataclass(slots=True)
class ToolCall:
    call_id: str
    name: str
    arguments: dict[str, Any] = field(default_factory=dict)

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ToolCall:
        args = data.get("arguments")
        return cls(
            call_id=str(data.get("call_id", "")),
            name=str(data.get("name", "")),
            arguments=dict(args) if isinstance(args, dict) else {},
        )


@dataclass(slots=True)
class ToolOutput:
    call_id: str
    content: str

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ToolOutput:
        return cls(
            call_id=str(data.get("call_id", "")),
            content=str(data.get("content", "")),
        )


@dataclass(slots=True)
class ToolInvocation:
    step: int
    call: ToolCall
    output: ToolOutput

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ToolInvocation:
        return cls(
            step=int(data.get("step", 0)),
            call=ToolCall.from_dict(dict(data.get("call") or {})),
            output=ToolOutput.from_dict(dict(data.get("output") or {})),
        )


@dataclass(slots=True)
class TurnResult:
    answer: str
    steps: int
    model: str
    tool_invocations: list[ToolInvocation] = field(default_factory=list)
    error: str | None = None

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> TurnResult:
        raw_invocations = data.get("tool_invocations") or []
        raw_error = data.get("error")
        return cls(
            answer=str(data.get("answer", "")),
            steps=int(data.get("steps", 0)),
            model=str(data.get("model", "")),
            tool_invocations=[
                ToolInvocation.from_dict(item) for item in raw_invocations
            ],
            error=None if raw_error is None else str(raw_error),
        )


@dataclass(slots=True)
class ListToolsResult:
    model: str
    base_url: str
    data_dir: str
    plugin_dir: str
    tools: list[ToolSpec] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ListToolsResult:
        raw_tools = data.get("tools") or []
        return cls(
            model=str(data.get("model", "")),
            base_url=str(data.get("base_url", "")),
            data_dir=str(data.get("data_dir", "")),
            plugin_dir=str(data.get("plugin_dir", "")),
            tools=[ToolSpec.from_dict(item) for item in raw_tools],
        )
