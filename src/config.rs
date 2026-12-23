//! 配置层（对应 codex-rs/config crate）。
//!
//! 所有可调项集中在这里，环境变量可覆盖同名项，不改代码即可切换运行环境。
use std::path::PathBuf;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[derive(Clone)]
pub struct Config {
    pub model: String,
    pub base_url: String,
    pub timeout_secs: u64,
    pub base_instructions: String,
    pub plugin_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: env_or("AGENT_BASE_URL", "http://127.0.0.1:11434/v1"),
            model: env_or("AGENT_MODEL", "qwen3:4b-instruct"),
            timeout_secs: env_or("AGENT_TIMEOUT", "120").parse().unwrap_or(120),
            base_instructions: env_or(
                "AGENT_INSTRUCTIONS",
                "你是一个通用助理。可以调用提供的工具来获取信息，拿到工具结果后用简洁的中文回答用户的问题。",
            ),
            plugin_dir: std::env::var("AGENT_PLUGIN_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| crate_root().join("tools/plugins")),
            data_dir: std::env::var("AGENT_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| crate_root().join("data")),
        }
    }
}
