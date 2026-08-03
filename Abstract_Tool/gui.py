#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Abstract Tool GUI —— 调用 CLI 文摘工具的图形界面

依赖：Python 3.7+（仅使用 tkinter 标准库，无需额外安装）

用法：
    python gui.py
"""

import subprocess
import threading
import tkinter as tk
from tkinter import filedialog, messagebox, scrolledtext, ttk
from pathlib import Path

# ─── 配置 ────────────────────────────────────────────
# CLI 可执行文件路径（同目录下的 release 版）
SCRIPT_DIR = Path(__file__).resolve().parent
EXE_CANDIDATES = [
    SCRIPT_DIR / "target" / "release" / "abstract-tool.exe",
    SCRIPT_DIR / "target" / "release" / "abstract-tool",
    SCRIPT_DIR / "target" / "debug" / "abstract-tool.exe",
    SCRIPT_DIR / "target" / "debug" / "abstract-tool",
]
DEFAULT_EXE = ""
for p in EXE_CANDIDATES:
    if p.is_file():
        DEFAULT_EXE = str(p)
        break


class AbstractToolGUI:
    """文摘工具 GUI"""

    def __init__(self, root: tk.Tk):
        self.root = root
        self.root.title("Abstract Tool · 文本摘要提炼")
        self.root.geometry("900x700")
        self.root.minsize(700, 500)

        # ── 菜单栏 ──
        menubar = tk.Menu(root)
        file_menu = tk.Menu(menubar, tearoff=0)
        file_menu.add_command(label="退出", command=root.quit)
        menubar.add_cascade(label="文件", menu=file_menu)
        help_menu = tk.Menu(menubar, tearoff=0)
        help_menu.add_command(label="关于", command=self._show_about)
        menubar.add_cascade(label="帮助", menu=help_menu)
        root.config(menu=menubar)

        # ── 顶部控制栏 ──
        control = ttk.Frame(root, padding=(10, 10, 10, 5))
        control.pack(fill=tk.X)

        # CLI 路径
        ttk.Label(control, text="CLI 路径:").grid(row=0, column=0, sticky=tk.W)
        self.exe_var = tk.StringVar(value=DEFAULT_EXE)
        exe_frame = ttk.Frame(control)
        exe_frame.grid(row=0, column=1, columnspan=3, sticky=tk.EW, padx=(5, 0))
        self.exe_entry = ttk.Entry(exe_frame, textvariable=self.exe_var)
        self.exe_entry.pack(side=tk.LEFT, fill=tk.X, expand=True)
        ttk.Button(exe_frame, text="浏览", command=self._browse_exe, width=6).pack(
            side=tk.RIGHT, padx=(5, 0)
        )

        # 输入文件
        ttk.Label(control, text="输入文件:").grid(row=1, column=0, sticky=tk.W, pady=(8, 0))
        self.file_var = tk.StringVar()
        file_frame = ttk.Frame(control)
        file_frame.grid(row=1, column=1, columnspan=3, sticky=tk.EW, padx=(5, 0), pady=(8, 0))
        self.file_entry = ttk.Entry(file_frame, textvariable=self.file_var)
        self.file_entry.pack(side=tk.LEFT, fill=tk.X, expand=True)
        ttk.Button(file_frame, text="浏览", command=self._browse_file, width=6).pack(
            side=tk.RIGHT, padx=(5, 0)
        )

        # 参数行
        param_frame = ttk.Frame(control)
        param_frame.grid(row=2, column=0, columnspan=4, sticky=tk.EW, pady=(10, 0))

        ttk.Label(param_frame, text="摘要句数:").pack(side=tk.LEFT, padx=(0, 3))
        self.sentences_var = tk.IntVar(value=5)
        ttk.Spinbox(param_frame, from_=1, to=20, textvariable=self.sentences_var,
                     width=4).pack(side=tk.LEFT, padx=(0, 12))

        ttk.Label(param_frame, text="核心术语:").pack(side=tk.LEFT, padx=(0, 3))
        self.top_terms_var = tk.IntVar(value=15)
        ttk.Spinbox(param_frame, from_=5, to=50, textvariable=self.top_terms_var,
                     width=4).pack(side=tk.LEFT, padx=(0, 12))

        ttk.Label(param_frame, text="窗口大小:").pack(side=tk.LEFT, padx=(0, 3))
        self.window_var = tk.IntVar(value=500)
        ttk.Spinbox(param_frame, from_=100, to=2000, increment=50,
                     textvariable=self.window_var, width=5).pack(side=tk.LEFT, padx=(0, 12))

        ttk.Label(param_frame, text="步长:").pack(side=tk.LEFT, padx=(0, 3))
        self.step_var = tk.IntVar(value=250)
        ttk.Spinbox(param_frame, from_=50, to=1000, increment=50,
                     textvariable=self.step_var, width=5).pack(side=tk.LEFT, padx=(0, 12))

        # 选项行
        opt_frame = ttk.Frame(control)
        opt_frame.grid(row=3, column=0, columnspan=4, sticky=tk.EW, pady=(8, 0))
        self.toc_var = tk.BooleanVar(value=True)
        ttk.Checkbutton(opt_frame, text="显示目录", variable=self.toc_var).pack(side=tk.LEFT, padx=(0, 10))
        self.terms_var = tk.BooleanVar(value=True)
        ttk.Checkbutton(opt_frame, text="显示术语", variable=self.terms_var).pack(side=tk.LEFT, padx=(0, 10))
        self.scores_var = tk.BooleanVar(value=False)
        ttk.Checkbutton(opt_frame, text="显示得分", variable=self.scores_var).pack(side=tk.LEFT, padx=(0, 10))
        self.plain_var = tk.BooleanVar(value=False)
        ttk.Checkbutton(opt_frame, text="纯文本", variable=self.plain_var).pack(side=tk.LEFT)

        # 运行按钮
        self.run_btn = ttk.Button(control, text="▶  运行摘要", command=self._run)
        self.run_btn.grid(row=3, column=3, sticky=tk.E, pady=(8, 0))

        control.columnconfigure(1, weight=1)

        # ── 输出区域（Notebook 分页） ──
        self.notebook = ttk.Notebook(root)
        self.notebook.pack(fill=tk.BOTH, expand=True, padx=10, pady=(5, 10))

        # 输出页
        out_tab = ttk.Frame(self.notebook)
        self.notebook.add(out_tab, text="输出")
        self.output_text = scrolledtext.ScrolledText(
            out_tab, font=("Consolas", 10), wrap=tk.WORD, state=tk.DISABLED
        )
        self.output_text.pack(fill=tk.BOTH, expand=True)

        # 日志页
        log_tab = ttk.Frame(self.notebook)
        self.notebook.add(log_tab, text="日志")
        self.log_text = scrolledtext.ScrolledText(
            log_tab, font=("Consolas", 10), wrap=tk.WORD, state=tk.DISABLED
        )
        self.log_text.pack(fill=tk.BOTH, expand=True)

        # ── 底部状态栏 ──
        self.status_var = tk.StringVar(value="就绪")
        status = ttk.Label(root, textvariable=self.status_var, relief=tk.SUNKEN,
                           anchor=tk.W, padding=(5, 2))
        status.pack(fill=tk.X, side=tk.BOTTOM)

        # 启动时检测 CLI
        if not DEFAULT_EXE:
            self._log("⚠ CLI 可执行文件未找到，请浏览选择或先执行 cargo build --release")
        else:
            self._log(f"✔ 检测到 CLI: {DEFAULT_EXE}")

    # ── 对话框 ────────────────────────────────────────

    def _browse_exe(self):
        path = filedialog.askopenfilename(
            title="选择 CLI 可执行文件",
            filetypes=[("可执行文件", "*.exe"), ("所有文件", "*")],
        )
        if path:
            self.exe_var.set(path)

    def _browse_file(self):
        path = filedialog.askopenfilename(
            title="选择 Markdown 文件",
            filetypes=[("Markdown", "*.md"), ("文本文件", "*.txt"), ("所有文件", "*")],
        )
        if path:
            self.file_var.set(path)

    def _show_about(self):
        messagebox.showinfo(
            "关于",
            "Abstract Tool GUI\n\n"
            "调用 Abstract Tool CLI 进行 Markdown 文本摘要提炼。\n"
            "基于 TF-IDF + TextRank + 两遍阅读加权。",
        )

    # ── 日志 ──────────────────────────────────────────

    def _log(self, msg: str):
        self.log_text.config(state=tk.NORMAL)
        if self.log_text.get("1.0", tk.END).strip():
            self.log_text.insert(tk.END, "\n")
        self.log_text.insert(tk.END, msg)
        self.log_text.see(tk.END)
        self.log_text.config(state=tk.DISABLED)

    # ── 运行 ──────────────────────────────────────────

    def _run(self):
        exe = self.exe_var.get().strip()
        filepath = self.file_var.get().strip()

        if not exe:
            messagebox.showerror("错误", "请选择 CLI 可执行文件路径")
            return
        if not filepath:
            messagebox.showerror("错误", "请选择要分析的 Markdown 文件")
            return
        if not Path(exe).is_file():
            messagebox.showerror("错误", f"CLI 可执行文件不存在:\n{exe}")
            return
        if not Path(filepath).is_file():
            messagebox.showerror("错误", f"输入文件不存在:\n{filepath}")
            return

        # 构建命令行
        cmd = [exe, filepath]
        cmd.extend(["-s", str(self.sentences_var.get())])
        cmd.extend(["-t", str(self.top_terms_var.get())])
        cmd.extend(["-W", str(self.window_var.get())])
        cmd.extend(["-S", str(self.step_var.get())])
        if not self.toc_var.get():
            cmd.append("--no-toc")
        if not self.terms_var.get():
            cmd.append("--no-terms")
        if self.scores_var.get():
            cmd.append("--show-scores")
        if self.plain_var.get():
            cmd.append("--plain")

        self._log(f"▶ 执行: {' '.join(cmd)}")

        # 清空输出
        self.output_text.config(state=tk.NORMAL)
        self.output_text.delete("1.0", tk.END)
        self.output_text.config(state=tk.DISABLED)

        # 禁用按钮
        self.run_btn.config(state=tk.DISABLED, text="⏳ 运行中...")
        self.status_var.set("正在分析...")

        # 后台线程执行
        thread = threading.Thread(target=self._execute, args=(cmd,), daemon=True)
        thread.start()

    def _execute(self, cmd: list):
        try:
            process = subprocess.run(
                cmd,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=120,
            )
            self.root.after(0, lambda: self._on_complete(process))
        except subprocess.TimeoutExpired:
            self.root.after(0, self._on_timeout)
        except Exception as e:
            self.root.after(0, lambda: self._on_error(str(e)))

    def _on_complete(self, process: subprocess.CompletedProcess):
        self.run_btn.config(state=tk.NORMAL, text="▶  运行摘要")
        if process.returncode != 0:
            self.status_var.set("运行出错")
            self.output_text.config(state=tk.NORMAL)
            self.output_text.insert(tk.END, process.stderr or "未知错误")
            self.output_text.config(state=tk.DISABLED)
            self._log(f"✘ 退出码 {process.returncode}: {process.stderr[:200]}")
        else:
            self.status_var.set("分析完成")
            self.output_text.config(state=tk.NORMAL)
            self.output_text.insert(tk.END, process.stdout)
            self.output_text.config(state=tk.DISABLED)
            lines = process.stdout.splitlines()
            self._log(f"✔ 成功（{len(lines)} 行输出）")

    def _on_timeout(self):
        self.run_btn.config(state=tk.NORMAL, text="▶  运行摘要")
        self.status_var.set("运行超时")
        self.output_text.config(state=tk.NORMAL)
        self.output_text.insert(tk.END, "[错误] 分析超时（超过 120 秒），文件可能过大")
        self.output_text.config(state=tk.DISABLED)
        self._log("✘ 运行超时")

    def _on_error(self, msg: str):
        self.run_btn.config(state=tk.NORMAL, text="▶  运行摘要")
        self.status_var.set("运行异常")
        self.output_text.config(state=tk.NORMAL)
        self.output_text.insert(tk.END, f"[异常] {msg}")
        self.output_text.config(state=tk.DISABLED)
        self._log(f"✘ 异常: {msg}")


def main():
    root = tk.Tk()
    app = AbstractToolGUI(root)
    root.mainloop()


if __name__ == "__main__":
    try:
        main()
    except Exception as e:
        # 双击启动时也能看到错误信息
        import traceback
        err = traceback.format_exc()
        try:
            root = tk.Tk()
            root.withdraw()
            messagebox.showerror("启动失败", f"Abstract Tool GUI 启动异常:\n\n{e}\n\n{err}")
        except Exception:
            pass
        print(err)
        input("按回车键退出...")
