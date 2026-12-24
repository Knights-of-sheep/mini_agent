//! 配置层（对应 codex-rs/config crate）。
//!
//! 所有可调项集中在这里，环境变量与 CLI 参数可覆盖同名项，不改代码即可切换运行环境。
//! 目录定位兼容 Linux 与 Windows，优先跟随可执行文件相对路径，便于产物整体搬迁。
use std::path::{Path, PathBuf};

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn env_or(key: &str, default: &str) -> String {
    env_non_empty(key).unwrap_or_else(|| default.to_string())
}

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn join_segments(base: &Path, segments: &[&str]) -> PathBuf {
    segments.iter().fold(base.to_path_buf(), |p, seg| p.join(seg))
}

/// 跨平台解析资源目录：
///   1. 环境变量显式指定（非空）
///   2. 从当前可执行文件所在目录向上最多查找两级（覆盖 `<dist>/<bin>` 与 `target/<profile>/<bin>`）
///   3. 回退到编译期 `CARGO_MANIFEST_DIR`
fn resolve_dir(env_key: &str, segments: &[&str]) -> PathBuf {
    if let Some(explicit) = env_non_empty(env_key) {
        return PathBuf::from(explicit);
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cursor = exe.parent();
        for _ in 0..3 {
            if let Some(dir) = cursor {
                let candidate = join_segments(dir, segments);
                if candidate.is_dir() {
                    return candidate;
                }
                cursor = dir.parent();
            } else {
                break;
            }
        }
    }

    join_segments(&crate_root(), segments)
}

#[derive(Debug, Clone)]
pub struct Config {
    pub model: String,
    pub base_url: String,
    pub timeout_secs: u64,
    pub base_instructions: String,
    pub plugin_dir: PathBuf,
    pub data_dir: PathBuf,
    pub python_bin: Option<PathBuf>,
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
            plugin_dir: resolve_dir("AGENT_PLUGIN_DIR", &["tools", "plugins"]),
            data_dir: resolve_dir("AGENT_DATA_DIR", &["data"]),
            python_bin: env_non_empty("AGENT_PYTHON").map(PathBuf::from),
        }
    }
}
