//! 跨平台 Python 解释器解析器（仅在加载外部 Python 插件时按需调用）。
//!
//! 镜像 codex `sdk/python-runtime` 的定位范式：
//!   1. 显式配置（`--python` / `AGENT_PYTHON`）
//!   2. 随包目录（`<exe_dir>/runtime/python/...` 或 `<exe_dir>/../runtime/python/...`）
//!   3. 按平台探测候选命令（Windows: `python` / `py -3` / `python3`；Unix: `python3` / `python`）
//!
//! 每个候选都会真实执行一次版本探活并取出 `sys.executable`，从而：
//!   - 剔除 Windows Microsoft Store 的假 `python3.exe` 跳转桩
//!   - 剔除过旧的 Python 版本（要求 >= 3.8）
//!   - 把 `py -3` 归一化为真实的解释器绝对路径
//! 并统一注入 `PYTHONUTF8=1` 与 `PYTHONIOENCODING=utf-8`，避免 Windows 默认 GBK 乱码。
use std::path::{Path, PathBuf};
use std::process::Command;

const PROBE_SCRIPT: &str = "import sys; assert sys.version_info >= (3, 8); print(sys.executable)";

#[derive(Debug, Clone)]
pub struct PythonRuntime {
    pub executable: PathBuf,
}

impl PythonRuntime {
    /// 构造一个已强制启用 UTF-8 IO 的 Python 子进程命令。
    pub fn command(&self) -> Command {
        let mut cmd = Command::new(&self.executable);
        cmd.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8");
        cmd
    }
}

/// 探测单个候选命令是否可用且满足 Python >= 3.8，成功时返回规范化的 `sys.executable`。
fn probe_candidate(program: &Path, prefix_args: &[&str]) -> Result<PythonRuntime, String> {
    let mut cmd = Command::new(program);
    cmd.args(prefix_args)
        .args(["-c", PROBE_SCRIPT])
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8");
    let out = cmd
        .output()
        .map_err(|e| format!("无法启动 {}：{e}", program.display()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{} 退出码 {}", program.display(), out.status)
        } else {
            format!("{} 探活失败：{stderr}", program.display())
        });
    }
    let resolved = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let exe = PathBuf::from(&resolved);
    if resolved.is_empty() || !exe.is_file() {
        return Err(format!(
            "{} 返回了无效的解释器路径：{resolved}",
            program.display()
        ));
    }
    Ok(PythonRuntime { executable: exe })
}

/// 返回随包预留的独立 Python 候选路径（为未来 `python-build-standalone` 分发预留）。
fn bundled_candidates() -> Vec<PathBuf> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let Some(exe_dir) = exe.parent() else {
        return Vec::new();
    };
    let mut bases = vec![exe_dir.to_path_buf()];
    if let Some(parent) = exe_dir.parent() {
        bases.push(parent.to_path_buf());
    }
    let rel: &[&str] = if cfg!(windows) {
        &["runtime", "python", "python.exe"]
    } else {
        &["runtime", "python", "bin", "python3"]
    };
    bases
        .into_iter()
        .map(|base| rel.iter().fold(base, |p, seg| p.join(seg)))
        .collect()
}

/// 按优先级解析可用的 Python 解释器。
pub fn resolve_python(configured: Option<&Path>) -> Result<PythonRuntime, String> {
    if let Some(explicit) = configured {
        return probe_candidate(explicit, &[])
            .map_err(|e| format!("显式指定的 Python 不可用（{}）：{e}", explicit.display()));
    }

    let mut tried = Vec::new();

    for path in bundled_candidates() {
        if path.is_file() {
            match probe_candidate(&path, &[]) {
                Ok(rt) => return Ok(rt),
                Err(e) => tried.push(format!("{} ({e})", path.display())),
            }
        }
    }

    #[cfg(windows)]
    let candidates: &[(&str, &[&str])] = &[("python", &[]), ("py", &["-3"]), ("python3", &[])];
    #[cfg(not(windows))]
    let candidates: &[(&str, &[&str])] = &[("python3", &[]), ("python", &[])];

    for (prog, args) in candidates {
        match probe_candidate(Path::new(prog), args) {
            Ok(rt) => return Ok(rt),
            Err(e) => {
                let label = if args.is_empty() {
                    prog.to_string()
                } else {
                    format!("{prog} {}", args.join(" "))
                };
                tried.push(format!("{label} ({e})"));
            }
        }
    }

    Err(format!(
        "未找到可用的 Python >= 3.8（已尝试：{}）；可设置环境变量 AGENT_PYTHON 或传 --python <路径>",
        tried.join("; ")
    ))
}
