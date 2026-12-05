# MarkVerse

> **落笔如诗，存稿如初。**
> 纯 Rust 与 GPUI 原生驱动，轻如一页纸。

[English](README.md) · [写作指南](docs/writing.md) · [构建说明](docs/development/setup.md)

MarkVerse 是使用 Rust 与 [GPUI Kit](https://github.com/longbridge/gpui-kit) 构建的免费开源、本地优先 Markdown 编辑器。界面由 GPU 原生绘制，不依赖 WebView、Electron 或 JavaScript 界面层。

![MarkVerse 写作界面](docs/design/images/gpui/paper.png)

*图为实际应用的隔离无窗口 GPU 渲染；真实系统验收单独记录。*

- 原生 Rust ProseMirror 架构文档内核（`rich_editor`）：支持标题、行内格式、超链接、列表、任务清单、引用、Callout、原地表格编辑、代码语法高亮卡片与块拖拽排序，底层始终保留标准 Markdown 原文与单步撤销。
- 统一纸面上的「瞬时阅读预览 ↔ 沉浸式写作」双模无缝切换，配合单文档静音面包屑 / 多文档标签条、可折叠三段式文件书架、平滑滚动大纲导航、全局命令面板（`Ctrl+P` / `⌘P`）与最近文档。
- 分组 `/` 斜杠插入菜单、选区浮动格式条、支持大小写/全词/正则/选区范围的查找替换，以及带目录与配色的独立 HTML 导出。
- 独立本地草稿恢复、明确的退出保护与外部文件修改检测。
- 外观模式（浅色 / 深色 / 跟随系统）与 8 套明暗双生读写主题（共 16 套调色盘）正交解耦；支持界面 / 正文 / 代码三槽可搜索系统字体选择、段落聚焦与打字机模式。
- 原生多端桌面体验：macOS 左上角红黄绿三点与原生全屏避让、`⌘` 快捷键、Dock 唤醒与未保存红点；Windows 内嵌应用/文档双图标、Snap 分屏与中文「最近」任务栏右键列表。
- 可选 Markdown 源码视图与原生只读预览，不自动请求远程图片。

核心写作无需账号或服务，AI 能力暂缓。代码块带语法高亮；表格在保持字面文本的同时支持格式菜单中的行列操作；公式以醒目等宽样式显示源码。保存由用户主动触发，恢复副本独立于文档。具体边界见[写作指南](docs/writing.md)。

## 构建与运行

通过 rustup 安装 Rust，并准备平台原生编译工具。仓库固定 Rust 1.99.1。

```sh
cargo run --locked
cargo run --locked -- --preview
make check
cargo build --locked --release
```

预览使用内存示例，不读取真实文档、设置或草稿。平台依赖和打包见[开发说明](docs/development/setup.md)。当前源码仍在开发，编译和无窗口测试通过不等同于正式发布验收。

[设计规范](DESIGN.md) · [贡献指南](CONTRIBUTING.md) · [路线图](ROADMAP.md) · [安全政策](SECURITY.md)

采用 [Apache-2.0](LICENSE)。署名和第三方材料见 [NOTICE](NOTICE)、[第三方声明](THIRD_PARTY_NOTICES.md)与[依赖清单](THIRD_PARTY.md)。MarkVerse 名称和 Logo 不以 Apache-2.0 授权。
