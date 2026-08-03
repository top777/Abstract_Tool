//! 分析管道：串联解析、分块、TF-IDF、TextRank 各模块

use crate::modules::parser::{self, ParsedDoc};
use crate::modules::tfidf::TfIdfAnalyzer;
use crate::modules::textrank::{self, SentenceScore};
use crate::modules::weighting::{self, WeightConfig};

/// 管道配置
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    /// 滑动窗口大小（字符数）
    pub window_size: usize,
    /// 滑动步长（字符数）
    pub step_size: usize,
    /// 摘要句子数
    pub summary_sentences: usize,
    /// 展示的核心术语数
    pub top_terms: usize,
    /// 是否显示目录
    pub show_toc: bool,
    /// 是否显示词频统计
    pub show_terms: bool,
    /// 是否显示句子得分
    pub show_scores: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            window_size: 500,
            step_size: 250,
            summary_sentences: 5,
            top_terms: 15,
            show_toc: true,
            show_terms: true,
            show_scores: false,
        }
    }
}

/// 管道运行结果
#[derive(Debug)]
pub struct PipelineResult {
    pub doc: ParsedDoc,
    pub blocks: Vec<String>,
    pub analyzer: TfIdfAnalyzer,
    pub summary: Vec<SentenceScore>,
    pub config: PipelineConfig,
}

/// 运行完整管道（含两遍阅读加权）
pub fn run(input: &str, config: PipelineConfig) -> anyhow::Result<PipelineResult> {
    // 1. 解析 Markdown
    let doc = parser::parse(input)?;

    // 2. 滑动窗口分块
    let blocks = sliding_window(&doc.plain_text, config.window_size, config.step_size);

    // 3. TF-IDF 分析
    let analyzer = TfIdfAnalyzer::new(&blocks);

    // 4. 两遍阅读加权 TextRank 摘要
    let summarizer = textrank::TextRankSummarizer::default();
    let weight_config = WeightConfig::default();
    let max_cap = config.summary_sentences * 3 + 15;

    // 4a. 切分句子
    let sentences = textrank::split_sentences(&doc.plain_text);

    // 4b. 第一遍：标准 TextRank（无权重）
    let first_pass = summarizer.summarize(&doc.plain_text, max_cap);

    // 4c. 提取标题关键词
    let titles: Vec<String> = doc.toc.iter().map(|n| n.title.clone()).collect();
    let title_keywords = weighting::extract_title_keywords(&titles);

    // 4d. 从第一遍 Top 句中提取中心思想关键词
    let scored: Vec<(f64, &str)> = first_pass
        .iter()
        .map(|s| (s.score, s.text.as_str()))
        .collect();
    let theme_keywords = weighting::extract_central_theme(&scored, 0.30);

    // 4e. 计算每个句子的综合权重
    let weights = weighting::compute_sentence_weights(
        &sentences,
        &title_keywords,
        &theme_keywords,
        &weight_config,
    );

    // 4f. 第二遍：加权 TextRank → 最终摘要
    let mut summary = summarizer.summarize_weighted(&doc.plain_text, max_cap, &weights);
    summary.retain(|s| !s.is_heading);
    summary.truncate(config.summary_sentences);

    Ok(PipelineResult {
        doc,
        blocks,
        analyzer,
        summary,
        config,
    })
}

/// 滑动窗口切分
///
/// 给定文本、窗口大小 W、步长 S，生成块序列 B_i = text[i*S : i*S+W]
fn sliding_window(text: &str, window_size: usize, step_size: usize) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }

    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let w = window_size.max(1);
    let s = step_size.max(1);

    let mut blocks = Vec::new();
    let mut start = 0;

    while start < len {
        let end = (start + w).min(len);
        let block: String = chars[start..end].iter().collect();
        let trimmed = block.trim();
        if !trimmed.is_empty() {
            blocks.push(trimmed.to_string());
        }
        if end >= len {
            break;
        }
        start += s;
    }

    blocks
}

/// 格式化输出结果
pub fn format_output(result: &PipelineResult) -> String {
    let mut out = String::new();

    // 标题
    out.push_str("═══════════════════════════════════════════════════════\n");
    out.push_str("              Abstract Tool · 文本摘要提炼\n");
    out.push_str("═══════════════════════════════════════════════════════\n\n");

    // 文档统计
    out.push_str(&format!("📄 文档统计\n"));
    out.push_str(&format!("   纯文本字符数: {}\n", result.doc.plain_text.chars().count()));
    out.push_str(&format!("   滑动窗口块数: {}\n", result.blocks.len()));
    out.push_str(&format!("   核心术语阈值 η: {:.6}\n", result.analyzer.threshold));
    out.push_str(&format!("   核心术语数量: {}\n", result.analyzer.core_terms.len()));
    out.push('\n');

    // 目录
    if result.config.show_toc && !result.doc.toc.is_empty() {
        out.push_str("📑 目录结构\n");
        out.push_str(&parser::format_toc(&result.doc.toc, 1));
        out.push('\n');
    }

    // 核心术语
    if result.config.show_terms && !result.analyzer.core_terms.is_empty() {
        out.push_str("🔑 核心术语 (Top)\n");
        let top = result.analyzer.top_core_terms(result.config.top_terms);
        for (i, term) in top.iter().enumerate() {
            let tfidf = result.analyzer.get_tfidf(term);
            out.push_str(&format!("   {:2}. {:<12} TF-IDF: {:.6}\n", i + 1, term, tfidf));
        }
        out.push('\n');
    }

    // 摘要
    out.push_str("═══════════════════════════════════════════════════════\n");
    out.push_str("                    📝 核心摘要\n");
    out.push_str("═══════════════════════════════════════════════════════\n\n");

    if result.summary.is_empty() {
        out.push_str("   （文本过短，无法生成摘要）\n");
    } else {
        for (i, sent) in result.summary.iter().enumerate() {
            if result.config.show_scores {
                out.push_str(&format!(
                    "   [{}] (得分: {:.4}) {}\n",
                    i + 1,
                    sent.score,
                    sent.text
                ));
            } else {
                out.push_str(&format!("   {}\n", sent.text));
            }
            if i < result.summary.len() - 1 {
                out.push('\n');
            }
        }
    }

    out.push_str("\n═══════════════════════════════════════════════════════\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sliding_window() {
        let text = "abcdefghij";
        let blocks = sliding_window(text, 5, 3);
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0], "abcde");
        assert_eq!(blocks[1], "defgh");
        assert_eq!(blocks[2], "ghij");
    }

    #[test]
    fn test_pipeline() {
        let md = r#"
# 第一章

自然语言处理是人工智能的重要方向。深度学习推动了自然语言处理的发展。

# 第二章

计算机视觉也是人工智能的重要方向。图像识别是计算机视觉的核心任务。
"#;
        let config = PipelineConfig::default();
        let result = run(md, config).unwrap();
        assert!(!result.blocks.is_empty());
        assert!(!result.summary.is_empty());
    }
}
