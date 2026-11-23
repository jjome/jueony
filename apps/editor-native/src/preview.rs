use std::ops::Range;
use std::path::{Path, PathBuf};

use jueony_editor_native::{
    BodyCaretRect, DocumentError, DocumentFormat, DocumentPage, DocumentVersion, DraftSnapshot, EditReceipt, FileError, Jueony,
    Paragraph, ReplaceText, SaveReceipt, TextPosition, TextRange, open,
};

use crate::clipboard::{ClipboardCommand, ClipboardError, TextClipboard, copy_selection, read_paragraph};
use crate::file_dialog::document_format;
use crate::page::Sheet;
use crate::selection::{BodySelection, Direction};
use crate::text_store::{ParagraphSnapshot, PendingEdit};

const FIRST_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };
const START: TextPosition = TextPosition { paragraph: FIRST_PARAGRAPH, byte: 0 };

pub struct Preview {
    editor: Jueony,
    version: DocumentVersion,
    saved_version: Option<DocumentVersion>,
    caret: TextPosition,
    selection: BodySelection,
    file: Option<PathBuf>,
    recovered_format: Option<DocumentFormat>,
    page: Option<DocumentPage>,
    notice: Option<&'static str>,
    pending_high_surrogate: Option<u16>,
}

#[derive(Clone, Copy)]
pub struct BodyDrag {
    version: DocumentVersion,
    anchor: TextPosition,
}

impl Preview {
    pub fn new() -> Result<Self, DocumentError> {
        let mut editor = open();
        let version = editor.create_document()?;
        let page = first_page(&editor, version)?;
        Ok(Self {
            editor,
            version,
            saved_version: Some(version),
            caret: START,
            selection: BodySelection::default(),
            file: None,
            recovered_format: None,
            page: Some(page),
            notice: None,
            pending_high_surrogate: None,
        })
    }

    pub fn page(&self) -> Option<&DocumentPage> {
        self.page.as_ref()
    }

    pub fn sheet(&self) -> Sheet {
        self.page.as_ref().map_or(Sheet::A4, |page| Sheet {
            width: page.size.width as f32,
            height: page.size.height as f32,
        })
    }

    pub fn notice(&self) -> Option<&'static str> {
        self.notice
    }

    pub fn paragraph_snapshot(&self) -> Result<ParagraphSnapshot<'_>, DocumentError> {
        let paragraph = self.caret.paragraph;
        let text = self.editor.paragraph(self.version, paragraph)?;
        self.selection.range(self.caret, text).map_err(|_| DocumentError::InvalidRange)?;
        Ok(ParagraphSnapshot {
            version: self.version,
            paragraph,
            text,
            caret: self.caret.byte,
            anchor: self.selection.anchor().map(|anchor| anchor.byte),
        })
    }

    pub fn move_horizontal(&mut self, direction: Direction, extend: bool) {
        self.cancel_pending_input();
        let moved = self.editor.paragraph(self.version, self.caret.paragraph)
            .and_then(|text| self.selection.horizontal(self.caret, text, direction, extend)
                .map_err(|_| DocumentError::InvalidRange));
        match moved {
            Ok(position) => {
                self.caret = position;
                self.notice = None;
            }
            Err(_) => self.notice = Some("선택 위치를 확인할 수 없습니다."),
        }
    }

    pub fn begin_body_drag(&mut self, x: f64, y: f64) -> Option<BodyDrag> {
        let caret = self.body_hit(x, y)?;
        self.set_pointer_selection(caret, caret)?;
        Some(BodyDrag { version: self.version, anchor: caret })
    }

    pub fn extend_body_drag(&mut self, drag: BodyDrag, x: f64, y: f64) -> bool {
        if drag.version != self.version {
            return false;
        }
        self.body_hit(x, y)
            .filter(|caret| caret.paragraph == drag.anchor.paragraph)
            .and_then(|caret| self.set_pointer_selection(caret, drag.anchor))
            .unwrap_or(false)
    }

    fn body_hit(&self, x: f64, y: f64) -> Option<TextPosition> {
        let page_index = self.page.as_ref()?.index;
        self.editor.hit_test_body(self.version, page_index, x, y).ok().flatten()
    }

    fn set_pointer_selection(&mut self, caret: TextPosition, anchor: TextPosition) -> Option<bool> {
        let text = self.editor.paragraph(self.version, caret.paragraph).ok()?;
        let selection = BodySelection::between(caret, anchor, text).ok()?;
        let changed = self.caret != caret || self.selection.anchor() != selection.anchor();
        self.caret = caret;
        self.selection = selection;
        self.notice = None;
        self.cancel_pending_input();
        Some(changed)
    }

    fn selected_bytes(&self) -> Result<Option<Range<usize>>, DocumentError> {
        let text = self.editor.paragraph(self.version, self.caret.paragraph)?;
        self.selection.range(self.caret, text).map(|range| range.map(|range| range.bytes))
            .map_err(|_| DocumentError::InvalidRange)
    }

    pub fn clipboard(&mut self, command: ClipboardCommand, clipboard: &mut impl TextClipboard) {
        let result = match command {
            ClipboardCommand::Copy | ClipboardCommand::Cut => self.copy_or_cut(clipboard, command == ClipboardCommand::Cut),
            ClipboardCommand::Paste => self.paste(clipboard),
        };
        if let Err(error) = result {
            self.notice = Some(match error {
                ClipboardError::Busy => "다른 프로그램에서 클립보드를 사용 중입니다.",
                ClipboardError::TransferFailed => "클립보드 내용을 전달하지 못했습니다.",
                ClipboardError::InvalidText => "클립보드 텍스트나 선택을 읽을 수 없습니다.",
                ClipboardError::UnsupportedMultiline => "한 문단의 일반 텍스트를 붙여넣을 수 있습니다.",
            });
        }
    }

    fn copy_or_cut(&mut self, clipboard: &mut impl TextClipboard, cut: bool) -> Result<(), ClipboardError> {
        let Some(range) = self.selected_bytes().map_err(|_| ClipboardError::InvalidText)? else { return Ok(()) };
        let text = self.editor.paragraph(self.version, self.caret.paragraph).map_err(|_| ClipboardError::InvalidText)?;
        let selected = text.get(range.clone()).ok_or(ClipboardError::InvalidText)?;
        if copy_selection(clipboard, selected)? && cut {
            self.cancel_pending_input();
            self.replace(range, "");
        }
        Ok(())
    }

    fn paste(&mut self, clipboard: &mut impl TextClipboard) -> Result<(), ClipboardError> {
        if let Some(text) = read_paragraph(clipboard)? {
            let range = self.selected_bytes().map_err(|_| ClipboardError::InvalidText)?
                .unwrap_or(self.caret.byte..self.caret.byte);
            self.cancel_pending_input();
            self.replace(range, &text);
        }
        Ok(())
    }

    pub fn body_caret_at(&self, byte: usize) -> Result<BodyCaretRect, DocumentError> {
        self.editor.caret_rect(self.version, TextPosition { byte, ..self.caret })
    }

    pub fn apply_tsf_edit(&mut self, edit: PendingEdit) {
        if edit.expected != self.version || edit.paragraph != self.caret.paragraph {
            self.notice_tsf_error();
            return;
        }
        let request = ReplaceText {
            version: edit.expected,
            range: TextRange { paragraph: edit.paragraph, bytes: edit.bytes },
            replacement: &edit.replacement,
        };
        let result = self.editor.replace_text(request).map(|version| EditReceipt {
            version,
            caret: TextPosition { paragraph: edit.paragraph, byte: edit.caret },
        });
        self.apply_edit(result);
    }

    pub fn notice_tsf_error(&mut self) {
        self.notice = Some("한글 조합 입력을 처리하지 못했습니다.");
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.saved_version != Some(self.version)
    }

    pub fn dirty_version(&self) -> Option<DocumentVersion> {
        self.has_unsaved_changes().then_some(self.version)
    }

    pub fn recovery_snapshot(&self, version: DocumentVersion) -> Result<DraftSnapshot, DocumentError> {
        DraftSnapshot::capture(&self.editor, version, self.preferred_format())
    }

    pub fn file_path(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub fn preferred_format(&self) -> DocumentFormat {
        self.file_path().and_then(document_format).or(self.recovered_format).unwrap_or(DocumentFormat::Hwpx)
    }

    /// The UI asks about unsaved changes before attempting to replace the current view.
    pub fn open_file(&mut self, path: PathBuf) -> Result<(), FileError> {
        let version = self.editor.open_file(path.clone())?;
        self.activate_document(version).map_err(FileError::Document)?;
        self.saved_version = Some(version);
        self.file = Some(path);
        self.recovered_format = None;
        self.notice = Some("문서를 열었습니다.");
        Ok(())
    }

    pub fn restore_untitled(&mut self, snapshot: &DraftSnapshot) -> Result<(), DocumentError> {
        let version = snapshot.restore(&mut self.editor)?;
        self.activate_document(version)?;
        self.saved_version = None;
        self.file = None;
        self.recovered_format = Some(snapshot.format());
        self.notice = Some("자동 복구 초안을 열었습니다. 저장할 때 새 이름을 선택하세요.");
        Ok(())
    }

    fn activate_document(&mut self, version: DocumentVersion) -> Result<(), DocumentError> {
        let next_page = first_page(&self.editor, version);
        let replace = next_page.and_then(|page| self.editor.close_document(self.version).map(|()| page));
        let page = match replace {
            Ok(page) => page,
            Err(error) => {
                // Release the new candidate and keep the previous view on failure.
                let _ = self.editor.close_document(version);
                return Err(error);
            }
        };
        self.version = version;
        self.caret = START;
        self.selection.clear();
        self.page = Some(page);
        self.cancel_pending_input();
        Ok(())
    }

    pub fn save_file(&mut self) -> Result<(), FileError> {
        let receipt = self.editor.save_document(self.version)?;
        self.mark_saved(receipt);
        Ok(())
    }

    pub fn save_new_file(&mut self, path: PathBuf) -> Result<(), FileError> {
        let receipt = self.editor.save_new_file(self.version, path)?;
        self.mark_saved(receipt);
        Ok(())
    }

    pub fn export_pdf(&mut self, path: PathBuf) -> Result<(), FileError> {
        let pages = self.page_count().map_err(FileError::Document)?;
        self.editor.export_new_pdf(self.version, 0..pages, path)?;
        self.notice = Some("PDF를 내보냈습니다.");
        Ok(())
    }

    pub fn page_count(&self) -> Result<u32, DocumentError> {
        self.editor.page_layout(self.version, 0..0).map(|layout| layout.total_pages)
    }

    pub fn print_pdf(&self, pages: Range<u32>) -> Result<Vec<u8>, DocumentError> {
        self.editor.pdf_bytes(self.version, pages)
    }

    pub fn show_notice(&mut self, message: &'static str) {
        self.notice = Some(message);
    }

    fn mark_saved(&mut self, receipt: SaveReceipt) {
        self.saved_version = Some(receipt.version);
        self.file = Some(receipt.path);
        self.recovered_format = None;
        self.notice = Some("문서를 저장했습니다.");
    }

    pub fn cancel_pending_input(&mut self) {
        self.pending_high_surrogate = None;
    }

    pub fn committed_unit(&mut self, unit: u16) -> bool {
        if unit == 8 {
            if self.pending_high_surrogate.take().is_some() {
                return false;
            }
            return self.backspace();
        }
        if unit == 13 {
            self.cancel_pending_input();
            let result = self.editor.split_paragraph(self.version, self.caret);
            self.apply_edit(result);
            return true;
        }
        let Some(character) = self.decode_unit(unit).filter(|character| !character.is_control()) else {
            return false;
        };
        match self.selected_bytes() {
            Ok(range) => self.replace(range.unwrap_or(self.caret.byte..self.caret.byte), character.encode_utf8(&mut [0; 4])),
            Err(_) => self.notice = Some("선택 위치를 확인할 수 없습니다."),
        }
        true
    }

    fn decode_unit(&mut self, unit: u16) -> Option<char> {
        if (0xd800..=0xdbff).contains(&unit) {
            self.pending_high_surrogate = Some(unit);
            return None;
        }
        let previous = self.pending_high_surrogate.take();
        if (0xdc00..=0xdfff).contains(&unit) {
            let first = previous?;
            char::decode_utf16([first, unit]).next()?.ok()
        } else {
            char::from_u32(u32::from(unit))
        }
    }

    fn backspace(&mut self) -> bool {
        match self.selected_bytes() {
            Ok(Some(range)) => { self.replace(range, ""); return true; }
            Err(_) => { self.notice = Some("선택 위치를 확인할 수 없습니다."); return true; }
            Ok(None) => {}
        }
        let TextPosition { paragraph, byte } = self.caret;
        if byte == 0 {
            let Some(index) = paragraph.index.checked_sub(1) else { return false };
            let first = Paragraph { index, ..paragraph };
            let result = self.editor.join_paragraphs(self.version, first);
            self.apply_edit(result);
        } else if let Some((last, _)) = self.editor.paragraph(self.version, paragraph)
            .ok().and_then(|text| text.get(..byte)).and_then(|text| text.char_indices().next_back())
        {
            self.replace(last..byte, "");
        } else {
            self.notice = Some("입력 위치를 읽을 수 없습니다.");
        }
        true
    }

    pub fn delete(&mut self) {
        self.cancel_pending_input();
        let range = self.selected_bytes().and_then(|selected| {
            if selected.is_some() {
                return Ok(selected);
            }
            let text = self.editor.paragraph(self.version, self.caret.paragraph)?;
            let tail = text.get(self.caret.byte..).ok_or(DocumentError::InvalidRange)?;
            Ok(tail.chars().next().map(|next| self.caret.byte..self.caret.byte + next.len_utf8()))
        });
        match range {
            Ok(Some(range)) => self.replace(range, ""),
            Ok(None) => {}
            Err(_) => self.notice = Some("선택 위치를 확인할 수 없습니다."),
        }
    }

    fn replace(&mut self, bytes: Range<usize>, replacement: &str) {
        let paragraph = self.caret.paragraph;
        let next_byte = bytes.start + replacement.len();
        let request = ReplaceText {
            version: self.version,
            range: TextRange { paragraph, bytes },
            replacement,
        };
        let result = self.editor.replace_text(request).map(|version| EditReceipt {
            version,
            caret: TextPosition { paragraph, byte: next_byte },
        });
        self.apply_edit(result);
    }

    pub fn restore_history(&mut self, redo: bool) {
        self.cancel_pending_input();
        let result = if redo { self.editor.redo(self.version) } else { self.editor.undo(self.version) };
        match result {
            Ok(version) => {
                let caret = self.editor.paragraph(version, self.caret.paragraph)
                    .ok()
                    .map_or(START, |text| TextPosition {
                        byte: (0..=self.caret.byte.min(text.len())).rev()
                            .find(|&position| text.is_char_boundary(position)).unwrap_or(0),
                        ..self.caret
                    });
                self.apply_edit(Ok(EditReceipt { version, caret }));
            }
            Err(DocumentError::HistoryUnavailable) => self.notice = Some("이동할 편집 이력이 없습니다."),
            Err(_) => self.notice = Some("편집 이력을 적용할 수 없습니다."),
        }
    }

    fn apply_edit(&mut self, result: Result<EditReceipt, DocumentError>) {
        match result {
            Ok(EditReceipt { version, caret }) => {
                self.version = version;
                self.caret = caret;
                self.selection.clear();
                self.page = first_page(&self.editor, version).ok();
                self.notice = self.page.is_none().then_some("쪽 표시를 갱신하지 못했습니다.");
            }
            Err(_) => self.notice = Some("입력 변경을 적용할 수 없습니다."),
        }
    }
}

fn first_page(editor: &Jueony, version: DocumentVersion) -> Result<DocumentPage, DocumentError> {
    let page = editor.page_layout(version, 0..1)?.pages.into_iter().next()
        .ok_or(DocumentError::EngineFailure)?;
    let width = page.size.width as f32;
    let height = page.size.height as f32;
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        Ok(page)
    } else {
        Err(DocumentError::EngineFailure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestClipboard {
        text: Option<String>,
        reject_writes: bool,
    }

    impl TextClipboard for TestClipboard {
        fn read(&mut self) -> Result<Option<String>, ClipboardError> {
            Ok(self.text.clone())
        }

        fn write(&mut self, text: &str) -> Result<(), ClipboardError> {
            if self.reject_writes {
                return Err(ClipboardError::Busy);
            }
            self.text = Some(text.to_owned());
            Ok(())
        }
    }

    #[test]
    fn clipboard_commands_keep_the_selection_on_failure_and_edit_once_on_success() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..7));
        let before = preview.version;

        let mut clipboard = TestClipboard { text: Some("이전".into()), reject_writes: true };
        preview.clipboard(ClipboardCommand::Cut, &mut clipboard);
        assert_eq!(preview.version, before);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..7));
        assert_eq!(clipboard.text.as_deref(), Some("이전"));

        clipboard.reject_writes = false;
        preview.clipboard(ClipboardCommand::Copy, &mut clipboard);
        assert_eq!(preview.version, before);
        assert_eq!(preview.selected_bytes().unwrap(), Some(3..7));
        assert_eq!(clipboard.text.as_deref(), Some("📝"));

        preview.clipboard(ClipboardCommand::Cut, &mut clipboard);
        assert_eq!(preview.version.revision, before.revision + 1);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한글");
        assert!(preview.selected_bytes().unwrap().is_none());
        preview.clipboard(ClipboardCommand::Paste, &mut clipboard);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝글");
        assert_eq!(preview.version.revision, before.revision + 2);

        clipboard.text = Some("한글\r\n둘째".into());
        let preserved = preview.version;
        preview.clipboard(ClipboardCommand::Paste, &mut clipboard);
        assert_eq!(preview.version, preserved);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한📝글");
    }

    #[test]
    fn mouse_drag_stays_in_its_paragraph_and_revision() {
        let mut preview = Preview::new().unwrap();
        for unit in "한\r둘".encode_utf16() {
            assert!(preview.committed_unit(unit));
        }
        let source = preview.editor.caret_rect(preview.version, START).unwrap();
        let other = preview.body_caret_at(0).unwrap();
        let hit_y = |rect: BodyCaretRect| rect.y + rect.height / 2.0;
        let drag = preview.begin_body_drag(source.x, hit_y(source)).unwrap();
        assert_eq!(preview.caret, START);
        assert!(!preview.extend_body_drag(drag, other.x, hit_y(other)));
        assert_eq!(preview.caret, START);
        assert!(preview.selection.anchor().is_none());

        assert!(preview.committed_unit('새' as u16));
        let current = preview.caret;
        assert!(!preview.extend_body_drag(drag, source.x, hit_y(source)));
        assert_eq!(preview.caret, current);
        assert!(preview.selection.anchor().is_none());

        let other = preview.editor.caret_rect(preview.version, TextPosition {
            paragraph: Paragraph { section: 0, index: 1 }, byte: 0,
        }).unwrap();
        assert!(preview.begin_body_drag(other.x, hit_y(other)).is_some());
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "둘");
    }

    #[test]
    fn clicking_a_drawn_table_cell_preserves_the_body_caret() {
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.insert_table(preview.version, START, 2, 2).unwrap();
        preview.page = Some(first_page(&preview.editor, preview.version).unwrap());
        let cell = preview.page().unwrap().table_cells[0].bounds;
        assert!(preview.begin_body_drag(cell.x + cell.width / 2.0, cell.y + cell.height / 2.0).is_none());
        assert_eq!(preview.caret, START);
        assert!(preview.selection.anchor().is_none());
    }

    #[test]
    fn typing_and_delete_replace_the_current_unicode_selection() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, true);
        preview.committed_unit('새' as u16);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한새글");
        preview.move_horizontal(Direction::Left, true);
        preview.delete();
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한글");
        assert!(preview.selected_bytes().unwrap().is_none());
    }

    #[test]
    fn commits_hangul_and_a_surrogate_pair_and_erases_a_complete_scalar() {
        let mut preview = Preview::new().unwrap();
        for unit in "한📝글".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한📝글");
        assert!(preview.notice().is_none());
        let visible: String = preview.page().unwrap().text.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(visible, "한📝글");
        assert!(preview.committed_unit(8));
        assert!(preview.committed_unit(8));
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한");
        assert!(!preview.committed_unit(0xd800));
        preview.cancel_pending_input();
        assert!(!preview.committed_unit(0xdc00));
        assert_eq!(preview.editor.paragraph(preview.version, FIRST_PARAGRAPH).unwrap(), "한");
    }

    #[test]
    fn enter_and_backspace_edit_the_active_paragraph_with_undo_and_redo() {
        let mut preview = Preview::new().unwrap();
        preview.committed_unit('앞' as u16);
        assert!(preview.committed_unit(13));
        let second = Paragraph { section: 0, index: 1 };
        assert_eq!(preview.caret, TextPosition { paragraph: second, byte: 0 });
        preview.committed_unit('뒤' as u16);
        assert_eq!(preview.editor.paragraph(preview.version, second).unwrap(), "뒤");

        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, second).unwrap(), "");
        assert!(preview.committed_unit(8));
        assert_eq!(preview.caret, TextPosition { paragraph: FIRST_PARAGRAPH, byte: "앞".len() });
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, second).unwrap(), "");
        preview.restore_history(true);
        assert_eq!(preview.editor.paragraph(preview.version, second), Err(DocumentError::InvalidRange));
    }

    #[test]
    fn a_failed_open_leaves_the_active_edit_and_binding() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("현재.hwp");
        let broken = directory.path().join("손상.hwpx");
        std::fs::write(&broken, b"invalid file").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(original.clone()).unwrap();
        preview.committed_unit('한' as u16);
        let version = preview.version;
        assert!(preview.open_file(broken).is_err());
        assert_eq!(preview.version, version);
        assert_eq!(preview.file_path(), Some(original.as_path()));
        assert_eq!(preview.editor.paragraph(version, FIRST_PARAGRAPH).unwrap(), "한");
        assert!(preview.has_unsaved_changes());
    }

    #[test]
    fn failed_save_as_preserves_the_dirty_file_binding_and_existing_target() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("현재.hwpx");
        let occupied = directory.path().join("기존.hwp");
        std::fs::write(&occupied, b"unexpected target").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(original.clone()).unwrap();
        preview.committed_unit('한' as u16);
        assert_eq!(preview.save_new_file(occupied.clone()), Err(FileError::TargetExists));
        assert_eq!(preview.file_path(), Some(original.as_path()));
        assert!(preview.has_unsaved_changes());
        assert_eq!(std::fs::read(occupied).unwrap(), b"unexpected target");
        preview.save_file().unwrap();
        assert!(!preview.has_unsaved_changes());
        let mut reopened = Preview::new().unwrap();
        reopened.open_file(original).unwrap();
        assert_eq!(reopened.editor.paragraph(reopened.version, FIRST_PARAGRAPH).unwrap(), "한");
    }

    #[test]
    fn pdf_export_keeps_the_current_document_dirty_and_at_its_saved_path() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("원본.hwp");
        let target = directory.path().join("문서.pdf");
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(source.clone()).unwrap();
        let original = std::fs::read(&source).unwrap();
        preview.committed_unit('한' as u16);

        preview.export_pdf(target.clone()).unwrap();
        assert!(std::fs::read(target).unwrap().starts_with(b"%PDF-"));
        assert_eq!(preview.file_path(), Some(source.as_path()));
        assert!(preview.has_unsaved_changes());
        assert_eq!(std::fs::read(source).unwrap(), original);
    }

    #[test]
    fn restored_view_is_dirty_untitled_and_keeps_the_snapshot_format() {
        let scratch = tempfile::tempdir().unwrap();
        let original = scratch.path().join("source.hwp");
        let mut authored = Preview::new().unwrap();
        authored.committed_unit('한' as u16);
        authored.save_new_file(original.clone()).unwrap();
        let original_bytes = std::fs::read(&original).unwrap();
        let snapshot = DraftSnapshot::capture(&authored.editor, authored.version, DocumentFormat::Hwp).unwrap();

        let mut preview = Preview::new().unwrap();
        preview.restore_untitled(&snapshot).unwrap();
        assert!(preview.has_unsaved_changes());
        assert!(preview.file_path().is_none());
        assert_eq!(preview.preferred_format(), DocumentFormat::Hwp);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "한");
        assert_eq!(preview.save_file(), Err(FileError::NoFileBinding));

        let copied = scratch.path().join("recovered.hwp");
        preview.save_new_file(copied.clone()).unwrap();
        assert_eq!(preview.file_path(), Some(copied.as_path()));
        assert!(!preview.has_unsaved_changes());
        assert_eq!(std::fs::read(&original).unwrap(), original_bytes);
    }
}
