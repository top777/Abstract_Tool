//! Abstract Tool — Markdown 文本摘要提炼 CLI
//!
//! 基于迅读助手（QuickDigest）设计思路实现：
//! - Markdown 解析与目录提取
//! - 滑动窗口分块
//! - TF-IDF 词频分析与核心术语标注
//! - TextRank 抽取式摘要

mod modules;

use anyhow::{Context, Result};
use clap::Parser;
use modules::pipeline::{self, PipelineConfig};
use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::PathBuf;

/// Abstract Tool — 从 Markdown 文本中提炼核心摘要
#[derive(Parser, Debug)]
#[command(
    name = "abstract-tool",
    version = "0.1.0",
    about = "从 Markdown 文本中提炼核心摘要（TF-IDF + TextRank）",
    long_about = r#"Abstract Tool —— 基于滑动窗口与结构引导的快速文献精读工具

处理流程：
  1. Markdown 解析与目录提取
  2. 滑动窗口分块
  3. TF-IDF 词频分析与核心术语标注
  4. TextRank 抽取式摘要生成

示例：
  abstract-tool input.md
  abstract-tool input.md -n 3 --top-terms 20
  cat article.md | abstract-tool
  abstract-tool input.md --no-toc --no-terms
"#
)]
struct Cli {
    /// 输入文件路径（不指定则从标准输入读取）
    #[arg(value_name = "FILE")]
    input: Option<PathBuf>,

    /// 摘要句子数 [default: 5]
    #[arg(short, long, default_value_t = 5)]
    sentences: usize,

    /// 展示的核心术语数 [default: 15]
    #[arg(short = 't', long, default_value_t = 15)]
    top_terms: usize,

    /// 滑动窗口大小（字符数）[default: 500]
    #[arg(short = 'W', long, default_value_t = 500)]
    window_size: usize,

    /// 滑动步长（字符数）[default: 250]
    #[arg(short = 'S', long, default_value_t = 250)]
    step_size: usize,

    /// 不显示目录结构
    #[arg(long)]
    no_toc: bool,

    /// 不显示核心术语
    #[arg(long)]
    no_terms: bool,

    /// 显示句子得分（调试用）
    #[arg(long)]
    show_scores: bool,

    /// 纯文本输出模式（仅输出摘要，无装饰）
    #[arg(short, long)]
    plain: bool,
}

/// 获取命令行参数（Windows 下使用 GetCommandLineW + CommandLineToArgvW 避免中文路径编码问题）
fn collect_args() -> Vec<std::ffi::OsString> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::System::Environment::GetCommandLineW;
        use windows_sys::Win32::UI::Shell::CommandLineToArgvW;
        unsafe {
            let cmd = GetCommandLineW();
            let mut argc: i32 = 0;
            let argv = CommandLineToArgvW(cmd, &mut argc);
            if argv.is_null() {
                return vec![];
            }
            let mut args = Vec::with_capacity(argc as usize);
            for i in 0..argc as usize {
                let item = *argv.add(i);
                let len = (0..).take_while(|&j| *item.add(j) != 0).count();
                let slice = std::slice::from_raw_parts(item, len);
                args.push(std::ffi::OsString::from_wide(slice));
            }
            args
        }
    }
    #[cfg(not(windows))]
    {
        env::args_os().collect()
    }
}

fn main() -> Result<()> {
    let args = collect_args();
    let cli = Cli::try_parse_from(args)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    // 读取输入
    let input = match &cli.input {
        Some(path) => {
            fs::read_to_string(path)
                .with_context(|| format!("读取文件失败: {}", path.display()))?
        }
        None => {
            // 直接双击 exe 时 stdin 是终端，显示帮助后退出，避免卡住
            if io::stdin().is_terminal() {
                use clap::CommandFactory;
                Cli::command().print_help()?;
                println!();
                std::process::exit(0);
            }
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .context("从标准输入读取失败")?;
            if buf.trim().is_empty() {
                anyhow::bail!("未收到输入。请提供 Markdown 文件路径或通过管道传入内容。");
            }
            buf
        }
    };

    // 构建配置
    let config = PipelineConfig {
        window_size: cli.window_size,
        step_size: cli.step_size,
        summary_sentences: cli.sentences,
        top_terms: cli.top_terms,
        show_toc: !cli.no_toc,
        show_terms: !cli.no_terms,
        show_scores: cli.show_scores,
    };

    // 运行管道
    let result = pipeline::run(&input, config)?;

    // 输出
    if cli.plain {
        // 纯文本模式：只输出摘要
        for sent in &result.summary {
            println!("{}", sent.text);
        }
    } else {
        print!("{}", pipeline::format_output(&result));
    }

    Ok(())
}
