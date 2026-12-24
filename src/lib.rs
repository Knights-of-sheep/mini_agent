//! `mini_agent` 库入口：将核心逻辑与 CLI 入口解耦，便于单元测试与未来服务化复用。
pub mod client;
pub mod config;
pub mod loop_;
pub mod prompt;
pub mod protocol;
pub mod tools;
