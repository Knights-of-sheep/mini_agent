//! Prompt 组装（对应 codex-rs/core/src/session/turn.rs::build_prompt）。
use serde_json::Value;

use crate::protocol::{Prompt, ToolSpec};

/// 把当前 history + 菜单 + 系统指令装配成一次模型请求的内容。
pub fn build_prompt(
    history: Vec<Value>,
    tools: Vec<ToolSpec>,
    base_instructions: String,
) -> Prompt {
    Prompt {
        input: history,
        tools,
        base_instructions,
    }
}
