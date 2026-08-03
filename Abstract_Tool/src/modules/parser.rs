//! Markdown 解析与目录树提取
//!
//! 职责：
//! - 解析 Markdown 标题层级（# ~ ######），构建树状目录（TOC）
//! - 提取纯文本（去除代码块、链接语法、HTML 标签等），保留段落边界
//! - 记录每个章节对应的字符偏移区间，供后续滑动窗口与精读定位使用

use anyhow::Result;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// 目录树节点
#[derive(Debug, Clone)]
pub struct TocNode {
    pub level: u8,        // 1 ~ 6 对应 # ~ ######
    pub title: String,
    pub start_char: usize, // 该章节在纯文本中的起始字符偏移
    pub end_char: usize,   // 结束字符偏移（不含）
    pub children: Vec<TocNode>,
}

/// 解析结果
#[derive(Debug)]
pub struct ParsedDoc {
    /// 去除 Markdown 标记后的纯文本（段落间以 \n 分隔）
    pub plain_text: String,
    /// 目录树（顶层章节列表）
    pub toc: Vec<TocNode>,
    /// 原始 Markdown 文本
    pub raw: String,
}

/// 解析 Markdown 文本
pub fn parse(input: &str) -> Result<ParsedDoc> {
    let raw = input.to_string();

    // 1. 提取目录结构（标题事件）
    let toc_events = extract_toc_events(input);

    // 2. 提取纯文本
    let plain_text = extract_plain_text(input);

    // 3. 将标题映射到纯文本字符偏移，构建带位置信息的 TOC
    let toc = build_toc_with_positions(&toc_events, &plain_text);

    Ok(ParsedDoc {
        plain_text,
        toc,
        raw,
    })
}

/// 标题事件
#[derive(Debug)]
struct TocEvent {
    level: u8,
    title: String,
}

/// 从 Markdown 中提取标题事件序列
fn extract_toc_events(input: &str) -> Vec<TocEvent> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_FOOTNOTES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(input, opts);
    let mut events = Vec::new();
    let mut in_heading = false;
    let mut current_level: u8 = 0;
    let mut current_text = String::new();

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = true;
                current_level = level as u8;
                current_text.clear();
            }
            Event::Text(t) | Event::Code(t) if in_heading => {
                current_text.push_str(&t);
            }
            Event::End(TagEnd::Heading(_)) => {
                if !current_text.trim().is_empty() {
                    events.push(TocEvent {
                        level: current_level,
                        title: current_text.trim().to_string(),
                    });
                }
                in_heading = false;
            }
            _ => {}
        }
    }

    events
}

/// 提取纯文本：跳过代码块、HTML 标签、图片；链接只保留显示文本
fn extract_plain_text(input: &str) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_FOOTNOTES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(input, opts);
    let mut output = String::with_capacity(input.len());
    let mut in_code_block = false;
    let mut in_link = false;
    let mut link_text = String::new();
    let mut prev_was_text = false;

    for event in parser {
        match event {
            Event::Start(Tag::CodeBlock(_)) => {
                in_code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                output.push('\n');
                prev_was_text = false;
            }
            Event::Start(Tag::Link { .. }) => {
                in_link = true;
                link_text.clear();
            }
            Event::End(TagEnd::Link) => {
                in_link = false;
                if !link_text.trim().is_empty() {
                    output.push_str(link_text.trim());
                    prev_was_text = true;
                }
            }
            Event::Start(Tag::Image { .. }) => {
                // 跳过图片
            }
            Event::Text(t) => {
                if in_code_block {
                    continue;
                }
                let s = t.to_string();
                if in_link {
                    link_text.push_str(&s);
                } else {
                    // 段落间保留换行
                    if prev_was_text {
                        output.push(' ');
                    }
                    output.push_str(&s);
                    prev_was_text = true;
                }
            }
            Event::SoftBreak => {
                if !in_code_block {
                    output.push(' ');
                    prev_was_text = true;
                }
            }
            Event::HardBreak => {
                if !in_code_block {
                    output.push('\n');
                    prev_was_text = false;
                }
            }
            Event::End(TagEnd::Paragraph) => {
                output.push('\n');
                prev_was_text = false;
            }
            Event::End(TagEnd::Heading(_)) => {
                output.push('\n');
                prev_was_text = false;
            }
            Event::End(TagEnd::Item) => {
                output.push('\n');
                prev_was_text = false;
            }
            Event::End(TagEnd::List(_)) => {
                output.push('\n');
                prev_was_text = false;
            }
            Event::Html(_) => {
                // 跳过内联 HTML
            }
            _ => {}
        }
    }

    // 清理多余空白
    let cleaned = output
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    cleaned
}

/// 将标题事件映射到纯文本位置，构建 TOC 树
fn build_toc_with_positions(events: &[TocEvent], plain_text: &str) -> Vec<TocNode> {
    if events.is_empty() {
        return Vec::new();
    }

    // 为每个标题找到在 plain_text 中的位置
    let mut positioned: Vec<(usize, &TocEvent)> = Vec::new();
    let mut search_start = 0;

    for event in events {
        if let Some(pos) = plain_text[search_start..].find(&event.title) {
            let abs_pos = search_start + pos;
            positioned.push((abs_pos, event));
            search_start = abs_pos + event.title.len();
        }
    }

    // 计算每个标题的 end_char（下一个同级或更高级标题的开始，或文本末尾）
    let mut nodes: Vec<TocNode> = Vec::new();
    for (i, (pos, event)) in positioned.iter().enumerate() {
        let end_char = if i + 1 < positioned.len() {
            positioned[i + 1].0
        } else {
            plain_text.len()
        };
        nodes.push(TocNode {
            level: event.level,
            title: event.title.clone(),
            start_char: *pos,
            end_char,
            children: Vec::new(),
        });
    }

    // 构建树：使用栈维护当前路径
    let mut roots: Vec<TocNode> = Vec::new();
    let _stack: Vec<&mut TocNode> = Vec::new();

    // 需要用索引方式构建树
    build_tree(&nodes)
}

/// 根据层级关系将扁平节点列表转为树
fn build_tree(nodes: &[TocNode]) -> Vec<TocNode> {
    if nodes.is_empty() {
        return Vec::new();
    }

    // 使用栈：(level, node_index_in_flat_list)
    let mut roots: Vec<TocNode> = Vec::new();
    let _stack: Vec<(usize, usize)> = Vec::new();

    // 简化：递归构建
    let mut idx = 0;
    build_tree_recursive(nodes, &mut idx, &mut roots, 0);
    roots
}

fn build_tree_recursive(
    nodes: &[TocNode],
    idx: &mut usize,
    container: &mut Vec<TocNode>,
    parent_level: u8,
) {
    while *idx < nodes.len() {
        let node = &nodes[*idx];
        if node.level <= parent_level && parent_level != 0 {
            break;
        }
        if node.level > parent_level || parent_level == 0 {
            let mut current = node.clone();
            *idx += 1;
            // 收集子节点
            if *idx < nodes.len() && nodes[*idx].level > current.level {
                build_tree_recursive(nodes, idx, &mut current.children, current.level);
            }
            container.push(current);
        }
    }
}

/// 打印目录树（用于 CLI 展示）
pub fn format_toc(toc: &[TocNode], indent: usize) -> String {
    let mut out = String::new();
    for node in toc {
        let prefix = "  ".repeat(indent);
        out.push_str(&format!("{}├── {}\n", prefix, node.title));
        if !node.children.is_empty() {
            out.push_str(&format_toc(&node.children, indent + 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic() {
        let md = r#"
# 第一章

这是第一章的内容。

## 1.1 小节

小节内容。

# 第二章

第二章内容。
"#;
        let doc = parse(md).unwrap();
        assert_eq!(doc.toc.len(), 2);
        assert_eq!(doc.toc[0].title, "第一章");
        assert_eq!(doc.toc[0].children.len(), 1);
        assert_eq!(doc.toc[0].children[0].title, "1.1 小节");
        assert_eq!(doc.toc[1].title, "第二章");
    }

    #[test]
    fn test_plain_text_strips_code() {
        let md = r#"
# 标题

```rust
let x = 1;
```

正文内容。
"#;
        let doc = parse(md).unwrap();
        assert!(!doc.plain_text.contains("let x = 1"));
        assert!(doc.plain_text.contains("正文内容"));
    }
}
