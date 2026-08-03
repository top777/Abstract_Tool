//! 句子权重调整模块
//!
//! 三个核心机制：
//! 1. 标题相关性——与标题语义差距大的关键字 → 低权重
//! 2. 两遍阅读——第一遍提取中心思想，第二遍重评句子相关性
//! 3. 噪音传播——垃圾区域周围文本也被降权（信息区域集中性）

use crate::modules::tokenizer;
use std::collections::{HashMap, HashSet};

/// 权重计算配置
pub struct WeightConfig {
    pub title_weight: f64,
    pub theme_weight: f64,
    pub noise_penalty: f64,
    pub noise_window: usize,
}

impl Default for WeightConfig {
    fn default() -> Self {
        Self {
            title_weight: 0.30,
            theme_weight: 0.50,
            noise_penalty: 0.20,
            noise_window: 2,
        }
    }
}

// ── 标题关键词 ──

/// 从标题列表中提取关键词集
pub fn extract_title_keywords(titles: &[String]) -> HashSet<String> {
    let mut keywords = HashSet::new();
    for title in titles {
        for t in tokenizer::tokenize(title) {
            keywords.insert(t);
        }
    }
    keywords
}

/// Jaccard 相似度：句子词集 vs 标题词集
fn title_relevance(sentence_tokens: &HashSet<String>, title_kw: &HashSet<String>) -> f64 {
    if title_kw.is_empty() || sentence_tokens.is_empty() {
        return 0.5;
    }
    let inter = sentence_tokens.intersection(title_kw).count() as f64;
    let union = sentence_tokens.union(title_kw).count() as f64;
    if union == 0.0 {
        0.5
    } else {
        inter / union
    }
}

// ── 中心主题提取（两遍阅读） ──

/// 从第一遍 TextRank 结果中提取全文中心思想关键词
///
/// `scored` 为 (得分, 句子文本) 列表，取 Top 30% 句中出现 ≥2 次的词作为中心主题
pub fn extract_central_theme(scored: &[(f64, &str)], top_ratio: f64) -> HashSet<String> {
    if scored.is_empty() {
        return HashSet::new();
    }

    let mut v: Vec<&(f64, &str)> = scored.iter().collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let top_n = ((v.len() as f64 * top_ratio).ceil() as usize).max(1).min(v.len());

    let mut freq: HashMap<String, usize> = HashMap::new();
    for (_s, text) in &v[..top_n] {
        for t in tokenizer::tokenize(text) {
            *freq.entry(t).or_insert(0) += 1;
        }
    }

    freq.into_iter()
        .filter(|(w, c)| *c >= 2 && w.chars().count() >= 2)
        .map(|(w, _)| w)
        .collect()
}

/// 句子与中心主题的重叠度：intersection / sqrt(|theme|)
fn theme_relevance(sentence_tokens: &HashSet<String>, theme: &HashSet<String>) -> f64 {
    if theme.is_empty() || sentence_tokens.is_empty() {
        return 0.5;
    }
    let inter = sentence_tokens.intersection(theme).count() as f64;
    let denom = (theme.len() as f64).sqrt();
    if denom == 0.0 {
        0.5
    } else {
        (inter / denom).min(1.0)
    }
}

// ── 噪音传播 ──

#[derive(Debug, PartialEq, Clone, Copy)]
enum Kind {
    Clean,
    Noise,
    Heading,
}

fn classify(sentences: &[(String, bool)]) -> Vec<Kind> {
    sentences
        .iter()
        .map(|(text, is_heading)| {
            if *is_heading {
                return Kind::Heading;
            }
            if is_noise(text) {
                return Kind::Noise;
            }
            Kind::Clean
        })
        .collect()
}

fn is_noise(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return true;
    }
    if text.starts_with("http") || text.starts_with("https") || text.starts_with("www.") {
        return true;
    }
    if chars.iter().all(|c| matches!(c, '=' | '-' | '*' | '_' | ' ' | '\t' | '\n')) {
        return true;
    }
    let sep = chars.iter().filter(|c| matches!(c, '=' | '-' | '*' | '_')).count();
    if sep * 100 / chars.len() > 40 {
        return true;
    }
    if text.contains("====") || text.contains("----") || text.contains("****") {
        return true;
    }
    if chars.len() < 5 {
        return true;
    }
    if chars.iter().all(|c| c.is_ascii_punctuation() || c.is_ascii_whitespace()) {
        return true;
    }
    false
}

/// 噪音传播：噪音句满分惩罚，邻句按 exp(-d) 衰减
fn noise_penalties(kinds: &[Kind], window: usize) -> Vec<f64> {
    let n = kinds.len();
    let mut p = vec![0.0; n];
    for i in 0..n {
        if kinds[i] == Kind::Noise {
            p[i] = 1.0;
            for d in 1..=window {
                let decay = (-(d as f64)).exp();
                if i >= d && kinds[i - d] != Kind::Noise {
                    if decay > p[i - d] { p[i - d] = decay; }
                }
                if i + d < n && kinds[i + d] != Kind::Noise {
                    if decay > p[i + d] { p[i + d] = decay; }
                }
            }
        }
    }
    p
}

// ── 综合权重 ──

/// 为每个句子计算综合权重（0~1）
///
/// weight = title_weight × title_rel + theme_weight × theme_rel − noise_penalty × noise
pub fn compute_sentence_weights(
    sentences: &[(String, bool)],
    title_keywords: &HashSet<String>,
    theme_keywords: &HashSet<String>,
    config: &WeightConfig,
) -> Vec<f64> {
    if sentences.is_empty() {
        return Vec::new();
    }

    let kinds = classify(sentences);
    let noise_p = noise_penalties(&kinds, config.noise_window);
    let mut weights = Vec::with_capacity(sentences.len());

    for (i, (text, is_heading)) in sentences.iter().enumerate() {
        if *is_heading || kinds[i] == Kind::Noise {
            weights.push(0.01);
            continue;
        }

        let tokens: HashSet<String> = tokenizer::tokenize(text).into_iter().collect();
        let tr = title_relevance(&tokens, title_keywords);
        let th = theme_relevance(&tokens, theme_keywords);

        let w = config.title_weight * tr
            + config.theme_weight * th
            - config.noise_penalty * noise_p[i];

        weights.push(w.clamp(0.05, 1.0));
    }

    weights
}
