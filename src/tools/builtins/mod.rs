//! 内置 Rust 工具（对应 codex-rs/core/src/tools/handlers/*.rs）。
//!
//! 高频基础工具直接内置在 Rust 核心中，零子进程开销、零 Python 依赖，
//! 在 Linux 与 Windows 上行为完全一致；外部 Python 插件仅作为可选扩展。
pub mod echo;
pub mod table_lookup;

use std::path::Path;

use serde_json::Value;

use crate::protocol::ToolSpec;

/// 内置工具统一接口：动态生成菜单（`spec`）并执行调用（`call`）。
pub trait BuiltinTool: Send + Sync {
    fn spec(&self, data_dir: &Path) -> ToolSpec;
    fn call(&self, args: &Value, data_dir: &Path) -> Result<String, String>;
}

/// 返回默认的内置工具集合。
pub fn default_builtins() -> Vec<Box<dyn BuiltinTool>> {
    vec![
        Box::new(echo::EchoTool),
        Box::new(table_lookup::TableLookupTool),
    ]
}
