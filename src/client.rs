//! 模型客户端层（对应 codex-rs/core/src/client.rs::ModelClientSession::stream）。
//!
//! 把 Prompt 序列化成请求发出去、把响应交回循环。
//! 换模型 / 换后端只改这一层（+ config.rs），车身不动。
use std::time::Duration;

use serde_json::{json, Value};

use crate::config::Config;
use crate::protocol::Prompt;

pub struct ModelClient {
    pub model: String,
    pub base_url: String,
    timeout_secs: u64,
}

impl ModelClient {
    pub fn new(config: &Config) -> Self {
        Self {
            model: config.model.clone(),
            base_url: config.base_url.clone(),
            timeout_secs: config.timeout_secs,
        }
    }

    /// 把 base_instructions 变成 system 消息，接在历史之前。
    fn messages(&self, prompt: &Prompt) -> Vec<Value> {
        let mut messages = Vec::new();
        if !prompt.base_instructions.is_empty() {
            messages.push(json!({"role": "system", "content": prompt.base_instructions}));
        }
        messages.extend(prompt.input.iter().cloned());
        messages
    }

    /// 对应 ModelClientSession::stream()：发请求，返回 assistant 消息。
    pub fn stream(&self, prompt: &Prompt) -> Result<Value, String> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(self.timeout_secs)))
            .build();
        let agent: ureq::Agent = config.into();
        let body = json!({
            "model": self.model,
            "messages": self.messages(prompt),
            "tools": prompt.tools.iter().map(|s| s.to_openai()).collect::<Vec<_>>(),
            "stream": false,
        });
        let resp = agent
            .post(&format!("{}/chat/completions", self.base_url))
            .send_json(&body)
            .map_err(|e| format!("请求模型失败：{e}"))?
            .body_mut()
            .read_json::<Value>()
            .map_err(|e| format!("解析响应失败：{e}"))?;
        resp["choices"][0]["message"]
            .as_object()
            .map(|_| resp["choices"][0]["message"].clone())
            .ok_or_else(|| format!("响应缺少 choices[0].message：{resp}"))
    }
}
