//! 内置通用查表工具（迁移自原 tools/plugins/table_lookup）。
//!
//! 坚持「核心零领域数据、菜单即发现」：运行时扫描 `data_dir` 下的 `*.json`
//! （文件名即表名），把可用表名与记录名写进工具描述，模型无需猜测或翻译。
use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::BuiltinTool;
use crate::protocol::ToolSpec;

const MAX_NAMES_IN_DESC: usize = 20;
const SMALL_TABLE: usize = 5;

pub struct TableLookupTool;

/// 列出 `data_dir` 下所有 `.json` 数据表的表名（按字典序）。
fn available_tables(data_dir: &Path) -> Vec<String> {
    if !data_dir.is_dir() {
        return Vec::new();
    }
    let mut names: Vec<String> = fs::read_dir(data_dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json"))
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(String::from))
        .collect();
    names.sort();
    names
}

/// 扫描 `data_dir`，返回 `[(表名, [记录名, ...])]`（最多保留 `MAX_NAMES_IN_DESC` 个）。
fn scan_tables(data_dir: &Path) -> Vec<(String, Vec<String>)> {
    let mut result = Vec::new();
    for table in available_tables(data_dir) {
        let path = data_dir.join(format!("{table}.json"));
        let names = match fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        {
            Some(Value::Object(map)) => map.keys().take(MAX_NAMES_IN_DESC).cloned().collect(),
            _ => Vec::new(),
        };
        result.push((table, names));
    }
    result
}

fn validate_table_name(table: &str) -> Result<(), String> {
    if table.is_empty() {
        return Err("缺少参数 table".to_string());
    }
    if table.contains('/') || table.contains('\\') || table.contains("..") {
        return Err(format!("非法数据表名：{table}"));
    }
    Ok(())
}

fn format_scalar(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_else(|_| other.to_string()),
    }
}

fn dump_record(record: &Map<String, Value>) -> String {
    record
        .iter()
        .map(|(k, v)| format!("{k}={}", format_scalar(v)))
        .collect::<Vec<_>>()
        .join("；")
}

fn load_table(data_dir: &Path, table: &str) -> Result<Map<String, Value>, String> {
    validate_table_name(table)?;
    let path = data_dir.join(format!("{table}.json"));
    if !path.is_file() {
        let tables = available_tables(data_dir);
        let hint = if tables.is_empty() {
            "（无）".to_string()
        } else {
            tables.join("、")
        };
        return Err(format!("数据表不存在：{table}（当前可用表：{hint}）"));
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取数据表失败：{e}"))?;
    let value: Value =
        serde_json::from_str(&content).map_err(|e| format!("数据表不是合法 JSON：{e}"))?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(format!("数据表 {table} 顶层必须是 JSON 对象")),
    }
}

impl BuiltinTool for TableLookupTool {
    fn spec(&self, data_dir: &Path) -> ToolSpec {
        let tables = scan_tables(data_dir);
        let (menu, table_hint) = if tables.is_empty() {
            ("（暂无）".to_string(), "（暂无）".to_string())
        } else {
            let menu_lines = tables
                .iter()
                .map(|(t, names)| format!("- {t}：{}", names.join("、")))
                .collect::<Vec<_>>()
                .join("\n");
            let hint = tables
                .iter()
                .map(|(t, _)| t.as_str())
                .collect::<Vec<_>>()
                .join("、");
            (menu_lines, hint)
        };

        ToolSpec {
            name: "lookup".to_string(),
            description: format!(
                "按名称查询数据表中的记录。\
                 数据表来自 data/ 目录下的 JSON 文件（文件名即表名）。\
                 当前可用数据表：{table_hint}。\
                 下表列出每张表里的记录名，name 参数必须与记录名逐字一致（保持原样，不要翻译成英文）：\n\
                 {menu}"
            ),
            parameters: json!({
                "type": "object",
                "properties": {
                    "table": {
                        "type": "string",
                        "description": format!("数据表名，只能取：{table_hint}")
                    },
                    "name": {
                        "type": "string",
                        "description": "要查询的记录名，必须与上表中的记录名逐字一致"
                    }
                },
                "required": ["table", "name"]
            }),
        }
    }

    fn call(&self, args: &Value, data_dir: &Path) -> Result<String, String> {
        let table = args.get("table").and_then(Value::as_str).unwrap_or("");
        let name = args.get("name").and_then(Value::as_str).unwrap_or("");
        let records = load_table(data_dir, table)?;

        match records.get(name) {
            Some(Value::Object(map)) => Ok(dump_record(map)),
            Some(other) => Ok(format_scalar(other)),
            None => {
                if records.len() <= SMALL_TABLE {
                    let whole = records
                        .iter()
                        .map(|(k, v)| match v {
                            Value::Object(map) => format!("{k}：{}", dump_record(map)),
                            other => format!("{k}：{}", format_scalar(other)),
                        })
                        .collect::<Vec<_>>()
                        .join("；");
                    Ok(format!("表 {table} 中没有记录「{name}」。本表全部记录：{whole}"))
                } else {
                    let mut keys: Vec<&str> = records.keys().map(String::as_str).collect();
                    keys.sort();
                    let available = if keys.is_empty() {
                        "（空表）".to_string()
                    } else {
                        keys.join("、")
                    };
                    Ok(format!(
                        "表 {table} 中没有记录「{name}」。可用名称：{available}"
                    ))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "mini_agent_lookup_{tag}_{}_{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lookup_spec_and_exact_hit() {
        let dir = TempDir::new("hit");
        fs::write(
            dir.0.join("inventory.json"),
            r#"{"激光切割机":{"库存":12,"单价(万)":28.5,"仓库":"A"}}"#,
        )
        .unwrap();

        let tool = TableLookupTool;
        let spec = tool.spec(&dir.0);
        assert_eq!(spec.name, "lookup");
        assert!(spec.description.contains("inventory"));
        assert!(spec.description.contains("激光切割机"));

        let out = tool
            .call(
                &json!({"table": "inventory", "name": "激光切割机"}),
                &dir.0,
            )
            .unwrap();
        assert!(out.contains("库存=12"));
        assert!(out.contains("单价(万)=28.5"));
        assert!(out.contains("仓库=A"));
    }

    #[test]
    fn lookup_small_table_fallback_dumps_all() {
        let dir = TempDir::new("small");
        fs::write(
            dir.0.join("items.json"),
            r#"{"激光切割机":{"库存":12},"工业相机":{"库存":47}}"#,
        )
        .unwrap();

        let tool = TableLookupTool;
        let out = tool
            .call(&json!({"table": "items", "name": "laser cutter"}), &dir.0)
            .unwrap();
        assert!(out.contains("没有记录「laser cutter」"));
        assert!(out.contains("本表全部记录"));
        assert!(out.contains("激光切割机"));
        assert!(out.contains("工业相机"));
    }

    #[test]
    fn lookup_missing_table_and_path_traversal() {
        let dir = TempDir::new("err");
        fs::write(dir.0.join("alpha.json"), r#"{}"#).unwrap();

        let tool = TableLookupTool;
        let missing = tool
            .call(&json!({"table": "beta", "name": "x"}), &dir.0)
            .unwrap_err();
        assert!(missing.contains("数据表不存在：beta"));
        assert!(missing.contains("alpha"));

        let traversal = tool
            .call(&json!({"table": "../secret", "name": "x"}), &dir.0)
            .unwrap_err();
        assert!(traversal.contains("非法数据表名"));
    }
}
