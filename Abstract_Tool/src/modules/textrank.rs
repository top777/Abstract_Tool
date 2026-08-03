//! TextRank 抽取式摘要
//!
//! 职责：
//! - 将文本切分为句子
//! - 基于词重叠构建句子相似度图
//! - 迭代计算句子中心度（PageRank）
//! - 选取 top N 句作为摘要，按原文顺序输出

use crate::modules::tokenizer;
use std::collections::HashSet;

/// TextRank 摘要器
pub struct TextRankSummarizer {
    damping: f64,      // 阻尼系数
    max_iter: usize,   // 最大迭代次数
    tolerance: f64,    // 收敛容差
}

impl Default for TextRankSummarizer {
    fn default() -> Self {
        Self {
            damping: 0.85,
            max_iter: 100,
            tolerance: 1e-6,
        }
    }
}

impl TextRankSummarizer {
    pub fn new(damping: f64, max_iter: usize, tolerance: f64) -> Self {
        Self {
            damping,
            max_iter,
            tolerance,
        }
    }

    /// 生成摘要（无权重，向后兼容）
    pub fn summarize(&self, text: &str, top_n: usize) -> Vec<SentenceScore> {
        self.summarize_weighted(text, top_n, &[])
    }

    /// 生成加权摘要
    ///
    /// `weights` 为每个句子的先验权重（0~1），
    /// 空数组表示所有句子等权重（退化为标准 TextRank）
    ///
    /// 加权策略：
    /// - PageRank 初始值按权重分配（权重高的句子起步分更高）
    /// - 边相似度乘以两端节点权重的几何均值
    pub fn summarize_weighted(
        &self,
        text: &str,
        top_n: usize,
        weights: &[f64],
    ) -> Vec<SentenceScore> {
        let sentences = split_sentences(text);
        if sentences.is_empty() {
            return Vec::new();
        }

        let n = sentences.len();
        let top_n = top_n.min(n);

        // 对每个句子分词
        let sentence_tokens: Vec<Vec<String>> = sentences
            .iter()
            .map(|(s, _)| tokenizer::tokenize(s))
            .collect();

        // 构建相似度矩阵（邻接表），边权重 = sim * sqrt(w_i * w_j)  if weights available
        let use_weights = weights.len() == n;
        let mut graph: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        let mut in_weights: Vec<f64> = vec![0.0; n];

        for i in 0..n {
            for j in (i + 1)..n {
                let mut sim = cosine_similarity(&sentence_tokens[i], &sentence_tokens[j]);
                if use_weights {
                    // 边权重 = 语义相似度 × 两端节点权重的几何均值
                    let edge_factor = (weights[i] * weights[j]).sqrt();
                    sim *= edge_factor;
                }
                if sim > 0.0 {
                    graph[i].push((j, sim));
                    graph[j].push((i, sim));
                    in_weights[j] += sim;
                    in_weights[i] += sim;
                }
            }
        }

        // 归一化出边权重
        let mut out_sum: Vec<f64> = vec![0.0; n];
        for i in 0..n {
            for &(_, w) in &graph[i] {
                out_sum[i] += w;
            }
        }

        // PageRank 初始值：有权重时按权重分配，否则均匀分配
        let mut scores: Vec<f64>;
        if use_weights {
            let total_w: f64 = weights.iter().sum();
            scores = weights
                .iter()
                .map(|w| if total_w > 0.0 { w / total_w } else { 1.0 / n as f64 })
                .collect();
        } else {
            scores = vec![1.0 / n as f64; n];
        }

        // PageRank 迭代（有权重时，damping 的随机跳转也偏向高权重节点）
        for _ in 0..self.max_iter {
            let mut new_scores = vec![0.0; n];
            let mut diff = 0.0;

            for i in 0..n {
                let mut incoming = 0.0;
                for &(j, w) in &graph[i] {
                    if out_sum[j] > 0.0 {
                        incoming += w / out_sum[j] * scores[j];
                    }
                }

                // 随机跳转概率：有权重时按权重分配，否则均匀
                let random_jump = if use_weights {
                    let total_w: f64 = weights.iter().sum();
                    if total_w > 0.0 {
                        weights[i] / total_w
                    } else {
                        1.0 / n as f64
                    }
                } else {
                    1.0 / n as f64
                };

                new_scores[i] = (1.0 - self.damping) * random_jump + self.damping * incoming;
                diff += (new_scores[i] - scores[i]).abs();
            }

            scores = new_scores;
            if diff < self.tolerance {
                break;
            }
        }

        // 构建结果
        let mut result: Vec<SentenceScore> = sentences
            .into_iter()
            .enumerate()
            .map(|(idx, (text, is_heading))| SentenceScore {
                index: idx,
                text,
                score: scores[idx],
                is_heading,
            })
            .collect();

        // 按得分降序取 top_n，然后按原文顺序排序
        result.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        result.truncate(top_n);
        result.sort_by_key(|s| s.index);

        result
    }
}

/// 句子得分
#[derive(Debug, Clone)]
pub struct SentenceScore {
    pub index: usize,
    pub text: String,
    pub score: f64,
    pub is_heading: bool,
}

/// 将文本切分为句子
///
/// 支持中英文句子分隔符：。！？.!?
/// 策略：以换行为段落边界，段落内按句末标点切分；无标点结尾的短行（标题行）独立成句
/// 返回 (句子, 是否为标题行)
pub fn split_sentences(text: &str) -> Vec<(String, bool)> {
    let mut sentences: Vec<(String, bool)> = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        // 过滤非内容行：URL、分隔线、纯数字行
        if is_non_content_line(line) {
            continue;
        }

        let chars: Vec<char> = line.chars().collect();

        // 如果该行没有句末标点，视为标题/独立片段，直接作为一句
        let has_sentence_end = chars.iter().any(|c| matches!(c, '。' | '！' | '？' | '.' | '!' | '?'));
        if !has_sentence_end {
            if line.chars().count() >= 2 {
                sentences.push((line.to_string(), true));
            }
            continue;
        }

        // 按句末标点切分
        let mut start = 0;
        for (i, &ch) in chars.iter().enumerate() {
            if matches!(ch, '。' | '！' | '？' | '!' | '?') {
                let sentence: String = chars[start..=i].iter().collect();
                let trimmed = sentence.trim();
                if !trimmed.is_empty() {
                    sentences.push((trimmed.to_string(), false));
                }
                start = i + 1;
            } else if ch == '.' {
                // . 仅在后面是空格或行尾时才视为句末（避免 "3." "v2.0" 被误判）
                let next_is_space_or_end = i + 1 >= chars.len() || chars[i + 1].is_whitespace();
                // 同时前面不能是数字（避免 "3." 被切分）
                let prev_is_digit = i > 0 && chars[i - 1].is_ascii_digit();
                if next_is_space_or_end && !prev_is_digit {
                    let sentence: String = chars[start..=i].iter().collect();
                    let trimmed = sentence.trim();
                    if !trimmed.is_empty() {
                        sentences.push((trimmed.to_string(), false));
                    }
                    start = i + 1;
                }
            }
        }

        // 行尾无标点残余
        if start < chars.len() {
            let remainder: String = chars[start..].iter().collect();
            let trimmed = remainder.trim();
            if !trimmed.is_empty() {
                sentences.push((trimmed.to_string(), false));
            }
        }
    }

    // 过滤过短的句子（少于 8 个字符的可能是碎片）
    sentences
        .into_iter()
        .filter(|(s, _)| s.chars().count() >= 8)
        .collect()
}

/// 判断是否为非内容行（URL、分隔线、纯数字等）
fn is_non_content_line(line: &str) -> bool {
    // URL
    if line.starts_with("http://") || line.starts_with("https://") || line.starts_with("www.") {
        return true;
    }
    // 分隔线：全 = - * _ 空格
    if !line.is_empty() && line.chars().all(|c| matches!(c, '=' | '-' | '*' | '_' | ' ' | '\t')) {
        return true;
    }
    // 分隔线变体：超过 40% 是分隔符字符，或包含连续 4+ 个 = - *
    if !line.is_empty() {
        let sep_count = line.chars().filter(|c| matches!(c, '=' | '-' | '*' | '_')).count();
        if sep_count * 100 / line.chars().count() > 40 {
            return true;
        }
        // 连续 4+ 分隔符（如 ====、----、****）
        if line.contains("====") || line.contains("----") || line.contains("****") {
            return true;
        }
    }
    // 纯数字
    if !line.is_empty() && line.chars().all(|c| c.is_ascii_digit() || c.is_whitespace()) {
        return true;
    }
    false
}

/// 计算两个词袋的余弦相似度
fn cosine_similarity(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }

    let set_a: HashSet<&str> = a.iter().map(|s| s.as_str()).collect();
    let set_b: HashSet<&str> = b.iter().map(|s| s.as_str()).collect();

    let intersection: f64 = set_a.intersection(&set_b).count() as f64;
    let norm_a = (set_a.len() as f64).sqrt();
    let norm_b = (set_b.len() as f64).sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        intersection / (norm_a * norm_b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_sentences() {
        // 单行多句：有标点的被切分，短句（<8字符）被过滤
        let text = "这是一段测试句子！这是第二段测试句子？这是第三段测试句子。";
        let sents = split_sentences(text);
        assert_eq!(sents.len(), 3);
        assert_eq!(sents[0].0, "这是一段测试句子！");
        assert_eq!(sents[1].0, "这是第二段测试句子？");
        assert_eq!(sents[2].0, "这是第三段测试句子。");
    }

    #[test]
    fn test_cosine_similarity() {
        let a = vec!["自然".to_string(), "语言".to_string(), "处理".to_string()];
        let b = vec!["自然".to_string(), "语言".to_string(), "理解".to_string()];
        let sim = cosine_similarity(&a, &b);
        assert!(sim > 0.0 && sim <= 1.0);
    }

    #[test]
    fn test_summarize() {
        let text = "\
自然语言处理是人工智能的一个重要方向。它研究如何让计算机理解和生成人类语言。
深度学习技术的发展极大地推动了自然语言处理的进步。目前大语言模型已经能够完成多种语言任务。
未来自然语言处理将在更多领域得到应用。机器翻译是自然语言处理的经典任务之一。
情感分析也是自然语言处理的重要应用。文本摘要可以帮助人们快速获取信息。";
        let summarizer = TextRankSummarizer::default();
        let summary = summarizer.summarize(text, 3);
        assert!(!summary.is_empty());
        assert!(summary.len() <= 3);
        // 句子应按原文顺序
        for i in 1..summary.len() {
            assert!(summary[i].index > summary[i - 1].index);
        }
    }
}
