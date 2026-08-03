# Abstract Tool

> 基于滑动窗口与结构引导的快速文献精读 CLI 工具

![Rust](https://img.shields.io/badge/Rust-1.74+-orange?logo=rust)
![License](https://img.shields.io/badge/License-MIT-blue)

参照《迅读助手（QuickDigest）软件开发说明书》设计，使用 Rust 实现的命令行版 Markdown 文本摘要提炼工具。

---

## ✨ 特性

- **Markdown 解析**：自动提取标题层级，构建树状目录（TOC）
- **滑动窗口分块**：可配置窗口大小与步长，支持长文档分析
- **中英文混合分词**：中文基于字符 bigram 分词（至少一字非停用词），英文基于空格/标点，纯 Rust 无 C 依赖
- **TF-IDF 词频分析**：统计全局词频、逆文档频率，自动标注核心术语 / 常见词 / 停用词
- **两遍阅读加权摘要**：
  - 第一遍获取全文初步排名 → 提取中心思想关键词
  - 标题相关性权重（Jaccard 相似度）
  - 中心主题相关性权重（词重叠度）
  - 噪音传播惩罚（垃圾区域周围文本降权）
  - 第二遍加权 TextRank 生成最终摘要
- **中文路径友好**：Windows 下使用 `GetCommandLineW` API，正确处理含中文/空格的路径
- **管道友好**：支持文件输入和标准输入，纯文本模式便于脚本集成
- **零网络依赖**：完全本地处理，数据安全

---

## 🚀 快速开始

### 安装

#### macOS / Linux

```bash
git clone <repository-url>
cd Abstract_Tool
cargo build --release
./target/release/abstract-tool
```

#### Windows

Windows 下推荐使用 **GNU toolchain** 编译（避免 MSVC 需要额外安装 Windows SDK）：

```bat
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
cd /d E:\devcode\06_rust_code\Abstract_Tool
cargo build --release
```

> **注意**：如果编译报错 `dlltool.exe not found`，需要安装 MinGW-w64：
> 1. 下载 [winlibs MinGW-w64](https://winlibs.com/)（选择 x86_64-posix-seh 版本）
> 2. 解压到 `D:\mingw64`
> 3. 编译时临时加入 PATH：
> ```bat
> set PATH=D:\mingw64\bin;%PATH%
> cargo build --release
> ```

### 系统要求

- Rust 1.74+（使用 edition 2021）
- 操作系统：Windows / macOS / Linux

### 基本用法

```bash
# 分析 Markdown 文件
abstract-tool input.md

# 指定摘要句数
abstract-tool input.md -s 3

# 纯文本输出（仅摘要，无装饰）
abstract-tool input.md -s 5 --plain

# 管道输入
cat article.md | abstract-tool

# 隐藏目录和术语，只看摘要
abstract-tool input.md --no-toc --no-terms

# 支持含中文、空格的路径（路径需加双引号）
abstract-tool "E:\知识库\学习资料\文章.md"
```

---

## 📖 命令行参数

```
abstract-tool [OPTIONS] [FILE]
```

| 参数 | 短选项 | 默认值 | 说明 |
|------|--------|--------|------|
| `FILE` | - | stdin | 输入文件路径（不指定则从标准输入读取） |
| `--sentences` | `-s` | 5 | 摘要句子数 |
| `--top-terms` | `-t` | 15 | 展示的核心术语数 |
| `--window-size` | `-W` | 500 | 滑动窗口大小（字符数） |
| `--step-size` | `-S` | 250 | 滑动步长（字符数） |
| `--no-toc` | - | false | 不显示目录结构 |
| `--no-terms` | - | false | 不显示核心术语 |
| `--show-scores` | - | false | 显示句子得分（调试用） |
| `--plain` | `-p` | false | 纯文本输出模式 |

**直接双击 exe**：未指定文件时自动显示帮助信息并退出，不会卡住。

---

## 🏗️ 处理流程

```
┌────────────────────────────────────────────────────────────────┐
│                     Abstract Tool 处理管道                       │
├────────────────────────────────────────────────────────────────┤
│                                                                │
│  Markdown 输入                                                  │
│       │                                                        │
│       ▼                                                        │
│  ┌─────────────────────┐                                       │
│  │ 1. Markdown 解析     │  → 纯文本 + 目录树（TOC）             │
│  └─────────────────────┘                                       │
│       │                                                        │
│       ▼                                                        │
│  ┌─────────────────────┐                                       │
│  │ 2. 滑动窗口分块      │  → 文本块序列 [B₁, B₂, ..., Bₙ]      │
│  └─────────────────────┘                                       │
│       │                                                        │
│       ▼                                                        │
│  ┌─────────────────────┐                                       │
│  │ 3. 分词 & TF-IDF     │  → 词频矩阵 + 核心术语集 KW           │
│  └─────────────────────┘                                       │
│       │                                                        │
│       ▼                                                        │
│  ┌──────────────────────┐                                      │
│  │ 4. 两遍阅读加权摘要   │                                      │
│  │  ┌─────────────────┐ │                                      │
│  │  │ Pass 1: 标准TR   │ → 初步句子排名                         │
│  │  ├─────────────────┤ │                                      │
│  │  │ 提取中心主题词    │ ← Top 30% 句的高频词                   │
│  │  ├─────────────────┤ │                                      │
│  │  │ 计算句子权重      │ │                                      │
│  │  │ · 标题相关性 30% │ ← Jaccard(句子, 标题词)               │
│  │  │ · 中心主题 50%  │ ← 词重叠度                             │
│  │  │ · 噪音惩罚 20%  │ ← exp(-d) 衰减传播                     │
│  │  ├─────────────────┤ │                                      │
│  │  │ Pass 2: 加权TR   │ → 边权重 × √(wᵢ·wⱼ) + 先验 + 偏置    │
│  │  └─────────────────┘ │                                      │
│  └──────────────────────┘                                      │
│       │                                                        │
│       ▼                                                        │
│  输出：目录 + 核心术语 + 摘要                                     │
│                                                                │
└────────────────────────────────────────────────────────────────┘
```

---

## 📊 输出示例

### 博客园页面（高噪音）

输入为博客园导出的完整页面（含大量侧边栏导航、广告），结果如下：

```
═══════════════════════════════════════════════════════
              Abstract Tool · 文本摘要提炼
═══════════════════════════════════════════════════════

📄 文档统计
   纯文本字符数: 4251
   滑动窗口块数: 17
   核心术语阈值 η: 0.003902
   核心术语数量: 114

📑 目录结构
  ├── Tony.Jia
  ├── SATA硬盘的数据和电源接口定义（转）
    ├── 公告
    ├── 搜索
    ├── 常用链接
    ├── ...
    ├── 最新评论
  ├── google-bidout-d.openx.net 被阻止

🔑 核心术语 (Top)
    1. 接口           TF-IDF: 0.020080
    2. 硬盘           TF-IDF: 0.013387
    3. 电源           TF-IDF: 0.013387
    4. sata         TF-IDF: 0.011713
    5. 数据           TF-IDF: 0.010918
    ...

═══════════════════════════════════════════════════════
                    📝 核心摘要
═══════════════════════════════════════════════════════

   现在 SATA设备越来越普及，包括STAT硬盘和光驱基本都已经是
   SATA接口的了，以前的电脑电源给硬盘供电没有设计15针 SATA接口
   的供电，现在的 SATA电源是15针的，那么我们有没有办法用以前的
   老式电源带动现在的新设备呢？

   SATA是Serial ATA（Serial Advanced Technology Attachment）
   亦称串行ATA，是由Intel、IBM、Dell、APT、Maxtor和Seagate公司
   共同提出的硬盘接口规范。

   本文的阐述重点是SATA的数据线和电源线接口引脚定义，并以连接
   SATA硬盘为例。

═══════════════════════════════════════════════════════
```

4251 字符中大部分为侧边栏/广告/iframe，但摘要完全聚焦正文。核心术语（接口、硬盘、sata）与文章标题高度相关。

### 清单式文章

```
═══════════════════════════════════════════════════════
                    📝 核心摘要
═══════════════════════════════════════════════════════

   做内容的你是不是经常遇到这些头疼事？

   找资料找到头秃，排版排到眼花，剪视频剪到手抽筋……别急，
   今天给大家整理了10个开源免费的Skill，把一整条内容产线全包了。

   全部亲测好用，赶紧收藏！

   一句话出杂志级HTML演示稿，配图、封面、演示动效全带。

   作者把十年设计经验压进了这一个Skill，做分享、做汇报省一晚上。

═══════════════════════════════════════════════════════
```

分隔线（`====`）、GitHub URL、`5k Star` 行被噪音过滤自动剔除。

---

## 🧩 项目结构

```
Abstract_Tool/
├── Cargo.toml              # 项目配置与依赖
├── README.md               # 本文件
└── src/
    ├── main.rs             # CLI 入口（clap + Windows 命令行处理）
    ├── modules.rs          # 模块声明
    └── modules/
        ├── parser.rs       # Markdown 解析 + 目录树提取
        ├── tokenizer.rs    # 中英文 bigram 分词 + 停用词过滤
        ├── tfidf.rs        # TF-IDF 词频分析 + 词标签标注
        ├── textrank.rs     # TextRank 加权抽取式摘要
        ├── weighting.rs    # 句子权重计算（标题/主题/噪音）
        └── pipeline.rs     # 管道串联 + 格式化输出
```

### 模块职责

| 模块 | 职责 | 对应说明书模块 |
|------|------|----------------|
| `parser.rs` | Markdown 解析、标题层级提取、目录树构建、纯文本提取 | DocImporter + TOCCreator |
| `tokenizer.rs` | 中文 bigram 分词（至少一字非停用词）、英文空格分词、停用词过滤 | LexicalAnalyzer（分词部分） |
| `tfidf.rs` | 词频统计、逆文档频率、TF-IDF 矩阵、核心术语提取、词标签标注 | LexicalAnalyzer（统计部分）+ GuidedReading |
| `weighting.rs` | 标题相关性、中心主题提取、噪音传播、句子综合权重计算 | **新增** |
| `textrank.rs` | 句子切分、相似度图构建、加权 PageRank 迭代、摘要生成 | Summarizer |
| `pipeline.rs` | 串联各模块、滑动窗口分块、两遍阅读流程、格式化输出 | 系统调度 |

---

## 🔧 核心算法

### 滑动窗口切分

给定总字符数 L，窗口大小 W，步长 S，生成块序列：

```
B_i = text[i×S : i×S+W]    (i = 0, 1, 2, ...)
```

### 中文分词（字符 Bigram）

纯 Rust 实现。相邻两字至少一字非停用词即可生成 bigram，避免"人工"（人=停用词）被丢弃：

```
输入: "自然语言处理"
输出: ["自然", "然语", "语言", "言处", "处理"]
输入: "人工智能"
输出: ["人工", "工智"]   // "人"是停用词但"工"不是 → 保留
```

### 两遍阅读加权机制

**第一遍**：标准 TextRank → 初步句子排名

**提取中心主题**：Top 30% 句子中出现 ≥2 次的词构成中心主题集

**句子综合权重**：

```
weight(sentence) = clip(
    0.30 × title_relevance +    // Jaccard 标题词相似度
    0.50 × theme_relevance -    // 中心主题词重叠度
    0.20 × noise_penalty,       // 噪音传播惩罚
    0.05, 1.0
)
```

**噪音传播**：噪音句（URL/分隔线/极短）惩罚值 = 1.0，向邻近 ±2 句以 `exp(-d)` 指数衰减，体现"垃圾信息周围也是垃圾信息"。

**第二遍**：加权 TextRank
- 边相似度 × `√(w_i × w_j)`（高权重节点间关联增强）
- PageRank 初始值按权重分配
- 随机跳转分布按权重偏置

### TF-IDF 计算

```
TF(t) = count(t) / total_terms
IDF(t) = log(N / df(t))
TF-IDF(t) = TF(t) × IDF(t)
```

自动过滤仅出现 1 次的噪音词。

### 词标签决策

取全局 TF-IDF 值的第 85 百分位作为阈值 η

---

## 🧪 测试

```bash
cargo test                    # 运行单元测试（13 个）
cargo run -- input.md         # 构建并运行示例
cargo build --release         # Release 构建
```

当前测试覆盖：
- Markdown 解析与目录提取、纯文本提取（代码块过滤）
- 中英文分词、停用词过滤、Unicode 脚本切分
- TF-IDF 计算与词标签
- TextRank 加权摘要、句子切分与噪音过滤
- 滑动窗口分块、完整管道集成

---

## 📦 依赖

| 库 | 用途 |
|----|------|
| `clap` | 命令行参数解析（derive 宏） |
| `pulldown-cmark` | Markdown 解析 |
| `unicode-segmentation` | Unicode 文本切分 |
| `indexmap` | 保持插入顺序的哈希映射 |
| `anyhow` | 错误处理 |
| `windows-sys`（仅 Windows） | `GetCommandLineW` / `CommandLineToArgvW`，支持中文路径 |

---

## 📄 许可证

MIT License

---

## 🙏 致谢

本项目设计思路来源于《迅读助手（QuickDigest）软件开发说明书》，该说明书提出了一套完整的从文档输入到核心内容提炼的六步自动化管道。本工具使用 Rust 实现了其中的核心模块，并在此基础上增加了两遍阅读加权、标题相关性、噪音传播等改进机制。
