//! agent loop 主循环（对应 codex-rs/core/src/session/turn.rs::run_turn）。
//!
//! 骨架与 docs/diagrams/agent-loop-simple.drawio 一一对应：
//!   al_start     收到用户输入 → 初始化 history
//!   al_build     组装请求：history + 菜单(ToolSpec) → build_prompt
//!   al_model     请求模型，消费响应
//!   al_decision  响应里有工具调用吗？
//!   al_exec      执行工具（点单 → 回执）：ToolCall → ToolOutput
//!   al_append    把回执回填进 history → 再转一圈
//!   al_end       无工具调用 → 返回最终答案
use serde_json::{json, Value};

use crate::client::ModelClient;
use crate::prompt::build_prompt;
use crate::protocol::{ToolCall, ToolInvocation, TurnResult};
use crate::tools::registry::ToolRegistry;

/// 把模型返回里的 tool_calls 解析成点单（ToolCall）。
fn parse_tool_calls(reply: &Value) -> Vec<ToolCall> {
    let mut calls = Vec::new();
    if let Some(arr) = reply.get("tool_calls").and_then(|v| v.as_array()) {
        for raw in arr {
            let args: Value = raw["function"]["arguments"]
                .as_str()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_else(|| json!({}));
            calls.push(ToolCall {
                call_id: raw["id"].as_str().unwrap_or("").to_string(),
                name: raw["function"]["name"].as_str().unwrap_or("").to_string(),
                arguments: args,
            });
        }
    }
    calls
}

fn log_line(log_to_stderr: bool, msg: &str) {
    if log_to_stderr {
        eprintln!("{msg}");
    } else {
        println!("{msg}");
    }
}

/// 运行一轮完整的 agent loop，返回结构化 `TurnResult`。
/// 当 `log_to_stderr` 为 `true` 时，所有过程日志写往 `stderr`，保持 `stdout` 干净（供 `--json` 使用）。
pub fn run_turn_detailed(
    user_input: &str,
    client: &ModelClient,
    registry: &ToolRegistry,
    base_instructions: &str,
    log_to_stderr: bool,
) -> TurnResult {
    let mut history: Vec<Value> = vec![json!({"role": "user", "content": user_input})]; // al_start
    let mut tool_invocations = Vec::new();
    let mut step = 0;

    loop {
        step += 1;
        let prompt = build_prompt(
            history.clone(),
            registry.specs(),
            base_instructions.to_string(),
        ); // al_build
        log_line(
            log_to_stderr,
            &format!(
                "[第 {step} 圈] 组装请求 → 调模型 (history {} 条, 菜单 {} 个)",
                prompt.input.len(),
                prompt.tools.len()
            ),
        );
        let reply = match client.stream(&prompt) {
            // al_model
            Ok(r) => r,
            Err(e) => {
                return TurnResult {
                    answer: String::new(),
                    steps: step,
                    model: client.model.clone(),
                    tool_invocations,
                    error: Some(e),
                };
            }
        };
        history.push(reply.clone());

        let calls = parse_tool_calls(&reply); // al_decision
        if calls.is_empty() {
            log_line(log_to_stderr, &format!("[第 {step} 圈] 无工具调用 → 返回最终答案")); // al_end
            return TurnResult {
                answer: reply["content"].as_str().unwrap_or("").to_string(),
                steps: step,
                model: client.model.clone(),
                tool_invocations,
                error: None,
            };
        }

        for call in calls {
            // al_exec
            log_line(
                log_to_stderr,
                &format!("[第 {step} 圈] 点单 ToolCall: {}({})", call.name, call.arguments),
            );
            let output = registry.dispatch(&call);
            log_line(
                log_to_stderr,
                &format!("[第 {step} 圈] 回执 ToolOutput: {}", output.content),
            );
            history.push(json!({ // al_append
                "role": "tool",
                "tool_call_id": output.call_id,
                "content": output.content,
            }));
            tool_invocations.push(ToolInvocation { step, call, output });
        }
    }
}

/// 兼容旧接口：向 stdout 输出过程日志并返回最终文本答案。
pub fn run_turn(
    user_input: &str,
    client: &ModelClient,
    registry: &ToolRegistry,
    base_instructions: &str,
) -> String {
    let result = run_turn_detailed(user_input, client, registry, base_instructions, false);
    match result.error {
        Some(err) => format!("模型调用失败：{err}"),
        None => result.answer,
    }
}
