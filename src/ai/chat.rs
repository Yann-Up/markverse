//! Pure-Rust multi-turn companion chat state (`ChatConversation`), visible
//! `@` context attachments, and Markdown proposal extraction for M4.

use super::{
    ChatMessage, ChatRole, ContextBudget, ContextItem, ContextKind, assemble_context_block,
    inline::strip_accidental_markdown_fence,
};
use std::path::PathBuf;

/// One user-visible `@` context attachment staged for the next chat turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatAttachment {
    pub id: String,
    pub kind: ContextKind,
    pub label: String,
    pub path: Option<PathBuf>,
    pub content: String,
}

impl ChatAttachment {
    pub fn char_count(&self) -> usize {
        self.content.chars().count()
    }
}

/// Interaction mode of the side-drawer AI Companion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatMode {
    /// Document-editing agent: emits structured `<mv_doc>` edit cards alongside concise notes.
    #[default]
    Edit,
    /// Read-only Q&A, brainstorming, and review without unsolicited full-document rewrites.
    Ask,
}

/// Target editor operation proposed inside a `<mv_doc>` envelope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocProposalOp {
    #[default]
    ReplaceDoc,
    ReplaceSelection,
    InsertAtCursor,
    AppendDoc,
}

impl DocProposalOp {
    fn from_attr(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "replace_selection" | "selection" => Self::ReplaceSelection,
            "insert" | "insert_at_cursor" | "cursor" => Self::InsertAtCursor,
            "append" | "append_doc" => Self::AppendDoc,
            _ => Self::ReplaceDoc,
        }
    }
}

/// Structured, ready-to-apply Markdown proposal extracted from `<mv_doc>...</mv_doc>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocProposal {
    pub op: DocProposalOp,
    pub summary: String,
    pub markdown: String,
    pub complete: bool,
}

impl DocProposal {
    pub fn line_count(&self) -> usize {
        if self.markdown.trim().is_empty() {
            0
        } else {
            self.markdown.lines().count()
        }
    }
}

/// Result of splitting an assistant reply into conversational prose and an optional
/// structured document edit proposal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedAssistantReply {
    pub prose_before: String,
    pub proposal: Option<DocProposal>,
    pub prose_after: String,
}

/// Review decision state for a `<mv_doc>` proposal card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProposalStatus {
    #[default]
    Pending,
    Applied,
    Rejected,
}

/// Which expanded body (if any) is currently shown on a `<mv_doc>` proposal card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProposalViewMode {
    #[default]
    Collapsed,
    Diff,
    Preview,
}

/// One row in a unified line diff for a document edit proposal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffRow {
    Context {
        old_line: usize,
        new_line: usize,
        text: String,
    },
    Removed {
        old_line: usize,
        text: String,
    },
    Added {
        new_line: usize,
        text: String,
    },
    Separator(usize),
}

/// Summary and collapsed-context hunks of a unified line diff.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineDiff {
    pub added: usize,
    pub removed: usize,
    pub rows: Vec<DiffRow>,
}

/// Compute a code-editor-style unified line diff with 2 lines of surrounding context
/// around each change and collapsed separators for long unchanged stretches.
pub fn compute_line_diff(old: &str, new: &str) -> LineDiff {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();

    // Fast-path common prefix & suffix trimming so unchanged edges cost O(n).
    let mut prefix = 0usize;
    let min_len = old_lines.len().min(new_lines.len());
    while prefix < min_len && old_lines[prefix] == new_lines[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix < (old_lines.len() - prefix).min(new_lines.len() - prefix)
        && old_lines[old_lines.len() - 1 - suffix] == new_lines[new_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let old_mid = &old_lines[prefix..old_lines.len() - suffix];
    let new_mid = &new_lines[prefix..new_lines.len() - suffix];

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Op {
        Equal(usize, usize),
        Remove(usize),
        Add(usize),
    }

    let mut ops: Vec<Op> = Vec::with_capacity(old_lines.len() + new_lines.len());
    for i in 0..prefix {
        ops.push(Op::Equal(i, i));
    }

    // Bounded LCS DP on the changed middle region (guard against huge O(N*M) matrices).
    if old_mid.len().saturating_mul(new_mid.len()) <= 160_000 {
        let m = old_mid.len();
        let n = new_mid.len();
        let mut dp = vec![0u32; (m + 1) * (n + 1)];
        let stride = n + 1;
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                dp[i * stride + j] = if old_mid[i] == new_mid[j] {
                    dp[(i + 1) * stride + (j + 1)] + 1
                } else {
                    dp[(i + 1) * stride + j].max(dp[i * stride + (j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < m && j < n {
            if old_mid[i] == new_mid[j] {
                ops.push(Op::Equal(prefix + i, prefix + j));
                i += 1;
                j += 1;
            } else if dp[(i + 1) * stride + j] >= dp[i * stride + (j + 1)] {
                ops.push(Op::Remove(prefix + i));
                i += 1;
            } else {
                ops.push(Op::Add(prefix + j));
                j += 1;
            }
        }
        while i < m {
            ops.push(Op::Remove(prefix + i));
            i += 1;
        }
        while j < n {
            ops.push(Op::Add(prefix + j));
            j += 1;
        }
    } else {
        for i in 0..old_mid.len() {
            ops.push(Op::Remove(prefix + i));
        }
        for j in 0..new_mid.len() {
            ops.push(Op::Add(prefix + j));
        }
    }

    let old_tail_start = old_lines.len() - suffix;
    let new_tail_start = new_lines.len() - suffix;
    for k in 0..suffix {
        ops.push(Op::Equal(old_tail_start + k, new_tail_start + k));
    }

    let mut added = 0usize;
    let mut removed = 0usize;
    let mut keep = vec![false; ops.len()];
    const CONTEXT: usize = 2;

    for (idx, op) in ops.iter().enumerate() {
        match op {
            Op::Add(_) => {
                added += 1;
                let lo = idx.saturating_sub(CONTEXT);
                let hi = (idx + CONTEXT + 1).min(ops.len());
                for flag in &mut keep[lo..hi] {
                    *flag = true;
                }
            }
            Op::Remove(_) => {
                removed += 1;
                let lo = idx.saturating_sub(CONTEXT);
                let hi = (idx + CONTEXT + 1).min(ops.len());
                for flag in &mut keep[lo..hi] {
                    *flag = true;
                }
            }
            Op::Equal(_, _) => {}
        }
    }

    let mut rows: Vec<DiffRow> = Vec::new();
    let mut hidden_run = 0usize;
    for (idx, op) in ops.iter().enumerate() {
        if !keep[idx] {
            hidden_run += 1;
            continue;
        }
        if hidden_run > 0 {
            rows.push(DiffRow::Separator(hidden_run));
            hidden_run = 0;
        }
        match *op {
            Op::Equal(oi, ni) => rows.push(DiffRow::Context {
                old_line: oi + 1,
                new_line: ni + 1,
                text: old_lines[oi].to_owned(),
            }),
            Op::Remove(oi) => rows.push(DiffRow::Removed {
                old_line: oi + 1,
                text: old_lines[oi].to_owned(),
            }),
            Op::Add(ni) => rows.push(DiffRow::Added {
                new_line: ni + 1,
                text: new_lines[ni].to_owned(),
            }),
        }
    }
    if hidden_run > 0 && !rows.is_empty() {
        rows.push(DiffRow::Separator(hidden_run));
    }

    LineDiff {
        added,
        removed,
        rows,
    }
}

/// One rendered turn in the companion chat timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatTurn {
    pub id: u64,
    pub role: ChatRole,
    pub content: String,
    pub reasoning: String,
    pub show_reasoning: bool,
    pub proposal_view: ProposalViewMode,
    pub base_document: Option<String>,
    pub proposal_status: ProposalStatus,
    pub attachment_labels: Vec<String>,
    pub streaming: bool,
    pub error: Option<String>,
}

const MAX_STORED_TURNS: usize = 64;
const MAX_ATTACHMENTS: usize = 16;

/// Complete state of a workspace-local companion chat conversation.
#[derive(Clone, Debug, Default)]
pub struct ChatConversation {
    next_turn_id: u64,
    pub mode: ChatMode,
    pub turns: Vec<ChatTurn>,
    pub attachments: Vec<ChatAttachment>,
}

impl ChatConversation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_attachment(&mut self, att: ChatAttachment) {
        if let Some(existing) = self.attachments.iter_mut().find(|a| a.id == att.id) {
            *existing = att;
        } else {
            if self.attachments.len() >= MAX_ATTACHMENTS {
                self.attachments.remove(0);
            }
            self.attachments.push(att);
        }
    }

    pub fn remove_attachment(&mut self, id: &str) {
        self.attachments.retain(|a| a.id != id);
    }

    pub fn has_attachment(&self, id: &str) -> bool {
        self.attachments.iter().any(|a| a.id == id)
    }

    pub fn clear(&mut self) {
        self.turns.clear();
        self.attachments.clear();
    }

    /// Push a user turn + placeholder streaming assistant turn, returning `(assistant_turn_id, extra_system, messages)`.
    pub fn begin_turn(&mut self, user_text: String) -> (u64, String, Vec<ChatMessage>) {
        let labels: Vec<String> = self.attachments.iter().map(|a| a.label.clone()).collect();
        let ctx_items: Vec<ContextItem> = self
            .attachments
            .iter()
            .map(|a| ContextItem {
                kind: a.kind.clone(),
                label: a.label.clone(),
                path: a.path.clone(),
                content: a.content.clone(),
            })
            .collect();
        let assembled_ctx = assemble_context_block(&ctx_items, ContextBudget::default());

        let base_document = self
            .attachments
            .iter()
            .find(|a| a.kind == ContextKind::ActiveDocument)
            .map(|a| a.content.clone());

        self.next_turn_id += 1;
        let user_id = self.next_turn_id;
        self.turns.push(ChatTurn {
            id: user_id,
            role: ChatRole::User,
            content: user_text.clone(),
            reasoning: String::new(),
            show_reasoning: false,
            proposal_view: ProposalViewMode::Collapsed,
            base_document: None,
            proposal_status: ProposalStatus::Pending,
            attachment_labels: labels,
            streaming: false,
            error: None,
        });

        // Build bounded history (up to last 16 completed turns) + latest user message with visible context.
        let mut messages: Vec<ChatMessage> = Vec::new();
        let prior = &self.turns[..self.turns.len().saturating_sub(1)];
        let start = prior.len().saturating_sub(16);
        for turn in &prior[start..] {
            if turn.error.is_some() || turn.content.trim().is_empty() {
                continue;
            }
            messages.push(ChatMessage {
                role: turn.role,
                content: turn.content.clone(),
            });
        }
        let latest_content = if assembled_ctx.is_empty() {
            user_text
        } else {
            format!("{assembled_ctx}\n<user_request>\n{user_text}\n</user_request>")
        };
        messages.push(ChatMessage::user(latest_content));

        self.next_turn_id += 1;
        let assistant_id = self.next_turn_id;
        self.turns.push(ChatTurn {
            id: assistant_id,
            role: ChatRole::Assistant,
            content: String::new(),
            reasoning: String::new(),
            show_reasoning: false,
            proposal_view: ProposalViewMode::Collapsed,
            base_document,
            proposal_status: ProposalStatus::Pending,
            attachment_labels: Vec::new(),
            streaming: true,
            error: None,
        });
        if self.turns.len() > MAX_STORED_TURNS {
            let excess = self.turns.len() - MAX_STORED_TURNS;
            self.turns.drain(..excess);
        }

        let extra_system = super::prompt::COMPANION_AGENT_SYSTEM_PROMPT;

        (assistant_id, extra_system.to_owned(), messages)
    }

    pub fn push_delta(&mut self, turn_id: u64, delta: &str, reasoning: bool) {
        if let Some(turn) = self.turns.iter_mut().find(|t| t.id == turn_id) {
            if reasoning {
                turn.reasoning.push_str(delta);
            } else {
                turn.content.push_str(delta);
            }
        }
    }

    pub fn finish_turn(&mut self, turn_id: u64, error: Option<String>) {
        if let Some(turn) = self.turns.iter_mut().find(|t| t.id == turn_id) {
            turn.streaming = false;
            if let Some(err) = error {
                turn.error = Some(err);
            } else if turn.content.trim().is_empty() && turn.reasoning.trim().is_empty() {
                turn.error = Some("模型未返回有效回复，请重试".into());
            }
        }
    }

    pub fn toggle_reasoning(&mut self, turn_id: u64) {
        if let Some(turn) = self.turns.iter_mut().find(|t| t.id == turn_id) {
            turn.show_reasoning = !turn.show_reasoning;
        }
    }

    pub fn toggle_proposal_view(&mut self, turn_id: u64, target: ProposalViewMode) {
        if let Some(turn) = self.turns.iter_mut().find(|t| t.id == turn_id) {
            turn.proposal_view = if turn.proposal_view == target {
                ProposalViewMode::Collapsed
            } else {
                target
            };
        }
    }

    pub fn set_proposal_status(&mut self, turn_id: u64, status: ProposalStatus) {
        if let Some(turn) = self.turns.iter_mut().find(|t| t.id == turn_id) {
            turn.proposal_status = status;
        }
    }

    pub fn set_mode(&mut self, mode: ChatMode) {
        self.mode = mode;
    }
}

/// Remove any inline `<think>...</think>`, `<thinking>...</thinking>`,
/// `<thought>...</thought>`, or `<reasoning>...</reasoning>` blocks
/// (case-insensitive, including unclosed trailing blocks during streaming).
pub fn strip_think_blocks(raw: &str) -> String {
    let mut out = raw.to_owned();
    for (open, close) in [
        ("<think>", "</think>"),
        ("<thinking>", "</thinking>"),
        ("<thought>", "</thought>"),
        ("<reasoning>", "</reasoning>"),
    ] {
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(start) = lower.find(open) else {
                break;
            };
            let after_open = start + open.len();
            if let Some(rel_end) = lower[after_open..].find(close) {
                let end = after_open + rel_end + close.len();
                out.replace_range(start..end, "");
            } else {
                out.truncate(start);
                break;
            }
        }
    }
    // Also hide a partial streaming opening think tag at the very start/tail (e.g. `<thin`).
    let trimmed_end = out.trim_end();
    if let Some(lt) = trimmed_end.rfind('<') {
        let tail = &trimmed_end[lt..];
        if !tail.contains('>') {
            let tail_lower = tail.to_ascii_lowercase();
            if ["<think>", "<thinking>", "<thought>", "<reasoning>"]
                .iter()
                .any(|tag| tag.starts_with(&tail_lower))
            {
                out.truncate(lt);
            }
        }
    }
    out
}

/// Strip trailing conversational commentary sections (`改动说明`, `修改说明`, `待你确认`,
/// `Change Notes`, etc.) when falling back to a plain assistant reply that did not use
/// `<mv_doc>`. Never strips content inside fenced code blocks.
fn strip_chat_commentary_sections(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let mut in_fence = false;
    let mut cut_at: Option<usize> = None;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let clean = trimmed
            .trim_start_matches('#')
            .trim()
            .trim_matches('*')
            .trim_matches('_')
            .trim();
        let is_meta_heading = [
            "改动说明",
            "修改说明",
            "变更说明",
            "优化说明",
            "待你确认",
            "待确认",
            "需要你确认",
            "建议与说明",
            "补充说明",
            "注意事项",
            "Change Notes",
            "Changes Made",
            "Summary of Changes",
            "Optional Follow-up",
            "Follow-up Questions",
            "Questions for You",
            "To Confirm",
        ]
        .iter()
        .any(|marker| {
            let clean_lower = clean.to_lowercase();
            let marker_lower = marker.to_lowercase();
            clean_lower == marker_lower
                || clean_lower.starts_with(&format!("{marker_lower}："))
                || clean_lower.starts_with(&format!("{marker_lower}:"))
        });

        if is_meta_heading && idx > 0 {
            // Also trim a preceding horizontal rule (`---`) if present.
            let mut cut = idx;
            while cut > 0 && lines[cut - 1].trim().is_empty() {
                cut -= 1;
            }
            if cut > 0
                && matches!(
                    lines[cut - 1].trim(),
                    "---" | "***" | "___" | "———" | "----"
                )
            {
                cut -= 1;
            }
            cut_at = Some(cut);
            break;
        }
    }

    match cut_at {
        Some(idx) if idx > 0 => lines[..idx].join("\n").trim().to_owned(),
        _ => raw.trim().to_owned(),
    }
}

fn parse_xml_attr(tag_header: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let lower = tag_header.to_ascii_lowercase();
    let pos = lower.find(&needle)?;
    let rest = tag_header[pos + needle.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[quote.len_utf8()..];
        let end = inner.find(quote)?;
        Some(inner[..end].trim().to_owned())
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].trim().to_owned())
    }
}

fn unwrap_fence_around_mv_doc(raw: &str) -> String {
    // Handle models that accidentally wrap `<mv_doc>...</mv_doc>` inside a ``` fence.
    let mut out = String::with_capacity(raw.len());
    let lines: Vec<&str> = raw.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if (trimmed.starts_with("```") || trimmed.starts_with("~~~"))
            && i + 1 < lines.len()
            && lines[i + 1]
                .trim_start()
                .to_ascii_lowercase()
                .starts_with("<mv_doc")
        {
            i += 1;
            continue;
        }
        if (trimmed == "```" || trimmed == "~~~")
            && i > 0
            && lines[i - 1]
                .trim_end()
                .to_ascii_lowercase()
                .ends_with("</mv_doc>")
        {
            i += 1;
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(lines[i]);
        i += 1;
    }
    out
}

/// Split an assistant reply into conversational prose and an optional structured
/// `<mv_doc op="..." summary="...">...</mv_doc>` document edit proposal.
pub fn parse_assistant_reply(reply: &str, streaming: bool) -> ParsedAssistantReply {
    let cleaned = unwrap_fence_around_mv_doc(&strip_think_blocks(reply));
    let lower = cleaned.to_ascii_lowercase();
    let Some(open_start) = lower.find("<mv_doc") else {
        return ParsedAssistantReply {
            prose_before: cleaned.trim().to_owned(),
            proposal: None,
            prose_after: String::new(),
        };
    };

    let prose_before = cleaned[..open_start].trim().to_owned();
    let after_open = &cleaned[open_start..];
    let Some(gt_rel) = after_open.find('>') else {
        // Still streaming the opening `<mv_doc ...` tag attributes.
        return ParsedAssistantReply {
            prose_before,
            proposal: Some(DocProposal {
                op: DocProposalOp::ReplaceDoc,
                summary: String::new(),
                markdown: String::new(),
                complete: false,
            }),
            prose_after: String::new(),
        };
    };

    let tag_header = &after_open[..=gt_rel];
    let op = parse_xml_attr(tag_header, "op")
        .map(|s| DocProposalOp::from_attr(&s))
        .unwrap_or_default();
    let summary = parse_xml_attr(tag_header, "summary").unwrap_or_default();

    let body_start = open_start + gt_rel + 1;
    let rest = &cleaned[body_start..];
    let rest_lower = rest.to_ascii_lowercase();

    let (raw_md, prose_after, complete) = if let Some(close_rel) = rest_lower.find("</mv_doc>") {
        let md_part = &rest[..close_rel];
        let after_close = &rest[close_rel + "</mv_doc>".len()..];
        (md_part, after_close.trim().to_owned(), true)
    } else {
        (rest, String::new(), !streaming)
    };

    let no_leaked = super::prompt::strip_leaked_protocol_tags(raw_md);
    let unfenced = strip_accidental_markdown_fence(&no_leaked).trim();
    let markdown = if complete {
        strip_chat_commentary_sections(unfenced)
    } else {
        unfenced.to_owned()
    };
    ParsedAssistantReply {
        prose_before,
        proposal: Some(DocProposal {
            op,
            summary,
            markdown,
            complete,
        }),
        prose_after,
    }
}

/// Extract clean Markdown from an assistant reply suitable for direct document insertion.
/// Prefers the structured `<mv_doc>` payload when present; otherwise strips `<think>` blocks,
/// accidental outer fences, and trailing commentary sections (`改动说明`, `待你确认`, etc.).
pub fn extract_insertable_markdown(reply: &str) -> String {
    let parsed = parse_assistant_reply(reply, false);
    if let Some(proposal) = parsed.proposal {
        return proposal.markdown;
    }
    let cleaned = super::prompt::strip_leaked_protocol_tags(&strip_think_blocks(reply));
    let unfenced = strip_accidental_markdown_fence(&cleaned);
    strip_chat_commentary_sections(unfenced)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversation_deduplicates_attachments_and_assembles_history() {
        let mut conv = ChatConversation::new();
        conv.add_attachment(ChatAttachment {
            id: "doc:a".into(),
            kind: ContextKind::File,
            label: "需求.md".into(),
            path: Some(PathBuf::from("需求.md")),
            content: "# 需求\n初版".into(),
        });
        conv.add_attachment(ChatAttachment {
            id: "doc:a".into(),
            kind: ContextKind::File,
            label: "需求.md".into(),
            path: Some(PathBuf::from("需求.md")),
            content: "# 需求\n修订版".into(),
        });
        assert_eq!(conv.attachments.len(), 1);
        assert!(conv.attachments[0].content.contains("修订版"));

        let (aid, _sys, msgs) = conv.begin_turn("帮我总结重点".into());
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].content.contains("修订版"));
        assert!(msgs[0].content.contains("帮我总结重点"));

        conv.push_delta(aid, "核心重点如下：", false);
        conv.push_delta(aid, "\n- 支持多文件上下文", false);
        conv.finish_turn(aid, None);
        assert_eq!(conv.turns.len(), 2);
        assert!(!conv.turns[1].streaming);
        assert_eq!(
            extract_insertable_markdown("```markdown\n- 要点\n```"),
            "- 要点"
        );
    }

    #[test]
    fn parses_mv_doc_proposal_and_isolates_commentary() {
        let reply = "<think>内部思考</think>\n\
            <mv_doc op=\"replace_doc\" summary=\"整理服务器配置与代码高亮\">\n\
            ## MySQL\n\n```yaml\nhost: 127.0.0.1\n```\n\
            </mv_doc>\n\n\
            ### 改动说明\n- 补充 yaml 语法标记\n\n### 待你确认\n1. 是否需要脱敏？";
        let parsed = parse_assistant_reply(reply, false);
        assert!(parsed.prose_before.is_empty());
        let prop = parsed.proposal.expect("should extract mv_doc proposal");
        assert_eq!(prop.op, DocProposalOp::ReplaceDoc);
        assert_eq!(prop.summary, "整理服务器配置与代码高亮");
        assert!(prop.complete);
        assert_eq!(prop.markdown, "## MySQL\n\n```yaml\nhost: 127.0.0.1\n```");
        assert!(parsed.prose_after.contains("改动说明"));
        assert!(parsed.prose_after.contains("待你确认"));
        // Insertable markdown must NEVER include thinking or commentary!
        assert_eq!(
            extract_insertable_markdown(reply),
            "## MySQL\n\n```yaml\nhost: 127.0.0.1\n```"
        );
    }

    #[test]
    fn fallback_strips_think_and_trailing_commentary_sections() {
        let reply = "<think>先分析一下</think>\n## Redis\n\n```yaml\nport: 6379\n```\n\n---\n\n## 改动说明\n- 修正错别字\n\n## 待你确认\n1. 端口对吗？";
        assert_eq!(
            extract_insertable_markdown(reply),
            "## Redis\n\n```yaml\nport: 6379\n```"
        );
    }

    #[test]
    fn strips_leaked_commentary_even_inside_mv_doc_envelope() {
        let reply = "<mv_doc op=\"replace_doc\" summary=\"整理格式\">\n\
            ## MySQL\n\n```yaml\nport: 3306\n```\n\n---\n\n### 改动说明\n- 补齐语法标记\n\
            </mv_doc>";
        let parsed = parse_assistant_reply(reply, false);
        let prop = parsed.proposal.expect("proposal present");
        assert_eq!(prop.markdown, "## MySQL\n\n```yaml\nport: 3306\n```");
    }

    #[test]
    fn computes_unified_line_diff_with_collapsed_context() {
        let old = "a\nb\nc\nd\ne\nf\nold line\ng\nh\ni\nj\nk";
        let new = "a\nb\nc\nd\ne\nf\nnew line 1\nnew line 2\ng\nh\ni\nj\nk";
        let diff = compute_line_diff(old, new);
        assert_eq!(diff.removed, 1);
        assert_eq!(diff.added, 2);
        assert!(matches!(diff.rows.first(), Some(DiffRow::Separator(4))));
        assert!(matches!(diff.rows.last(), Some(DiffRow::Separator(3))));
        assert!(
            diff.rows
                .iter()
                .any(|r| matches!(r, DiffRow::Removed { old_line: 7, text } if text == "old line"))
        );
        assert!(
            diff.rows
                .iter()
                .any(|r| matches!(r, DiffRow::Added { new_line: 7, text } if text == "new line 1"))
        );
    }
}
