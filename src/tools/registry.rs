//! 工具登记表（对应 codex-rs/core/src/tools/registry.rs::ToolRegistry）。
//!
//! 与 codex 的差别只有一处，但很关键：
//!   codex —— 工具在代码里逐个注册（spec_plan.rs 手工装配）
//!   本项目 —— 工具在运行时从插件目录自动发现（loader.rs），新增工具不改核心代码
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::loader::{load_all_plugins, PluginEntry};
use crate::protocol::{ToolCall, ToolOutput, ToolSpec};

pub struct ToolRegistry {
    entries: Vec<PluginEntry>,
    data_dir: PathBuf,
}

impl ToolRegistry {
    pub fn from_plugin_dir(plugin_dir: &Path, data_dir: &Path) -> Self {
        Self {
            entries: load_all_plugins(plugin_dir, data_dir),
            data_dir: data_dir.to_path_buf(),
        }
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.entries.iter().map(|e| e.spec.clone()).collect()
    }

    pub fn tool_names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.spec.name.clone()).collect()
    }

    /// 按工具名查表 → 执行 → 产出回执（对应 dispatch_any_with_state）。
    pub fn dispatch(&self, call: &ToolCall) -> ToolOutput {
        let entry = match self.entries.iter().find(|e| e.spec.name == call.name) {
            Some(e) => e,
            None => {
                return ToolOutput {
                    call_id: call.call_id.clone(),
                    content: format!("未知工具：{}", call.name),
                }
            }
        };
        let args = serde_json::to_string(&call.arguments).unwrap_or_else(|_| "{}".to_string());
        let result = Command::new("python3")
            .arg(&entry.handler)
            .arg(&self.data_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                child
                    .stdin
                    .take()
                    .ok_or_else(|| std::io::Error::other("无法打开 stdin"))?
                    .write_all(args.as_bytes())?;
                child.wait_with_output()
            });
        match result {
            Ok(out) if out.status.success() => ToolOutput {
                call_id: call.call_id.clone(),
                content: String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
            },
            Ok(out) => ToolOutput {
                call_id: call.call_id.clone(),
                content: format!(
                    "工具 {} 执行失败：{}",
                    call.name,
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
            },
            Err(e) => ToolOutput {
                call_id: call.call_id.clone(),
                content: format!("工具 {} 执行失败：{e}", call.name),
            },
        }
    }
}
