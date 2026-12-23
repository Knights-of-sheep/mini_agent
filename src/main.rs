//! 入口层（对应 codex-rs/cli/src/main.rs）。
//!
//! 很薄：解析参数 → 装配各层依赖 → 调 run_turn → 打印结果。
//! 运行（在 mini_agent/ 目录下）：
//!     cargo run --offline -- "你的问题"
//!     cargo run --offline -- --list-tools
//!     cargo run --offline -- --model qwen3:8b "你的问题"
mod client;
mod config;
mod loop_;
mod prompt;
mod protocol;
mod tools;

use client::ModelClient;
use config::Config;
use tools::registry::ToolRegistry;

struct Args {
    question: String,
    model: Option<String>,
    instructions: Option<String>,
    list_tools: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut parts = Vec::new();
    let mut model = None;
    let mut instructions = None;
    let mut list_tools = false;
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--model" => model = Some(iter.next().ok_or("--model 缺少值")?),
            "--instructions" => instructions = Some(iter.next().ok_or("--instructions 缺少值")?),
            "--list-tools" => list_tools = true,
            "-h" | "--help" => {
                println!("用法：mini_agent [选项] \"你的问题\"\n选项：--model <名>  --instructions <文本>  --list-tools");
                std::process::exit(0);
            }
            _ => parts.push(arg),
        }
    }
    Ok(Args {
        question: parts.join(" ").trim().to_string(),
        model,
        instructions,
        list_tools,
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

    let config = Config::default();
    let model = args.model.unwrap_or_else(|| config.model.clone());
    let instructions = args
        .instructions
        .unwrap_or_else(|| config.base_instructions.clone());
    let registry = ToolRegistry::from_plugin_dir(&config.plugin_dir, &config.data_dir);
    let mut run_config = config.clone();
    run_config.model = model.clone();
    run_config.base_instructions = instructions.clone();
    let client = ModelClient::new(&run_config);

    println!("模型：{} @ {}", model, client.base_url);
    println!("插件目录：{}", config.plugin_dir.display());
    println!("已加载工具：{}", registry.tool_names().join(", "));

    if args.list_tools {
        for spec in registry.specs() {
            println!("  - {}: {}", spec.name, spec.description);
        }
        return;
    }

    if args.question.is_empty() {
        eprintln!("请提供问题，或使用 --list-tools 查看可用工具");
        std::process::exit(2);
    }
    println!("提问：{}", args.question);

    let answer = loop_::run_turn(&args.question, &client, &registry, &instructions);
    println!("\n========== 最终答案 ==========");
    println!("{answer}");
}
