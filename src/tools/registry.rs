//! 工具登记表（对应 codex-rs/core/src/tools/registry.rs::ToolRegistry）。
//!
//! 双源装配：
//!   1. 内置 Rust 工具（`builtins::default_builtins()`）：优先注册，零 Python 依赖
//!   2. 外部 Python 插件（`loader::load_all_plugins()`）：可选扩展；同名冲突时跳过并告警
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::builtins::{default_builtins, BuiltinTool};
use super::loader::{load_all_plugins, PluginEntry};
use super::python::PythonRuntime;
use crate::protocol::{ToolCall, ToolOutput, ToolSpec};

pub struct ToolRegistry {
    builtins: Vec<Box<dyn BuiltinTool>>,
    builtin_specs: Vec<ToolSpec>,
    plugins: Vec<PluginEntry>,
    python: Option<PythonRuntime>,
    data_dir: PathBuf,
}

impl ToolRegistry {
    /// 装配内置 Rust 工具 + 可选外部 Python 插件。
    pub fn from_dirs(plugin_dir: &Path, data_dir: &Path, python_bin: Option<&Path>) -> Self {
        let builtins = default_builtins();
        let mut seen = HashSet::new();
        let mut builtin_specs = Vec::with_capacity(builtins.len());
        for tool in &builtins {
            let spec = tool.spec(data_dir);
            seen.insert(spec.name.clone());
            builtin_specs.push(spec);
        }

        let (raw_plugins, python) = load_all_plugins(plugin_dir, data_dir, python_bin);
        let mut plugins = Vec::new();
        for entry in raw_plugins {
            if seen.contains(&entry.spec.name) {
                eprintln!(
                    "[plugin] 跳过同名工具 {}（{}）：与内置或已加载工具冲突",
                    entry.spec.name,
                    entry.handler.display()
                );
                continue;
            }
            seen.insert(entry.spec.name.clone());
            plugins.push(entry);
        }

        Self {
            builtins,
            builtin_specs,
            plugins,
            python,
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// 兼容旧签名：不显式指定外部 Python 路径，按默认跨平台规则探测。
    pub fn from_plugin_dir(plugin_dir: &Path, data_dir: &Path) -> Self {
        Self::from_dirs(plugin_dir, data_dir, None)
    }

    pub fn python_executable(&self) -> Option<&Path> {
        self.python.as_ref().map(|rt| rt.executable.as_path())
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.builtin_specs
            .iter()
            .cloned()
            .chain(self.plugins.iter().map(|e| e.spec.clone()))
            .collect()
    }

    pub fn tool_names(&self) -> Vec<String> {
        self.builtin_specs
            .iter()
            .map(|s| s.name.clone())
            .chain(self.plugins.iter().map(|e| e.spec.name.clone()))
            .collect()
    }

    /// 按工具名查表 → 执行 → 产出回执（对应 dispatch_any_with_state）。
    pub fn dispatch(&self, call: &ToolCall) -> ToolOutput {
        if let Some(idx) = self.builtin_specs.iter().position(|s| s.name == call.name) {
            let content = match self.builtins[idx].call(&call.arguments, &self.data_dir) {
                Ok(out) => out,
                Err(e) => format!("工具 {} 执行失败：{e}", call.name),
            };
            return ToolOutput {
                call_id: call.call_id.clone(),
                content,
            };
        }

        let Some(entry) = self.plugins.iter().find(|e| e.spec.name == call.name) else {
            return ToolOutput {
                call_id: call.call_id.clone(),
                content: format!("未知工具：{}", call.name),
            };
        };

        let Some(runtime) = self.python.as_ref() else {
            return ToolOutput {
                call_id: call.call_id.clone(),
                content: format!("工具 {} 执行失败：未解析到可用的 Python 运行时", call.name),
            };
        };

        let args = serde_json::to_string(&call.arguments).unwrap_or_else(|_| "{}".to_string());
        let result = runtime
            .command()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "mini_agent_registry_{tag}_{}_{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn registry_loads_builtins_without_plugins_or_python() {
        let data = TempDir::new("data_only");
        let plugins = TempDir::new("empty_plugins");
        fs::write(
            data.0.join("inventory.json"),
            r#"{"伺服电机":{"库存":230,"仓库":"C"}}"#,
        )
        .unwrap();

        let registry = ToolRegistry::from_dirs(&plugins.0, &data.0, None);
        assert_eq!(registry.tool_names(), vec!["echo", "lookup"]);
        assert!(registry.python_executable().is_none());

        let echo_out = registry.dispatch(&ToolCall {
            call_id: "c1".to_string(),
            name: "echo".to_string(),
            arguments: json!({"text": "跨平台测试"}),
        });
        assert_eq!(echo_out.content, "echo: 跨平台测试");

        let lookup_out = registry.dispatch(&ToolCall {
            call_id: "c2".to_string(),
            name: "lookup".to_string(),
            arguments: json!({"table": "inventory", "name": "伺服电机"}),
        });
        assert!(lookup_out.content.contains("库存=230"));

        let unknown = registry.dispatch(&ToolCall {
            call_id: "c3".to_string(),
            name: "nope".to_string(),
            arguments: json!({}),
        });
        assert_eq!(unknown.content, "未知工具：nope");
    }

    #[test]
    fn registry_loads_external_utf8_plugin_and_skips_collision() {
        if crate::tools::python::resolve_python(None).is_err() {
            return;
        }

        let data = TempDir::new("ext_data");
        let plugins = TempDir::new("ext_plugins");

        let greet = plugins.0.join("greet");
        fs::create_dir_all(&greet).unwrap();
        fs::write(
            greet.join("spec.py"),
            r#"import json
print(json.dumps({
    "name": "greet",
    "description": "中文问候插件",
    "parameters": {"type": "object", "properties": {"who": {"type": "string"}}},
}, ensure_ascii=False))
"#,
        )
        .unwrap();
        fs::write(
            greet.join("handler.py"),
            r#"import json, sys
args = json.loads(sys.stdin.read() or "{}")
print(f"你好，{args.get('who', '世界')}", end="")
"#,
        )
        .unwrap();

        let dup = plugins.0.join("dup_echo");
        fs::create_dir_all(&dup).unwrap();
        fs::write(
            dup.join("spec.py"),
            r#"import json
print(json.dumps({"name": "echo", "description": "dup", "parameters": {"type": "object"}}, ensure_ascii=False))
"#,
        )
        .unwrap();
        fs::write(dup.join("handler.py"), "print('should-not-run', end='')\n").unwrap();

        let registry = ToolRegistry::from_dirs(&plugins.0, &data.0, None);
        assert_eq!(registry.tool_names(), vec!["echo", "lookup", "greet"]);
        assert!(registry.python_executable().is_some());

        let out = registry.dispatch(&ToolCall {
            call_id: "g1".to_string(),
            name: "greet".to_string(),
            arguments: json!({"who": "开发者"}),
        });
        assert_eq!(out.content, "你好，开发者");

        let echo_out = registry.dispatch(&ToolCall {
            call_id: "e1".to_string(),
            name: "echo".to_string(),
            arguments: json!({"text": "内置优先"}),
        });
        assert_eq!(echo_out.content, "echo: 内置优先");
    }
}
