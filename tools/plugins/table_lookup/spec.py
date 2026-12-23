"""菜单声明：通用查表工具（对应 codex 的 handlers/*_spec.rs）。

本插件不含任何领域数据：可用数据表与记录名在运行时扫描 data/ 目录得到，
并写进工具自己的描述（菜单即发现）——模型看菜单就知道该传什么参数，
不用靠猜、不用自己翻译。argv[1] 为 data 目录。
"""
import json
import sys
from pathlib import Path

MAX_NAMES_IN_DESC = 20


def _scan_tables(data_dir: Path) -> dict[str, list[str]]:
    """扫描 data/ 目录，返回 {表名: [记录名, ...]}。"""
    tables: dict[str, list[str]] = {}
    if not data_dir.is_dir():
        return tables
    for path in sorted(data_dir.glob("*.json")):
        try:
            records = json.loads(path.read_text(encoding="utf-8"))
        except Exception:  # noqa: BLE001 —— 数据坏掉不应让 agent 崩掉
            tables[path.stem] = []
            continue
        if isinstance(records, dict):
            tables[path.stem] = [str(k) for k in list(records)[:MAX_NAMES_IN_DESC]]
        else:
            tables[path.stem] = []
    return tables


def create_tool(data_dir: Path) -> dict:
    tables = _scan_tables(data_dir)
    if tables:
        menu = "\n".join(f"- {table}：{'、'.join(names)}" for table, names in tables.items())
        table_hint = "、".join(tables)
    else:
        menu = "（暂无）"
        table_hint = "（暂无）"

    return {
        "name": "lookup",
        "description": (
            "按名称查询数据表中的记录。"
            "数据表来自 data/ 目录下的 JSON 文件（文件名即表名）。"
            f"当前可用数据表：{table_hint}。"
            "下表列出每张表里的记录名，name 参数必须与记录名逐字一致（保持原样，不要翻译成英文）：\n"
            f"{menu}"
        ),
        "parameters": {
            "type": "object",
            "properties": {
                "table": {"type": "string", "description": f"数据表名，只能取：{table_hint}"},
                "name": {"type": "string", "description": "要查询的记录名，必须与上表中的记录名逐字一致"},
            },
            "required": ["table", "name"],
        },
    }


if __name__ == "__main__":
    data_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("data")
    print(json.dumps(create_tool(data_dir), ensure_ascii=False))
