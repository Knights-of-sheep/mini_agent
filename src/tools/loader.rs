//! 插件加载器（对应 codex-rs/core/src/tools/spec_plan.rs 装配步骤 + core-plugins 机制）。
//!
//! 插件约定（每个插件一个目录，成对两个 Python 脚本，对标 codex 的 Python skills 示例脚本）：
//!     <插件目录>/spec.py      —— 运行时打印 create_tool() 的 JSON（菜单）
//!     <插件目录>/handler.py   —— 从 stdin 读 JSON 参数，打印 handle(**kwargs) 的结果（做法）
//!
//! Rust 核心通过子进程 + JSON 与 Python 插件通信，边界与 codex 的跨语言契约一致：
//! 核心不含任何领域数据，新增工具 = 新增一个插件目录，不改核心代码。
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::protocol::ToolSpec;

pub const SPEC_FILE: &str = "spec.py";
pub const HANDLER_FILE: &str = "handler.py";

/// 一个已装配的插件：菜单 + 做法脚本路径。
#[derive(Debug, Clone)]
pub struct PluginEntry {
    pub spec: ToolSpec,
    pub handler: PathBuf,
}

/// 列出插件目录下的所有插件子目录（跳过隐藏项与 __pycache__）。
pub fn discover_plugin_dirs(plugin_dir: &Path) -> Vec<PathBuf> {
    if !plugin_dir.is_dir() {
        return Vec::new();
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(plugin_dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && !p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .starts_with(['.', '_'])
        })
        .collect();
    dirs.sort();
    dirs
}

/// 加载单个插件，返回 PluginEntry（菜单 / 做法脚本路径）。
pub fn load_plugin(plugin_path: &Path, data_dir: &Path) -> Result<PluginEntry, String> {
    let spec_path = plugin_path.join(SPEC_FILE);
    let handler_path = plugin_path.join(HANDLER_FILE);
    if !spec_path.is_file() || !handler_path.is_file() {
        return Err(format!("缺少 {SPEC_FILE} 或 {HANDLER_FILE}"));
    }

    let out = Command::new("python3")
        .arg(&spec_path)
        .arg(data_dir)
        .output()
        .map_err(|e| format!("调用 python3 失败：{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "spec.py 执行失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let json: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("spec.py 输出不是合法 JSON：{e}"))?;
    let spec: ToolSpec = serde_json::from_value(json)
        .map_err(|e| format!("spec.py 输出不符合 ToolSpec 契约：{e}"))?;

    Ok(PluginEntry {
        spec,
        handler: handler_path,
    })
}

/// 加载全部插件；单个插件出错只告警跳过，不影响整体启动。
pub fn load_all_plugins(plugin_dir: &Path, data_dir: &Path) -> Vec<PluginEntry> {
    let mut loaded = Vec::new();
    for plugin_path in discover_plugin_dirs(plugin_dir) {
        match load_plugin(&plugin_path, data_dir) {
            Ok(entry) => loaded.push(entry),
            Err(e) => println!("[plugin] 跳过 {}：{e}", plugin_path.display()),
        }
    }
    loaded
}
