"""做法实现：通用查表，数据从 argv[1] 指定的 data/ 目录读取（不在代码里写死领域数据）。"""
import json
import sys
from pathlib import Path
from typing import Any

# 表很小（记录数不超过这个数）时，未命中就把整张表回执给模型，
# 让模型自己认——模型有时会把记录名翻译成英文或用别名。
SMALL_TABLE = 5


def _available_tables(data_dir: Path) -> list[str]:
    if not data_dir.is_dir():
        return []
    return sorted(p.stem for p in data_dir.glob("*.json"))


def _load_table(data_dir: Path, table: str) -> dict[str, Any]:
    path = data_dir / f"{table}.json"
    if not path.is_file():
        raise FileNotFoundError(
            f"数据表不存在：{table}（当前可用表：{'、'.join(_available_tables(data_dir)) or '（无）'}）"
        )
    return json.loads(path.read_text(encoding="utf-8"))


def _dump(record: dict[str, Any]) -> str:
    return "；".join(f"{k}={v}" for k, v in record.items())


def handle(data_dir: Path, table: str = "", name: str = "", **_: Any) -> str:
    records = _load_table(data_dir, table)
    record = records.get(name)
    if record is None:
        if len(records) <= SMALL_TABLE:
            whole = "；".join(
                f"{k}：{_dump(v) if isinstance(v, dict) else v}" for k, v in records.items()
            )
            return f"表 {table} 中没有记录「{name}」。本表全部记录：{whole}"
        available = "、".join(sorted(records)) or "（空表）"
        return f"表 {table} 中没有记录「{name}」。可用名称：{available}"
    if isinstance(record, dict):
        return _dump(record)
    return str(record)


if __name__ == "__main__":
    data_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("data")
    args = json.loads(sys.stdin.read() or "{}")
    try:
        print(handle(data_dir=data_dir, **args), end="")
    except Exception as exc:  # noqa: BLE001 —— 工具失败要回执给模型，而不是让 agent 崩掉
        print(f"工具 lookup 执行失败：{exc}", end="")
