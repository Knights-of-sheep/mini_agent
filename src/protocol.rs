//! 契约层（对应 codex-rs/tools + codex-api 的请求类型）。
//!
//! 最少依赖、不放业务逻辑，只负责「把意思说清楚」（三份单据 + 请求内容 + CLI JSON 输出契约）。
//! 每个核心单据类型都实现 Display（对应 Python 版的 pretty() / __str__），便于其它地方打印。
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt;

const MAX_LINE: usize = 200;

fn one_line(value: &str) -> String {
    let flat: String = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= MAX_LINE {
        flat
    } else {
        flat.chars().take(MAX_LINE).collect::<String>() + "…"
    }
}

fn compact(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| value.to_string())
}

fn tool_call_lines(calls: &Value) -> Vec<String> {
    let mut lines = vec!["      tool_calls:".to_string()];
    match calls {
        Value::Array(arr) => {
            for raw in arr {
                let name = raw["function"]["name"].as_str().unwrap_or("?");
                let call_id = raw["id"]
                    .as_str()
                    .or_else(|| raw["call_id"].as_str())
                    .unwrap_or("");
                let args_str = match &raw["function"]["arguments"] {
                    Value::String(s) => match serde_json::from_str::<Value>(s) {
                        Ok(v) => one_line(&compact(&v)),
                        Err(_) => one_line(s),
                    },
                    other => one_line(&compact(other)),
                };
                let tail = if call_id.is_empty() {
                    String::new()
                } else {
                    format!("  [id={call_id}]")
                };
                lines.push(format!("        - {name}({args_str}){tail}"));
            }
        }
        other => lines.push(format!("        - {}", one_line(&compact(other)))),
    }
    lines
}

/// 菜单：向模型声明一个工具有哪些参数。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl ToolSpec {
    /// 序列化成 Chat Completions API 的 function 定义。
    pub fn to_openai(&self) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.parameters,
            }
        })
    }

    /// 字段明细（不含标题行与工具名行），供 Prompt 复用。
    pub fn detail_lines(&self) -> Vec<String> {
        vec![
            format!("描述：{}", one_line(&self.description)),
            format!("参数：{}", one_line(&compact(&self.parameters))),
        ]
    }
}

impl fmt::Display for ToolSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "ToolSpec 菜单")?;
        writeln!(f, "  工具名：{}", self.name)?;
        for line in self.detail_lines() {
            writeln!(f, "  {line}")?;
        }
        Ok(())
    }
}

/// 点单：模型提出的工具调用。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub call_id: String,
    pub name: String,
    pub arguments: Value,
}

impl fmt::Display for ToolCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "ToolCall 点单")?;
        writeln!(f, "  call_id：{}", self.call_id)?;
        writeln!(f, "  工具：{}", self.name)?;
        writeln!(f, "  参数：{}", one_line(&compact(&self.arguments)))
    }
}

/// 回执：工具执行结果，回填给模型。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolOutput {
    pub call_id: String,
    pub content: String,
}

impl fmt::Display for ToolOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "ToolOutput 回执")?;
        writeln!(f, "  call_id：{}", self.call_id)?;
        writeln!(f, "  内容：{}", one_line(&self.content))
    }
}

/// 一次工具调用的完整记录（供 `--json` 与外部 SDK 消费）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolInvocation {
    pub step: usize,
    pub call: ToolCall,
    pub output: ToolOutput,
}

/// 单轮 `run_turn` 的结构化输出契约（`--json` 模式）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TurnResult {
    pub answer: String,
    pub steps: usize,
    pub model: String,
    pub tool_invocations: Vec<ToolInvocation>,
    pub error: Option<String>,
}

/// `--list-tools --json` 模式的结构化输出契约。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ListToolsResult {
    pub model: String,
    pub base_url: String,
    pub data_dir: String,
    pub plugin_dir: String,
    pub tools: Vec<ToolSpec>,
}

/// 发给模型的语义内容（对应 core/src/client_common.rs::Prompt）。
#[derive(Debug, Clone)]
pub struct Prompt {
    pub input: Vec<Value>,
    pub tools: Vec<ToolSpec>,
    pub base_instructions: String,
}

impl fmt::Display for Prompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Prompt 订货单")?;
        writeln!(f, "  history：{} 条", self.input.len())?;
        writeln!(f, "  菜单：{} 个", self.tools.len())?;
        if self.tools.is_empty() {
            writeln!(f, "    （无）")?;
        }
        for spec in &self.tools {
            writeln!(f, "    - {}", spec.name)?;
            for line in spec.detail_lines() {
                writeln!(f, "      {line}")?;
            }
        }
        let instr = self.base_instructions.trim();
        let instr = if instr.is_empty() {
            "（无）".to_string()
        } else {
            one_line(instr)
        };
        writeln!(f, "  系统指令：{instr}")?;
        writeln!(f)?;
        for (i, msg) in self.input.iter().enumerate() {
            let role = msg["role"].as_str().unwrap_or("?");
            let content = msg["content"].as_str().unwrap_or("");
            let content = one_line(content);
            let content = if content.is_empty() {
                "（空）".to_string()
            } else {
                content
            };
            writeln!(f, "    [{}] {role:<9} | {content}", i + 1)?;
            if let Some(calls) = msg.get("tool_calls") {
                if !calls.is_null() {
                    for line in tool_call_lines(calls) {
                        writeln!(f, "{line}")?;
                    }
                }
            }
            if let Some(id) = msg["tool_call_id"].as_str() {
                writeln!(f, "      tool_call_id: {id}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_result_json_round_trip() {
        let original = TurnResult {
            answer: "激光切割机库存为 12".to_string(),
            steps: 2,
            model: "qwen3:4b".to_string(),
            tool_invocations: vec![ToolInvocation {
                step: 1,
                call: ToolCall {
                    call_id: "call_1".to_string(),
                    name: "lookup".to_string(),
                    arguments: json!({"table": "inventory", "name": "激光切割机"}),
                },
                output: ToolOutput {
                    call_id: "call_1".to_string(),
                    content: "库存=12".to_string(),
                },
            }],
            error: None,
        };
        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: TurnResult = serde_json::from_str(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn list_tools_result_json_round_trip() {
        let original = ListToolsResult {
            model: "qwen3:4b".to_string(),
            base_url: "http://127.0.0.1:11434/v1".to_string(),
            data_dir: "/tmp/data".to_string(),
            plugin_dir: "/tmp/plugins".to_string(),
            tools: vec![ToolSpec {
                name: "echo".to_string(),
                description: "原样回显".to_string(),
                parameters: json!({"type": "object"}),
            }],
        };
        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: ListToolsResult = serde_json::from_str(&encoded).unwrap();
        assert_eq!(original, decoded);
    }
}
