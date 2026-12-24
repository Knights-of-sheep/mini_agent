//! 内置 echo 工具：原样回显输入文本，用于验证工具调用链路。
use std::path::Path;

use serde_json::{json, Value};

use super::BuiltinTool;
use crate::protocol::ToolSpec;

pub struct EchoTool;

impl BuiltinTool for EchoTool {
    fn spec(&self, _data_dir: &Path) -> ToolSpec {
        ToolSpec {
            name: "echo".to_string(),
            description: "原样回显传入的文本。用于验证工具调用链路是否通畅。".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "text": {
                        "type": "string",
                        "description": "要回显的文本"
                    }
                },
                "required": ["text"]
            }),
        }
    }

    fn call(&self, args: &Value, _data_dir: &Path) -> Result<String, String> {
        let text = args.get("text").and_then(Value::as_str).unwrap_or("");
        Ok(format!("echo: {text}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_spec_and_utf8_call() {
        let tool = EchoTool;
        let data_dir = Path::new(".");
        let spec = tool.spec(data_dir);
        assert_eq!(spec.name, "echo");
        assert_eq!(spec.parameters["required"], json!(["text"]));

        let out = tool
            .call(&json!({"text": "你好，Rust 工具！"}), data_dir)
            .expect("echo should succeed");
        assert_eq!(out, "echo: 你好，Rust 工具！");
    }

    #[test]
    fn echo_missing_text_defaults_empty() {
        let tool = EchoTool;
        let out = tool.call(&json!({}), Path::new(".")).unwrap();
        assert_eq!(out, "echo: ");
    }
}
