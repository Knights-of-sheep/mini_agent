//! 工具层（对应 codex-rs/core/src/tools/）。
//!
//! 采用双源装配：
//!   - `builtins/`：高频基础工具用 Rust 原生内置（echo、lookup），零 Python 依赖、跨平台一致
//!   - `loader.rs` + `python.rs`：可选外部 Python 插件，仅在插件目录非空时按需探测 Python
pub mod builtins;
pub mod loader;
pub mod python;
pub mod registry;
