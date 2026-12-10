# MarkVerse 全量 Markdown 格式测试文档

> 这份文档覆盖了 MarkVerse 支持的全部基础与扩展 Markdown 语法，可用于测试**视觉编辑**、**源码保真**、**macOS 空格快速预览（Quick Look）**、**HTML / PDF 导出**以及 **16 套明暗主题**。

---

## 1. 标题层级（H1 – H6）

### 三级标题 H3 — 中英文 Mixed Typography
#### 四级标题 H4 — 段落层级与大纲跳转
##### 五级标题 H5 — 细粒度小节
###### 六级标题 H6 — 最小层级标题

---

## 2. 行内格式与富文本

普通正文段落支持 **加粗文本**、*斜体文本*、***粗斜体组合***、<u>下划线文本</u>、~~删除线文本~~、==荧光高亮标记== 以及 `inline_code()` 行内代码。

- 链接测试：[MarkVerse 官网](https://markverse.cc) · 裸链接 https://github.com/markverse-app/markverse
- 双链与脚注：参考 [[架构设计]] 或 [[使用指南|快速上手]]，这里附带一个脚注[^1] 和第二个脚注[^2]。
- 行内数学公式：质能方程 $E = mc^2$，高斯求和 $\sum_{k=1}^{n} k = \frac{n(n+1)}{2}$，欧拉公式 $e^{i\pi} + 1 = 0$。
- 行内 HTML 标签：按下 <kbd>Cmd</kbd> + <kbd>/</kbd> 打开快捷键速查；水的化学式是 H<sub>2</sub>O，字节换算是 2<sup>10</sup> = 1024。

---

## 3. 列表与任务清单

### 无序与有序嵌套列表
- 一级无序列表项 A
  - 二级嵌套子项 A.1（含 **加粗** 与 `代码`）
    - 三级嵌套子项 A.1.a
  - 二级嵌套子项 A.2
- 一级无序列表项 B

1. 第一步：打开文档并开始写作
2. 第二步：选中文字使用快捷格式条或 `Cmd/Ctrl + B/I/U`
   1. 子步骤 2.1：输入 `/` 唤起斜杠菜单
   2. 子步骤 2.2：按 `Alt + ↑/↓` 上下移动当前块
3. 第三步：按 `Cmd/Ctrl + S` 原样保存

### 任务清单（按 `Cmd/Ctrl + Enter` 切换）
- [x] 纯 Rust + GPUI 原生渲染引擎
- [x] macOS Finder 空格快速预览（Quick Look）
- [x] 2×2 双栏快捷键速查弹窗（`Cmd/Ctrl + /`）
- [ ] 待测项：切换深浅色模式检查预览效果
  - [x] 子任务：浅色纸面主题验证
  - [ ] 子任务：深色石墨主题验证

---

## 4. 引用与 Callout 提示框

> 好的写作工具应当退到文字背后——平时隐身，需要时触手可及。
>
> > 嵌套引用：保持纯文本的克制，同时拥有现代排版的美感。

> [!NOTE]
> **Note 提示**：MarkVerse 的块级源码拼接确保未编辑的段落字节级完全不变。

> [!TIP]
> **Tip 技巧**：在未选中文字时直接按 `Cmd/Ctrl + C` 或 `Cmd/Ctrl + X`，可以快速复制或剪切当前整段。

> [!IMPORTANT]
> **Important 重要**：API Key 仅保存在操作系统钥匙串（Keyring）中，绝不写入明文配置文件。

> [!WARNING]
> **Warning 警告**：云图床上传失败时不会静默回退本地，而是弹出明确引导供你决定。

> [!CAUTION]
> **Caution 危险操作**：按 `Cmd/Ctrl + Shift + Backspace` 会直接删除当前整段（可随时 `Cmd/Ctrl + Z` 撤销）。

---

## 5. 代码块与语法高亮（含超长行横向滚动测试）

### Rust（含超长单行测试横向滚动条）
```rust
use std::collections::BTreeMap;

/// A deliberately long comment line to verify horizontal scrolling inside code blocks without wrapping or clipping: https://github.com/markverse-app/markverse/releases/tag/v0.1.9-beta.1
pub fn summarize_channels(channels: &BTreeMap<String, Vec<String>>) -> usize {
    channels
        .values()
        .map(|models| models.iter().filter(|m| !m.trim().is_empty()).count())
        .sum()
}
```

### TypeScript / JSON / Shell
```typescript
interface PreviewReply {
  title: string;
  dark: boolean;
  htmlBytes: Uint8Array;
}

export const formatTitle = (name: string): string => `MarkVerse · ${name.trim()}`;
```

```json
{
  "name": "MarkVerse",
  "version": "0.1.9-beta.1",
  "features": ["prose-fidelity", "mermaid-svg", "mathml", "macos-quicklook"]
}
```

```bash
scripts/bundle-macos.sh --release --no-dmg && pluginkit -m -v -p com.apple.quicklook.preview
```

---

## 6. 块级数学公式（2D LaTeX / MathML）

求根公式与定积分：

$$
x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}, \qquad \int_{-\infty}^{+\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

矩阵与拉格朗日插值余项：

$$
\mathbf{A} = \begin{pmatrix}
1 & 2 & 3 \\
4 & 5 & 6 \\
7 & 8 & 9
\end{pmatrix}, \qquad
R_n(x) = \frac{f^{(n+1)}(\xi)}{(n+1)!} \prod_{i=0}^{n} (x - x_i)
$$

---

## 7. Mermaid 图表（流程图 · 时序图 · 状态图 · 饼图）

### 流程图（含中文节点、菱形分支与子图）
```mermaid
flowchart TD
    A[用户在 Finder 选中 .md 文件] --> B{按下空格键?}
    B -- 是 --> C[macOS 拉起 MarkVerseQuickLook.appex]
    B -- 否 --> D[直接双击在 MarkVerse 打开]
    subgraph Rust 离线渲染管线
        C --> E[读取 UTF-8 Markdown]
        E --> F[syntect 高亮 + MathML + Mermaid SVG]
        F --> G[输出自包含 HTML5]
    end
    G --> H[Quick Look 原生渲染展示]
```

### 时序图（含 alt / else 分支）
```mermaid
sequenceDiagram
    participant U as 用户
    participant MV as MarkVerse
    participant AI as AI 渠道接口
    U->>MV: 点击「获取模型列表」
    MV->>AI: 并发请求 GET /models
    alt 返回成功
        AI-->>MV: 模型 ID 列表
        MV-->>U: 按渠道分组填入下拉框
    else 部分或全部失败
        AI-->>MV: 错误详情
        MV-->>U: 清晰提示排查原因
    end
```

### 状态图与饼图
```mermaid
stateDiagram-v2
    [*] --> 编辑中
    编辑中 --> 已修改: 输入或排版
    已修改 --> 已保存: Cmd/Ctrl + S
    已保存 --> 编辑中: 继续写作
    已保存 --> [*]
```

```mermaid
pie title MarkVerse 核心能力构成
    "所见即所得视觉编辑" : 35
    "源码保真与导出" : 25
    "图表与公式渲染" : 20
    "AI 伴写与 Diff 审阅" : 20
```

---

## 8. 表格（左对齐 · 居中 · 右对齐 · 单元格内富文本）

| 能力模块 | 快捷键（Win / macOS） | 渲染方式 | 状态 |
| :--- | :---: | :---: | ---: |
| **快捷键速查** | `Ctrl+/` / `⌘/` | 原生 GPUI 双栏浮层 | 已完成 |
| **删除整段** | `Ctrl+Shift+Backspace` / `⇧⌘⌫` | 单步可撤销事务 | 已完成 |
| **PDF 导出** | 视图 → 导出 → PDF | 无头打印 + MathML + SVG | 已完成 |
| **Quick Look** | Finder `Space` | `.appex` + Rust 静态库 | Beta 测试 |

---

## 9. 本地图片与折叠详情（HTML）

![MarkVerse Logo](../../resources/icon.png)

<details>
<summary>点击展开折叠内容（HTML details / summary 测试）</summary>

这里是被折叠的补充说明，包含 `行内代码` 与 **加粗文字**，用于验证原生 HTML 块的渲染与导出兼容性。

</details>

---

[^1]: 这是第一个脚注，用于验证脚注引用与底部定义区的跳转和导出效果。
[^2]: 这是第二个脚注，支持 **加粗** 与 `行内代码`。
