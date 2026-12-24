//! 入口层（对应 codex-rs/cli/src/main.rs）。
//!
//! 很薄：解析参数 → 装配各层依赖 → 调 run_turn_detailed → 输出结果（人类可读或 `--json`）。
//! 运行（在 mini_agent/ 目录下）：
//!     cargo run --offline -- "你的问题"
//!     cargo run --offline -- --list-tools
//!     cargo run --offline -- --list-tools --json
//!     cargo run --offline -- --model qwen3:8b --json "你的问题"
use std::path::PathBuf;

use mini_agent::client::ModelClient;
use mini_agent::config::Config;
use mini_agent::loop_;
use mini_agent::protocol::ListToolsResult;
use mini_agent::tools::registry::ToolRegistry;

struct Args {
    question: String,
    model: Option<String>,
    instructions: Option<String>,
    data_dir: Option<PathBuf>,
    plugin_dir: Option<PathBuf>,
    python_bin: Option<PathBuf>,
    list_tools: bool,
    json: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut parts = Vec::new();
    let mut model = None;
    let mut instructions = None;
    let mut data_dir = None;
    let mut plugin_dir = None;
    let mut python_bin = None;
    let mut list_tools = false;
    let mut json = false;

    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--model" => model = Some(iter.next().ok_or("--model 缺少值")?),
            "--instructions" => instructions = Some(iter.next().ok_or("--instructions 缺少值")?),
            "--data-dir" => data_dir = Some(PathBuf::from(iter.next().ok_or("--data-dir 缺少值")?)),
            "--plugin-dir" => {
                plugin_dir = Some(PathBuf::from(iter.next().ok_or("--plugin-dir 缺少值")?))
            }
            "--python" => python_bin = Some(PathBuf::from(iter.next().ok_or("--python 缺少值")?)),
            "--list-tools" => list_tools = true,
            "--json" => json = true,
            "-h" | "--help" => {
                println!(
                    "用法：mini_agent [选项] \"你的问题\"\n\
                     选项：\n  \
                       --model <名>         覆盖模型名\n  \
                       --instructions <文本> 覆盖系统指令\n  \
                       --data-dir <路径>    覆盖领域数据目录\n  \
                       --plugin-dir <路径>  覆盖外部 Python 插件目录\n  \
                       --python <路径>      显式指定外部插件使用的 Python 解释器\n  \
                       --list-tools         打印已加载工具并退出（不连模型）\n  \
                       --json               以 JSON 输出到 stdout（过程日志写往 stderr）"
                );
                std::process::exit(0);
            }
            _ => parts.push(arg),
        }
    }

    Ok(Args {
        question: parts.join(" ").trim().to_string(),
        model,
        instructions,
        data_dir,
        plugin_dir,
        python_bin,
        list_tools,
        json,
    })
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    let mut config = Config::default();
    if let Some(m) = args.model {
        config.model = m;
    }
    if let Some(i) = args.instructions {
        config.base_instructions = i;
    }
    if let Some(d) = args.data_dir {
        config.data_dir = d;
    }
    if let Some(p) = args.plugin_dir {
        config.plugin_dir = p;
    }
    if let Some(py) = args.python_bin {
        config.python_bin = Some(py);
    }

    let registry = ToolRegistry::from_dirs(
        &config.plugin_dir,
        &config.data_dir,
        config.python_bin.as_deref(),
    );
    let client = ModelClient::new(&config);

    if args.list_tools {
        if args.json {
            let payload = ListToolsResult {
                model: config.model.clone(),
                base_url: client.base_url.clone(),
                data_dir: config.data_dir.display().to_string(),
                plugin_dir: config.plugin_dir.display().to_string(),
                tools: registry.specs(),
            };
            match serde_json::to_string_pretty(&payload) {
                Ok(text) => println!("{text}"),
                Err(e) => {
                    eprintln!("序列化工具列表 JSON 失败：{e}");
                    std::process::exit(1);
                }
            }
        } else {
            println!("模型：{} @ {}", config.model, client.base_url);
            println!("数据目录：{}", config.data_dir.display());
            println!("插件目录：{}", config.plugin_dir.display());
            if let Some(py) = registry.python_executable() {
                println!("外部插件 Python：{}", py.display());
            }
            println!("已加载工具：{}", registry.tool_names().join(", "));
            for spec in registry.specs() {
                println!("  - {}: {}", spec.name, spec.description);
            }
        }
        return;
    }

    if args.question.is_empty() {
        eprintln!("请提供问题，或使用 --list-tools 查看可用工具");
        std::process::exit(2);
    }

    if args.json {
        let result = loop_::run_turn_detailed(
            &args.question,
            &client,
            &registry,
            &config.base_instructions,
            true,
        );
        match serde_json::to_string(&result) {
            Ok(text) => println!("{text}"),
            Err(e) => {
                eprintln!("序列化 TurnResult JSON 失败：{e}");
                std::process::exit(1);
            }
        }
        if result.error.is_some() {
            std::process::exit(1);
        }
    } else {
        println!("模型：{} @ {}", config.model, client.base_url);
        println!("数据目录：{}", config.data_dir.display());
        println!("插件目录：{}", config.plugin_dir.display());
        if let Some(py) = registry.python_executable() {
            println!("外部插件 Python：{}", py.display());
        }
        println!("已加载工具：{}", registry.tool_names().join(", "));
        println!("提问：{}", args.question);

        let result = loop_::run_turn_detailed(
            &args.question,
            &client,
            &registry,
            &config.base_instructions,
            false,
        );
        println!("\n========== 最终答案 ==========");
        match result.error {
            Some(err) => {
                println!("模型调用失败：{err}");
                std::process::exit(1);
            }
            None => println!("{}", result.answer),
        }
    }
}
