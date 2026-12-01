//! N031 (5차) — agent runs over a table cell or a header/footer instead of body paragraphs.
//!
//! The run is the regular `AgentLoop` in story coordinates (`AgentLoop::with_story`): its one
//! range is `Paragraph { section: 0, index: 0 }` of the story, every payload names the story, and
//! reads go through `agent_story::StoryReadFacade` over the text the user approved. Only the
//! approved range is ever readable.
//!
//! The proposal goes through that story's own existing review, shown in the same structure-aware
//! approval window ("AI 본문 변경 확인") as body edits:
//!
//! * a direct, unmerged table cell → `SimpleCellTextTarget` → `prepare_simple_cell_text` →
//!   `PendingDocumentEdit::SimpleCellText` (same-format copy check, one Undo);
//! * a direct, all-pages, single-line header or footer → `HeaderFooterSelection` →
//!   `prepare_header_footer_text` → `PendingDocumentEdit::HeaderFooterText` (the engine's atomic,
//!   self-checking single-line replacement, one Undo).
//!
//! Each of these reviews holds exactly one target and depends on the live cell selection or body
//! caret, so a story run has one range and cannot be mixed with body ranges in one batch.

use jueony_editor_native::{
    CellParagraph, DocumentVersion, HeaderFooterAddress, HeaderFooterKind, Jueony, Paragraph, TextRange,
    agent_context::{StoryKind, StoryLabel},
    agent_ports::{AppliedEdit, EditResolution, ProposedEdit, TextStamp},
    agent_story::ApprovedStoryContext,
    document_context::ContextError,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_OKCANCEL, MessageBoxW};
use windows::core::{PCWSTR, w};

use super::{RunContext, WindowState};
use crate::agent_review::SimpleCellTextTarget;
use crate::document_tabs::DocumentTabId;
use crate::preview::{HeaderFooterSelection, Preview};

/// A story run's one range lies in the story's first paragraph.
const STORY_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

/// The story half of an open run.
pub(super) struct StoryRun {
    pub(super) context: ApprovedStoryContext,
    /// The captured review target, taken once by the run's single proposal.
    target: Option<StoryTarget>,
    read_back: ReadBack,
}

enum StoryTarget {
    Cell(SimpleCellTextTarget),
    HeaderFooter(HeaderFooterSelection),
}

/// Where the applied text is read back from after the commit.
#[derive(Clone, Copy)]
enum ReadBack {
    Cell(CellParagraph),
    HeaderFooter(HeaderFooterAddress),
}

/// A story captured for a run, before its read approval and transmission consent.
pub(super) struct PreparedStory {
    pub(super) label: StoryLabel,
    pub(super) version: DocumentVersion,
    /// The story paragraph's text at `version`.
    pub(super) text: String,
    /// The approved range in story coordinates.
    pub(super) range: TextRange,
    target: StoryTarget,
    read_back: ReadBack,
}

impl PreparedStory {
    /// The exact text the run may read and replace.
    pub(super) fn selected(&self) -> &str {
        self.text.get(self.range.bytes.clone()).unwrap_or_default()
    }

    /// Binds the approval to the live editor. Call only after the read approval and consent.
    pub(super) fn into_run(self, editor: &Jueony) -> Result<StoryRun, ContextError> {
        let context = ApprovedStoryContext::from_user_approval(
            editor, self.version, self.label, vec![self.text], vec![self.range],
        )?;
        Ok(StoryRun { context, target: Some(self.target), read_back: self.read_back })
    }
}

pub(super) fn kind_name(kind: StoryKind) -> &'static str {
    match kind {
        StoryKind::TableCell => "표 셀",
        StoryKind::Header => "머리말",
        StoryKind::Footer => "꼬리말",
    }
}

impl WindowState {
    /// The story a run starts from: the focused direct cell, or — with a collapsed body caret —
    /// the page's direct header or footer. `None` leaves the run to the body selection.
    pub(super) fn capture_agent_story(&self, hwnd: HWND, tab: u64) -> Option<Result<PreparedStory, String>> {
        let (cell, caret_only) = {
            let preview = self.preview.borrow();
            (preview.agent_cell_focus(), preview.agent_body_caret_only())
        };
        if cell {
            if !self.active_document_allows_cell_edit() {
                return Some(Err("현재 문서 탭은 표 셀 편집이 보호되어 있습니다.".into()));
            }
            let captured = self.preview.borrow().capture_agent_cell_story(tab);
            return Some(captured
                .map_err(|error| format!("{error} 병합되지 않은 일반 표 셀의 한 문단 안에서 글자를 선택하세요."))
                .and_then(|capture| {
                    let cell = capture.cell;
                    let location = format!("{}쪽 · 구역 {} · 문단 {}의 표 · {}행 {}열 · 셀 {}번째 문단",
                        capture.page + 1, cell.table.anchor.section + 1, cell.table.anchor.index + 1,
                        u32::from(cell.row) + 1, u32::from(cell.column) + 1, cell.paragraph + 1);
                    let label = StoryLabel::new(StoryKind::TableCell, &location)
                        .map_err(|_| "표 셀 위치를 표시할 수 없습니다.".to_owned())?;
                    Ok(PreparedStory {
                        label, version: capture.version,
                        range: TextRange { paragraph: STORY_PARAGRAPH, bytes: capture.bytes },
                        text: capture.paragraph, target: StoryTarget::Cell(capture.target), read_back: ReadBack::Cell(cell),
                    })
                }));
        }
        if !caret_only {
            return None;
        }
        let (header, footer) = {
            let preview = self.preview.borrow();
            (preview.capture_agent_header_footer_story(HeaderFooterKind::Header),
                preview.capture_agent_header_footer_story(HeaderFooterKind::Footer))
        };
        if header.is_err() && footer.is_err() {
            // No supported header or footer: the body path reports the missing selection.
            return None;
        }
        let chosen = match self.select_header_footer_review(hwnd, header, footer, w!("AI 실행 대상"), "") {
            Ok(Some(chosen)) => chosen,
            Ok(None) => return Some(Err("AI 실행을 취소했습니다.".into())),
            Err(message) => return Some(Err(message)),
        };
        let kind = match chosen.kind {
            HeaderFooterKind::Header => StoryKind::Header,
            HeaderFooterKind::Footer => StoryKind::Footer,
        };
        let location = format!("{}쪽 · 구역 {} · 전체 쪽 {}",
            chosen.page + 1, chosen.address.anchor.section + 1, kind_name(kind));
        let Ok(label) = StoryLabel::new(kind, &location) else {
            return Some(Err("머리말·꼬리말 위치를 표시할 수 없습니다.".into()));
        };
        // The review replaces the whole single-line story, so the run's range is all of it.
        let bytes = 0..chosen.text.len();
        Some(Ok(PreparedStory {
            label, version: chosen.version, range: TextRange { paragraph: STORY_PARAGRAPH, bytes },
            text: chosen.text, target: StoryTarget::HeaderFooter(chosen.selection), read_back: ReadBack::HeaderFooter(chosen.address),
        }))
    }

    /// The local read approval of a story run: the story's address and the exact text the run may
    /// read and replace. The story must still be the captured one afterwards.
    pub(super) fn approve_agent_story_read(&self, hwnd: HWND, prepared: &PreparedStory, tab: u64) -> bool {
        let selected = prepared.selected();
        if selected.is_empty() || selected.contains('\0') {
            return false;
        }
        let question = format!(
            "AI 실행이 다음 {} 글자를 읽고 고칠 수 있도록 승인할까요?\r\n\r\n[{} · {}자]\r\n{selected}",
            kind_name(prepared.label.kind()), prepared.label.location(), selected.chars().count(),
        );
        let wide: Vec<u16> = question.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("문서 읽기 승인"), MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        answer == IDOK && self.document_read_input_ready() && self.agent_story_is_current(prepared, tab)
    }

    /// Whether the captured story is still the live one: same revision, and the same cell
    /// selection or the same header/footer, body caret and text.
    pub(super) fn agent_story_is_current(&self, prepared: &PreparedStory, tab: u64) -> bool {
        let preview = self.preview.borrow();
        preview.is_current_version(prepared.version) && match &prepared.target {
            StoryTarget::Cell(target) => preview.check_simple_cell_text(tab, target).is_ok(),
            StoryTarget::HeaderFooter(selection) => preview.agent_header_footer_is_current(selection),
        }
    }

    /// Routes a story run's one proposal through that story's own review, shown in the same
    /// structure-aware approval window as body edits.
    pub(super) fn review_story_agent_edit(&self, hwnd: HWND, edits: Vec<ProposedEdit>) {
        let taken = {
            let mut slot = self.agent_loop.borrow_mut();
            slot.active.as_mut().and_then(|active| {
                let tab = active.tab;
                let RunContext::Story(story) = &mut active.context else { return None };
                let text = story.context.paragraph(STORY_PARAGRAPH).ok()?.to_owned();
                Some((tab, story.target.take()?, text))
            })
        };
        let reject = |message: &str| self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some(message.to_owned()));
        let ([edit], Some((tab, target, text))) = (edits.as_slice(), taken) else {
            return reject("AI 제안이 승인한 표 셀·머리말 범위와 맞지 않습니다.");
        };
        let Some(before) = text.get(edit.range.bytes.clone()).map(str::to_owned) else {
            return reject("AI 제안이 승인한 표 셀·머리말 범위와 맞지 않습니다.");
        };
        let staged = match target {
            StoryTarget::Cell(mut target) => {
                // The same workspace guard the regular cell text command binds before sending.
                let Some(workspace) = self.month_fill_workspace() else {
                    return reject("한글 입력이나 문서 탭 보호 상태 때문에 표 셀 변경을 검토할 수 없습니다.");
                };
                target.bind_workspace(workspace);
                self.model_session.prepare_simple_cell_text(&self.preview.borrow(), tab, target, edit.replacement.clone())
            }
            StoryTarget::HeaderFooter(selection) => {
                let Some(tab_id) = DocumentTabId::new(tab) else { return reject("현재 문서 탭이 없습니다.") };
                let preview = self.preview.borrow();
                preview.prepare_header_footer_text_review(tab_id, selection, edit.replacement.clone())
                    .map_err(|_| "확인한 머리말·꼬리말이 바뀌었거나 이 문구로 바꿀 수 없습니다.".to_owned())
                    .and_then(|review| self.model_session.prepare_header_footer_text(&preview, Some(tab_id), review))
            }
        };
        self.confirm_agent_loop_review(hwnd, staged, vec![(edit.range.clone(), before, edit.replacement.clone())]);
    }
}

impl StoryRun {
    /// The applied text of the run's range, read from the live story after the commit.
    pub(super) fn read_back(&self, preview: &Preview, range: &TextRange, approved_bytes: usize) -> Option<TextStamp> {
        read_back_stamp(self.read_back, preview, range, approved_bytes)
    }

    /// The run's commit for "최근 AI 실행 기록…": the story, where to read it again and the receipts.
    pub(super) fn receipt(&self, edits: Vec<AppliedEdit>) -> StoryReceipt {
        StoryReceipt { label: self.context.story().clone(), read_back: self.read_back, edits }
    }
}

fn read_back_stamp(read_back: ReadBack, preview: &Preview, range: &TextRange, approved_bytes: usize) -> Option<TextStamp> {
    let live = match read_back {
        ReadBack::Cell(cell) => preview.agent_cell_text(cell)?,
        ReadBack::HeaderFooter(address) => preview.agent_header_footer_text(address)?,
    };
    let end = range.bytes.start.checked_add(approved_bytes)?;
    live.get(range.bytes.start..end).map(TextStamp::of)
}

/// The latest story run's commit. Like the body receipt it needs no file: it re-reads the live
/// cell or header/footer of the applied revision when shown.
pub(super) struct StoryReceipt {
    label: StoryLabel,
    read_back: ReadBack,
    edits: Vec<AppliedEdit>,
}

impl StoryReceipt {
    pub(super) fn describe(&self, preview: &Preview, same_tab: bool) -> String {
        let mut lines = vec!["최근 적용 결과".to_owned()];
        for edit in &self.edits {
            let current = same_tab && preview.is_current_version(edit.applied);
            let matches = current
                && read_back_stamp(self.read_back, preview, &edit.range, edit.approved.bytes) == Some(edit.approved);
            let status = if matches {
                "현재 문서에서 승인한 문구 그대로 확인됨"
            } else if current {
                "현재 문서에서 승인한 문구를 확인하지 못함"
            } else {
                "그 뒤 문서가 바뀌었거나 다른 탭이어서 확인하지 않음"
            };
            lines.push(format!(
                "{} · {} · 원본 UTF-8 {}..{} · {}자 → {}자 · 리비전 {} → {} · {status}",
                kind_name(self.label.kind()), self.label.location(), edit.range.bytes.start, edit.range.bytes.end,
                edit.before.characters, edit.approved.characters, edit.original.revision, edit.applied.revision,
            ));
        }
        lines.join("\r\n")
    }
}
