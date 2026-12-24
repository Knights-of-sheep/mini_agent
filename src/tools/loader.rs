//! 外部 Python 插件加载器（对应 codex-rs/core/src/tools/spec_plan.rs 装配步骤 + core-plugins 机制）。
//!
//! 插件约定（每个插件一个目录，成对两个 Python 脚本）：
//!     <插件目录>/spec.py      —— 运行时打印 create_tool() 的 JSON（菜单）
//!     <插件目录>/handler.py   —— 从 stdin 读 JSON 参数，打印 handle(**kwargs) 的结果（做法）
//!
//! 仅当插件目录中实际存在外部插件子目录时才会探测 Python 解释器；
//! 宿主机无 Python 或单个插件出错时，只向 stderr 打印告警并跳过，不影响内置 Rust 工具。
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::python::{resolve_python, PythonRuntime};
use crate::protocol::ToolSpec;

pub const SPEC_FILE: &str = "spec.py";
pub const HANDLER_FILE: &str = "handler.py";

/// 一个已装配的外部 Python 插件：菜单 + 做法脚本路径。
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

/// 使用指定 Python 运行时加载单个插件，返回 PluginEntry。
pub fn load_plugin(
    plugin_path: &Path,
    data_dir: &Path,
    runtime: &PythonRuntime,
) -> Result<PluginEntry, String> {
    let spec_path = plugin_path.join(SPEC_FILE);
    let handler_path = plugin_path.join(HANDLER_FILE);
    if !spec_path.is_file() || !handler_path.is_file() {
        return Err(format!("缺少 {SPEC_FILE} 或 {HANDLER_FILE}"));
    }

    let out = runtime
        .command()
        .arg(&spec_path)
        .arg(data_dir)
        .output()
        .map_err(|e| format!("调用 Python（{}）失败：{e}", runtime.executable.display()))?;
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

/// 加载全部外部插件；目录为空时不探测 Python，出错只向 stderr 告警跳过。
pub fn load_all_plugins(
    plugin_dir: &Path,
    data_dir: &Path,
    configured_python: Option<&Path>,
) -> (Vec<PluginEntry>, Option<PythonRuntime>) {
    let dirs = discover_plugin_dirs(plugin_dir);
    if dirs.is_empty() {
        return (Vec::new(), None);
    }

    let runtime = match resolve_python(configured_python) {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("[plugin] 跳过全部外部 Python 插件：{e}");
            return (Vec::new(), None);
        }
    };

    let mut loaded = Vec::new();
    for plugin_path in dirs {
        match load_plugin(&plugin_path, data_dir, &runtime) {
            Ok(entry) => loaded.push(entry),
            Err(e) => eprintln!("[plugin] 跳过 {}：{e}", plugin_path.display()),
        }
    }
    (loaded, Some(runtime))
}
