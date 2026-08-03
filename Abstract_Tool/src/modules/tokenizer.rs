//! 分词与停用词过滤（纯 Rust 实现，无 C 依赖）
//!
//! 职责：
//! - 中文：基于字符 bigram 的分词（跳过停用词单字）
//! - 英文：基于空格与标点分词
//! - 过滤停用词、纯数字、单字符
//! - 输出词元列表供 TF-IDF 使用

use unicode_segmentation::UnicodeSegmentation;

/// 中文停用词表（精简版，覆盖最常见的虚词、代词、助词等）
const CN_STOPWORDS: &[&str] = &[
    "的", "了", "在", "是", "我", "有", "和", "就", "不", "人", "都", "一", "一个",
    "上", "也", "很", "到", "说", "要", "去", "你", "会", "着", "没有", "看", "好",
    "自己", "这", "他", "她", "它", "们", "那", "些", "什么", "怎么", "如何", "为什么",
    "哪", "哪个", "哪里", "多少", "几", "谁", "吗", "呢", "吧", "啊", "哦", "嗯",
    "呀", "哈", "嘛", "被", "把", "从", "向", "对", "与", "及", "或", "但", "而",
    "然而", "不过", "因此", "所以", "因为", "由于", "虽然", "即使", "如果", "假如",
    "则", "乃", "且", "并", "而", "之", "其", "此", "该", "各", "每", "某", "另",
    "即", "便", "就", "才", "还", "又", "再", "亦", "越", "最", "更",
    "非常", "已经", "正在", "曾经", "将", "可以", "能", "能够", "应该", "必须",
    "需要", "得", "地", "过", "来", "去", "起", "出", "入", "下", "中", "内", "外",
    "里", "间", "边", "面", "方", "头", "部", "类", "种", "些", "下", "等", "等等",
    "以及", "或者", "并且", "但是", "可是", "只是", "而是", "而且", "同时", "此外",
    "另外", "其次", "首先", "最后", "总之", "总而言之", "综上所述", "例如", "比如",
    "像", "如", "属", "属于", "关于", "对于", "至于", "按照", "根据", "通过",
    "经过", "随着", "除了", "除", "以外", "以内", "之间", "其中", "其他",
    "其余", "其它", "有的", "所有", "任何", "一切", "全部", "整个", "部分",
    "大部分", "少数", "多数", "一些", "一点", "许多", "很多", "几个", "两种",
    "方面", "角度", "层面", "领域", "范围", "过程", "结果", "目的", "目标",
    "方法", "方式", "手段", "途径", "步骤", "阶段", "时期", "时代", "年代",
    "今年", "去年", "明年", "今天", "昨天", "明天", "现在", "以前", "以后",
    "当时", "后来", "之前", "之后", "期间", "时候", "时间", "时刻", "目前",
    "当前", "最近", "刚刚", "刚", "已", "曾", "仍", "依然", "依旧", "尚",
    "尚未", "并未", "并没", "毫无", "绝非", "并不", "没", "未", "无", "非",
    "别", "勿", "莫",
    "大", "小", "高", "低", "多", "少", "左", "右",
    "词", "预", "向", "模", "语", "言", "智", "能", "网", "络",
    "机", "器", "学", "习", "型", "据", "结", "构",
    "让", "给", "叫", "请", "使", "令", "派", "要求", "规定", "确定",
    "认为", "觉得", "感到", "以为", "知道", "了解", "明白", "理解",
    "希望", "期望", "愿意", "想", "打算", "计划", "准备", "开始",
    "继续", "坚持", "保持", "完成", "实现", "达到", "获得", "取得",
    "成为", "作为", "属于", "位于", "处于", "具有", "拥有",
    "包含", "包括", "涉及", "涵盖", "覆盖", "影响", "决定", "制约",
    "限制", "促进", "推动", "带动", "引导", "指导", "领导", "管理",
    "组织", "协调", "配合", "参与", "加入", "进入", "退出", "离开",
];

/// 英文停用词表（精简版）
const EN_STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "if", "then", "else", "when",
    "at", "by", "for", "with", "about", "against", "between", "into",
    "through", "during", "before", "after", "above", "below", "to", "from",
    "up", "down", "in", "out", "on", "off", "over", "under", "again",
    "further", "then", "once", "here", "there", "where", "why", "how",
    "all", "both", "each", "few", "more", "most", "other", "some", "such",
    "no", "nor", "not", "only", "own", "same", "so", "than", "too", "very",
    "s", "t", "can", "will", "just", "don", "should", "now", "is", "are",
    "was", "were", "be", "been", "being", "have", "has", "had", "do", "does",
    "did", "of", "this", "that", "these", "those", "i", "me", "my", "myself",
    "we", "our", "ours", "ourselves", "you", "your", "yours", "yourself",
    "he", "him", "his", "himself", "she", "her", "hers", "herself", "it",
    "its", "itself", "they", "them", "their", "theirs", "themselves", "what",
    "which", "who", "whom", "this", "that", "am",
];

/// 停用词集合（用于快速查找）
struct StopWords {
    cn: std::collections::HashSet<String>,
    en: std::collections::HashSet<String>,
}

impl StopWords {
    fn new() -> Self {
        // 用 const 初始化避免 once_cell
        Self {
            cn: CN_STOPWORDS.iter().map(|s| s.to_string()).collect(),
            en: EN_STOPWORDS.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn is_stopword(&self, word: &str) -> bool {
        let w = word.to_lowercase();
        self.cn.contains(w.as_str()) || self.en.contains(w.as_str())
    }
}

fn get_stopwords() -> &'static StopWords {
    use std::sync::OnceLock;
    static SW: OnceLock<StopWords> = OnceLock::new();
    SW.get_or_init(StopWords::new)
}

/// 对文本进行分词，返回过滤后的词元列表
///
/// 策略：
/// - 中文段：字符 bigram（相邻两个汉字组成一个词元），停用词单字跳过
/// - 英文段：按空格/标点分词，过滤停用词、纯数字、长度 < 2 的词
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let stop = get_stopwords();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let segments = split_by_script(line);
        for (is_cn, seg) in segments {
            if seg.is_empty() {
                continue;
            }
            if is_cn {
                // 中文 bigram：至少一字非停用词即可生成（避免"人"是停用词导致
                // "人工"被丢弃）。两字都是停用词才跳过。
                // 不产生单字，避免噪音。
                let chars: Vec<char> = seg.chars().filter(|c| !c.is_whitespace()).collect();
                let mut i = 0;
                while i < chars.len() {
                    let c = chars[i];
                    let c_str: String = c.to_string();

                    // 标点直接跳过
                    if is_punctuation(&c_str) {
                        i += 1;
                        continue;
                    }

                    // 尝试 bigram — 至少一字非停用词
                    if i + 1 < chars.len() {
                        let next = chars[i + 1];
                        let next_str: String = next.to_string();
                        if !is_punctuation(&next_str) {
                            let c_sw = stop.is_stopword(&c_str);
                            let n_sw = stop.is_stopword(&next_str);
                            if !c_sw || !n_sw {
                                // 至少一字非停用词 → 生成 bigram
                                let bigram = format!("{}{}", c, next);
                                tokens.push(bigram);
                            }
                        }
                    }

                    // 不保留单字，继续
                    i += 1;
                }
            } else {
                // 英文/数字段：按空格和标点分词，最少 3 字符
                for word in seg.unicode_words() {
                    let word = word.to_lowercase();
                    if word.len() < 3 {
                        continue;
                    }
                    if is_pure_number(&word) {
                        continue;
                    }
                    if stop.is_stopword(&word) {
                        continue;
                    }
                    tokens.push(word);
                }
            }
        }
    }

    tokens
}

/// 按"中文相关字符"与"非中文字符"将字符串分段
/// 返回 Vec<(是否中文段, 段内容)>
fn split_by_script(s: &str) -> Vec<(bool, String)> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut current_is_cn: Option<bool> = None;

    for ch in s.chars() {
        let is_cn = is_cjk(ch);
        match current_is_cn {
            None => {
                current_is_cn = Some(is_cn);
                current.push(ch);
            }
            Some(cn) if cn == is_cn => {
                current.push(ch);
            }
            Some(_) => {
                if !current.trim().is_empty() {
                    result.push((current_is_cn.unwrap(), current.clone()));
                }
                current.clear();
                current.push(ch);
                current_is_cn = Some(is_cn);
            }
        }
    }

    if !current.trim().is_empty() {
        if let Some(cn) = current_is_cn {
            result.push((cn, current));
        }
    }

    result
}

/// 判断字符是否为 CJK 相关字符
fn is_cjk(ch: char) -> bool {
    matches!(ch,
        '\u{4E00}'..='\u{9FFF}' |  // CJK 统一汉字
        '\u{3400}'..='\u{4DBF}' |  // CJK 扩展 A
        '\u{20000}'..='\u{2A6DF}' | // CJK 扩展 B
        '\u{F900}'..='\u{FAFF}' |   // CJK 兼容汉字
        '\u{3000}'..='\u{303F}' |   // CJK 符号和标点
        '\u{FF00}'..='\u{FFEF}'     // 全角字符
    )
}

/// 判断字符串是否全为标点
fn is_punctuation(s: &str) -> bool {
    s.chars().all(|c| {
        c.is_ascii_punctuation() || matches!(c,
            '\u{3000}'..='\u{303F}' |
            '\u{FF00}'..='\u{FFEF}'
        )
    })
}

/// 判断字符串是否全为数字
fn is_pure_number(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

/// 对文本进行分词，返回 (词, 词性) 列表
///
/// 纯 Rust 实现不依赖 jieba，词性使用启发式规则：
/// - 中文词：统一标记为 "n"（名词），因为无词典无法精确标注
/// - 英文词：标记为 "eng"
pub fn tokenize_with_pos(text: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let stop = get_stopwords();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let segments = split_by_script(line);
        for (is_cn, seg) in segments {
            if seg.is_empty() {
                continue;
            }
            if is_cn {
                let chars: Vec<char> = seg.chars().filter(|c| !c.is_whitespace()).collect();
                let mut i = 0;
                while i < chars.len() {
                    let c = chars[i];
                    let c_str: String = c.to_string();

                    if is_punctuation(&c_str) {
                        i += 1;
                        continue;
                    }

                    if i + 1 < chars.len() {
                        let next = chars[i + 1];
                        let next_str: String = next.to_string();
                        if !is_punctuation(&next_str) {
                            let c_sw = stop.is_stopword(&c_str);
                            let n_sw = stop.is_stopword(&next_str);
                            if !c_sw || !n_sw {
                                let bigram = format!("{}{}", c, next);
                                result.push((bigram, "n".to_string()));
                            }
                        }
                    }

                    i += 1;
                }
            } else {
                for word in seg.unicode_words() {
                    let word = word.to_lowercase();
                    if word.len() < 3 || is_pure_number(&word) || stop.is_stopword(&word) {
                        continue;
                    }
                    result.push((word, "eng".to_string()));
                }
            }
        }
    }

    result
}

/// 判断词性是否为实词（用于核心术语筛选）
///
/// 纯 Rust 实现中：
/// - "n" = 中文名词（默认实词）
/// - "eng" = 英文词（默认实词）
pub fn is_content_word_pos(pos: &str) -> bool {
    matches!(pos, "n" | "eng" | "nr" | "ns" | "v" | "a" | "i" | "j" | "x" | "z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_chinese() {
        let tokens = tokenize("自然语言处理是人工智能的重要方向");
        // bigram-only: 应包含 "自然"、"处理"、"重要"、"方向" 等
        assert!(tokens.contains(&"自然".to_string()) || tokens.contains(&"处理".to_string()));
        // 停用词应被过滤
        assert!(!tokens.contains(&"是".to_string()));
        assert!(!tokens.contains(&"的".to_string()));
        // 单字不应出现
        assert!(!tokens.contains(&"然".to_string()));
    }

    #[test]
    fn test_tokenize_english() {
        let tokens = tokenize("Natural language processing is a subfield of AI.");
        assert!(tokens.contains(&"natural".to_string()));
        assert!(tokens.contains(&"language".to_string()));
        assert!(tokens.contains(&"processing".to_string()));
        assert!(tokens.contains(&"subfield".to_string()));
        // 停用词
        assert!(!tokens.contains(&"is".to_string()));
        assert!(!tokens.contains(&"a".to_string()));
    }

    #[test]
    fn test_split_by_script() {
        let segs = split_by_script("Hello世界World");
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0], (false, "Hello".to_string()));
        assert_eq!(segs[1], (true, "世界".to_string()));
        assert_eq!(segs[2], (false, "World".to_string()));
    }

    #[test]
    fn test_content_word_pos() {
        assert!(is_content_word_pos("n"));
        assert!(is_content_word_pos("nr"));
        assert!(is_content_word_pos("v"));
        assert!(is_content_word_pos("eng"));
        assert!(!is_content_word_pos("p")); // 介词
        assert!(!is_content_word_pos("u")); // 助词
    }
}
