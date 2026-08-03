//! TF-IDF 词频分析
//!
//! 职责：
//! - 统计全局词频 Freq(word)
//! - 计算逆文档频率 IDF(word) = log(N / df(word))
//! - 计算 TF-IDF 得分
//! - 依据得分分布和词性标注，将词分为：核心术语 / 常见词 / 停用词
//! - 提取全局核心术语集 KW

use crate::modules::tokenizer::{self, is_content_word_pos};
use indexmap::IndexMap;
use std::collections::HashMap;

/// 词的全局统计信息
#[derive(Debug, Clone)]
pub struct WordStats {
    pub word: String,
    pub total_freq: usize,       // 全局出现次数
    pub doc_freq: usize,         // 出现在多少个块中
    pub tfidf: f64,              // 全局 TF-IDF 得分
    pub label: WordLabel,        // 词标签
    pub pos: String,             // 词性
}

/// 词标签（对齐说明书 3.6 节）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordLabel {
    CoreTerm,   // 核心术语：TF-IDF > η 且为实词
    Common,     // 常见词：中等频率，非停用词
    StopWord,   // 停用词：极高频率无区分度
}

/// TF-IDF 分析器
#[derive(Debug)]
pub struct TfIdfAnalyzer {
    pub total_blocks: usize,
    pub word_stats: IndexMap<String, WordStats>, // 保持插入顺序
    pub core_terms: Vec<String>,                  // 核心术语集 KW
    pub threshold: f64,                           // 核心术语阈值 η
}

impl TfIdfAnalyzer {
    /// 构建分析器
    ///
    /// `blocks` 是滑动窗口切分后的文本块列表
    pub fn new(blocks: &[String]) -> Self {
        let total_blocks = blocks.len();
        if total_blocks == 0 {
            return Self {
                total_blocks: 0,
                word_stats: IndexMap::new(),
                core_terms: Vec::new(),
                threshold: 0.0,
            };
        }

        // 1. 统计每个块的词频
        let mut block_term_freqs: Vec<HashMap<String, usize>> = Vec::with_capacity(total_blocks);
        let mut global_freq: HashMap<String, usize> = HashMap::new();
        let mut doc_freq: HashMap<String, usize> = HashMap::new();
        let mut word_pos: HashMap<String, String> = HashMap::new();

        for block in blocks {
            let tagged = tokenizer::tokenize_with_pos(block);
            let mut local_freq: HashMap<String, usize> = HashMap::new();
            for (word, pos) in &tagged {
                *local_freq.entry(word.clone()).or_insert(0) += 1;
                *global_freq.entry(word.clone()).or_insert(0) += 1;
                word_pos.insert(word.clone(), pos.clone());
            }
            // 文档频率：每个词在该块中出现即计 1
            for word in local_freq.keys() {
                *doc_freq.entry(word.clone()).or_insert(0) += 1;
            }
            block_term_freqs.push(local_freq);
        }

        // 2. 计算 IDF 和 TF-IDF
        let n = total_blocks as f64;
        let mut word_stats: IndexMap<String, WordStats> = IndexMap::new();
        let mut tfidf_values: Vec<f64> = Vec::new();

        for (word, &total_freq) in &global_freq {
            let df = *doc_freq.get(word).unwrap_or(&1).max(&1);

            // 过滤噪音：只出现在 1 个块中且总频次 <= 1 的词（hapax legomena）
            if df <= 1 && total_freq <= 1 {
                continue;
            }

            let idf = (n / df as f64).ln();
            // TF 使用归一化频率（总出现次数 / 总词数）
            let total_terms: usize = global_freq.values().sum();
            let tf = total_freq as f64 / total_terms.max(1) as f64;
            let tfidf = tf * idf;
            tfidf_values.push(tfidf);

            let pos = word_pos.get(word).cloned().unwrap_or_default();
            word_stats.insert(
                word.clone(),
                WordStats {
                    word: word.clone(),
                    total_freq,
                    doc_freq: df,
                    tfidf,
                    label: WordLabel::Common, // 临时，后续更新
                    pos,
                },
            );
        }

        // 3. 计算阈值 η（第 85 百分位）
        let threshold = percentile(&mut tfidf_values, 0.85);

        // 4. 打标签
        let mut core_terms: Vec<String> = Vec::new();
        for stats in word_stats.values_mut() {
            if stats.tfidf >= threshold && is_content_word_pos(&stats.pos) {
                stats.label = WordLabel::CoreTerm;
                core_terms.push(stats.word.clone());
            } else if stats.total_freq > total_blocks * 3 && stats.tfidf < threshold {
                // 高频但低 TF-IDF → 停用词
                stats.label = WordLabel::StopWord;
            } else {
                stats.label = WordLabel::Common;
            }
        }

        // 按 TF-IDF 降序排列核心术语
        core_terms.sort_by(|a, b| {
            let sa = word_stats.get(a).map(|s| s.tfidf).unwrap_or(0.0);
            let sb = word_stats.get(b).map(|s| s.tfidf).unwrap_or(0.0);
            sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
        });

        Self {
            total_blocks,
            word_stats,
            core_terms,
            threshold,
        }
    }

    /// 获取指定词的 TF-IDF 得分
    pub fn get_tfidf(&self, word: &str) -> f64 {
        self.word_stats.get(word).map(|s| s.tfidf).unwrap_or(0.0)
    }

    /// 获取 top N 核心术语
    pub fn top_core_terms(&self, n: usize) -> &[String] {
        let end = n.min(self.core_terms.len());
        &self.core_terms[..end]
    }

    /// 获取所有词统计（按 TF-IDF 降序）
    pub fn ranked_words(&self) -> Vec<&WordStats> {
        let mut words: Vec<&WordStats> = self.word_stats.values().collect();
        words.sort_by(|a, b| b.tfidf.partial_cmp(&a.tfidf).unwrap_or(std::cmp::Ordering::Equal));
        words
    }
}

/// 计算百分位数（会排序输入）
fn percentile(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((values.len() - 1) as f64 * p) as usize;
    values[idx.min(values.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tfidf_basic() {
        let blocks = vec![
            "自然语言处理 是 人工智能 的 重要 方向".to_string(),
            "深度 学习 推动 了 自然语言 处理 的 发展".to_string(),
            "计算机 视觉 是 人工智能 的 另 一 个 方向".to_string(),
        ];
        let analyzer = TfIdfAnalyzer::new(&blocks);
        // bigram tokenization: "人工智能" → "人工" or "智能"
        // At least one of these bigrams should appear across multiple blocks
        assert!(analyzer.get_tfidf("人工") > 0.0 || analyzer.get_tfidf("智能") > 0.0);
        // 核心术语应包含实词
        assert!(!analyzer.core_terms.is_empty());
    }

    #[test]
    fn test_empty_blocks() {
        let analyzer = TfIdfAnalyzer::new(&[]);
        assert_eq!(analyzer.total_blocks, 0);
        assert!(analyzer.core_terms.is_empty());
    }
}
