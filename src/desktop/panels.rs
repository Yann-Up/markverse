use super::ui::{ButtonScale, ButtonTone, UiButton, UiTextField};
use super::views::{button, ctx_menu_row, menu_row, separator};
use super::workbench::Panel;
use super::*;
use assets::icon;
use gpui_kit::base::FocusTrapElement;
use gpui_kit::base::Selectable;
use gpui_kit::{
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputGroup},
    },
    prelude::*,
};

impl Workbench {
    pub(super) fn search_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p().floating();
        div()
            .id("floating-search")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, c| c.stop_propagation())
            .on_scroll(|_, _, c| c.stop_propagation())
            .absolute()
            .top(px(10.))
            .right(px(20.))
            .w(px(376.))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .bg(rgb(p.paper))
            .border_1()
            .border_color(rgb(p.edge))
            .rounded(px(10.))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div().flex_1().min_w_0().child(
                            UiTextField::new("find-field", &self.search, p)
                                .icon("search")
                                .height(30.)
                                .clearable()
                                .recessed()
                                .invalid(self.search_error.is_some()),
                        ),
                    )
                    .child(
                        div()
                            .w(px(46.))
                            .text_center()
                            .text_size(px(11.5))
                            .text_color(rgb(p.muted))
                            .child(if self.matches.is_empty() {
                                "0 / 0".into()
                            } else {
                                format!("{}/{}", self.match_index + 1, self.matches.len())
                            }),
                    )
                    .child(
                        button("previous-match", "previous", "上一个 (Shift+Enter)", p, cx)
                            .compact()
                            .quiet()
                            .disabled(self.matches.is_empty())
                            .on_click(cx.listener(|s, _, w, c| s.next_match(false, w, c))),
                    )
                    .child(
                        button("next-match", "next", "下一个 (Enter)", p, cx)
                            .compact()
                            .quiet()
                            .disabled(self.matches.is_empty())
                            .on_click(cx.listener(|s, _, w, c| s.next_match(true, w, c))),
                    )
                    .child(
                        UiButton::new("toggle-replace", "替换", p)
                            .tone(ButtonTone::Ghost)
                            .scale(ButtonScale::Sm)
                            .active(self.replace_open)
                            .on_click(cx.listener(|s, _, _, c| {
                                s.replace_open = !s.replace_open;
                                c.notify();
                            })),
                    )
                    .child(
                        button("close-search", "close", "关闭查找 (Esc)", p, cx)
                            .compact()
                            .quiet()
                            .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                    ),
            )
            .child(
                div().flex().items_center().gap(px(4.)).children(
                    [
                        (0, "Aa", "区分大小写", self.search_options.case),
                        (1, "全词", "全词匹配", self.search_options.words),
                        (2, ".*", "正则表达式", self.search_options.regex),
                        (
                            3,
                            "选区内",
                            "仅在当前选区内查找",
                            self.search_options.scoped,
                        ),
                    ]
                    .into_iter()
                    .map(|(index, label, tip, active)| {
                        Button::new(("search-option", index))
                            .ghost()
                            .h(px(24.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(if active { p.accent } else { p.edge }))
                            .text_size(px(11.5))
                            .text_color(rgb(if active { p.ink } else { p.muted }))
                            .tooltip(tip)
                            .label(label)
                            .when(active, |b| b.bg(rgb(p.hover)))
                            .on_click(
                                cx.listener(move |s, _, w, c| s.toggle_search_option(index, w, c)),
                            )
                    }),
                ),
            )
            .when_some(self.search_error.clone(), |d, error| {
                d.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(p.accent))
                        .child(error),
                )
            })
            .when(self.replace_open, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div().flex_1().min_w_0().child(
                                UiTextField::new("replace-field", &self.replace, p)
                                    .height(30.)
                                    .clearable()
                                    .recessed(),
                            ),
                        )
                        .child(
                            UiButton::new("replace-one", "替换", p)
                                .tone(ButtonTone::Secondary)
                                .scale(ButtonScale::Md)
                                .disabled(self.matches.is_empty())
                                .on_click(cx.listener(|s, _, w, c| s.replace_match(false, w, c))),
                        )
                        .child(
                            UiButton::new("replace-all", "全部", p)
                                .tone(ButtonTone::Secondary)
                                .scale(ButtonScale::Md)
                                .disabled(self.matches.is_empty())
                                .on_click(cx.listener(|s, _, w, c| s.replace_match(true, w, c))),
                        ),
                )
            })
    }

    pub(super) fn panel_view(
        &self,
        panel: Panel,
        progress: f32,
        interactive: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if matches!(panel, Panel::Appearance) {
            return self.settings_modal(progress, interactive, window, cx);
        }
        let p = self.p().floating();
        let utility = matches!(
            &panel,
            Panel::View
                | Panel::Format
                | Panel::Tabs
                | Panel::Recent
                | Panel::Document(_)
                | Panel::ContextMenu
        );
        let is_context_menu = matches!(&panel, Panel::ContextMenu);
        let width = match &panel {
            Panel::CommandPalette => 520.,
            Panel::Tabs => 360.,
            Panel::Recent => 400.,
            Panel::View | Panel::Format | Panel::Document(_) => 304.,
            Panel::ContextMenu => 208.,
            Panel::Appearance => 448.,
            _ => 420.,
        };
        let viewport = window.viewport_size();
        let anchor = match &panel {
            Panel::Tabs => point(
                viewport.width
                    - px(if platform::has_right_window_controls(window, cx) {
                        117.
                    } else {
                        0.
                    })
                    - px(80. + width),
                px(48.),
            ),
            Panel::Format => point(
                (viewport.width - px(width)) / 2.,
                px(if self.show_toolbar { 88. } else { 48. }),
            ),
            Panel::Document(_) | Panel::ContextMenu => self.panel_anchor,
            _ => point(viewport.width - px(width + 16.), px(48.)),
        };
        let anchor = point(
            anchor.x.clamp(px(8.), viewport.width - px(width + 8.)),
            anchor.y.clamp(px(48.), viewport.height - px(248.)),
        );
        let max_height = if utility {
            viewport.height - anchor.y - px(32.)
        } else {
            viewport.height - px(64.)
        };
        let title = match &panel {
            Panel::Appearance => "外观与纸张",
            Panel::View => "视图与文件",
            Panel::Format => "插入格式",
            Panel::Close { .. } => "保留这次修改？",
            Panel::Error(_) => "操作未完成",
            Panel::Exit => "退出前，保留未完成的文字",
            Panel::Recent => "最近打开",
            Panel::Tabs => "打开的文档",
            Panel::Document(_) => "文档操作",
            Panel::Reload { .. } => "重新载入文件",
            Panel::Link { .. } => "编辑链接",
            Panel::Code { .. } => "代码语言",
            Panel::CommandPalette => "命令面板",
            Panel::ContextMenu => "编辑操作",
            Panel::NewFile => "新建 Markdown 笔记",
        };
        let mut content = div()
            .id("panel-body")
            .flex()
            .flex_col()
            .gap(px(if is_context_menu {
                1.
            } else if utility {
                2.
            } else {
                12.
            }))
            .p(px(if is_context_menu {
                5.
            } else if utility {
                6.
            } else {
                18.
            }))
            .w(px(width))
            .max_h(max_height)
            .overflow_y_scroll()
            .bg(rgb(p.paper))
            .border_1()
            .border_color(rgb(p.edge))
            .rounded(px(if utility { 9. } else { 12. }))
            .shadow_md()
            .opacity(progress)
            .relative()
            .top(px((1. - progress) * if interactive { -4. } else { -2. }))
            .on_mouse_down(MouseButton::Left, |_, _, c| c.stop_propagation());
        if !is_context_menu {
            content = content.child(
                div()
                    .h(px(if utility { 28. } else { 32. }))
                    .flex_shrink_0()
                    .when(utility, |d| d.pl(px(9.)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(if utility { 12. } else { 14. }))
                            .text_color(rgb(if utility { p.muted } else { p.ink }))
                            .font_weight(if utility {
                                FontWeight::NORMAL
                            } else {
                                FontWeight::SEMIBOLD
                            })
                            .child(title),
                    )
                    .child(
                        button("close-panel", "close", "关闭", p, cx)
                            .compact()
                            .quiet()
                            .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                    ),
            );
        }
        match panel {
            Panel::Appearance => unreachable!("handled by settings_modal"),
            Panel::View => {
                let writer = self.writer();
                let writer = writer.read(cx);
                let source = writer.editor.source_mode();
                let reading = writer.read_only;
                for (index, label, checked) in [
                    (0, "写作模式", !source && !reading),
                    (1, "Markdown 源码", source),
                    (2, "预览模式", reading),
                ] {
                    content = content.child(
                        menu_row(
                            ("mode", index as usize),
                            if checked {
                                "check"
                            } else if index == 2 {
                                "read"
                            } else if index == 1 {
                                "code"
                            } else {
                                "edit"
                            },
                            label,
                            if index == 1 {
                                if cfg!(target_os = "macos") {
                                    "⇧⌘M"
                                } else {
                                    "Ctrl+Shift+M"
                                }
                            } else {
                                ""
                            },
                            p,
                        )
                        .when(checked, |b| b.bg(rgb(p.hover)))
                        .on_click(
                            cx.listener(move |s, _, w, c| s.set_mode(index == 1, index == 2, w, c)),
                        ),
                    );
                }
                content = content
                    .child(separator(p))
                    .child(
                        menu_row(
                            "menu-focus-mode",
                            if self.focus_mode { "check" } else { "focus" },
                            "全屏沉浸模式",
                            "",
                            p,
                        )
                        .when(self.focus_mode, |b| b.bg(rgb(p.hover)))
                        .on_click(cx.listener(|s, _, w, c| {
                            s.focus_mode = !s.focus_mode;
                            if s.focus_mode {
                                s.sidebar = false;
                            }
                            s.dismiss(w, c);
                        })),
                    )
                    .child(
                        menu_row(
                            "menu-paragraph-focus",
                            if self.paragraph_focus {
                                "check"
                            } else {
                                "focus"
                            },
                            "段落聚焦模式",
                            "F8",
                            p,
                        )
                        .when(self.paragraph_focus, |b| b.bg(rgb(p.hover)))
                        .on_click(cx.listener(|s, _, w, c| {
                            s.toggle_paragraph_focus(c);
                            s.dismiss(w, c);
                        })),
                    )
                    .child(
                        menu_row(
                            "menu-typewriter",
                            if self.typewriter { "check" } else { "edit" },
                            "打字机居中模式",
                            "F9",
                            p,
                        )
                        .when(self.typewriter, |b| b.bg(rgb(p.hover)))
                        .on_click(cx.listener(|s, _, w, c| {
                            s.toggle_typewriter(w, c);
                            s.dismiss(w, c);
                        })),
                    )
                    .child(
                        menu_row("menu-insert-format", "plus", "插入块格式…", "/", p)
                            .on_click(cx.listener(|s, _, w, c| s.show_panel(Panel::Format, w, c))),
                    )
                    .child(
                        menu_row(
                            "menu-command-palette",
                            "search",
                            "全局命令面板…",
                            if cfg!(target_os = "macos") {
                                "⌘P"
                            } else {
                                "Ctrl+P"
                            },
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| s.open_command_palette(w, c))),
                    )
                    .child(separator(p))
                    .child(
                        menu_row(
                            "menu-export-html",
                            "read",
                            "导出主题化 HTML…",
                            if cfg!(target_os = "macos") {
                                "⇧⌘E"
                            } else {
                                "Ctrl+Shift+E"
                            },
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| s.export_html(w, c))),
                    )
                    .child(
                        menu_row(
                            "menu-save",
                            "save",
                            "保存文档",
                            if cfg!(target_os = "macos") {
                                "⌘S"
                            } else {
                                "Ctrl+S"
                            },
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| {
                            s.panel = None;
                            s.save(false, None, w, c);
                        })),
                    )
                    .child(
                        menu_row(
                            "menu-open",
                            "folder",
                            "打开文档…",
                            if cfg!(target_os = "macos") {
                                "⌘O"
                            } else {
                                "Ctrl+O"
                            },
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| s.prompt_open(false, w, c))),
                    )
                    .child(
                        menu_row(
                            "menu-save-as",
                            "save",
                            "另存为…",
                            if cfg!(target_os = "macos") {
                                "⇧⌘S"
                            } else {
                                "Ctrl+Shift+S"
                            },
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| s.save(true, None, w, c))),
                    )
                    .child(
                        menu_row("menu-recent", "recovery", "最近打开…", "", p)
                            .on_click(cx.listener(|s, _, w, c| s.show_panel(Panel::Recent, w, c))),
                    );
            }
            Panel::Tabs => {
                for (index, tab) in self.tabs.iter().enumerate() {
                    let detail = tab
                        .path
                        .as_ref()
                        .map(|p| crate::storage::display_path(p))
                        .unwrap_or_else(|| "尚未保存".into());
                    content = content.child(
                        Button::new(("all-tab", tab.id))
                            .ghost()
                            .selected(index == self.active)
                            .h(px(52.))
                            .w_full()
                            .px(px(10.))
                            .rounded(px(8.))
                            .when(index == self.active, |b| b.bg(rgb(p.hover)))
                            .accessibility_label(format!("{}，{}", tab.name, detail))
                            .tooltip(detail.clone())
                            .justify_start()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .min_w_0()
                                    .child(icon("file").with_size(px(16.)).flex_shrink_0())
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .text_ellipsis()
                                                    .child(tab.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(rgb(p.muted))
                                                    .text_ellipsis()
                                                    .child(detail),
                                            ),
                                    )
                                    .child(div().size(px(16.)).flex_shrink_0().when(
                                        index == self.active,
                                        |d| {
                                            d.text_color(rgb(p.accent))
                                                .child(icon("check").with_size(px(16.)))
                                        },
                                    )),
                            )
                            .on_click(cx.listener(move |s, _, w, c| {
                                s.panel = None;
                                s.activate(index, w, c);
                            })),
                    );
                }
            }
            Panel::Document(id) => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
                    let tab = &self.tabs[index];
                    content = content.child(
                        div()
                            .id("context-document-name")
                            .w_full()
                            .min_w_0()
                            .px(px(10.))
                            .py(px(4.))
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .text_ellipsis()
                            .aria_label(tab.name.clone())
                            .child(tab.name.clone()),
                    );
                    if let Some(path) = tab.path.clone() {
                        content = content.child(
                            menu_row("copy-path", "copy", "复制完整路径", "", p).on_click(
                                cx.listener(move |s, _, w, c| {
                                    c.write_to_clipboard(ClipboardItem::new_string(
                                        path.to_string_lossy().into_owned(),
                                    ));
                                    s.dismiss(w, c);
                                    s.notice = Some("已复制文件路径".into());
                                }),
                            ),
                        );
                    }
                    content = content
                        .child(
                            menu_row("context-save", "save", "保存此文档", "", p).on_click(
                                cx.listener(move |s, _, w, c| {
                                    s.activate(index, w, c);
                                    s.panel = None;
                                    s.save(false, None, w, c);
                                }),
                            ),
                        )
                        .child(
                            menu_row("reload-file", "refresh", "从磁盘重新载入…", "", p)
                                .disabled(tab.path.is_none() || tab.saving)
                                .on_click(
                                    cx.listener(move |s, _, w, c| s.request_reload(id, w, c)),
                                ),
                        )
                        .child(
                            menu_row("context-close", "close", "关闭此文档", "", p).on_click(
                                cx.listener(move |s, _, w, c| s.request_close(index, w, c)),
                            ),
                        );
                }
            }
            Panel::Reload { tab, revision } => {
                content = content
                    .child("当前修改会替换为磁盘上的内容。重新载入后仍可撤销，恢复修改。")
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                Button::new("cancel-reload")
                                    .h(px(36.))
                                    .label("继续编辑")
                                    .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                            )
                            .child(
                                Button::new("confirm-reload")
                                    .primary()
                                    .h(px(36.))
                                    .label("重新载入")
                                    .on_click(cx.listener(move |s, _, w, c| {
                                        s.reload_document(tab, revision, w, c)
                                    })),
                            ),
                    );
            }
            Panel::Format => {
                for (index, b) in writer::BLOCKS.iter().enumerate() {
                    content = content.child(
                        menu_row(("format", index), b.icon, b.title, b.hint, p).on_click(
                            cx.listener(move |s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.block(index, w, c));
                                c.notify();
                            }),
                        ),
                    );
                }
                if self.writer().read(cx).table_context() {
                    content = content.child(separator(p));
                    for (op, b) in writer::TABLE_OPS.iter().enumerate() {
                        content = content.child(
                            menu_row(("format-table", op), b.0, b.1, "", p).on_click(cx.listener(
                                move |s, _, w, c| {
                                    s.panel = None;
                                    s.writer().update(c, |writer, c| {
                                        writer.block(writer::BLOCKS.len() + op, w, c)
                                    });
                                    c.notify();
                                },
                            )),
                        );
                    }
                }
            }
            Panel::Close { index, window: all } => {
                content = content
                    .child(div().text_size(px(14.)).child(format!(
                        "“{}”有尚未保存的修改。关闭后，这些修改将丢失。",
                        self.tabs.get(index).map_or("文档", |t| t.name.as_str())
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .pt(px(8.))
                            .child(
                                Button::new("discard")
                                    .ghost()
                                    .h(px(36.))
                                    .label("不保存")
                                    .on_click(cx.listener(move |s, _, w, c| {
                                        s.discard_close(index, all, w, c)
                                    })),
                            )
                            .child(div().flex_1())
                            .child(
                                Button::new("cancel-close")
                                    .h(px(36.))
                                    .label("继续编辑")
                                    .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                            )
                            .child(
                                Button::new("save-close")
                                    .primary()
                                    .h(px(36.))
                                    .label("保存")
                                    .on_click(cx.listener(move |s, _, w, c| {
                                        s.save(false, Some((index, all)), w, c)
                                    })),
                            ),
                    );
            }
            Panel::Error(message) => {
                content = content
                    .child(div().text_size(px(14.)).child(message))
                    .when(
                        self.session_error.is_some() && self.journal.is_some(),
                        |d| {
                            d.child(
                                Button::new("retry-backup")
                                    .h(px(36.))
                                    .label("重试草稿备份")
                                    .on_click(cx.listener(|s, _, w, c| s.retry_checkpoint(w, c))),
                            )
                        },
                    )
                    .child(
                        Button::new("error-return")
                            .primary()
                            .h(px(36.))
                            .label("返回编辑")
                            .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                    );
            }
            Panel::Exit => {
                content = content.child(div().text_size(px(14.)).child(if self.ephemeral {
                    "预览中的示例仅保存在内存。关闭后将丢弃本次修改。"
                } else {
                    "保留草稿会保存本次写作进度，下次打开时恢复；不会改动原始 Markdown 文件。"
                }));
                content = content.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .mt(px(16.))
                        .child(
                            Button::new("discard-exit")
                                .ghost()
                                .label("不保留")
                                .h(px(36.))
                                .on_click(cx.listener(|s, _, w, c| s.discard_and_quit(w, c))),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new("cancel-exit")
                                .ghost()
                                .label("取消")
                                .h(px(36.))
                                .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                        )
                        .when(!self.ephemeral, |d| {
                            d.child(
                                Button::new("save-exit")
                                    .ghost()
                                    .label("保存全部")
                                    .h(px(36.))
                                    .on_click(cx.listener(|s, _, w, c| s.save_next_and_quit(w, c))),
                            )
                        })
                        .when(!self.ephemeral, |d| {
                            d.child(
                                Button::new("keep-exit")
                                    .primary()
                                    .label("保留草稿")
                                    .h(px(36.))
                                    .on_click(cx.listener(|s, _, w, c| s.keep_and_quit(w, c))),
                            )
                        }),
                );
            }
            Panel::Recent => {
                content = content.child(
                    UiTextField::new("recent-filter-field", &self.recent_filter, p)
                        .icon("search")
                        .height(32.)
                        .clearable()
                        .recessed()
                        .aria_label("搜索最近文档"),
                );
                let query = self.recent_filter.read(cx).value().to_lowercase();
                let mut count = 0;
                let mut rows = div()
                    .id("recent-list")
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for (index, path) in self.recent.iter().enumerate() {
                    if !path.to_lowercase().contains(&query) {
                        continue;
                    }
                    count += 1;
                    let path = std::path::PathBuf::from(path);
                    let open = path.clone();
                    rows = rows.child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .child(
                                menu_row(
                                    ("recent", index),
                                    "file",
                                    &path.file_name().unwrap_or_default().to_string_lossy(),
                                    "",
                                    p,
                                )
                                .flex_1()
                                .min_w_0()
                                .tooltip(crate::storage::display_path(&path))
                                .on_click(cx.listener(
                                    move |s, _, w, c| {
                                        s.panel = None;
                                        s.open_path(open.clone(), w, c);
                                    },
                                )),
                            )
                            .child(
                                button(("forget-recent", index), "close", "移除这条记录", p, cx)
                                    .compact()
                                    .quiet()
                                    .on_click(cx.listener(move |s, _, _, c| {
                                        if index < s.recent.len() {
                                            s.recent.remove(index);
                                            s.session_changed();
                                            c.notify();
                                        }
                                    })),
                            ),
                    );
                }
                if self.recent.is_empty() {
                    rows = rows.child(
                        div()
                            .py(px(24.))
                            .px(px(10.))
                            .text_color(rgb(p.muted))
                            .child("打开过的文档会出现在这里"),
                    );
                } else if count == 0 {
                    rows = rows.child(
                        div()
                            .py(px(24.))
                            .px(px(10.))
                            .text_color(rgb(p.muted))
                            .child("没有匹配的最近文档"),
                    );
                }
                content = content.child(rows).child(separator(p)).child(
                    menu_row("clear-recent", "recovery", "清除记录", "", p)
                        .disabled(self.recent.is_empty())
                        .on_click(cx.listener(|s, _, _, c| {
                            s.recent.clear();
                            s.session_changed();
                            if !s.ephemeral {
                                super::sync_os_jump_list(&[], c);
                            }
                            c.notify();
                        })),
                );
            }
            Panel::Link { existing, .. } => {
                content = content
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .child("显示文字"),
                    )
                    .child(
                        InputGroup::new("link-label-field")
                            .h(px(36.))
                            .invalid(self.entry_error.is_some() && self.entry_label_invalid)
                            .input(Input::new(&self.entry_label).aria_label("显示文字")),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .child("链接地址"),
                    )
                    .child(
                        InputGroup::new("link-address-field")
                            .h(px(36.))
                            .invalid(self.entry_error.is_some() && !self.entry_label_invalid)
                            .input(Input::new(&self.entry_value).aria_label("链接地址")),
                    )
                    .when_some(self.entry_error.clone(), |d, error| {
                        d.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(p.accent))
                                .child(error),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .when(existing, |d| {
                                d.child(
                                    UiButton::new("remove-link", "移除链接", p)
                                        .tone(ButtonTone::Danger)
                                        .scale(ButtonScale::Lg)
                                        .on_click(
                                            cx.listener(|s, _, w, c| s.apply_entry(true, w, c)),
                                        ),
                                )
                            })
                            .child(div().flex_1())
                            .child(
                                UiButton::new("cancel-entry", "取消", p)
                                    .tone(ButtonTone::Secondary)
                                    .scale(ButtonScale::Lg)
                                    .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                            )
                            .child(
                                UiButton::new("apply-entry", "应用", p)
                                    .tone(ButtonTone::Primary)
                                    .scale(ButtonScale::Lg)
                                    .on_click(cx.listener(|s, _, w, c| s.apply_entry(false, w, c))),
                            ),
                    );
            }
            Panel::CommandPalette => {
                let items = self.command_items(cx);
                content = content
                    .child(
                        UiTextField::new("command-query-field", &self.command_query, p)
                            .icon("search")
                            .height(34.)
                            .clearable()
                            .recessed()
                            .aria_label("搜索命令、文档、大纲或主题"),
                    )
                    .child({
                        let mut list = div()
                            .id("command-list")
                            .max_h(px(340.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(2.));
                        if items.is_empty() {
                            list = list.child(
                                div()
                                    .py(px(28.))
                                    .text_center()
                                    .text_size(px(13.))
                                    .text_color(rgb(p.muted))
                                    .child("没有匹配的命令、文档或大纲"),
                            );
                        }
                        for (idx, item) in items.into_iter().take(40).enumerate() {
                            let action = item.action.clone();
                            let highlighted = idx == 0;
                            list = list.child(
                                Button::new(("cmd-item", idx))
                                    .ghost()
                                    .h(px(38.))
                                    .w_full()
                                    .px(px(10.))
                                    .rounded(px(8.))
                                    .justify_start()
                                    .when(highlighted, |b| b.bg(rgb(p.hover)))
                                    .accessibility_label(item.title.clone())
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .size(px(16.))
                                                    .flex_shrink_0()
                                                    .text_color(rgb(if highlighted {
                                                        p.accent
                                                    } else {
                                                        p.muted
                                                    }))
                                                    .child(icon(item.icon).with_size(px(16.))),
                                            )
                                            .child(
                                                div()
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(4.))
                                                    .bg(rgb(p.rail))
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(p.muted))
                                                    .flex_shrink_0()
                                                    .child(item.category),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_ellipsis()
                                                    .text_size(px(13.))
                                                    .child(item.title),
                                            )
                                            .when(!item.hint.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .text_color(rgb(p.muted))
                                                        .child(item.hint),
                                                )
                                            }),
                                    )
                                    .on_click(cx.listener(move |s, _, w, c| {
                                        s.run_command(action.clone(), w, c)
                                    })),
                            );
                        }
                        list
                    });
            }
            Panel::ContextMenu => {
                let readonly = self.writer().read(cx).read_only;
                content = content
                    .child(
                        ctx_menu_row("ctx-bold", "bold", "加粗", platform::shortcut("B"), p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.format("**", w, c));
                                c.notify();
                            })),
                    )
                    .child(
                        ctx_menu_row("ctx-italic", "italic", "斜体", platform::shortcut("I"), p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.format("*", w, c));
                                c.notify();
                            })),
                    )
                    .child(
                        ctx_menu_row("ctx-code", "code", "行内代码", platform::shortcut("E"), p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.format("`", w, c));
                                c.notify();
                            })),
                    )
                    .child(
                        ctx_menu_row("ctx-link", "link", "编辑链接…", platform::shortcut("K"), p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| s.open_link(w, c))),
                    )
                    .child(separator(p))
                    .child(
                        ctx_menu_row("ctx-table", "table", "插入表格", "", p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.block(10, w, c));
                                c.notify();
                            })),
                    )
                    .child(
                        ctx_menu_row("ctx-codeblock", "code", "插入代码块", "", p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.block(7, w, c));
                                c.notify();
                            })),
                    )
                    .child(
                        ctx_menu_row("ctx-divider", "divider", "插入分割线", "---", p)
                            .disabled(readonly)
                            .on_click(cx.listener(|s, _, w, c| {
                                s.panel = None;
                                s.writer().update(c, |writer, c| writer.block(9, w, c));
                                c.notify();
                            })),
                    )
                    .child(separator(p))
                    .child(
                        ctx_menu_row(
                            "ctx-focus",
                            if self.paragraph_focus {
                                "check"
                            } else {
                                "focus"
                            },
                            "段落聚焦模式",
                            "F8",
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| {
                            s.toggle_paragraph_focus(c);
                            s.dismiss(w, c);
                        })),
                    )
                    .child(
                        ctx_menu_row(
                            "ctx-typewriter",
                            if self.typewriter { "check" } else { "edit" },
                            "打字机模式",
                            "F9",
                            p,
                        )
                        .on_click(cx.listener(|s, _, w, c| {
                            s.toggle_typewriter(w, c);
                            s.dismiss(w, c);
                        })),
                    )
                    .child(
                        ctx_menu_row("ctx-export", "read", "导出主题化 HTML…", "", p)
                            .on_click(cx.listener(|s, _, w, c| s.export_html(w, c))),
                    );
            }
            Panel::NewFile => {
                content = content
                    .child(div().text_size(px(12.5)).text_color(rgb(p.muted)).child(
                        "将在当前打开的工作文件夹中创建新的 Markdown 文件（自动补全 .md 后缀）。",
                    ))
                    .child(
                        InputGroup::new("new-file-field")
                            .h(px(36.))
                            .invalid(self.entry_error.is_some())
                            .input(Input::new(&self.new_file_name).aria_label("新笔记文件名")),
                    )
                    .when_some(self.entry_error.clone(), |d, error| {
                        d.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(p.accent))
                                .child(error),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                UiButton::new("cancel-new-file", "取消", p)
                                    .tone(ButtonTone::Secondary)
                                    .scale(ButtonScale::Lg)
                                    .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                            )
                            .child(
                                UiButton::new("confirm-new-file", "创建", p)
                                    .tone(ButtonTone::Primary)
                                    .scale(ButtonScale::Lg)
                                    .on_click(cx.listener(|s, _, w, c| s.create_folder_file(w, c))),
                            ),
                    );
            }
            Panel::Code { .. } => {
                content = content
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(p.muted))
                            .child("例如 rust、python 或 javascript；留空表示纯文本。"),
                    )
                    .child(
                        InputGroup::new("code-language-field")
                            .h(px(36.))
                            .invalid(self.entry_error.is_some())
                            .input(Input::new(&self.entry_value).aria_label("代码语言")),
                    )
                    .when_some(self.entry_error.clone(), |d, error| {
                        d.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(p.accent))
                                .child(error),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                UiButton::new("cancel-entry", "取消", p)
                                    .tone(ButtonTone::Secondary)
                                    .scale(ButtonScale::Lg)
                                    .on_click(cx.listener(|s, _, w, c| s.dismiss(w, c))),
                            )
                            .child(
                                UiButton::new("apply-entry", "应用", p)
                                    .tone(ButtonTone::Primary)
                                    .scale(ButtonScale::Lg)
                                    .on_click(cx.listener(|s, _, w, c| s.apply_entry(false, w, c))),
                            ),
                    );
            }
        }
        let overlay = div()
            .id("modal")
            .role(if utility { Role::Menu } else { Role::Dialog })
            .aria_label(title)
            .track_focus(&self.panel_focus)
            .when(interactive, |d| {
                d.occlude().on_scroll(|_, _, c| c.stop_propagation())
            })
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .when(!utility, |d| {
                d.bg(Hsla {
                    a: 0.16 * progress,
                    ..black()
                })
            })
            .when(interactive, |d| {
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, _, w, c| {
                        c.stop_propagation();
                        if utility {
                            s.dismiss(w, c);
                        }
                    }),
                )
            })
            .child(
                content
                    .when(!interactive, |d| {
                        d.child(
                            div()
                                .absolute()
                                .inset_0()
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, c| c.stop_propagation()),
                        )
                    })
                    .when(utility, |d| {
                        d.absolute().left(anchor.x).top(
                            anchor.y + px((1. - progress) * if interactive { -4. } else { -2. }),
                        )
                    }),
            );
        if interactive {
            overlay
                .focus_trap("workbench-dialog", &self.panel_focus)
                .into_any_element()
        } else {
            overlay.into_any_element()
        }
    }
}
