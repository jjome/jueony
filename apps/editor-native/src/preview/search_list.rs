//! Every body match of a query, for the 탐색 pane's result list.

use super::*;

/// One match: its range, one-based page and the surrounding text.
#[derive(Clone, Debug)]
pub(crate) struct SearchHit {
    pub(crate) range: TextRange,
    pub(crate) page: u32,
    pub(crate) context: String,
}

thread_local! {
    /// The document and (x, bottom) in 1/7200 inch of the last shape inserted, so the next one
    /// can go below it when the caret cannot be measured.
    static LAST_SHAPE: std::cell::Cell<Option<(jueony_editor_native::DocumentId, (u32, u32))>> = const { std::cell::Cell::new(None) };
}

/// Where 클릭 on a 하이퍼링크로 연결 상호 참조 leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReferenceLead {
    /// Its target in this document.
    Here(jueony_editor_native::StoryPosition),
    /// Its target is gone.
    Gone,
    /// A target in the document at `path`, where it stands there (None when the file or the
    /// target is not there).
    OtherDocument { path: PathBuf, at: Option<jueony_editor_native::StoryPosition>, open: u8 },
}

/// 문단 띠's height in HWPUNIT (1.06 mm), as Hangul 2024 makes it.
const PARAGRAPH_BAND_HEIGHT: u32 = 300;

impl Preview {
    /// All body matches, or None when the body cannot be searched. The flag says the engine
    /// stopped at its result limit.
    pub(crate) fn body_search_hits(&self, query: &str) -> Option<(Vec<SearchHit>, bool)> {
        let found = self.editor.find_body_text(self.version, query).ok()?;
        let hits = found.ranges.iter().map(|range| {
            let start = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
            let page = self.editor.caret_rect(self.version, start).map_or(0, |rect| rect.page_index) + 1;
            let text = self.editor.paragraph(self.version, range.paragraph).unwrap_or("");
            SearchHit { range: range.clone(), page, context: context(text, range.bytes.clone()) }
        }).collect();
        Some((hits, found.has_more))
    }

    /// Selects a listed match, as 다음 찾기 would, and returns its bounds for scrolling.
    pub(crate) fn select_search_hit(&mut self, hit: &SearchHit) -> Option<[BodyCaretRect; 2]> {
        let bounds = self.select_search_range(&hit.range, true).ok()?;
        self.show_notice(format!("{}쪽의 검색 결과로 이동했습니다.", hit.page));
        Some(bounds)
    }
}

impl Preview {
    /// The pages the caret's section covers, for 인쇄's 현재 구역.
    /// 문서 연결: the next document's path as the file names it; None without a link.
    pub(crate) fn linked_document(&self) -> Option<String> {
        self.editor.linked_document(self.version).ok().flatten()
    }

    /// 문서 연결: links to `path` (None removes it) as one undo step.
    pub(crate) fn set_linked_document(&mut self, path: Option<&str>) -> Result<(), DocumentError> {
        let version = self.editor.set_linked_document(self.version, path)?;
        if version != self.version {
            let caret = self.caret;
            self.apply_edit(Ok(EditReceipt { version, caret }));
        }
        Ok(())
    }

    /// 호환 문서: the program the document keeps compatible with.
    pub(crate) fn compatible_program(&self) -> Result<jueony_editor_native::CompatibleProgram, DocumentError> {
        self.editor.compatible_program(self.version)
    }

    /// 호환 문서: chooses `program` as one undo step; true when it changed.
    pub(crate) fn set_compatible_program(&mut self, program: jueony_editor_native::CompatibleProgram) -> Result<bool, DocumentError> {
        let version = self.editor.set_compatible_program(self.version, program)?;
        if version == self.version {
            return Ok(false);
        }
        let caret = self.caret;
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(true)
    }

    /// 인쇄's 연결된 문서 포함: the documents after this one, following each one's 문서 연결, as
    /// existing files (a relative link is read beside the document that names it). Stops at a
    /// missing or unreadable file, a repeat, or 32 documents.
    pub(crate) fn linked_chain(&self) -> Vec<PathBuf> {
        let mut chain: Vec<PathBuf> = Vec::new();
        let mut seen: Vec<PathBuf> = self.file_path().map(Path::to_path_buf).into_iter().collect();
        let mut base = self.file_path().and_then(Path::parent).map(Path::to_path_buf);
        let mut next = self.linked_document();
        while let Some(link) = next.take() {
            let path = PathBuf::from(&link);
            let path = if path.is_relative() { base.as_ref().map_or(path.clone(), |base| base.join(&path)) } else { path };
            if chain.len() >= 32 || seen.contains(&path) || !path.is_file() {
                break;
            }
            let mut editor = jueony_editor_native::open();
            let Ok(version) = editor.open_file(path.clone()) else { break };
            next = editor.linked_document(version).ok().flatten();
            base = path.parent().map(Path::to_path_buf);
            seen.push(path.clone());
            chain.push(path);
        }
        chain
    }

    /// 인쇄's 선택한 쪽만: the pages the block runs over, first to last; None without a block.
    pub(crate) fn selected_pages(&self) -> Option<std::ops::Range<u32>> {
        let anchor = self.selection.anchor().filter(|anchor| *anchor != self.caret)?;
        let page = |at| self.editor.caret_rect(self.version, at).ok().map(|rect| rect.page_index);
        let (first, last) = (page(anchor)?, page(self.caret)?);
        Some(first.min(last)..first.max(last) + 1)
    }

    pub(crate) fn current_section_pages(&self) -> Option<std::ops::Range<u32>> {
        let section = self.active_section();
        let first_page = |section: usize| {
            let start = TextPosition { paragraph: Paragraph { section, index: 0 }, byte: 0 };
            self.editor.caret_rect(self.version, start).ok().map(|rect| rect.page_index)
        };
        let first = first_page(section)?;
        let count = self.page_count().ok()?;
        let end = first_page(section + 1).unwrap_or(count).clamp(first + 1, count.max(first + 1));
        Some(first..end)
    }

    /// 누름틀 넣기: an empty input field at the body caret, shown with `guide` until filled.
    pub(crate) fn insert_input_field(&mut self, guide: &str) -> Result<(), DocumentError> {
        let object = |_: &Self| jueony_editor_native::text_format::StoryObject::InputField { guide: guide.to_owned() };
        if let Some(done) = self.put_in_cell(object) {
            return done;
        }
        let (version, at) = self.body_insertion()?;
        let updated = self.editor.insert_input_field(version, at, guide)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
        Ok(())
    }

    /// What 한자 입력 converts: a selected single Hangul syllable, or the syllable just before the
    /// caret, with its range.
    pub(crate) fn hanja_target(&self) -> Option<(TextRange, char)> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return None;
        }
        let paragraph = self.caret.paragraph;
        let text = self.editor.paragraph(self.version, paragraph).ok()?;
        let bytes = match self.selected_bytes().ok()?.filter(|bytes| !bytes.is_empty()) {
            Some(bytes) => bytes,
            None => {
                let (start, _) = text.get(..self.caret.byte)?.char_indices().last()?;
                start..self.caret.byte
            }
        };
        let mut chars = text.get(bytes.clone())?.chars();
        let syllable = chars.next().filter(|ch| crate::hanja::is_syllable(*ch) && chars.next().is_none())?;
        Some((TextRange { paragraph, bytes }, syllable))
    }

    /// A registered 한자 단어 ending at the caret (or the selected one): its range, the Hangul word
    /// and the Hanja words it was registered as.
    pub(crate) fn hanja_word_target(&self, words: &crate::hanja_words::HanjaWords) -> Option<(TextRange, String, Vec<String>)> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return None;
        }
        let paragraph = self.caret.paragraph;
        let text = self.editor.paragraph(self.version, paragraph).ok()?;
        let end = match self.selected_bytes().ok()?.filter(|bytes| !bytes.is_empty()) {
            Some(bytes) => bytes.end,
            None => self.caret.byte,
        };
        let (length, hangul, written) = words.word_ending(text.get(..end)?)?;
        let start = end - length;
        if self.selected_bytes().ok()?.filter(|bytes| !bytes.is_empty()).is_some_and(|bytes| bytes.start != start) {
            return None;
        }
        Some((TextRange { paragraph, bytes: start..end }, hangul, written))
    }

    /// A Hanja dictionary word ending at the caret (two syllables or more, no block): its range, the
    /// Hangul word and the Hanja words the dictionary lists for it.
    pub(crate) fn hanja_dictionary_target(&self) -> Option<(TextRange, String, Vec<String>)> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some()
            || self.selected_bytes().ok()?.is_some_and(|bytes| !bytes.is_empty())
        {
            return None;
        }
        let paragraph = self.caret.paragraph;
        let text = self.editor.paragraph(self.version, paragraph).ok()?;
        let end = self.caret.byte;
        let (length, hangul, written) = crate::hanja_dictionary::word_ending(text.get(..end)?)?;
        let written = written.iter().map(|word| (*word).to_owned()).collect();
        Some((TextRange { paragraph, bytes: end - length..end }, hangul.to_owned(), written))
    }

    /// The Hangul word 한자 단어 등록 starts with: the selection when it is all Hangul syllables,
    /// or the syllables just before the caret.
    pub(crate) fn hangul_word_before_caret(&self) -> Option<String> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return None;
        }
        let text = self.editor.paragraph(self.version, self.caret.paragraph).ok()?;
        if let Some(bytes) = self.selected_bytes().ok()?.filter(|bytes| !bytes.is_empty()) {
            let selected = text.get(bytes)?;
            return selected.chars().all(crate::hanja::is_syllable).then(|| selected.to_owned());
        }
        let before = text.get(..self.caret.byte)?;
        let word: String = before.chars().rev().take_while(|ch| crate::hanja::is_syllable(*ch)).collect::<Vec<_>>().into_iter().rev().collect();
        (!word.is_empty()).then_some(word)
    }

    /// 상호 참조 targets by kind (Hangul's order: 표, 그림, 수식, 각주, 미주, 개요, 책갈피), each
    /// with the page it is on and whether it stands above the caret.
    pub(crate) fn reference_targets(&self) -> Vec<Vec<crate::cross_reference_dialog::Target>> {
        use crate::cross_reference_dialog::Target;
        // In a table cell or a 글상자 the caret stands where its table or box does: what is in
        // a paragraph before that one is above it.
        let caret = match (self.cell_focus, self.visible_selected_text_box()) {
            (Some(cell), _) => (cell.caret.paragraph.table.anchor.section, cell.caret.paragraph.table.anchor.index, 0),
            (None, Some(owner)) => (owner.anchor.section, owner.anchor.index, 0),
            (None, None) => (self.caret.paragraph.section, self.caret.paragraph.index, self.caret.byte),
        };
        let mut all = vec![Vec::new(); crate::cross_reference_dialog::KINDS.len()];
        for item in self.editor.cross_reference_targets(self.version).unwrap_or_default() {
            let at = item.at;
            let Some(list) = all.get_mut(usize::from(item.kind)) else { continue };
            list.push(Target {
                page: item.page,
                above: (at.paragraph.section, at.paragraph.index, at.byte) < caret,
                target: item.target, label: item.label, number: item.number, text: item.text, block: item.block,
            });
        }
        all
    }

    /// Tells the document the folder of its file, which a 상호 참조 path starting with `.`
    /// (`.\sub\other.hwpx`) is read from, as Hangul 2024 read it (12-18). A document without a
    /// file has none, and such a reference shows `?`.
    pub(crate) fn sync_reference_folder(&self) {
        let _ = self.editor.set_reference_folder(self.version, self.file_path().and_then(Path::parent));
    }

    /// Makes every 상호 참조 show what its target is now, as Hangul 2024 does when it saves or
    /// prints (12-16), as one undo step; the caret stays with its text, in the body or in a
    /// table cell. False when none changed, or while a selection or another story holds the
    /// caret (they wait for the next time).
    pub(crate) fn refresh_cross_references(&mut self) -> bool {
        self.sync_reference_folder();
        if let Some(cell) = self.cell_focus.filter(|focus| focus.anchor.is_none()) {
            if self.active_cell_view().is_some() || self.merged_cell.is_some() {
                return false;
            }
            let before = self.editor.cell_paragraph(self.version, cell.caret.paragraph).map(str::to_owned).unwrap_or_default();
            let Ok((version, _)) = self.editor.refresh_cross_references(self.version) else { return false };
            if version == self.version {
                return false;
            }
            let after = self.editor.cell_paragraph(version, cell.caret.paragraph).map(str::to_owned).unwrap_or_default();
            self.cancel_pending_input();
            self.publish_cell_caret(version, CellTextPosition { byte: byte_kept(&before, &after, cell.caret.byte), ..cell.caret });
            return true;
        }
        if self.cell_focus.is_some() || self.active_cell_view().is_some() || !self.can_insert_document() {
            return false;
        }
        let Ok((version, changes)) = self.editor.refresh_cross_references(self.version) else { return false };
        if version == self.version {
            return false;
        }
        let caret = TextPosition { byte: caret_after_changes(self.caret, &changes), ..self.caret };
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret }));
        true
    }

    /// 상호 참조's 넣기 at the caret, which then follows the reference's text.
    pub(crate) fn insert_cross_reference(&mut self, reference: &crate::cross_reference_dialog::Reference) -> Result<(), DocumentError> {
        use jueony_editor_native::StoryParagraph;
        let crate::cross_reference_dialog::Reference { kind, content, ref target, ref shown, link, open } = *reference;
        self.sync_reference_folder();
        // In a table cell it goes in at the cell's caret, with nothing selected.
        if let Some(cell) = self.cell_focus {
            if self.active_cell_view().is_some() || self.merged_cell.is_some() || !self.active_selection().is_ok_and(|range| range.is_none()) {
                return Err(DocumentError::Unsupported);
            }
            let at = CellTextPosition { byte: self.active_byte(), ..cell.caret };
            let (version, byte) = self.editor.insert_story_cross_reference(
                self.version, StoryParagraph::Cell(at.paragraph), at.byte, kind, content, target, shown, link, open,
            )?;
            self.cancel_pending_input();
            self.publish_cell_caret(version, CellTextPosition { byte, ..at });
            return Ok(());
        }
        // In the selected 글상자 it goes in at the caret the last edit there left, or else at the
        // end of its last paragraph, as 글자 겹치기 does.
        if let Some(owner) = self.visible_selected_text_box() {
            let capture = self.selected_text_box_for_edit()?;
            let at = self.draft_text_box_range(&capture).filter(|(anchor, focus)| anchor == focus && capture.paragraph == 0)
                .map_or(capture.original.len(), |(_, focus)| focus);
            let story = StoryParagraph::TextBox { owner, paragraph: capture.paragraph };
            let (version, byte) = self.editor.insert_story_cross_reference(capture.version, story, at, kind, content, target, shown, link, open)?;
            self.cancel_pending_input();
            self.refresh_story_page(version);
            self.text_box_focus = self.page().filter(|page| page.text_boxes.iter().any(|item| item.owner == owner))
                .map(|page| (version, page.index, owner));
            if capture.paragraph == 0 {
                self.remember_draft_text_box(owner, (byte, byte));
            }
            return Ok(());
        }
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        let receipt = self.editor.insert_cross_reference(
            self.version, self.caret, reference.kind, reference.content, &reference.target, &reference.shown, reference.link, reference.open,
        )?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// 제목 차례 entries: each outline paragraph above `levels` (level, text, one-based page).
    pub(crate) fn contents_entries(&self, levels: Option<u8>, codes: bool) -> Vec<(u8, String, u32)> {
        let mut entries = Vec::new();
        let marks = self.editor.contents_marks(self.version).unwrap_or_default();
        let marked = |paragraph: Paragraph, hidden: bool| {
            marks.iter().any(|(at, title, hide)| *at == paragraph && if hidden { *hide } else { *title })
        };
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                let text = text.trim();
                // 차례 숨기기 wins over a 제목 차례 표시 or outline level on the same paragraph.
                if text.is_empty() || marked(paragraph, true) {
                    continue;
                }
                let outline = self.editor.paragraph_outline(self.version, paragraph).ok().and_then(|outline| outline.level)
                    .filter(|level| levels.is_some_and(|levels| *level < levels));
                let level = match outline {
                    Some(level) => level,
                    None if codes && marked(paragraph, false) => 0,
                    None => continue,
                };
                let page = self.editor.caret_rect(self.version, TextPosition { paragraph, byte: 0 }).map_or(1, |rect| rect.page_index + 1);
                entries.push((level, text.to_owned(), page));
            }
        }
        entries
    }

    /// 표 차례 (0), 그림 차례 (1) or 수식 차례 (2): each object's caption, or its kind and number
    /// where it has none, with its one-based page.
    pub(crate) fn object_contents_entries(&self, kind: usize) -> Vec<(u8, String, u32)> {
        use jueony_editor_native::{BodyObjectAddress, BodyObjectStory};
        let mut found: Vec<(BodyObjectAddress, u32)> = Vec::new();
        if kind == 0 {
            for section in 0.. {
                if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                    break;
                }
                for index in 0.. {
                    let paragraph = Paragraph { section, index };
                    if self.editor.paragraph(self.version, paragraph).is_err() {
                        break;
                    }
                    let page = self.editor.caret_rect(self.version, TextPosition { paragraph, byte: 0 }).map_or(1, |rect| rect.page_index + 1);
                    for table in self.editor.tables(self.version, paragraph).unwrap_or_default() {
                        found.push((BodyObjectAddress { anchor: table.anchor, control: table.control }, page));
                    }
                }
            }
        } else if let Ok(layout) = self.page_count().and_then(|count| self.editor.page_layout(self.version, 0..count)) {
            for page in &layout.pages {
                let owners: Vec<BodyObjectAddress> = if kind == 1 {
                    page.pictures.iter().filter_map(|picture| picture.owner).collect()
                } else {
                    page.equations.iter().map(|equation| equation.owner).collect()
                };
                for owner in owners {
                    if !found.iter().any(|(seen, _)| *seen == owner) {
                        found.push((owner, page.index + 1));
                    }
                }
            }
        }
        let name = ["표", "그림", "수식"][kind.min(2)];
        found.into_iter().enumerate().map(|(index, (owner, page))| {
            let caption = self.editor.body_object_text(self.version, owner, BodyObjectStory::Caption, 0).ok()
                .map(str::trim).filter(|caption| !caption.is_empty()).map(str::to_owned);
            (0, caption.unwrap_or_else(|| format!("{name} {}", index + 1)), page)
        }).collect()
    }

    /// The body bookmarks in document order: name and place (구역 and 문단, counted from one).
    pub(crate) fn body_bookmark_places(&self) -> Vec<(String, String)> {
        let mut marks = self.editor.body_bookmarks(self.version).unwrap_or_default();
        marks.sort_by_key(|mark| (mark.position.paragraph.section, mark.position.paragraph.index, mark.position.byte));
        marks.into_iter().map(|mark| {
            let place = format!("{}구역 {}문단", mark.position.paragraph.section + 1, mark.position.paragraph.index + 1);
            (mark.name, place)
        }).collect()
    }

    /// 정렬: the paragraphs the selection runs through, first to last, trade their text so
    /// they stand in `order`. Returns how many paragraphs were sorted.
    pub(crate) fn sort_selected_paragraphs(&mut self, order: crate::sort_dialog::Order) -> Result<usize, DocumentError> {
        let anchor = self.selection.anchor().filter(|_| !self.selection.is_read_only()).ok_or(DocumentError::InvalidRange)?;
        let (from, to) = (anchor.paragraph, self.caret.paragraph);
        if from.section != to.section || from.index == to.index || self.cell_focus.is_some() {
            return Err(DocumentError::InvalidRange);
        }
        let (section, first, last) = (from.section, from.index.min(to.index), from.index.max(to.index));
        let mut version = self.version;
        let old = (first..=last)
            .map(|index| self.editor.paragraph(version, Paragraph { section, index }).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        let new = crate::sort_dialog::sorted(&old, order);
        for (offset, text) in new.iter().enumerate() {
            if old[offset] != *text {
                let paragraph = Paragraph { section, index: first + offset };
                version = self.editor.replace_text(ReplaceText { version, range: TextRange { paragraph, bytes: 0..old[offset].len() }, replacement: text })?;
            }
        }
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: Paragraph { section, index: first }, byte: 0 } }));
        Ok(old.len())
    }

    /// 제목 차례 표시 (`hide` false) or 차례 숨기기 (true) at the start of the caret's paragraph,
    /// stored in the document as Hangul stores them. As in Hangul, the caret goes to the start of
    /// the paragraph, just after the mark, and a mark the paragraph has already is not doubled.
    pub(crate) fn mark_contents(&mut self, hide: bool) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let version = self.editor.mark_contents(version, at.paragraph, hide)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: at.paragraph, byte: 0 } }));
        Ok(())
    }

    /// 차례 새로 고침: the lines `old` made earlier give way to `entries`. `None` when those
    /// lines are no longer in the document as they were made.
    pub(crate) fn refresh_contents(&mut self, old: &[String], entries: &[(u8, String, u32)], leader: u8) -> Result<Option<usize>, DocumentError> {
        if old.is_empty() || entries.is_empty() {
            return Ok(None);
        }
        let mut version = self.text_snapshot()?.version;
        let mut first = None;
        'sections: for section in 0.. {
            let mut texts = Vec::new();
            for index in 0.. {
                let Ok(text) = self.editor.paragraph(version, Paragraph { section, index }) else { break };
                texts.push(text);
            }
            if texts.is_empty() {
                break;
            }
            if let Some(index) = texts.windows(old.len()).position(|run| run.iter().zip(old).all(|(have, made)| have == made)) {
                first = Some(Paragraph { section, index });
                break 'sections;
            }
        }
        let Some(first) = first else { return Ok(None) };
        // Empty the old lines and fold them into one, then make the list again there.
        for offset in 0..old.len() {
            let paragraph = Paragraph { section: first.section, index: first.index + offset };
            version = self.editor.replace_text(ReplaceText { version, range: TextRange { paragraph, bytes: 0..old[offset].len() }, replacement: "" })?;
        }
        for _ in 1..old.len() {
            version = self.editor.join_paragraphs(version, first)?.version;
        }
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: first, byte: 0 } }));
        self.insert_contents(entries, leader).map(Some)
    }

    /// 차례 만들기 (문자열로 넣기): one paragraph per entry at the caret, indented by level, with the
    /// page number after a tab. Returns how many lines went in.
    pub(crate) fn insert_contents(&mut self, entries: &[(u8, String, u32)], leader: u8) -> Result<usize, DocumentError> {
        if entries.is_empty() {
            return Ok(0);
        }
        let (mut version, mut at) = self.body_insertion()?;
        // Start on a line of its own.
        if at.byte > 0 {
            let receipt = self.editor.split_paragraph(version, at)?;
            version = receipt.version;
            at = receipt.caret;
        }
        // Page numbers sit at the body's right edge after the chosen 채울 모양 (점선 in Hangul).
        let right_tab = self.editor.section_page_setup(version, at.paragraph.section).ok().map(|setup| {
            let paper = match setup.orientation {
                jueony_editor_native::PageOrientation::Portrait => setup.paper_width.0,
                _ => setup.paper_height.0,
            };
            let margins = setup.margins.left.0 + setup.margins.right.0 + setup.margins.gutter.0;
            jueony_editor_native::ParagraphTabs {
                stops: vec![jueony_editor_native::ParagraphTabStop { position: paper.saturating_sub(margins), alignment: 1, leader: leader.min(3) }],
                auto_left: false,
                auto_right: false,
            }
        });
        for (index, (level, text, page)) in entries.iter().enumerate() {
            // The tab stop goes on while the line is still free of tabs, which the engine
            // requires; a line that cannot take it keeps the plain tab.
            if let Some(tabs) = right_tab.clone() {
                if let Ok(next) = self.editor.set_paragraph_tabs(version, at.paragraph, tabs) {
                    version = next;
                }
            }
            let line = contents_line(*level, text, *page);
            version = self.editor.replace_text(ReplaceText { version, range: TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte }, replacement: &line })?;
            at.byte += line.len();
            let more_after = self.editor.paragraph(version, at.paragraph).is_ok_and(|text| text.len() > at.byte);
            if index + 1 < entries.len() || more_after {
                let receipt = self.editor.split_paragraph(version, at)?;
                version = receipt.version;
                at = receipt.caret;
            }
        }
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: at }));
        Ok(entries.len())
    }

    /// Puts `lines` at the caret as paragraphs of their own (참고 문헌 목록).
    pub(crate) fn insert_lines(&mut self, lines: &[String]) -> Result<usize, DocumentError> {
        if lines.is_empty() {
            return Ok(0);
        }
        let (mut version, mut at) = self.body_insertion()?;
        if at.byte > 0 {
            let receipt = self.editor.split_paragraph(version, at)?;
            version = receipt.version;
            at = receipt.caret;
        }
        for (index, line) in lines.iter().enumerate() {
            version = self.editor.replace_text(ReplaceText { version, range: TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte }, replacement: line })?;
            at.byte += line.len();
            let more_after = self.editor.paragraph(version, at.paragraph).is_ok_and(|text| text.len() > at.byte);
            if index + 1 < lines.len() || more_after {
                let receipt = self.editor.split_paragraph(version, at)?;
                version = receipt.version;
                at = receipt.caret;
            }
        }
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: at }));
        Ok(lines.len())
    }

    /// 개인 정보 바꾸기: every match of the chosen kinds (and `other` text) in the body, in order.
    pub(crate) fn privacy_ranges(&self, kinds: &[crate::privacy::Kind], other: Option<&str>) -> Vec<TextRange> {
        let mut found = Vec::new();
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                found.extend(crate::privacy::find(text, kinds, other).into_iter().map(|bytes| TextRange { paragraph, bytes }));
            }
        }
        found
    }

    /// 원고지 on a blank document: `paper` (width, height in 1/7200 inch), then a grid of
    /// `columns` cells across the body and up to `rows` rows that fit, ruled in `color`; the
    /// caret goes to the first cell.
    pub(crate) fn build_manuscript(
        &mut self, paper: (PageLength, PageLength), columns: u16, rows: u16, color: [u8; 3],
    ) -> Result<(), DocumentError> {
        let (version, section, mut setup) = self.current_page_setup()?;
        setup.paper_width = paper.0;
        setup.paper_height = paper.1;
        setup.orientation = jueony_editor_native::PageOrientation::Portrait;
        let margins = setup.margins;
        let body_width = paper.0.0.saturating_sub(margins.left.0 + margins.right.0 + margins.gutter.0);
        let body_height = paper.1.0.saturating_sub(margins.top.0 + margins.bottom.0 + margins.header.0 + margins.footer.0);
        // Every square of the sheet is on the page: the cells shrink to the tighter side and the
        // grid stands in the middle of the paper. A little height is left for the line after it.
        let rows = rows.max(1);
        let cell = (body_width / u32::from(columns.max(1))).min(body_height.saturating_sub(600) / u32::from(rows));
        let side = paper.0.0.saturating_sub(margins.gutter.0 + cell * u32::from(columns)) / 2;
        setup.margins.left = PageLength(side);
        setup.margins.right = PageLength(side);
        self.apply_page_setup(version, section, setup)?;
        let updated = self.editor.make_manuscript(self.version, columns, rows, PageLength(cell), color)?;
        self.cancel_pending_input();
        let caret = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// 라벨 문서 만들기 on a blank document: `paper` with the first label at `margins` (left, top)
    /// and `pages` borderless tables of `columns` × `rows` labels, each `size` from the next (in
    /// 1/7200 inch), caret in the first label.
    pub(crate) fn build_label_sheet(
        &mut self, paper: (PageLength, PageLength), margins: (PageLength, PageLength), columns: u16, rows: u16,
        size: (PageLength, PageLength), pages: u16,
    ) -> Result<(), DocumentError> {
        let (version, section, mut setup) = self.current_page_setup()?;
        setup.paper_width = paper.0;
        setup.paper_height = paper.1;
        setup.orientation = jueony_editor_native::PageOrientation::Portrait;
        // What the grid leaves free at the right and the bottom, at most as much as before it.
        let free = |whole: u32, start: u32, used: u32| PageLength(whole.saturating_sub(start + used).min(start.max(283)));
        setup.margins = jueony_editor_native::PageMargins {
            left: margins.0, right: free(paper.0.0, margins.0.0, size.0.0 * u32::from(columns)),
            top: margins.1, bottom: PageLength(free(paper.1.0, margins.1.0, size.1.0 * u32::from(rows) + 566).0),
            header: PageLength(0), footer: PageLength(0), gutter: PageLength(0),
        };
        self.apply_page_setup(version, section, setup)?;
        let (version, at) = self.body_insertion()?;
        let (mut version, table) = self.place_label_table(version, at, columns, rows, size)?;
        for _ in 1..pages {
            version = self.append_label_page(version, at.paragraph.section, columns, rows, size)?.0;
        }
        let first = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 };
        self.publish_cell_caret(version, first);
        Ok(())
    }

    /// One page of labels: a borderless, top-aligned table at `at`.
    fn place_label_table(
        &mut self, version: DocumentVersion, at: TextPosition, columns: u16, rows: u16, size: (PageLength, PageLength),
    ) -> Result<(DocumentVersion, jueony_editor_native::TableAddress), DocumentError> {
        let mut version = self.editor.insert_table(version, at, rows, columns)?;
        let table = match self.editor.tables(version, at.paragraph)?.as_slice() {
            [table] => *table,
            _ => return Err(DocumentError::InvalidRange),
        };
        version = self.editor.make_label_table(version, table)?;
        for row in 0..rows {
            for column in 0..columns {
                version = self.editor.set_table_cell_size(version, CellParagraph { table, row, column, paragraph: 0 }, size)?;
            }
        }
        // A new table keeps the core's default line height (1000 units) per row in its total height,
        // and the last row takes up the difference; shortening that row makes the grid exact.
        let leftover = 1000 * u32::from(rows);
        if size.1.0 > leftover + 1000 {
            for column in 0..columns {
                let cell = CellParagraph { table, row: rows - 1, column, paragraph: 0 };
                version = self.editor.set_table_cell_size(version, cell, (size.0, PageLength(size.1.0 - leftover)))?;
            }
        }
        Ok((version, table))
    }

    /// Another page of labels after the last paragraph of `section`. Each page is its own table,
    /// because a table may not be taller than the page body.
    fn append_label_page(
        &mut self, version: DocumentVersion, section: usize, columns: u16, rows: u16, size: (PageLength, PageLength),
    ) -> Result<(DocumentVersion, jueony_editor_native::TableAddress), DocumentError> {
        let last = (0..).map(|index| Paragraph { section, index })
            .take_while(|paragraph| self.editor.paragraph(version, *paragraph).is_ok())
            .last().ok_or(DocumentError::InvalidRange)?;
        let text_length = self.editor.paragraph(version, last)?.len();
        let plain_empty = text_length == 0 && self.editor.tables(version, last)?.is_empty();
        let (version, at) = if plain_empty {
            (version, TextPosition { paragraph: last, byte: 0 })
        } else {
            let receipt = self.editor.split_paragraph(version, TextPosition { paragraph: last, byte: text_length })?;
            (receipt.version, receipt.caret)
        };
        self.place_label_table(version, at, columns, rows, size)
    }

    /// 라벨 새 쪽 추가하기: another page of labels shaped like the caret's label table.
    pub(crate) fn add_label_page(&mut self) -> Result<(), DocumentError> {
        let caret = self.cell_focus.map(|cell| cell.caret).ok_or(DocumentError::InvalidRange)?;
        let cell = caret.paragraph;
        let version = self.version;
        let at = |row: u16, column: u16| CellParagraph { row, column, paragraph: 0, ..cell };
        // The first row has the label size; the last one is shortened to fit the page.
        let size = self.editor.table_cell_size(version, at(0, 0))?;
        // The grid comes from the table's own cell list.
        let cells = self.editor.table_cell_edges(version, cell.table)?.ok_or(DocumentError::InvalidRange)?;
        let rows = cells.iter().map(|(row, _, _)| row + 1).max().ok_or(DocumentError::InvalidRange)?;
        let columns = cells.iter().map(|(_, column, _)| column + 1).max().ok_or(DocumentError::InvalidRange)?;
        let (version, table) = self.append_label_page(version, cell.table.anchor.section, columns, rows, size)?;
        let first = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 };
        self.publish_cell_caret(version, first);
        Ok(())
    }

    /// The body text of `range`.
    pub(crate) fn range_text(&self, range: &TextRange) -> Option<String> {
        self.editor.paragraph(self.version, range.paragraph).ok()?.get(range.bytes.clone()).map(str::to_owned)
    }

    /// Selects a found range, as 찾기 does, and returns its bounds for scrolling.
    pub(crate) fn select_found_range(&mut self, range: &TextRange) -> Option<[BodyCaretRect; 2]> {
        self.select_search_range(range, true).ok()
    }

    /// The range after the caret that comes first among `found`, wrapping to the start.
    pub(crate) fn next_found(&self, found: &[TextRange]) -> Option<TextRange> {
        let caret = (self.caret.paragraph.section, self.caret.paragraph.index, self.caret.byte);
        let key = |range: &TextRange| (range.paragraph.section, range.paragraph.index, range.bytes.start);
        found.iter().find(|range| key(range) >= caret).or_else(|| found.first()).cloned()
    }

    /// Masks each range with `mask` as one undoable edit; returns how many were masked.
    /// With `whole`, every character is masked, as 개인 정보 보호 does; otherwise separators stay.
    pub(crate) fn mask_ranges(&mut self, ranges: &[TextRange], mask: char, whole: bool) -> Result<usize, DocumentError> {
        if ranges.is_empty() {
            return Ok(0);
        }
        let version = self.text_snapshot()?.version;
        let replacements: Vec<String> = ranges.iter().map(|range| {
            let text = self.editor.paragraph(version, range.paragraph).ok().and_then(|text| text.get(range.bytes.clone())).unwrap_or("");
            if whole { text.chars().map(|_| mask).collect() } else { crate::privacy::masked(text, mask) }
        }).collect();
        let requests: Vec<ReplaceText<'_>> = ranges.iter().zip(&replacements)
            .map(|(range, replacement)| ReplaceText { version, range: range.clone(), replacement })
            .collect();
        let updated = self.editor.replace_text_batch(version, requests)?;
        self.cancel_pending_input();
        // Masks can be shorter than the text they cover, so the caret goes to the first one.
        let caret = TextPosition { paragraph: ranges[0].paragraph, byte: ranges[0].bytes.start };
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(ranges.len())
    }

    /// The body caret and the paragraph text before it, when nothing is selected.
    pub(crate) fn text_before_caret(&self) -> Option<(TextPosition, String)> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() || self.selected_bytes().ok()?.is_some_and(|bytes| !bytes.is_empty()) {
            return None;
        }
        let text = self.editor.paragraph(self.version, self.caret.paragraph).ok()?;
        Some((self.caret, text.get(..self.caret.byte)?.to_owned()))
    }

    /// The body caret and the paragraph text before it, whatever is selected: Hangul's 코드 변환
    /// (Shift+Alt+F10) reads at the caret and the edit drops the selection.
    pub(crate) fn text_before_body_caret(&self) -> Option<(TextPosition, String)> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return None;
        }
        let text = self.editor.paragraph(self.version, self.caret.paragraph).ok()?;
        Some((self.caret, text.get(..self.caret.byte)?.to_owned()))
    }

    /// The selected body text within one paragraph, with its range.
    pub(crate) fn selected_body_range(&self) -> Option<(TextRange, String)> {
        let text = self.selected_body_text()?;
        let bytes = self.selected_bytes().ok()??;
        (!bytes.is_empty()).then(|| (TextRange { paragraph: self.caret.paragraph, bytes }, text))
    }

    /// Writes `replacement` over `range`, which ends before the caret in its paragraph, and keeps
    /// the caret where it was relative to the text after the range (빠른 교정).
    pub(crate) fn replace_before_caret(&mut self, range: TextRange, replacement: &str) -> Result<(), DocumentError> {
        let version = self.text_snapshot()?.version;
        let byte = self.caret.byte.checked_sub(range.bytes.len()).ok_or(DocumentError::InvalidRange)? + replacement.len();
        let caret = TextPosition { paragraph: range.paragraph, byte };
        let updated = self.editor.replace_text(ReplaceText { version, range, replacement })?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// Writes `replacement` over `range` and leaves the caret after it.
    pub(crate) fn replace_body_range(&mut self, range: TextRange, replacement: &str) -> Result<(), DocumentError> {
        let version = self.text_snapshot()?.version;
        let caret = TextPosition { paragraph: range.paragraph, byte: range.bytes.start + replacement.len() };
        let updated = self.editor.replace_text(ReplaceText { version, range, replacement })?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// The picture, equation or drawing object that is selected, if any.
    pub(crate) fn focused_object(&self) -> Option<jueony_editor_native::BodyObjectAddress> {
        self.picture_focus.map(|(_, _, owner)| owner)
            .or(self.equation_focus.map(|(_, _, owner)| owner))
            .or(self.rectangle_focus.as_ref().map(|(_, _, rectangle, _)| rectangle.owner))
    }

    /// 개체 보호하기 on the selected object. True when it was not protected before.
    pub(crate) fn protect_focused_object(&mut self) -> Result<bool, DocumentError> {
        let object = self.focused_object().ok_or(DocumentError::InvalidRange)?;
        let version = self.version;
        let updated = self.editor.set_object_lock(version, Some(object), true)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(updated != version)
    }

    /// 모든 보호 개체 해제하기: returns how many objects were released.
    pub(crate) fn release_protected_objects(&mut self) -> Result<usize, DocumentError> {
        let version = self.version;
        let before = self.editor.locked_object_count(version)?;
        let updated = self.editor.set_object_lock(version, None, false)?;
        if updated != version {
            self.refresh_formatted_body(updated);
        }
        Ok(before)
    }

    /// 조판 부호 지우기 over the selection in one paragraph, or the whole body when nothing is
    /// selected. Returns how many marks went and how many of the chosen kinds remain.
    pub(crate) fn remove_control_codes(&mut self, kinds: u8) -> Result<(usize, usize), DocumentError> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.text_snapshot()?.version;
        let paragraph = self.caret.paragraph;
        let range = self.selected_bytes()?.filter(|bytes| !bytes.is_empty()).map(|bytes| {
            (TextPosition { paragraph, byte: bytes.start }, TextPosition { paragraph, byte: bytes.end })
        });
        let chosen = |counts: [usize; 6]| counts.iter().enumerate().filter(|(kind, _)| kinds & (1 << kind) != 0).map(|(_, count)| count).sum::<usize>();
        let before = chosen(self.editor.control_code_counts(version)?);
        let updated = self.editor.remove_control_codes(version, range, kinds)?;
        let after = chosen(self.editor.control_code_counts(updated)?);
        if updated != version {
            self.cancel_pending_input();
            let caret = self.caret;
            self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        }
        Ok((before.saturating_sub(after), after))
    }

    /// The body block 글자 바꾸기 works on (Hangul runs it only on a block).
    pub(crate) fn character_conversion_span(&self) -> Option<(TextPosition, TextPosition)> {
        self.text_table_selection()
    }

    /// The block 글자 바꾸기 works on in a table: a block in one cell paragraph, or an F5 cell
    /// block (Hangul converts every paragraph of its cells; measured 12-14), in a top-level table
    /// or in one nested in a cell (measured 12-15).
    pub(crate) fn cell_conversion_span(&self) -> Option<jueony_editor_native::CellConversionSpan> {
        use jueony_editor_native::CellConversionSpan;
        if let Some(view) = self.active_cell_view() {
            if !view.path.owners().is_empty() {
                return match view.location {
                    CellViewLocation::Block { anchor, focus } => {
                        let corner = CellViewLocation::Caret { cell: anchor, paragraph: 0, byte: 0 };
                        let (cell, _) = super::body_style_selection::nested_text_position(&view.path, corner)?;
                        Some(CellConversionSpan::NestedBlock { cell, last: (focus.row, focus.column) })
                    }
                    CellViewLocation::Caret { .. } => {
                        let anchor = view.text_anchor? as usize;
                        let (address, caret) = super::body_style_selection::nested_text_position(&view.path, view.location)?;
                        let bytes = anchor.min(caret)..anchor.max(caret);
                        (!bytes.is_empty()).then_some(CellConversionSpan::NestedText { address, bytes })
                    }
                };
            }
            let CellViewLocation::Block { anchor, focus } = view.location else { return None };
            return Some(CellConversionSpan::Block {
                table: view.path.root(), first: (anchor.row, anchor.column), last: (focus.row, focus.column),
            });
        }
        // A block across the paragraphs of a cell (Hangul 2024 converts it, 12-14 and 12-17).
        if let Some((start, end)) = self.cell_span() {
            return Some(CellConversionSpan::Paragraphs { start, end });
        }
        let CellFocus { caret, anchor: Some(anchor) } = self.cell_focus? else { return None };
        let bytes = caret.byte.min(anchor)..caret.byte.max(anchor);
        (!bytes.is_empty()).then(|| CellConversionSpan::Text(CellTextRange { paragraph: caret.paragraph, bytes }))
    }

    /// The caret and anchor of a block across the paragraphs of the focused cell, each with its
    /// character count in its paragraph, to put the block back after the UTF-8 lengths change.
    fn cell_span_ends(&self, version: DocumentVersion) -> Result<[(CellTextPosition, usize); 2], DocumentError> {
        let ((start, end), caret) = self.cell_span().zip(self.cell_focus.map(|focus| focus.caret)).ok_or(DocumentError::InvalidRange)?;
        let anchor = if caret == start { end } else { start };
        let count = |position: CellTextPosition| -> Result<usize, DocumentError> {
            let text = self.editor.cell_paragraph(version, position.paragraph)?;
            text.get(..position.byte).map(|prefix| prefix.chars().count()).ok_or(DocumentError::InvalidRange)
        };
        Ok([(caret, count(caret)?), (anchor, count(anchor)?)])
    }

    /// Whether 대문자/소문자, 전각/반각 and 일어 바꾸기 have a block to work on: in the body or in
    /// a table, nested ones included, or the block a story box left (see `story_conversion`).
    pub(crate) fn has_character_conversion_block(&self) -> bool {
        self.character_conversion_span().is_some() || self.cell_conversion_span().is_some()
            || self.story_conversion_block().is_some()
    }

    /// 글자 바꾸기 in a table: the text block stays selected over the changed characters, and an
    /// F5 block stays as it was. One undo step; Ok(false) when nothing in it changes.
    fn convert_cell_characters(
        &mut self, span: jueony_editor_native::CellConversionSpan, conversion: jueony_editor_native::CharacterConversion,
    ) -> Result<bool, DocumentError> {
        let version = self.version;
        let location = self.cell_view_location();
        let focus = self.cell_focus;
        // The text block's ends as character counts, since UTF-8 lengths may change.
        let ends = match (&span, focus) {
            (jueony_editor_native::CellConversionSpan::Text(range), Some(CellFocus { caret, anchor: Some(anchor) })) => {
                let text = self.editor.cell_paragraph(version, range.paragraph)?;
                let count = |byte: usize| text.get(..byte).map(|prefix| prefix.chars().count()).ok_or(DocumentError::InvalidRange);
                Some((caret, count(caret.byte)?, count(anchor)?))
            }
            _ => None,
        };
        // A block in a nested cell: its caret and anchor as character counts too.
        let nested_ends = match (&span, location.as_ref(), self.active_cell_view().and_then(|view| view.text_anchor)) {
            (jueony_editor_native::CellConversionSpan::NestedText { address, .. },
                Some((_, CellViewLocation::Caret { byte, .. })), Some(anchor)) => {
                let text = self.editor.nested_cell_text(version, address)?;
                let count = |byte: usize| text.get(..byte).map(|prefix| prefix.chars().count()).ok_or(DocumentError::InvalidRange);
                Some((address.clone(), count(*byte as usize)?, count(anchor as usize)?))
            }
            _ => None,
        };
        // A block across the cell's paragraphs: its caret and anchor as character counts.
        let span_ends = match &span {
            jueony_editor_native::CellConversionSpan::Paragraphs { .. } => Some(self.cell_span_ends(version)?),
            _ => None,
        };
        let updated = self.editor.convert_cell_characters(version, &span, conversion)?;
        if updated == version {
            return Ok(false);
        }
        self.cancel_pending_input();
        if let Some([(caret, caret_chars), (anchor, anchor_chars)]) = span_ends {
            let at = |editor: &Jueony, position: CellTextPosition, chars: usize| -> Result<CellTextPosition, DocumentError> {
                let text = editor.cell_paragraph(updated, position.paragraph)?;
                Ok(CellTextPosition { byte: text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte), ..position })
            };
            let (caret, anchor) = (at(&self.editor, caret, caret_chars)?, at(&self.editor, anchor, anchor_chars)?);
            self.publish_cell_caret(updated, caret);
            self.set_cell_span(caret, anchor);
            return Ok(true);
        }
        if let (Some((address, caret_chars, anchor_chars)), Some((path, CellViewLocation::Caret { cell, paragraph, .. }))) =
            (nested_ends, location.clone())
        {
            self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph: address.anchor, byte: 0 } }));
            let text = self.editor.nested_cell_text(updated, &address)?.to_owned();
            let byte = |chars: usize| text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte);
            let (Ok(caret), Ok(anchor)) = (u32::try_from(byte(caret_chars)), u32::try_from(byte(anchor_chars))) else {
                return Ok(true);
            };
            let at = CellViewLocation::Caret { cell, paragraph, byte: caret };
            if self.set_nested_text_selection(path.clone(), at, anchor).is_none() {
                self.set_cell_view(path, at);
            }
            return Ok(true);
        }
        if let Some((caret, caret_chars, anchor_chars)) = ends {
            let text = self.editor.cell_paragraph(updated, caret.paragraph)?.to_owned();
            let byte = |chars: usize| text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte);
            let caret = CellTextPosition { byte: byte(caret_chars), ..caret };
            self.publish_cell_caret(updated, caret);
            self.set_cell_selection(caret, byte(anchor_chars));
        } else {
            let anchor = match &span {
                jueony_editor_native::CellConversionSpan::Text(range) => range.paragraph.table.anchor,
                jueony_editor_native::CellConversionSpan::Block { table, .. } => table.anchor,
                jueony_editor_native::CellConversionSpan::NestedText { address, .. } => address.anchor,
                jueony_editor_native::CellConversionSpan::NestedBlock { cell, .. } => cell.anchor,
                jueony_editor_native::CellConversionSpan::Paragraphs { start, .. } => start.paragraph.table.anchor,
            };
            self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph: anchor, byte: 0 } }));
            if let Some((path, location)) = location {
                self.set_cell_view(path, location);
            }
        }
        Ok(true)
    }

    /// 글자 바꾸기 over the block, in the body or in a table. The block stays selected over the
    /// changed characters, whose UTF-8 length may change. Ok(false) when nothing in it changes.
    pub(crate) fn convert_selected_characters(&mut self, conversion: jueony_editor_native::CharacterConversion) -> Result<bool, DocumentError> {
        if let Some(span) = self.cell_conversion_span() {
            return self.convert_cell_characters(span, conversion);
        }
        if self.character_conversion_span().is_none() && self.story_conversion_block().is_some() {
            return self.convert_story_block(|text, start, end| crate::edit_box_conversion::converted_selection(text, start, end, conversion));
        }
        let (start, end) = self.character_conversion_span().ok_or(DocumentError::InvalidRange)?;
        let version = self.text_snapshot()?.version;
        let scalars = |position: TextPosition| -> Result<usize, DocumentError> {
            let text = self.editor.paragraph(version, position.paragraph)?;
            text.get(..position.byte).map(|prefix| prefix.chars().count()).ok_or(DocumentError::InvalidRange)
        };
        let (start_chars, end_chars) = (scalars(start)?, scalars(end)?);
        let backward = self.selection.anchor() == Some(end);
        let updated = self.editor.convert_characters(version, start, end, conversion)?;
        if updated == version {
            return Ok(false);
        }
        let byte_at = |editor: &Jueony, position: TextPosition, chars: usize| -> Result<(TextPosition, String), DocumentError> {
            let text = editor.paragraph(updated, position.paragraph)?.to_owned();
            let byte = text.char_indices().nth(chars).map_or(text.len(), |(byte, _)| byte);
            Ok((TextPosition { byte, ..position }, text))
        };
        let (start, start_text) = byte_at(&self.editor, start, start_chars)?;
        let (end, end_text) = byte_at(&self.editor, end, end_chars)?;
        self.cancel_pending_input();
        let (caret, anchor) = if backward { ((start, start_text), (end, end_text)) } else { ((end, end_text), (start, start_text)) };
        self.apply_edit(Ok(EditReceipt { version: updated, caret: caret.0 }));
        if let Ok(selection) = BodySelection::between_paragraphs(caret.0, &caret.1, anchor.0, &anchor.1) {
            self.selection = selection;
        }
        Ok(true)
    }

    /// 한글로 바꾸기 over the body block: `choose` answers 한글 선택하여 바꾸기 for each Hanja with
    /// several readings, in text order (None leaves it). The changes are one undo step and the
    /// block stays over the converted text. Ok(false) when nothing in it changes.
    pub(crate) fn convert_selected_to_hangul(
        &mut self, options: crate::hangul_conversion::Options, choose: &mut dyn FnMut(char, &[char]) -> Option<char>,
    ) -> Result<bool, DocumentError> {
        let source = self.hangul_conversion_source()?;
        let planned = source.plan(options, choose);
        self.apply_hangul_conversion(&source, planned)
    }

    /// 간체/번체 바꾸기 over the body block: 간체를 번체로 (`traditional`) or 번체를 간체로, one undo
    /// step, with the block kept over the converted text. Ok(false) when nothing in it changes.
    pub(crate) fn convert_selected_chinese(&mut self, traditional: bool) -> Result<bool, DocumentError> {
        let source = self.hangul_conversion_source()?;
        let planned = source.plan_chinese(traditional);
        self.apply_hangul_conversion(&source, planned)
    }

    /// The block 한글로 바꾸기 (and 간체/번체 바꾸기) reads: in the body (across sections too) or in
    /// a table (a block in a cell, nested ones included, or an F5 cell block), with every
    /// paragraph it reaches in text order, the cells, text boxes, 머리말/꼬리말 and 각주/미주 it holds
    /// included, as Hangul 2024 converts and asks (12-16). Taken before any dialog opens, so no
    /// borrow is held while one runs.
    pub(crate) fn hangul_conversion_source(&self) -> Result<HangulConversionSource, DocumentError> {
        use jueony_editor_native::{CellConversionSpan, ConversionScope};
        if let Some(span) = self.cell_conversion_span() {
            let version = self.version;
            let paragraphs = self.editor.conversion_paragraphs(version, &ConversionScope::Cell(span.clone()))?;
            // A text block's ends, to put the block back over the converted text.
            let ends = match (&span, self.cell_focus, self.cell_view_location(), self.active_cell_view().and_then(|view| view.text_anchor)) {
                (CellConversionSpan::Text(_), Some(CellFocus { caret, anchor: Some(anchor) }), _, _) => Some((caret.byte, anchor)),
                (CellConversionSpan::NestedText { .. }, _, Some((_, CellViewLocation::Caret { byte, .. })), Some(anchor)) => {
                    Some((byte as usize, anchor as usize))
                }
                _ => None,
            };
            // A text block's paragraph comes first (in pieces when it holds a table or a note).
            let end = match &span {
                CellConversionSpan::Text(range) => paragraphs.first().map(|first| (first.place.clone(), range.bytes.end)),
                CellConversionSpan::NestedText { bytes, .. } => paragraphs.first().map(|first| (first.place.clone(), bytes.end)),
                // A block across a cell's paragraphs ends in its last one (the cell's own
                // paragraph, not one of a table nested in it).
                CellConversionSpan::Paragraphs { end, .. } => paragraphs.iter().rev().find(|paragraph| matches!(&paragraph.place,
                    jueony_editor_native::ConversionPlace::Story { path, .. } if path.len() == 1 && path[0].2 == end.paragraph.paragraph))
                    .map(|last| (last.place.clone(), end.byte)),
                _ => None,
            };
            let block = ConversionBlock::Cell { span, location: self.cell_view_location(), focus: self.cell_focus, ends, end };
            return Ok(HangulConversionSource { version, block, paragraphs });
        }
        let (start, end) = self.character_conversion_span().ok_or(DocumentError::InvalidRange)?;
        let version = self.text_snapshot()?.version;
        let paragraphs = self.editor.conversion_paragraphs(version, &ConversionScope::Body { start, end })?;
        let block = ConversionBlock::Body { start, end, backward: self.selection.anchor() == Some(end) };
        Ok(HangulConversionSource { version, block, paragraphs })
    }

    /// Applies what [`HangulConversionSource::plan`] chose, when the document is still that version.
    pub(crate) fn apply_hangul_conversion(
        &mut self, source: &HangulConversionSource,
        (replacements, end_byte): (Vec<jueony_editor_native::StoryCharacterReplacement>, usize),
    ) -> Result<bool, DocumentError> {
        if replacements.is_empty() {
            return Ok(false);
        }
        let version = source.version;
        let updated = self.editor.replace_story_characters(version, &replacements)?;
        if updated == version {
            return Ok(false);
        }
        self.cancel_pending_input();
        match &source.block {
            ConversionBlock::Body { start, end, backward } => {
                let start = *start;
                let end = TextPosition { byte: end_byte, ..*end };
                let start_text = self.editor.paragraph(updated, start.paragraph)?.to_owned();
                let end_text = self.editor.paragraph(updated, end.paragraph)?.to_owned();
                let (caret, anchor) = if *backward { ((start, start_text), (end, end_text)) } else { ((end, end_text), (start, start_text)) };
                self.apply_edit(Ok(EditReceipt { version: updated, caret: caret.0 }));
                if let Ok(selection) = BodySelection::between_paragraphs(caret.0, &caret.1, anchor.0, &anchor.1) {
                    self.selection = selection;
                }
            }
            ConversionBlock::Cell { span, location, focus, ends, end } => {
                use jueony_editor_native::CellConversionSpan;
                // The block's start stays; its end moves with the text put in before it.
                let moved = |byte: usize| if Some(byte) == end.as_ref().map(|(_, end)| *end) { end_byte } else { byte };
                match (span, focus, location, ends) {
                    (CellConversionSpan::Text(_), Some(CellFocus { caret, .. }), _, Some((caret_byte, anchor))) => {
                        let caret = CellTextPosition { byte: moved(*caret_byte), ..*caret };
                        self.publish_cell_caret(updated, caret);
                        self.set_cell_selection(caret, moved(*anchor));
                    }
                    (CellConversionSpan::Paragraphs { start, end: last }, Some(CellFocus { caret, .. }), _, _) if end.is_some() => {
                        // The block keeps its direction; its end moves with the text put in before it.
                        let last = CellTextPosition { byte: end_byte, ..*last };
                        let (caret, anchor) = if caret == start { (*start, last) } else { (last, *start) };
                        self.publish_cell_caret(updated, caret);
                        self.set_cell_span(caret, anchor);
                    }
                    (CellConversionSpan::NestedText { address, .. }, _, Some((path, CellViewLocation::Caret { cell, paragraph, .. })), Some((caret, anchor))) => {
                        self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph: address.anchor, byte: 0 } }));
                        let (Ok(caret), Ok(anchor)) = (u32::try_from(moved(*caret)), u32::try_from(moved(*anchor))) else { return Ok(true) };
                        let at = CellViewLocation::Caret { cell: *cell, paragraph: *paragraph, byte: caret };
                        if self.set_nested_text_selection(path.clone(), at, anchor).is_none() {
                            self.set_cell_view(path.clone(), at);
                        }
                    }
                    _ => {
                        let anchor = match span {
                            CellConversionSpan::Text(range) => range.paragraph.table.anchor,
                            CellConversionSpan::Block { table, .. } => table.anchor,
                            CellConversionSpan::NestedText { address, .. } => address.anchor,
                            CellConversionSpan::NestedBlock { cell, .. } => cell.anchor,
                            CellConversionSpan::Paragraphs { start, .. } => start.paragraph.table.anchor,
                        };
                        self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph: anchor, byte: 0 } }));
                        if let Some((path, location)) = location {
                            self.set_cell_view(path.clone(), *location);
                        }
                    }
                }
            }
        }
        Ok(true)
    }

    /// The selected body text within one paragraph, for 하이퍼링크's 표시할 문자열.
    pub(crate) fn selected_body_text(&self) -> Option<String> {
        if self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return None;
        }
        let bytes = self.selected_bytes().ok()??;
        self.editor.paragraph(self.version, self.caret.paragraph).ok()?.get(bytes).map(str::to_owned)
    }

    /// 하이퍼링크 넣기: links the selection (replaced by `display` when that was edited), or
    /// types `display` at the caret and links it.
    pub(crate) fn insert_hyperlink(&mut self, display: &str, uri: &str) -> Result<(), DocumentError> {
        self.put_hyperlink(display, uri, false)
    }

    /// 하이퍼링크 넣기 with the name of a place chosen on the 한글 문서 tab while text was
    /// selected: Hangul 2024 (12-15) puts the name in as a new link in front of the selected
    /// text, which stays as it was.
    pub(crate) fn insert_hyperlink_ahead(&mut self, display: &str, uri: &str) -> Result<(), DocumentError> {
        self.put_hyperlink(display, uri, true)
    }

    fn put_hyperlink(&mut self, display: &str, uri: &str, ahead: bool) -> Result<(), DocumentError> {
        if !display.is_empty() && !display.contains(['\r', '\n']) && self.inserts_in_cell() {
            let (text, uri) = (display.to_owned(), uri.to_owned());
            return self.put_in_cell(|_| jueony_editor_native::text_format::StoryObject::Hyperlink { text, uri })
                .unwrap_or(Err(DocumentError::Unsupported));
        }
        if display.is_empty() || display.contains(['\r', '\n']) || self.cell_focus.is_some() || self.active_cell_view().is_some() {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.text_snapshot()?.version;
        let paragraph = self.caret.paragraph;
        let text = self.editor.paragraph(version, paragraph)?.to_owned();
        let look = crate::phrases::hyperlink_look();
        let selected = self.selected_bytes()?.filter(|bytes| !bytes.is_empty())
            .map(|bytes| if ahead { bytes.start..bytes.start } else { bytes });
        let (range, updated) = match selected {
            Some(bytes) if !bytes.is_empty() && text.get(bytes.clone()) == Some(display) => {
                let updated = self.editor.insert_hyperlink_with_look(version, TextRange { paragraph, bytes: bytes.clone() }, uri, look)?;
                (bytes, updated)
            }
            // The typed text and its link are one edit, so one 되돌리기 takes both back as in Hangul.
            selected => {
                let at = selected.unwrap_or(self.caret.byte..self.caret.byte);
                let updated = self.editor.insert_typed_hyperlink_with_look(version, TextRange { paragraph, bytes: at.clone() }, display, uri, look)?;
                (at.start..at.start + display.len(), updated)
            }
        };
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph, byte: range.end } }));
        // 하이퍼링크 글자 모양's 글꼴; a font the document cannot take leaves the link as made.
        if let Some(font) = crate::phrases::hyperlink_font()
            && self.put_font_name_on(TextRange { paragraph, bytes: range }, &font).is_err()
        {
            self.show_notice(format!("하이퍼링크를 넣었지만 이 문서의 링크 글자에는 '{font}' 글꼴을 입힐 수 없습니다."));
        }
        Ok(())
    }

    /// 하이퍼링크 글자 모양's 문서 전체 적용: every link in the body takes `look`, in one undo step.
    /// Returns how many links changed.
    /// 금칙 문자 사용자 설정 on the lines this document stored, as one edit; false when none goes
    /// against it (nothing changes then). The text and the caret stay where they are.
    pub(crate) fn apply_line_break_rule(&mut self) -> Result<bool, DocumentError> {
        // A document that may not change (read-only, protected) keeps its lines.
        self.editor.check_document_edit_policy(self.version)?;
        let Some(version) = self.editor.apply_line_break_rule(self.version)? else { return Ok(false) };
        self.cancel_pending_input();
        self.refresh_formatted_body(version);
        Ok(true)
    }

    pub(crate) fn restyle_all_hyperlinks(&mut self, look: jueony_editor_native::HyperlinkLook) -> Result<usize, DocumentError> {
        let mut ranges = Vec::new();
        let mut section = 0;
        loop {
            let mut index = 0;
            while self.editor.paragraph(self.version, jueony_editor_native::Paragraph { section, index }).is_ok() {
                let paragraph = jueony_editor_native::Paragraph { section, index };
                for (bytes, _) in self.editor.body_hyperlinks(self.version, paragraph)? {
                    ranges.push(TextRange { paragraph, bytes });
                }
                index += 1;
            }
            if index == 0 {
                break;
            }
            section += 1;
        }
        if ranges.is_empty() {
            return Ok(0);
        }
        let version = self.editor.restyle_hyperlinks(self.version, &ranges, look)?;
        self.refresh_formatted_body(version);
        // 글꼴 goes on each link after the look; a link the font cannot reach keeps its font.
        if let Some(font) = crate::phrases::hyperlink_font() {
            let missed = ranges.iter().filter(|range| self.put_font_name_on((*range).clone(), &font).is_err()).count();
            if missed > 0 {
                self.show_notice(format!("링크 {missed}개에는 '{font}' 글꼴을 입힐 수 없어 모양만 바꿨습니다."));
            }
        }
        Ok(ranges.len())
    }

    /// 클릭 on a link: its address, after the link takes 열어 본 링크's look.
    pub(crate) fn visit_hyperlink_at(&mut self, x: f64, y: f64) -> Option<String> {
        self.visit_hyperlink_from_at(x, y).map(|(uri, _)| uri)
    }

    /// As [`Self::visit_hyperlink_at`], with where the link starts: 하이퍼링크 이전 comes back there,
    /// as Hangul 2024 does, wherever in the link the click was.
    pub(crate) fn visit_hyperlink_from_at(&mut self, x: f64, y: f64) -> Option<(String, jueony_editor_native::StoryPosition)> {
        let page = self.page()?.index;
        let at = self.editor.hit_test_body(self.version, page, x, y).ok()??;
        let (bytes, uri) = self.editor.body_hyperlinks(self.version, at.paragraph).ok()?
            .into_iter().find(|(bytes, _)| bytes.contains(&at.byte))?;
        Some(self.visit_hyperlink(at.paragraph, bytes, uri))
    }

    /// The link over `bytes` of body paragraph `paragraph` is followed: it takes 열어 본 링크's
    /// look; its address and where it starts.
    pub(crate) fn visit_hyperlink(
        &mut self, paragraph: Paragraph, bytes: std::ops::Range<usize>, uri: String,
    ) -> (String, jueony_editor_native::StoryPosition) {
        let start = jueony_editor_native::StoryPosition {
            paragraph: jueony_editor_native::DocumentSourceLocation::Body(paragraph), byte: bytes.start,
        };
        let range = TextRange { paragraph, bytes };
        let clean = !self.has_unsaved_changes();
        if let Ok(version) = self.editor.restyle_hyperlinks(self.version, &[range], crate::phrases::visited_hyperlink_look()) {
            self.refresh_formatted_body(version);
            // Hangul 2024 (12-19) gives a followed link 열어 본 링크's colour (and saves it with
            // the document) without counting it as a change: no save question comes of it.
            if clean {
                self.saved_version = Some(self.version);
            }
        }
        (uri, start)
    }

    /// 클릭 on a 하이퍼링크로 연결 상호 참조 at page point (`x`, `y`): where the reference
    /// starts and where its target stands (None when the target is gone). Unlike a 하이퍼링크
    /// it keeps the look of the text around it (Hangul 2024's help).
    pub(crate) fn linked_cross_reference_from_at(&self, x: f64, y: f64) -> Option<(jueony_editor_native::StoryPosition, ReferenceLead)> {
        let page = self.page()?.index;
        self.sync_reference_folder();
        let (start, place) = self.editor.linked_cross_reference_at_point(self.version, page, x, y).ok()??;
        let story = |at: TextPosition| jueony_editor_native::StoryPosition {
            paragraph: jueony_editor_native::DocumentSourceLocation::Body(at.paragraph), byte: at.byte,
        };
        let lead = match place {
            jueony_editor_native::ReferencePlace::Here(at) => ReferenceLead::Here(story(at)),
            jueony_editor_native::ReferencePlace::Gone => ReferenceLead::Gone,
            jueony_editor_native::ReferencePlace::OtherDocument { path, at, open } => ReferenceLead::OtherDocument { path: PathBuf::from(path), at: at.map(story), open },
        };
        Some((story(start), lead))
    }

    /// 상호 참조's 파일: what the Hangul file at `path` offers, by kind as
    /// [`Self::reference_targets`] lists this document's, each named by the path, `?` and its
    /// target there. Hangul 2024 (12-17) showed 위 for the other file's bookmark in a paragraph
    /// before the reference's and 아래 for its heading in the paragraph of the same number: the
    /// paragraphs' numbers alone are compared.
    pub(crate) fn reference_targets_in_file(&self, path: &Path) -> Result<Vec<Vec<crate::cross_reference_dialog::Target>>, String> {
        use crate::cross_reference_dialog::Target;
        let bytes = std::fs::read(path).map_err(|_| format!("{}을(를) 읽을 수 없습니다.", path.display()))?;
        let found = self.editor.cross_reference_targets_in_file(&bytes)
            .map_err(|_| format!("{}은(는) Jueony가 읽을 수 있는 한글 문서가 아닙니다.", path.display()))?;
        let caret = match (self.cell_focus, self.visible_selected_text_box()) {
            (Some(cell), _) => (cell.caret.paragraph.table.anchor.section, cell.caret.paragraph.table.anchor.index),
            (None, Some(owner)) => (owner.anchor.section, owner.anchor.index),
            (None, None) => (self.caret.paragraph.section, self.caret.paragraph.index),
        };
        let mut all = vec![Vec::new(); crate::cross_reference_dialog::KINDS.len()];
        for item in found {
            let Some(list) = all.get_mut(usize::from(item.kind)) else { continue };
            list.push(Target {
                page: item.page,
                above: (item.at.paragraph.section, item.at.paragraph.index) < caret,
                target: format!("{}?{}", path.display(), item.target), label: item.label, number: item.number, text: item.text, block: item.block,
            });
        }
        Ok(all)
    }

    /// 하이퍼링크's 한글 문서 tree for this document (책갈피, 개요, 표, 그림, 수식).
    pub(crate) fn link_places(&self) -> jueony_editor_native::bookmark_editing::LinkPlaces {
        self.editor.link_places(self.version).unwrap_or_default()
    }

    /// The 한글 문서 tree of another Hangul file, read without opening it.
    pub(crate) fn link_places_in_file(&self, path: &Path) -> Result<jueony_editor_native::bookmark_editing::LinkPlaces, String> {
        let bytes = std::fs::read(path).map_err(|_| format!("{}을(를) 읽을 수 없습니다.", path.display()))?;
        self.editor.link_places_in_file(&bytes).map_err(|_| format!("{}은(는) Jueony가 읽을 수 있는 한글 문서가 아닙니다.", path.display()))
    }

    /// Where a link of 대상 종류 `target_type` to `mark` (after the `?`) leads in this document.
    pub(crate) fn link_place_story_position(&self, target_type: u32, mark: &str) -> Option<jueony_editor_native::StoryPosition> {
        let at = self.editor.link_place_position(self.version, target_type, mark).ok()??;
        Some(jueony_editor_native::StoryPosition { paragraph: jueony_editor_native::DocumentSourceLocation::Body(at.paragraph), byte: at.byte })
    }

    /// The 대상 종류 of the link that starts at `start` in a body paragraph (0 when unknown).
    pub(crate) fn link_target_type_at(&self, start: jueony_editor_native::StoryPosition) -> u32 {
        let jueony_editor_native::DocumentSourceLocation::Body(paragraph) = start.paragraph else { return 0 };
        self.editor.body_hyperlink_target_types(self.version, paragraph).unwrap_or_default().into_iter()
            .find(|(bytes, _)| bytes.start == start.byte).map_or(0, |(_, target_type)| target_type)
    }

    /// The 여는 방법 of the link that starts at `start` in a body paragraph (0 현재 탭으로, 1 새 탭으로,
    /// 2 새 창으로; 0 when unknown).
    pub(crate) fn link_open_at(&self, start: jueony_editor_native::StoryPosition) -> u8 {
        let jueony_editor_native::DocumentSourceLocation::Body(paragraph) = start.paragraph else { return 0 };
        self.editor.body_hyperlink_opens(self.version, paragraph).unwrap_or_default().into_iter()
            .find(|(bytes, _)| bytes.start == start.byte).map_or(0, |(_, open)| u8::try_from(open.min(2)).unwrap_or(0))
    }

    /// This document saved in `format`, for 새 문서 만들기's new file.
    pub(crate) fn document_bytes(&self, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.editor.encode_document(self.version, format)
    }

    /// Where the body bookmark `name` stands, for a link to it.
    pub(crate) fn body_bookmark_story_position(&self, name: &str) -> Option<jueony_editor_native::StoryPosition> {
        let bookmarks = self.editor.body_bookmarks(self.version).ok()?;
        let mark = bookmarks.into_iter().find(|mark| mark.name == name)?;
        Some(jueony_editor_native::StoryPosition {
            paragraph: jueony_editor_native::DocumentSourceLocation::Body(mark.position.paragraph), byte: mark.position.byte,
        })
    }

    /// 도형: a 가로 글상자 (kind 0) or 직사각형 (kind 1) in front of the text, its corner at the
    /// body caret. Hangul draws it by dragging; a click there gives its default size.
    pub(crate) fn insert_shape(&mut self, kind: u8, text: &str) -> Result<(), DocumentError> {
        if let Some(done) = self.insert_cell_shape(kind, text) {
            return done;
        }
        let (version, at) = self.body_insertion()?;
        // 문단 띠 (8) is Hangul's band: a black bar 100% of the paragraph wide and 300 HWPUNIT
        // (1.06 mm) tall at the paragraph's top left corner. The engine keeps the body width it
        // was made with as the box's own size, as Hangul does.
        if kind == 8 {
            let (_, _, setup) = self.current_page_setup()?;
            let paper = match setup.orientation {
                jueony_editor_native::PageOrientation::Portrait => setup.paper_width.0,
                _ => setup.paper_height.0,
            };
            let width = paper.saturating_sub(setup.margins.left.0 + setup.margins.gutter.0 + setup.margins.right.0);
            let size = (PageLength(width), PageLength(PARAGRAPH_BAND_HEIGHT));
            let updated = self.editor.insert_shape(version, at, 8, size, (PageLength(0), PageLength(0)), "")?;
            self.cancel_pending_input();
            self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
            return Ok(());
        }
        let size = match kind {
            0 => (PageLength(17008), PageLength(5669)),
            7 => (PageLength(5669), PageLength(17008)),
            // A straight line lies flat; its height is the line's rise.
            3 => (PageLength(11339), PageLength(0)),
            _ => (PageLength(11339), PageLength(8504)),
        };
        // Page DIPs (1/96 inch) to 1/7200 inch.
        let unit = |dips: f64| PageLength((dips.max(0.0) * 75.0).round() as u32);
        let offset = match self.editor.caret_rect(version, at) {
            // A shape starts just below the caret line so it does not cover the text there.
            Ok(caret) => (unit(caret.x), unit(caret.y + caret.height + 4.0)),
            // A paragraph that already holds a shape has no measured caret: the new shape goes 5 mm
            // below the last one inserted in this document, or at the body corner.
            Err(_) => match LAST_SHAPE.get().filter(|(document, _)| *document == version.document) {
                Some((_, (x, bottom))) => (PageLength(x), PageLength(bottom + 1417)),
                None => {
                    let (_, _, setup) = self.current_page_setup()?;
                    (PageLength(setup.margins.left.0 + setup.margins.gutter.0), PageLength(setup.margins.top.0 + setup.margins.header.0))
                }
            },
        };
        let updated = self.editor.insert_shape(version, at, kind, size, offset, text)?;
        LAST_SHAPE.set(Some((version.document, (offset.0.0, offset.1.0 + size.1.0))));
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
        Ok(())
    }

    /// 문단 첫 글자 장식: the caret paragraph's first letter moves into a borderless box
    /// `lines` lines tall at the paragraph's corner, and the text wraps beside it. The box is
    /// placed on the paper, so it stays where it is when lines are added above the paragraph.
    pub(crate) fn insert_drop_cap(&mut self, lines: u8) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let start = TextPosition { paragraph: at.paragraph, byte: 0 };
        let text = self.editor.paragraph(version, at.paragraph)?.to_owned();
        let first = text.chars().next().filter(|first| !first.is_whitespace() && !first.is_control()).ok_or(DocumentError::InvalidRange)?;
        // Page DIPs (1/96 inch) to 1/7200 inch; the box is as tall as the lines it spans.
        let corner = self.editor.caret_rect(version, start)?;
        let line = corner.height * 75.0;
        let height = (line * f64::from(lines.clamp(2, 3)) * 1.3).round() as u32;
        let width = if first.is_ascii() { height * 11 / 20 } else { height * 17 / 20 };
        let updated = self.editor.insert_shape(
            version, start, 9, (PageLength(width.max(600)), PageLength(height.max(600))),
            (PageLength((corner.x.max(0.0) * 75.0).round() as u32), PageLength((corner.y.max(0.0) * 75.0).round() as u32)), &first.to_string(),
        )?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: start }));
        Ok(())
    }

    /// 양식 개체 menu: a form object of `kind` (Hangul's menu order) at the body caret.
    pub(crate) fn insert_form_object(&mut self, kind: u8) -> Result<(), DocumentError> {
        if let Some(done) = self.put_in_cell(|_| jueony_editor_native::text_format::StoryObject::Form { kind }) {
            return done;
        }
        let (version, at) = self.body_insertion()?;
        let updated = self.editor.insert_form_object(version, at, kind)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
        Ok(())
    }

    /// 덧말 넣기: `ruby` in place of the selection, or at the caret; the caret goes after it.
    pub(crate) fn insert_ruby(&mut self, ruby: &jueony_editor_native::BodyRuby) -> Result<(), DocumentError> {
        if self.active_cell_view().is_some() {
            return Err(DocumentError::InvalidRange);
        }
        // Hangul 2024 puts 덧말 in table cells too (12-14): in place of the cell's block, or at
        // its caret, which stays at the 덧말.
        if let Some(cell) = self.cell_focus {
            let bytes = self.active_selection()?.unwrap_or(cell.caret.byte..cell.caret.byte);
            let range = jueony_editor_native::CellTextRange { paragraph: cell.caret.paragraph, bytes };
            let (version, at) = self.editor.insert_cell_ruby(self.version, range, ruby)?;
            self.cancel_pending_input();
            self.publish_cell_caret(version, at);
            // As in the body, the caret is right after the 덧말 it put in.
            self.set_ruby_side(true);
            return Ok(());
        }
        let version = self.text_snapshot()?.version;
        let paragraph = self.caret.paragraph;
        let bytes = self.selected_bytes()?.unwrap_or(self.caret.byte..self.caret.byte);
        let updated = self.editor.insert_ruby(version, TextRange { paragraph, bytes: bytes.clone() }, ruby)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph, byte: bytes.start } }));
        // Hangul leaves the caret right after the 덧말 it puts in.
        self.set_ruby_side(true);
        Ok(())
    }

    /// The 덧말 at the body caret (Hangul's 덧말 고치기 takes the one right after the caret).
    pub(crate) fn ruby_at_caret(&self) -> Option<jueony_editor_native::BodyRuby> {
        if self.active_cell_view().is_some() || self.active_selection().ok().flatten().is_some_and(|bytes| !bytes.is_empty()) {
            return None;
        }
        if let Some(cell) = self.cell_focus {
            let rubies = self.editor.cell_rubies(self.version, cell.caret.paragraph).ok()?;
            return rubies.into_iter().find(|(at, _)| at.byte == cell.caret.byte).map(|(_, ruby)| ruby);
        }
        let rubies = self.editor.body_rubies(self.version, self.caret.paragraph).ok()?;
        rubies.into_iter().find(|(at, _)| *at == self.caret).map(|(_, ruby)| ruby)
    }

    /// The block 덧말 넣기 offers as its 본말: the body selection, or the block in a cell.
    pub(crate) fn ruby_main_text(&self) -> Option<String> {
        let Some(cell) = self.cell_focus else { return self.selected_body_text() };
        let bytes = self.active_selection().ok()??;
        self.editor.cell_paragraph(self.version, cell.caret.paragraph).ok()?.get(bytes).map(str::to_owned)
    }

    /// 적용할 스타일 for 덧말 넣기: every style of the document, paragraph and character alike,
    /// in ID order (Hangul stores the chosen one's ID).
    pub(crate) fn ruby_styles(&self) -> Vec<(u16, String)> {
        let mut styles: Vec<(u16, String)> = self.editor.paragraph_style_declarations(self.version).unwrap_or_default().into_iter()
            .chain(self.editor.character_style_declarations(self.version).unwrap_or_default())
            .map(|(id, name)| (u16::from(id), name))
            .collect();
        styles.sort_by_key(|(id, _)| *id);
        styles.dedup_by_key(|(id, _)| *id);
        styles
    }

    /// 덧말 고치기 (`Some`) or 덧말 지우기 (`None`) for the 덧말 at the caret.
    pub(crate) fn change_ruby(&mut self, ruby: Option<&jueony_editor_native::BodyRuby>) -> Result<(), DocumentError> {
        if self.ruby_at_caret().is_none() {
            return Err(DocumentError::InvalidRange);
        }
        if let Some(cell) = self.cell_focus {
            let (version, at) = self.editor.change_cell_ruby(self.version, cell.caret, ruby)?;
            self.cancel_pending_input();
            // 고치기 leaves the caret at the 덧말; 지우기 after its 본말.
            self.publish_cell_caret(version, if ruby.is_some() { cell.caret } else { at });
            if ruby.is_some() {
                self.set_ruby_side(true);
            }
            return Ok(());
        }
        let version = self.text_snapshot()?.version;
        let (updated, caret) = self.editor.change_ruby(version, self.caret, ruby)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        if ruby.is_some() {
            self.set_ruby_side(true);
        }
        Ok(())
    }

    /// 주석 모양: the caret section's 각주 모양 and 미주 모양, that section and the section count.
    pub(crate) fn note_shapes(&self) -> Option<(jueony_editor_native::NoteShape, jueony_editor_native::NoteShape, usize, usize)> {
        let section = self.caret.paragraph.section;
        let footnote = self.editor.note_shape(self.version, section, false).ok().flatten()?;
        let endnote = self.editor.note_shape(self.version, section, true).ok().flatten()?;
        let count = (0..).take_while(|&index| self.editor.paragraph(self.version, Paragraph { section: index, index: 0 }).is_ok()).count();
        Some((footnote, endnote, section, count.max(1)))
    }

    /// 주석 모양 설정 — each change for a section or the whole document (`None`), 각주 or 미주 —
    /// as one undo step; true when something changed.
    pub(crate) fn set_note_shapes(
        &mut self, changes: &[(Option<usize>, bool, jueony_editor_native::NoteShape)],
    ) -> Result<bool, DocumentError> {
        let version = self.version;
        let updated = self.editor.set_note_shapes(version, changes)?;
        if updated == version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: self.caret }));
        Ok(true)
    }

    /// 주석 모양의 적용 범위 새 구역으로: splits the section at the body caret and gives the new
    /// section both tabs' shapes, as one undo step; the caret goes to the new section's start.
    pub(crate) fn set_note_shapes_in_new_section(
        &mut self, footnote: &jueony_editor_native::NoteShape, endnote: &jueony_editor_native::NoteShape,
    ) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let receipt = self.editor.insert_section_break_with_note_shapes(version, at, footnote, endnote)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }

    /// 새 번호로 시작: restarts `kind` numbering at `start` from the body caret.
    pub(crate) fn insert_new_number(&mut self, kind: u8, start: u16) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let updated = self.editor.insert_new_number(version, at, kind, start)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
        Ok(())
    }

    /// Form objects on the shown page: [x, y, width, height] in page DIPs, kind, label, checked.
    pub(crate) fn form_marks(&self) -> Vec<([f32; 4], u8, String, bool)> {
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        let mut marks = self.editor.form_marks(self.version, shown).unwrap_or_default();
        // 교정 부호 ride along as kind 100 and up, drawn round their text while 보기 > 교정 부호 is on.
        if crate::hangul_chrome::view_flag("교정 부호") {
            marks.extend(self.proof_mark_bounds(Some(shown)).into_iter().map(|(_, bounds, kind, text)| (bounds, 100 + kind, text, false)));
        }
        marks
    }

    /// Each 교정 부호 on page `shown` (every page when none) whose text lies on one line: its
    /// page, box and kind.
    pub(crate) fn proof_mark_bounds(&self, shown: Option<u32>) -> Vec<(u32, [f32; 4], u8, String)> {
        let mut found = Vec::new();
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() || found.len() > 256 {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                if self.editor.paragraph(self.version, paragraph).is_err() {
                    break;
                }
                let Ok(marks) = self.editor.body_proof_marks(self.version, paragraph) else { break };
                for (bytes, kind, text) in marks {
                    if kind >= 14 {
                        self.more_proof_marks(paragraph, bytes, kind, &text, shown, &mut found);
                        continue;
                    }
                    let at = |byte: usize| self.editor.caret_rect(self.version, TextPosition { paragraph, byte }).ok();
                    let (Some(start), Some(end)) = (at(bytes.start), at(bytes.end)) else { continue };
                    if shown.is_some_and(|shown| start.page_index != shown) || end.page_index != start.page_index || (start.y - end.y).abs() > 0.5 {
                        continue;
                    }
                    found.push((start.page_index, [start.x as f32 - 1.0, start.y as f32, (end.x - start.x) as f32 + 2.0, start.height as f32], kind, text));
                }
            }
        }
        found
    }

    /// The marks from kind 14 on. Each line of the marked text gets its own box, 줄 이음표 and
    /// 줄 서로 바꿈표 one over the lines they join; the second part of a two-part mark and the
    /// distances of 자리 옮김표 go along in page DIPs.
    fn more_proof_marks(
        &self, paragraph: Paragraph, bytes: Range<usize>, kind: u8, text: &str, shown: Option<u32>,
        found: &mut Vec<(u32, [f32; 4], u8, String)>,
    ) {
        let Ok(whole) = self.editor.paragraph(self.version, paragraph) else { return };
        let (Some(before), Some(marked)) = (whole.get(..bytes.start), whole.get(bytes.clone())) else { return };
        let start = before.chars().count();
        let count = marked.chars().count();
        let place = [paragraph.section, paragraph.index];
        let Ok(lines) = self.editor.place_boxes(self.version, &place, start, start + count) else { return };
        let lines: Vec<(u32, [f32; 4])> = lines.into_iter().filter(|(page, _)| shown.is_none_or(|shown| shown == *page)).collect();
        let Some(&(page, [left, top, right, height])) = lines.first() else { return };
        let boxed = |[left, top, right, height]: [f32; 4]| [left - 1.0, top, right - left + 2.0, height];
        match kind {
            15 | 17 => {
                let same = lines.iter().filter(|(at, _)| *at == page);
                let (mut x, mut far, mut bottom) = (left, right, top + height);
                for (_, [l, t, r, h]) in same {
                    x = x.min(*l);
                    far = far.max(*r);
                    bottom = bottom.max(t + h);
                }
                found.push((page, boxed([x, top, far, bottom - top]), kind, format!("{height}")));
            }
            16 => {
                let second = text.parse::<usize>().unwrap_or(0).min(count);
                let split = self.editor.place_boxes(self.version, &place, start + count - second, start + count - second).ok()
                    .and_then(|boxes| boxes.first().map(|(_, [x, ..])| *x)).unwrap_or((left + right) / 2.0);
                found.push((page, boxed([left, top, right, height]), kind, format!("{}", split - left + 1.0)));
            }
            18 | 19 => {
                let mut numbers = text.split(',').map(|part| part.parse::<f32>().unwrap_or(0.0) / 75.0);
                let (from, distance) = (numbers.next().unwrap_or(0.0), numbers.next().unwrap_or(0.0));
                for (at, line) in &lines {
                    found.push((*at, boxed(*line), kind, format!("{from},{distance}")));
                }
            }
            _ => {
                for (index, (at, line)) in lines.iter().enumerate() {
                    found.push((*at, boxed(*line), kind, if index == 0 { text.to_owned() } else { String::new() }));
                }
            }
        }
    }

    /// How many characters the second part of the selected text has for 자리 바꿈표 (`kind` 16:
    /// divided at the space nearest the middle) and 줄 서로 바꿈표 (17: from the second line on).
    pub(crate) fn proof_mark_second_part(&self, kind: u8) -> Option<usize> {
        let (range, text) = self.selected_body_range()?;
        let chars: Vec<char> = text.chars().collect();
        if kind == 16 {
            let middle = chars.len() / 2;
            let space = (1..chars.len().saturating_sub(1)).filter(|&at| chars[at].is_whitespace()).min_by_key(|&at| at.abs_diff(middle));
            let at = space.map_or(middle, |at| at + 1);
            return (at > 0 && at < chars.len()).then(|| chars.len() - at);
        }
        let whole = self.editor.paragraph(self.version, range.paragraph).ok()?;
        let start = whole.get(..range.bytes.start)?.chars().count();
        let place = [range.paragraph.section, range.paragraph.index];
        let line = |at: usize| self.editor.place_boxes(self.version, &place, start + at, start + at).ok()
            .and_then(|boxes| boxes.first().map(|(page, [_, top, ..])| (*page, *top)));
        let first = line(0)?;
        (1..chars.len()).find(|&at| line(at).is_some_and(|here| here.0 != first.0 || (here.1 - first.1).abs() > 0.5))
            .map(|at| chars.len() - at)
    }

    /// 교정 부호: marks the selected body text with proofreading mark `kind` (0: 뺌표).
    pub(crate) fn insert_proof_mark(&mut self, kind: u8, text: &str) -> Result<(), DocumentError> {
        // Caret marks (9 and up) sit at the caret; the others cover the selection.
        let range = if matches!(kind, 9..=13) {
            let (at, _) = self.text_before_caret().ok_or(DocumentError::InvalidRange)?;
            TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte }
        } else {
            self.selected_body_range().ok_or(DocumentError::InvalidRange)?.0
        };
        let version = self.text_snapshot()?.version;
        let caret = TextPosition { paragraph: range.paragraph, byte: range.bytes.end };
        let updated = self.editor.insert_proof_mark(version, range, kind, text)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// Control codes on the shown page, placed at their caret, for 보기 > 조판 부호.
    pub(crate) fn control_mark_positions(&self) -> Vec<([f32; 3], String)> {
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        let Ok(marks) = self.editor.control_marks(self.version) else { return Vec::new() };
        let mut placed: Vec<([f32; 3], String)> = Vec::new();
        for (at, name) in marks {
            let Ok(rect) = self.editor.caret_rect(self.version, at) else { continue };
            if rect.page_index != shown {
                continue;
            }
            let spot = [rect.x as f32, rect.y as f32, rect.height as f32];
            // Codes at the same place read as one run, e.g. [구역 나누기][단 정의].
            match placed.iter_mut().find(|(existing, _)| existing == &spot) {
                Some((_, label)) => label.push_str(&format!("[{name}]")),
                None => placed.push((spot, format!("[{name}]"))),
            }
        }
        placed
    }

    /// Border edges of every cell of the tables on the shown page.
    pub(crate) fn cell_edge_styles(&self) -> Vec<(jueony_editor_native::TableAddress, u16, u16, [bool; 4])> {
        let Some(page) = self.page() else { return Vec::new() };
        let mut tables: Vec<jueony_editor_native::TableAddress> = Vec::new();
        for cell in page.table_cells.iter().chain(&page.merged_cells) {
            if !tables.contains(&cell.table) {
                tables.push(cell.table);
            }
        }
        tables.into_iter().flat_map(|table| {
            self.editor.table_cell_edges(self.version, table).ok().flatten().unwrap_or_default()
                .into_iter().map(move |(row, column, edges)| (table, row, column, edges))
        }).collect()
    }

    /// The whole body as plain text, for 원고지's 현재 문서에서 내용을 가져다 채움.
    pub(crate) fn body_plain_text(&self) -> Option<String> {
        // Each paragraph of the body in order; objects and tables carry no plain text.
        let end = self.editor.body_document_edge(self.version, true)?;
        let mut lines: Vec<String> = Vec::new();
        for section in 0..=end.paragraph.section {
            let last = (section == end.paragraph.section).then_some(end.paragraph.index);
            for index in 0.. {
                if last.is_some_and(|last| index > last) {
                    break;
                }
                match self.editor.paragraph(self.version, Paragraph { section, index }) {
                    Ok(text) => lines.push(text.to_owned()),
                    Err(_) if last.is_some() => {}
                    Err(_) => break,
                }
            }
        }
        let text = lines.join("\n");
        (!text.trim().is_empty()).then_some(text)
    }

    /// Tables on the shown page ruled in a colour other than black (a 원고지).
    pub(crate) fn table_line_colors(&self) -> Vec<(jueony_editor_native::TableAddress, [u8; 3])> {
        let Some(page) = self.page() else { return Vec::new() };
        let mut out: Vec<(jueony_editor_native::TableAddress, [u8; 3])> = Vec::new();
        let mut seen: Vec<jueony_editor_native::TableAddress> = Vec::new();
        for cell in page.table_cells.iter().chain(&page.merged_cells) {
            if seen.contains(&cell.table) {
                continue;
            }
            seen.push(cell.table);
            if let Ok(Some(color)) = self.editor.table_line_color(self.version, cell.table) {
                out.push((cell.table, color));
            }
        }
        out
    }

    /// The caret's body paragraph on the shown page: its top and bottom in page DIPs, cut to the
    /// page when it runs over from or onto another.
    pub(crate) fn caret_paragraph_extent(&self) -> Option<(f64, f64)> {
        if self.cell_focus.is_some() {
            return None;
        }
        let shown = self.page()?;
        let paragraph = self.caret.paragraph;
        let length = self.editor.paragraph(self.version, paragraph).ok()?.len();
        let at = |byte: usize| self.editor.caret_rect(self.version, TextPosition { paragraph, byte }).ok();
        let (first, last) = (at(0)?, at(length)?);
        if last.page_index < shown.index || first.page_index > shown.index {
            return None;
        }
        let top = if first.page_index == shown.index { first.y } else { 0.0 };
        let bottom = if last.page_index == shown.index { last.y + last.height } else { shown.size.height };
        Some((top, bottom))
    }

    /// The fonts the text on the first pages asks for (up to 30 pages, to keep opening quick).
    pub(crate) fn used_font_names(&self) -> Vec<String> {
        let count = self.page_count().unwrap_or(0).min(30);
        let Ok(layout) = self.editor.page_layout(self.version, 0..count) else { return Vec::new() };
        let mut names: Vec<String> = Vec::new();
        for run in layout.pages.iter().flat_map(|page| &page.text) {
            if !run.text.trim().is_empty() && !names.contains(&run.font_family) {
                names.push(run.font_family.clone());
            }
        }
        names
    }

    /// 빈 쪽 없이 이어서 인쇄: the pages in `pages` with no text, table, picture or equation on them.
    pub(crate) fn blank_pages(&self, pages: std::ops::Range<u32>) -> Vec<u32> {
        let Ok(layout) = self.editor.page_layout(self.version, pages) else { return Vec::new() };
        layout.pages.iter().filter(|page| {
            page.text.iter().all(|run| run.text.trim().is_empty()) && page.tables.is_empty()
                && page.pictures.is_empty() && page.equations.is_empty()
        }).map(|page| page.index).collect()
    }

    /// 개체 설명문 표시: the description of the picture at page point (x, y), the topmost first.
    pub(crate) fn object_description_at(&self, x: f64, y: f64) -> Option<String> {
        let page = self.page()?;
        page.pictures.iter().rev()
            .filter(|picture| {
                let bounds = picture.bounds;
                (bounds.x..=bounds.x + bounds.width).contains(&x) && (bounds.y..=bounds.y + bounds.height).contains(&y)
            })
            .find_map(|picture| self.editor.body_object_description(self.version, picture.owner?))
    }

    /// 편집 영역에서 마우스로 가리키면 설명 표시: the web address of the link at page point (x, y).
    pub(crate) fn hyperlink_at(&self, x: f64, y: f64) -> Option<String> {
        let page = self.page()?.index;
        let at = self.editor.hit_test_body(self.version, page, x, y).ok()??;
        let links = self.editor.body_hyperlinks(self.version, at.paragraph).ok()?;
        links.into_iter().find(|(bytes, _)| bytes.contains(&at.byte)).map(|(_, uri)| uri)
    }

    /// For 인쇄's 누름틀 안내문, 메모 and 교정 부호: every empty field's prompt, memo and mark, with its page.
    pub(crate) fn print_marks(&self, guides: bool, memos: bool, proofs: bool) -> Vec<crate::print_extras::PrintMark> {
        use crate::print_extras::PrintMark;
        let mut marks = Vec::new();
        if guides {
            for (at, text) in self.editor.empty_field_guides(self.version).unwrap_or_default() {
                if let Ok(rect) = self.editor.caret_rect(self.version, at) {
                    marks.push(PrintMark::FieldGuide { page: rect.page_index, at: [rect.x as f32, rect.y as f32, rect.height as f32], text });
                }
            }
        }
        if memos {
            marks.extend(self.memo_print_marks());
        }
        if proofs {
            for (page, bounds, kind, text) in self.proof_mark_bounds(None) {
                marks.push(PrintMark::Proof { page, bounds, kind, text });
            }
        }
        marks
    }

    /// Empty 누름틀 on the shown page with their prompt text, placed at the field's caret.
    pub(crate) fn field_guide_marks(&self) -> Vec<([f32; 3], String)> {
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        let Ok(guides) = self.editor.empty_field_guides(self.version) else { return Vec::new() };
        guides.into_iter().filter_map(|(at, guide)| {
            let rect = self.editor.caret_rect(self.version, at).ok()?;
            (rect.page_index == shown).then(|| ([rect.x as f32, rect.y as f32, rect.height as f32], guide))
        }).collect()
    }

    /// Where each body paragraph ends on the shown page (x, y, height in page DIPs), for
    /// 보기 > 문단 부호. Stops after a few thousand paragraphs so paint stays quick.
    pub(crate) fn paragraph_end_marks(&self) -> Vec<[f32; 3]> {
        const LIMIT: usize = 4000;
        let Some(shown) = self.page().map(|page| page.index) else { return Vec::new() };
        let mut marks = Vec::new();
        let mut visited = 0;
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                visited += 1;
                if visited > LIMIT {
                    return marks;
                }
                let end = TextPosition { paragraph, byte: text.len() };
                if let Ok(rect) = self.editor.caret_rect(self.version, end) {
                    if rect.page_index == shown {
                        marks.push([rect.x as f32, rect.y as f32, rect.height as f32]);
                    } else if rect.page_index > shown {
                        return marks;
                    }
                }
            }
        }
        marks
    }
}

/// Up to twelve characters either side of the match, on one line.
fn context(text: &str, bytes: std::ops::Range<usize>) -> String {
    let (Some(before), Some(found), Some(after)) = (text.get(..bytes.start), text.get(bytes.clone()), text.get(bytes.end..)) else {
        return String::new();
    };
    let before: String = before.chars().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect();
    let after: String = after.chars().take(12).collect();
    format!("{before}[{found}]{after}").replace(['\r', '\n', '\t'], " ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn context_marks_the_match_and_trims_long_neighbours() {
        assert_eq!(super::context("hello abc world", 6..9), "hello [abc] world");
        let long = "가".repeat(20) + "찾기" + &"나".repeat(20);
        let start = "가".repeat(20).len();
        let shown = super::context(&long, start..start + "찾기".len());
        assert_eq!(shown, "가".repeat(12) + "[찾기]" + &"나".repeat(12));
    }
}

#[cfg(test)]
mod hanja_word_tests {
    use super::*;

    #[test]
    fn a_registered_word_before_the_caret_is_found() {
        let mut preview = Preview::new().unwrap();
        for ch in "우리 한국".chars() {
            assert!(preview.insert_character(ch));
        }
        assert_eq!(preview.hangul_word_before_caret().as_deref(), Some("한국"));
        let mut words = crate::hanja_words::HanjaWords::default();
        assert!(preview.hanja_word_target(&words).is_none(), "nothing registered");
        words.add("한국", "韓國");
        let (range, hangul, written) = preview.hanja_word_target(&words).expect("the registered word");
        assert_eq!((hangul.as_str(), written), ("한국", vec!["韓國".to_owned()]));
        assert_eq!(range.bytes, "우리 ".len().."우리 한국".len());
        // The dictionary knows longer words: 대한민국 before the caret.
        let mut other = Preview::new().unwrap();
        for ch in "우리 대한민국".chars() {
            assert!(other.insert_character(ch));
        }
        let (found, hangul, written) = other.hanja_dictionary_target().expect("a dictionary word");
        assert_eq!((found.bytes, hangul.as_str()), ("우리 ".len().."우리 대한민국".len(), "대한민국"));
        assert!(written.contains(&"大韓民國".to_owned()));
        assert_eq!(preview.replace_body_range(range, "韓國"), Ok(()));
        assert_eq!(preview.editor.paragraph(preview.version, preview.caret.paragraph).unwrap(), "우리 韓國");
    }
}

#[cfg(test)]
mod label_sheet_tests {
    use super::*;

    #[test]
    fn a_label_sheet_builds_pages_and_stays_saveable() {
        let mut preview = Preview::new().unwrap();
        let size = (PageLength(28346), PageLength(19488));
        let paper = (PageLength(59528), PageLength(84188));
        let built = preview.build_label_sheet(paper, (PageLength(1417), PageLength(2835)), 2, 4, size, 1);
        assert_eq!(built, Ok(()));
        assert!(preview.recovery_snapshot(preview.document_version()).is_ok(), "one page");
        let edges = preview.cell_edge_styles();
        assert!(!edges.is_empty() && edges.iter().all(|(_, _, _, sides)| *sides == [false; 4]), "{edges:?}");
        let added = preview.add_label_page();
        assert_eq!(added, Ok(()));
        assert!(preview.recovery_snapshot(preview.document_version()).is_ok(), "two pages");
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    use jueony_editor_native::PageSimpleShape;

    #[test]
    fn a_text_box_and_a_rectangle_are_drawn_after_insertion() {
        for kind in [0, 1, 2, 3, 4, 5, 6, 7] {
            let mut preview = Preview::new().unwrap();
            preview.insert_character('가');
            assert_eq!(preview.insert_shape(kind, if matches!(kind, 0 | 7) { "상자" } else { "" }), Ok(()));
            let page = preview.page().unwrap();
            assert!(match kind {
                0 => !page.text_boxes.is_empty(),
                7 => page.text.iter().any(|run| run.text == "상"),
                1 => page.basic_rectangle.is_some(),
                2 => matches!(page.simple_shapes.as_slice(), [PageSimpleShape::Ellipse { .. }]),
                3 => matches!(page.simple_shapes.as_slice(), [PageSimpleShape::Line { .. }]),
                _ => matches!(page.simple_shapes.as_slice(), [PageSimpleShape::Path { .. }]),
            }, "{kind} {:?}", page.simple_shapes);
        }
        let mut both = Preview::new().unwrap();
        both.insert_character('가');
        assert_eq!(both.insert_shape(1, ""), Ok(()));
        assert_eq!(both.insert_shape(0, "상자"), Ok(()), "a text box beside a rectangle");
        let page = both.page().unwrap();
        assert!(!page.text_boxes.is_empty() && page.basic_rectangle.is_some(), "both shapes are drawn");
    }
}

#[cfg(test)]
mod proof_mark_tests {
    use super::*;

    #[test]
    fn a_delete_mark_is_drawn_and_its_line_stays_editable() {
        let mut preview = Preview::new().unwrap();
        for ch in "교정 부호".chars() {
            preview.insert_character(ch);
        }
        let paragraph = Paragraph { section: 0, index: 0 };
        preview.select_found_range(&TextRange { paragraph, bytes: 0..6 });
        assert_eq!(preview.insert_proof_mark(0, ""), Ok(()));
        let marks = preview.editor.body_proof_marks(preview.version, paragraph);
        let caret = preview.editor.caret_rect(preview.version, TextPosition { paragraph, byte: 0 }).map(|_| ());
        assert!(preview.form_marks().iter().any(|mark| mark.1 == 100), "the mark is drawn");
        let end = TextPosition { paragraph, byte: preview.editor.paragraph(preview.version, paragraph).unwrap().len() };
        let split = preview.editor.split_paragraph(preview.version, end).map(|_| ());
        assert_eq!(split, Ok(()), "Enter after a marked run");
    }
}

/// The body block as 한글로 바꾸기 found it: each paragraph, its text, the part in the block and
/// the byte offsets with a control just before them.
pub(crate) struct HangulConversionSource {
    version: DocumentVersion,
    block: ConversionBlock,
    /// Every paragraph the block reaches, in text order; for a block in a table the first is the
    /// block's own paragraph.
    paragraphs: Vec<jueony_editor_native::ConversionParagraph>,
}

/// Where a 한글로 바꾸기 block lies, to put it back over the converted text.
enum ConversionBlock {
    Body { start: TextPosition, end: TextPosition, backward: bool },
    /// A block in a table, with the cell view it was made in and, for a text block, its caret
    /// and anchor bytes.
    Cell {
        span: jueony_editor_native::CellConversionSpan,
        location: Option<(CellTablePath, CellViewLocation)>,
        focus: Option<CellFocus>,
        ends: Option<(usize, usize)>,
        /// A text block's paragraph and the byte its end is at.
        end: Option<(jueony_editor_native::ConversionPlace, usize)>,
    },
}

impl HangulConversionSource {
    /// The replacements and where the block's end moves, asking `choose` in text order.
    pub(crate) fn plan(
        &self, options: crate::hangul_conversion::Options, choose: &mut dyn FnMut(char, &[char]) -> Option<char>,
    ) -> (Vec<jueony_editor_native::StoryCharacterReplacement>, usize) {
        self.plan_with(&mut |text, range, breaks| crate::hangul_conversion::plan(text, range, breaks, options, choose))
    }

    /// 간체/번체 바꾸기's replacements and where the block's end moves.
    pub(crate) fn plan_chinese(&self, traditional: bool) -> (Vec<jueony_editor_native::StoryCharacterReplacement>, usize) {
        self.plan_with(&mut |text, range, _| crate::chinese_conversion::plan(text, range, traditional))
    }

    /// Each paragraph's part of the block through `plan` (text, the block's bytes, the control
    /// offsets), as replacements in text order, and where the block's end goes in its paragraph
    /// (the body block's last paragraph, or the cell paragraph of a block in a table).
    fn plan_with(
        &self, plan: &mut dyn FnMut(&str, std::ops::Range<usize>, &[usize]) -> Vec<(std::ops::Range<usize>, String)>,
    ) -> (Vec<jueony_editor_native::StoryCharacterReplacement>, usize) {
        let (end_place, mut end_byte) = match &self.block {
            ConversionBlock::Body { end, .. } => (Some(jueony_editor_native::ConversionPlace::Body(end.paragraph)), end.byte),
            ConversionBlock::Cell { end, .. } => match end {
                Some((place, byte)) => (Some(place.clone()), *byte),
                None => (None, 0),
            },
        };
        let block_end = end_byte;
        let mut replacements = Vec::new();
        for paragraph in &self.paragraphs {
            let ends_block = end_place.as_ref() == Some(&paragraph.place);
            for (bytes, new) in plan(&paragraph.text, paragraph.bytes.clone(), &paragraph.breaks) {
                if ends_block && bytes.start <= block_end {
                    end_byte = end_byte + new.len() - bytes.len();
                }
                replacements.push(jueony_editor_native::StoryCharacterReplacement { place: paragraph.place.clone(), bytes, text: new });
            }
        }
        (replacements, end_byte)
    }
}

#[cfg(test)]
mod hangul_conversion_tests {
    use super::*;
    use crate::hangul_conversion::Options;

    /// 한글로 바꾸기 through the preview on the fixture Hangul 2024 converted on 12-14: paragraph n
    /// with 표시 방식 한글 or 漢字(한글), 金 answered with its first reading (금) and 李 cancelled.
    /// Jueony asks for the same Hanja, writes the same text, keeps the block over it, and one
    /// 되돌리기 brings each paragraph back.
    #[test]
    fn the_block_converts_as_hangul_did_and_undoes_at_once() {
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join("hanja.hwpx");
        std::fs::write(&file, include_bytes!("../../tests/fixtures/hanja-hangul-source.hwpx")).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(file).unwrap();
        let mut hangul = jueony_editor_native::open();
        let theirs = hangul.open_document(include_bytes!("../../tests/fixtures/hanja-hangul-hangul.hwpx")).unwrap();
        let forms = [false, true, true, false, true, false, true, false, true];
        for (index, &bracket) in forms.iter().enumerate() {
            let paragraph = Paragraph { section: 0, index: index + 1 };
            let before = preview.editor.paragraph(preview.version, paragraph).unwrap().to_owned();
            preview.select_found_range(&TextRange { paragraph, bytes: 0..before.len() });
            let mut asked = Vec::new();
            let mut choose = |hanja: char, readings: &[char]| {
                asked.push(hanja);
                (hanja == '金').then(|| readings[0])
            };
            let converted = preview.convert_selected_to_hangul(Options { bracket, ..Options::DEFAULT }, &mut choose);
            assert_eq!(converted, Ok(true), "paragraph {}", index + 1);
            let want = hangul.paragraph(theirs, paragraph).unwrap();
            assert_eq!(preview.editor.paragraph(preview.version, paragraph).unwrap(), want, "paragraph {}", index + 1);
            if index + 1 >= 7 && index + 1 <= 8 {
                assert_eq!(asked, ['金', '李', '金']);
            } else {
                assert!(asked.is_empty(), "paragraph {}: {asked:?}", index + 1);
            }
            assert_eq!(preview.character_conversion_span().map(|(start, end)| (start.byte, end.byte)), Some((0, want.len())));
            preview.restore_history(false);
            assert_eq!(preview.editor.paragraph(preview.version, paragraph).unwrap(), before, "paragraph {}", index + 1);
            preview.restore_history(true);
            assert_eq!(preview.editor.paragraph(preview.version, paragraph).unwrap(), want);
        }
        // Without a Hanja in the block nothing changes.
        let paragraph = Paragraph { section: 0, index: 1 };
        preview.select_found_range(&TextRange { paragraph, bytes: 0..6 });
        assert_eq!(preview.convert_selected_to_hangul(Options::DEFAULT, &mut |_, _| None), Ok(false));
    }

    /// 漢字(한글) on 앞 大韓[民國]人 뒤 with 民國 in a 누름틀, as Hangul 2024 did on 12-18: the
    /// 누름틀's end cuts the Hanja word too, so 人 gets its own bracket.
    #[test]
    fn a_field_end_cuts_the_bracketed_word_as_in_hangul() {
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join("field.hwpx");
        std::fs::write(&file, include_bytes!("../../tests/fixtures/hanja-hangul-field-end-source.hwpx")).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(file).unwrap();
        let mut hangul = jueony_editor_native::open();
        let theirs = hangul.open_document(include_bytes!("../../tests/fixtures/hanja-hangul-field-end-hangul.hwpx")).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let before = preview.editor.paragraph(preview.version, paragraph).unwrap().to_owned();
        preview.select_found_range(&TextRange { paragraph, bytes: 0..before.len() });
        let converted = preview.convert_selected_to_hangul(Options { bracket: true, ..Options::DEFAULT }, &mut |_, _| None);
        assert_eq!(converted, Ok(true));
        let want = hangul.paragraph(theirs, paragraph).unwrap();
        assert_eq!(want, "앞 大韓(대한)民國(민국)人(인) 뒤");
        assert_eq!(preview.editor.paragraph(preview.version, paragraph).unwrap(), want);
    }

    /// 간체/번체 바꾸기 through the preview, as Hangul 2024 did on 12-14: two paragraphs in one
    /// block change at once (汉语 | 发后 → 漢語 | 發後) and one 되돌리기 brings both back; only the
    /// block's part changes (汉[语汉]语 → 汉語漢语), and a block with no ideograph to change is left.
    #[test]
    fn chinese_conversion_changes_the_block_in_one_undo() {
        let mut preview = Preview::new().unwrap();
        for ch in "汉语".chars() {
            preview.insert_character(ch);
        }
        let (version, at) = preview.body_insertion().unwrap();
        let receipt = preview.editor.split_paragraph(version, at);
        preview.apply_edit(receipt);
        for ch in "发后".chars() {
            preview.insert_character(ch);
        }
        let first = Paragraph { section: 0, index: 0 };
        let second = Paragraph { section: 0, index: 1 };
        let line = |preview: &Preview, paragraph| preview.editor.paragraph(preview.version, paragraph).unwrap().to_owned();
        preview.selection = BodySelection::between_paragraphs(
            TextPosition { paragraph: second, byte: 6 }, "发后", TextPosition { paragraph: first, byte: 0 }, "汉语",
        ).unwrap();
        assert!(preview.character_conversion_span().is_some());
        assert_eq!(preview.convert_selected_chinese(true), Ok(true));
        assert_eq!((line(&preview, first), line(&preview, second)), ("漢語".to_owned(), "發後".to_owned()));
        assert!(preview.character_conversion_span().is_some(), "the block stays");
        assert_eq!(preview.convert_selected_chinese(true), Ok(false), "nothing left to change");
        assert_eq!(preview.convert_selected_chinese(false), Ok(true));
        assert_eq!((line(&preview, first), line(&preview, second)), ("汉语".to_owned(), "发后".to_owned()));
        preview.restore_history(false);
        assert_eq!((line(&preview, first), line(&preview, second)), ("漢語".to_owned(), "發後".to_owned()), "one undo per conversion");
        preview.restore_history(false);
        assert_eq!((line(&preview, first), line(&preview, second)), ("汉语".to_owned(), "发后".to_owned()));
        // Only the block's part of the paragraph.
        preview.select_found_range(&TextRange { paragraph: first, bytes: 3..6 });
        assert_eq!(preview.convert_selected_chinese(true), Ok(true));
        assert_eq!(line(&preview, first), "汉語");
        assert_eq!(preview.selected_body_text().as_deref(), Some("語"));
    }

    /// A 2×2 table (A1 老國, B1 樂, A2 jkl, B2 mno) and 更 in the paragraph after it.
    fn table_preview() -> (Preview, jueony_editor_native::TableAddress, Paragraph) {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        for ((row, column), replacement) in [((0, 0), "老國"), ((0, 1), "樂"), ((1, 0), "jkl"), ((1, 1), "mno")] {
            let range = CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 };
            preview.version = preview.editor.replace_cell_text(ReplaceCellText { version: preview.version, range, replacement }).unwrap().version;
        }
        let last = (0..).map(|index| Paragraph { section: 0, index })
            .take_while(|paragraph| preview.editor.paragraph(preview.version, *paragraph).is_ok()).last().unwrap();
        let range = TextRange { paragraph: last, bytes: 0..0 };
        preview.version = preview.editor.replace_text(ReplaceText { version: preview.version, range, replacement: "更" }).unwrap();
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        (preview, table, last)
    }

    fn cells(preview: &Preview, table: jueony_editor_native::TableAddress) -> [String; 2] {
        [(0, 0), (0, 1)].map(|(row, column)| {
            preview.editor.cell_paragraph(preview.version, CellParagraph { table, row, column, paragraph: 0 }).unwrap().to_owned()
        })
    }

    /// Hangul 2024 (12-16) converts a block in a cell and every paragraph of an F5 cell block,
    /// asking for each Hanja with several readings in text order, each as one undo step; the
    /// block stays (over the brackets 漢字(한글) adds too).
    #[test]
    fn blocks_in_a_table_convert_to_hangul_in_one_undo_each() {
        let (mut preview, table, _) = table_preview();
        let a1 = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let caret = CellTextPosition { paragraph: a1, byte: 0 };
        preview.publish_cell_caret(preview.version, caret);
        preview.set_cell_selection(caret, "老國".len()).unwrap();
        let mut asked = Vec::new();
        let version = preview.version;
        let converted = preview.convert_selected_to_hangul(Options::DEFAULT, &mut |hanja, readings| { asked.push(hanja); Some(readings[0]) });
        assert_eq!(converted, Ok(true));
        assert_eq!(asked, ['老']);
        assert_eq!(cells(&preview, table), ["노국", "樂"]);
        assert_eq!(preview.version.revision, version.revision + 1);
        let block = |bytes| Some(jueony_editor_native::CellConversionSpan::Text(CellTextRange { paragraph: a1, bytes }));
        assert_eq!(preview.cell_conversion_span(), block(0.."노국".len()), "the block stays");
        preview.restore_history(false);
        assert_eq!(cells(&preview, table), ["老國", "樂"]);
        // 漢字(한글): the reading follows the Hanja and the block takes it in.
        preview.publish_cell_caret(preview.version, caret);
        preview.set_cell_selection(caret, "老國".len()).unwrap();
        let bracket = Options { bracket: true, ..Options::DEFAULT };
        assert_eq!(preview.convert_selected_to_hangul(bracket, &mut |_, readings| Some(readings[0])), Ok(true));
        assert_eq!(cells(&preview, table), ["老國(노국)", "樂"]);
        assert_eq!(preview.cell_conversion_span(), block(0.."老國(노국)".len()));
        preview.restore_history(false);

        // An F5 block over A1 and B1.
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        let bounds = preview.page().unwrap().table_cells.iter().find(|cell| cell.row == 0 && cell.column == 0).unwrap().bounds;
        preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
        assert!(preview.toggle_cell_block());
        preview.move_cell_view(1, 0);
        assert!(preview.has_character_conversion_block());
        let mut asked = Vec::new();
        let version = preview.version;
        assert_eq!(preview.convert_selected_to_hangul(Options::DEFAULT, &mut |hanja, readings| { asked.push(hanja); Some(readings[0]) }), Ok(true));
        assert_eq!(asked, ['老', '樂']);
        assert_eq!(cells(&preview, table), ["노국", "낙"]);
        assert_eq!(preview.version.revision, version.revision + 1);
        assert_eq!(preview.cell_conversion_span(), Some(jueony_editor_native::CellConversionSpan::Block { table, first: (0, 0), last: (0, 1) }));
        preview.restore_history(false);
        assert_eq!(cells(&preview, table), ["老國", "樂"]);
    }

    /// Hangul 2024 (12-16): a body block over a table asks for the body's Hanja and the cells' in
    /// text order and converts all of them in one undo step.
    #[test]
    fn a_body_block_over_a_table_converts_its_cells_in_one_undo() {
        let (mut preview, table, last) = table_preview();
        let first = Paragraph { section: 0, index: 0 };
        let first_text = preview.editor.paragraph(preview.version, first).unwrap().to_owned();
        preview.selection = BodySelection::between_paragraphs(
            TextPosition { paragraph: last, byte: "更".len() }, "更", TextPosition { paragraph: first, byte: 0 }, &first_text,
        ).unwrap();
        preview.caret = TextPosition { paragraph: last, byte: "更".len() };
        assert!(preview.cell_conversion_span().is_none());
        assert!(preview.character_conversion_span().is_some());
        let mut asked = Vec::new();
        let version = preview.version;
        assert_eq!(preview.convert_selected_to_hangul(Options::DEFAULT, &mut |hanja, readings| { asked.push(hanja); Some(readings[0]) }), Ok(true));
        assert_eq!(asked, ['老', '樂', '更']);
        assert_eq!(cells(&preview, table), ["노국", "낙"]);
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("갱"));
        assert_eq!(preview.version.revision, version.revision + 1);
        assert!(preview.character_conversion_span().is_some(), "the block stays");
        preview.restore_history(false);
        assert_eq!(cells(&preview, table), ["老國", "樂"]);
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("更"));
    }
}

/// One line of a made 차례: the title indented by level, a tab, and the page.
pub(crate) fn contents_line(level: u8, text: &str, page: u32) -> String {
    format!("{}{text}\t{page}", "  ".repeat(usize::from(level)))
}

#[cfg(test)]
mod contents_mark_tests {
    use super::*;

    #[test]
    fn marked_lines_are_gathered_and_the_list_refreshes() {
        let mut preview = Preview::new().unwrap();
        let mut type_line = |preview: &mut Preview, text: &str| {
            for ch in text.chars() {
                preview.insert_character(ch);
            }
        };
        let enter = |preview: &mut Preview| {
            let (version, at) = preview.body_insertion().unwrap();
            let receipt = preview.editor.split_paragraph(version, at);
            preview.apply_edit(receipt);
        };
        type_line(&mut preview, "가나");
        assert_eq!(preview.mark_contents(false), Ok(()));
        assert_eq!(preview.caret, TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }, "the caret goes to the line start, as in Hangul");
        preview.caret.byte = "가나".len();
        assert_eq!(preview.contents_entries(None, false), vec![], "marks count only when codes are gathered");
        let entries = preview.contents_entries(None, true);
        assert_eq!(entries, vec![(0, "가나".to_owned(), 1)]);
        enter(&mut preview);
        assert_eq!(preview.insert_contents(&entries, 3), Ok(1));
        let old = vec![contents_line(0, "가나", 1)];
        enter(&mut preview);
        type_line(&mut preview, "다라");
        assert_eq!(preview.mark_contents(false), Ok(()));
        assert_eq!(preview.mark_contents(false), Ok(()), "a second mark changes nothing");
        preview.caret.byte = "다라".len();
        let entries = preview.contents_entries(None, true);
        assert_eq!(entries.len(), 2);
        assert_eq!(preview.refresh_contents(&old, &entries, 3), Ok(Some(2)));
        let line = |preview: &Preview, index: usize| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).unwrap().to_owned();
        assert_eq!([line(&preview, 0), line(&preview, 1), line(&preview, 2), line(&preview, 3)], ["가나", "가나\t1", "다라\t1", "다라"].map(str::to_owned));
        assert_eq!(preview.refresh_contents(&["없는 줄".to_owned()], &entries, 3), Ok(None), "a list that was changed is left alone");
        preview.caret = TextPosition { paragraph: Paragraph { section: 0, index: 3 }, byte: 0 };
        assert_eq!(preview.mark_contents(true), Ok(()));
        assert_eq!(preview.contents_entries(None, true).len(), 1, "a hidden line is left out");
    }
}

#[cfg(test)]
mod cell_conversion_tests {
    use super::*;
    use jueony_editor_native::{CellConversionSpan, CharacterConversion};

    /// Hangul 2024 (measured 12-14) converts a block in a cell, and every paragraph of the cells
    /// of an F5 block, each as one undo step; the block stays.
    #[test]
    fn a_cell_text_block_and_an_f5_block_convert_with_one_undo_each() {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for ((row, column), replacement) in [((0, 0), "abc one"), ((0, 1), "ghi"), ((1, 0), "jkl"), ((1, 1), "mno")] {
            let range = CellTextRange { paragraph: cell(row, column), bytes: 0..0 };
            preview.version = preview.editor.replace_cell_text(ReplaceCellText {
                version: preview.version, range, replacement,
            }).unwrap().version;
        }
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        let read = |preview: &Preview| [(0, 0), (0, 1), (1, 0), (1, 1)]
            .map(|(row, column)| preview.editor.cell_paragraph(preview.version, cell(row, column)).unwrap().to_owned());
        let original = read(&preview);

        // A block of "abc" in A1, made backwards.
        let caret = CellTextPosition { paragraph: cell(0, 0), byte: 0 };
        preview.publish_cell_caret(preview.version, caret);
        preview.set_cell_selection(caret, 3).unwrap();
        let block = |bytes| Some(CellConversionSpan::Text(CellTextRange { paragraph: cell(0, 0), bytes }));
        assert_eq!(preview.cell_conversion_span(), block(0..3));
        assert!(preview.has_character_conversion_block());
        let version = preview.version;
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Width { full: true, targets: 0b10 }), Ok(true));
        assert_eq!(read(&preview), ["ａｂｃ one", "ghi", "jkl", "mno"]);
        assert_eq!(preview.version.revision, version.revision + 1);
        // The block stays over the wider characters, with the caret where it was.
        assert_eq!(preview.cell_conversion_span(), block(0..9));
        assert_eq!(preview.cell_focus.unwrap().caret.byte, 0);
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Width { full: true, targets: 0b10 }), Ok(false));
        preview.restore_history(false);
        assert_eq!(read(&preview), original);

        // An F5 block over A1 and B1.
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        let bounds = preview.page().unwrap().table_cells.iter().find(|cell| cell.row == 0 && cell.column == 0).unwrap().bounds;
        preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
        assert!(preview.cell_conversion_span().is_none(), "a caret in a cell is not a block");
        assert!(preview.toggle_cell_block());
        preview.move_cell_view(1, 0);
        assert_eq!(preview.cell_conversion_span(), Some(CellConversionSpan::Block { table, first: (0, 0), last: (0, 1) }));
        let version = preview.version;
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(true));
        assert_eq!(read(&preview), ["ABC ONE", "GHI", "jkl", "mno"]);
        assert_eq!(preview.version.revision, version.revision + 1);
        assert_eq!(preview.cell_conversion_span(), Some(CellConversionSpan::Block { table, first: (0, 0), last: (0, 1) }), "the block stays");
        preview.restore_history(false);
        assert_eq!(read(&preview), original);
    }

    /// Hangul 2024 (measured 12-15) converts a block in a cell of a table nested in a cell, and
    /// every paragraph of the cells of an F5 block there, each as one undo step.
    #[test]
    fn blocks_in_a_nested_table_convert_with_one_undo_each() {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        preview.insert_table_in_cell(2, 2).unwrap();
        assert_eq!(preview.type_in_nested_cell("nest one"), Some(true));
        let address = |preview: &Preview| {
            let view = preview.active_cell_view().unwrap();
            super::super::body_style_selection::nested_text_position(&view.path, view.location).unwrap().0
        };
        let a1 = address(&preview);
        let (path, _) = preview.cell_view_location().unwrap();
        let read = |preview: &Preview| preview.editor.nested_cell_text(preview.version, &a1).unwrap().to_owned();
        assert_eq!(read(&preview), "nest one");

        // A block of "one", made backwards from the end.
        assert!(preview.cell_conversion_span().is_none(), "a caret is not a block");
        for _ in 0..3 {
            preview.extend_cell_view(-1, 0);
        }
        let block = Some(CellConversionSpan::NestedText { address: a1.clone(), bytes: 5..8 });
        assert_eq!(preview.cell_conversion_span(), block);
        assert!(preview.has_character_conversion_block());
        let version = preview.version;
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(true));
        assert_eq!(read(&preview), "nest ONE");
        assert_eq!(preview.version.revision, version.revision + 1);
        assert_eq!(preview.cell_conversion_span(), block, "the block stays");
        // Wider characters: the block grows with them.
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Width { full: true, targets: 0b10 }), Ok(true));
        assert_eq!(read(&preview), "nest ＯＮＥ");
        assert_eq!(preview.cell_conversion_span(), Some(CellConversionSpan::NestedText { address: a1.clone(), bytes: 5..14 }));
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(read(&preview), "nest one");

        // An F5 block on the nested A1 and B1.
        preview.set_cell_view(path, CellViewLocation::Caret { cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, byte: 0 }).unwrap();
        assert!(preview.toggle_cell_block());
        preview.move_cell_view(1, 0);
        assert_eq!(preview.cell_conversion_span(), Some(CellConversionSpan::NestedBlock { cell: a1.clone(), last: (0, 1) }));
        let version = preview.version;
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(true));
        assert_eq!(read(&preview), "NEST ONE");
        assert_eq!(preview.version.revision, version.revision + 1);
        assert_eq!(preview.cell_conversion_span(), Some(CellConversionSpan::NestedBlock { cell: a1.clone(), last: (0, 1) }), "the block stays");
        assert_eq!(preview.convert_selected_characters(CharacterConversion::Case(0)), Ok(false));
        preview.restore_history(false);
        assert_eq!(read(&preview), "nest one");
    }
}

/// Where the caret's byte is after `changes` (each a text that started at a place and went
/// from one length to another, all places as they were before): text before it moves it, and
/// a caret inside a changed text goes to its end.
/// Where a caret at `byte` of `before` stands in `after`, the same paragraph once references
/// in it changed: as far from the end when what follows it is unchanged, at the same byte
/// when what precedes it is, else at the nearest character start.
fn byte_kept(before: &str, after: &str, byte: usize) -> usize {
    let byte = byte.min(before.len());
    if after.ends_with(&before[byte..]) {
        return after.len() - (before.len() - byte);
    }
    let mut kept = byte.min(after.len());
    while !after.is_char_boundary(kept) {
        kept -= 1;
    }
    kept
}

fn caret_after_changes(caret: TextPosition, changes: &[(TextPosition, usize, usize)]) -> usize {
    let mut shift = 0_isize;
    let mut changes: Vec<_> = changes.iter().filter(|(at, _, _)| at.paragraph == caret.paragraph && at.byte < caret.byte).collect();
    changes.sort_by_key(|(at, _, _)| at.byte);
    for (at, before, after) in changes {
        if caret.byte < at.byte + before {
            return (at.byte as isize + shift) as usize + after;
        }
        shift += *after as isize - *before as isize;
    }
    (caret.byte as isize + shift) as usize
}

#[cfg(test)]
mod cross_reference_tests {
    use super::*;

    /// A caret after a reference whose text grew or shrank moves with its own text; one inside
    /// goes to the reference's end; one before it, or in another paragraph, stays.
    #[test]
    fn the_caret_stays_with_its_text_when_references_before_it_change() {
        let paragraph = Paragraph { section: 0, index: 3 };
        let at = |byte: usize| TextPosition { paragraph, byte };
        let changes = [(at(10), 3, 9), (at(2), 4, 1)];
        assert_eq!(caret_after_changes(at(20), &changes), 20 - 3 + 6);
        assert_eq!(caret_after_changes(at(11), &changes), 10 - 3 + 9, "inside the second");
        assert_eq!(caret_after_changes(at(8), &changes), 8 - 3);
        assert_eq!(caret_after_changes(at(2), &changes), 2);
        let other = TextPosition { paragraph: Paragraph { section: 0, index: 4 }, byte: 20 };
        assert_eq!(caret_after_changes(other, &changes), 20);
    }

    /// 상호 참조 in Hangul 2024's own file (12-15): the dialog's lists hold every kind with the
    /// page and 위/아래 from the caret; 넣기 puts in a field showing the chosen content and 고치기
    /// changes its kind, content and target, each as one undo step.
    #[test]
    fn cross_reference_goes_in_and_changes_kind_as_one_undo_each() {
        use jueony_editor_native::{ModifyData, ModifyKind};
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.open_document(
            include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference.hwpx"),
        ).unwrap();
        let last = (0..).map(|index| Paragraph { section: 0, index })
            .take_while(|paragraph| preview.editor.paragraph(preview.version, *paragraph).is_ok()).last().unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단"));
        let end = TextPosition { paragraph: last, byte: "끝 문단".len() };
        assert!(preview.place_body_caret(end));
        let targets = preview.reference_targets();
        let labels: Vec<Vec<&str>> = targets.iter().map(|list| list.iter().map(|item| item.label.as_str()).collect()).collect();
        assert_eq!(labels, [
            vec!["표 1 표글", "표 2"], vec!["그림 1 그림글"], vec!["수식 1 수식글"], vec!["1) 각주글"], vec!["1) 미주글"],
            vec!["1.첫 제목"], vec!["갈피1"],
        ]);
        assert!(targets.iter().flatten().all(|item| item.above && item.page == 1), "all on page 1, above the caret");
        // 넣기: the heading's 개요 번호.
        let heading = &targets[5][0];
        let reference = crate::cross_reference_dialog::Reference { kind: 5, content: 1, target: heading.target.clone(), shown: heading.number.clone(), link: false, open: 0 };
        preview.insert_cross_reference(&reference).unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단1."));
        assert_eq!(preview.caret, TextPosition { paragraph: last, byte: "끝 문단1.".len() });
        assert!(preview.place_body_caret(end));
        let found = preview.modify_target().unwrap();
        assert_eq!(found.kind, ModifyKind::CrossReference);
        assert_eq!(preview.modify_data(found),
            Some(ModifyData::CrossReference { kind: 5, content: 1, target: heading.target.clone(), shown: "1.".into(), link: false, open: 0 }));
        // 고치기: to the table's caption.
        let table = &targets[0][0];
        let changed = ModifyData::CrossReference { kind: 0, content: 2, target: table.target.clone(), shown: table.text.clone(), link: false, open: 0 };
        assert!(preview.set_modify_data(found, &changed).unwrap());
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단표 1 표글"));
        assert_eq!(preview.modify_data(found), Some(changed));
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단1."));
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단"));
    }

    /// 한글 2024 (12-16): the dialog lists the headings, pictures, equations and endnotes of a
    /// table cell and a 글상자 with the body's, numbered in document order (the 글상자's heading
    /// `3.`, the body's after it `4.`), and a reference to the 글상자's heading goes in as one undo.
    #[test]
    fn the_dialog_lists_numbered_targets_in_cells_and_text_boxes_in_document_order() {
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.open_document(
            include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference-boxes.hwpx"),
        ).unwrap();
        let last = (0..).map(|index| Paragraph { section: 0, index })
            .take_while(|paragraph| preview.editor.paragraph(preview.version, *paragraph).is_ok()).last().unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단"));
        let end = TextPosition { paragraph: last, byte: "끝 문단".len() };
        assert!(preview.place_body_caret(end));
        let targets = preview.reference_targets();
        let labels: Vec<Vec<&str>> = targets.iter().map(|list| list.iter().map(|item| item.label.as_str()).collect()).collect();
        assert_eq!(labels[1], ["그림 1 칸그림글", "그림 2 상자그림글", "그림 3 본문그림글"]);
        assert_eq!(labels[2], ["수식 1 칸수식글", "수식 2 상자수식글", "수식 3 본문수식글"]);
        assert_eq!(labels[4], ["1) 칸미주글", "2) 상자미주글", "3) 본문미주"]);
        assert_eq!(labels[5], ["1.첫 제목", "2.칸제목", "3.상자제목", "가.상자둘째", "4.뒤 제목"]);
        // The body's picture, equation and endnote stand on page 2, as Hangul lays them out.
        let pages: Vec<Vec<u32>> = [1, 2, 4].iter().map(|kind| targets[*kind].iter().map(|item| item.page).collect()).collect();
        assert_eq!(pages, [[1, 1, 2], [1, 1, 2], [1, 1, 2]]);
        let heading = &targets[5][2];
        let reference = crate::cross_reference_dialog::Reference { kind: 5, content: 1, target: heading.target.clone(), shown: heading.number.clone(), link: false, open: 0 };
        preview.insert_cross_reference(&reference).unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단3."));
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단"));
    }

    /// With the caret in a table cell the reference goes in at the cell's caret as one undo step
    /// and the caret follows it there; one whose text is not what its target is now follows it
    /// at the next refresh, which is an undo step of its own.
    #[test]
    fn a_reference_goes_in_at_a_table_cell_s_caret_and_follows_its_target() {
        use jueony_editor_native::CellTextPosition;
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
        for unit in "앞".encode_utf16() {
            preview.committed_unit(unit);
        }
        let targets = preview.reference_targets();
        let table = targets[0].first().expect("the table is listed").clone();
        assert_eq!((table.label.as_str(), table.number.as_str()), ("표 1", "1"));
        let reference = crate::cross_reference_dialog::Reference { kind: 0, content: 1, target: table.target.clone(), shown: "1".into(), link: false, open: 0 };
        preview.insert_cross_reference(&reference).unwrap();
        assert_eq!(preview.cell_focus.expect("the caret stays in the cell").caret, CellTextPosition { paragraph: cell, byte: "앞1".len() });
        // What it shows is what its target is: nothing to refresh.
        assert_eq!(preview.editor.refresh_cross_references(preview.version).unwrap().0, preview.version);
        preview.restore_history(false);
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞"));
        // Text that is not the table's number: a refresh writes it, as one undo step.
        let stale = crate::cross_reference_dialog::Reference { shown: "9".into(), ..reference };
        preview.cell_focus = Some(CellFocus { caret: CellTextPosition { paragraph: cell, byte: "앞".len() }, anchor: None });
        preview.insert_cross_reference(&stale).unwrap();
        assert_eq!(preview.cell_focus.expect("the caret stays in the cell").caret.byte, "앞9".len());
        let before = preview.version;
        let (version, changes) = preview.editor.refresh_cross_references(before).unwrap();
        assert_ne!(version, before);
        assert_eq!(changes.iter().map(|change| (change.1, change.2)).collect::<Vec<_>>(), [(0, 0)], "the body's text stays");
        assert_eq!(preview.editor.refresh_cross_references(version).unwrap(), (version, Vec::new()), "it shows the number now");
    }

    /// 한글 2024 (12-16): a file opens with its references showing what their targets are now
    /// (Hangul's own file, whose heading 첫 제목 was made 바꾼 첫 제목 outside Hangul); typing in
    /// the heading leaves the reference, and the refresh a save or a print does brings it along
    /// as one undo step, the caret staying with its text.
    #[test]
    fn references_follow_their_targets_when_a_file_opens_and_when_it_is_saved_or_printed() {
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.open_document(
            include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference-stale.hwpx"),
        ).unwrap();
        let find = |preview: &Preview, start: &str| (0..).map(|index| Paragraph { section: 0, index })
            .take_while(|paragraph| preview.editor.paragraph(preview.version, *paragraph).is_ok())
            .find(|paragraph| preview.editor.paragraph(preview.version, *paragraph).unwrap().starts_with(start)).unwrap();
        let reference = find(&preview, "RO2 [");
        assert_eq!(preview.editor.paragraph(preview.version, reference), Ok("RO2 [바꾼 첫 제목]"));
        assert!(!preview.refresh_cross_references(), "nothing is left to follow after opening");
        let heading = find(&preview, "바꾼 첫 제목");
        assert!(preview.place_body_caret(TextPosition { paragraph: heading, byte: 0 }));
        for ch in "또 ".chars() {
            assert!(preview.insert_character(ch));
        }
        assert_eq!(preview.editor.paragraph(preview.version, heading), Ok("또 바꾼 첫 제목"));
        assert_eq!(preview.editor.paragraph(preview.version, reference), Ok("RO2 [바꾼 첫 제목]"), "not while editing");
        assert!(preview.place_body_caret(TextPosition { paragraph: reference, byte: "RO2 [바꾼 첫 제목]".len() }));
        assert!(preview.refresh_cross_references());
        assert_eq!(preview.editor.paragraph(preview.version, reference), Ok("RO2 [또 바꾼 첫 제목]"));
        assert_eq!(preview.caret, TextPosition { paragraph: reference, byte: "RO2 [또 바꾼 첫 제목]".len() });
        assert!(!preview.refresh_cross_references());
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, reference), Ok("RO2 [바꾼 첫 제목]"));
        assert_eq!(preview.editor.paragraph(preview.version, heading), Ok("또 바꾼 첫 제목"));
    }

    /// Hangul 2024 refreshes references when it saves or prints wherever the caret is; with the
    /// caret in a table cell the refresh is one undo step too and the caret stays with its text.
    #[test]
    fn a_refresh_with_the_caret_in_a_table_cell_keeps_the_caret_with_its_text() {
        use jueony_editor_native::CellTextPosition;
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
        for unit in "앞뒤".encode_utf16() {
            preview.committed_unit(unit);
        }
        let table = preview.reference_targets()[0][0].clone();
        preview.cell_focus = Some(CellFocus { caret: CellTextPosition { paragraph: cell, byte: "앞".len() }, anchor: None });
        let stale = crate::cross_reference_dialog::Reference { kind: 0, content: 1, target: table.target, shown: "99".into(), link: false, open: 0 };
        preview.insert_cross_reference(&stale).unwrap();
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞99뒤"));
        for (caret, after) in [("앞99뒤".len(), "앞1뒤".len()), ("앞99".len(), "앞1".len()), (0, 0)] {
            preview.cell_focus = Some(CellFocus { caret: CellTextPosition { paragraph: cell, byte: caret }, anchor: None });
            assert!(preview.refresh_cross_references(), "{caret}");
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞1뒤"));
            assert_eq!(preview.cell_focus.expect("the caret stays in the cell").caret, CellTextPosition { paragraph: cell, byte: after });
            assert!(!preview.refresh_cross_references(), "nothing is left");
            preview.restore_history(false);
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞99뒤"), "one undo step");
        }
        assert_eq!(byte_kept("가[9]나", "가[12]나", "가[9]".len()), "가[12]".len());
        assert_eq!(byte_kept("가[9]나", "가[12]나", 0), 0);
    }

    /// 하이퍼링크로 연결 (Hangul 2024, 12-17, saved as the command's fourth part `1` and HWPX
    /// `RefHyperLink`): the reference goes in with it as one undo step, leads to its target,
    /// and 고치기 takes it away.
    #[test]
    fn a_reference_linked_to_its_target_leads_there_and_changes_back() {
        use jueony_editor_native::ModifyData;
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.open_document(
            include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference.hwpx"),
        ).unwrap();
        let last = (0..).map(|index| Paragraph { section: 0, index })
            .take_while(|paragraph| preview.editor.paragraph(preview.version, *paragraph).is_ok()).last().unwrap();
        let end = TextPosition { paragraph: last, byte: "끝 문단".len() };
        assert!(preview.place_body_caret(end));
        let mark = preview.reference_targets()[6][0].clone();
        let reference = crate::cross_reference_dialog::Reference { kind: 6, content: 1, target: mark.target.clone(), shown: "갈피1".into(), link: true, open: 0 };
        preview.insert_cross_reference(&reference).unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단갈피1"));
        assert!(preview.place_body_caret(end));
        let found = preview.modify_target().unwrap();
        let linked = ModifyData::CrossReference { kind: 6, content: 1, target: mark.target.clone(), shown: "갈피1".into(), link: true, open: 0 };
        assert_eq!(preview.modify_data(found), Some(linked.clone()));
        let plain = ModifyData::CrossReference { kind: 6, content: 1, target: mark.target.clone(), shown: "갈피1".into(), link: false, open: 0 };
        assert!(preview.set_modify_data(found, &plain).unwrap());
        preview.restore_history(false);
        assert_eq!(preview.modify_data(found).map(|data| matches!(data, ModifyData::CrossReference { link: true, .. })), Some(true));
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, last), Ok("끝 문단"));
    }

    /// 상호 참조's 파일 (Hangul 2024, 12-17/12-18): another Hangul file's targets are listed
    /// named by its path, and a reference to one goes in as one undo step, follows the file
    /// when references are refreshed (`?` once it is gone) and leads into that file.
    #[test]
    fn a_reference_to_another_document_comes_from_its_file_and_leads_there() {
        let folder = std::env::temp_dir().join(format!("jueony-app-other-reference-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("other.hwpx");
        std::fs::write(&file, include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference-other.hwpx")).unwrap();
        let mut preview = Preview::new().unwrap();
        for unit in "앞 문단 ".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert!(preview.committed_unit(13));
        let first = Paragraph { section: 0, index: 0 };
        let end = TextPosition { paragraph: first, byte: "앞 문단 ".len() };
        assert!(preview.place_body_caret(end));
        let targets = preview.reference_targets_in_file(&file).unwrap();
        let path = file.display().to_string();
        let heading = targets[5][0].clone();
        assert_eq!((heading.target.as_str(), heading.number.as_str(), heading.text.as_str(), heading.page),
            (format!("{path}?#201650243").as_str(), "1.", "개요글", 1));
        let second = targets[6].iter().find(|item| item.label == "갈피2").unwrap().clone();
        assert_eq!((second.page, second.above), (2, false));
        assert!(preview.reference_targets_in_file(&folder.join("없음.hwpx")).is_err());
        let reference = crate::cross_reference_dialog::Reference { kind: 6, content: 0, target: second.target.clone(), shown: "2".into(), link: true, open: 0 };
        let rect = preview.editor.caret_rect(preview.version, end).unwrap();
        let put = preview.insert_cross_reference(&reference);
        assert_eq!(put, Ok(()));
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("앞 문단 2"));
        let y = rect.y + rect.height / 2.0;
        let lead = (0..60).find_map(|step| preview.linked_cross_reference_from_at(rect.x + f64::from(step), y)).map(|(_, lead)| lead);
        assert!(matches!(&lead, Some(ReferenceLead::OtherDocument { path: led, at: Some(_), open: 0 }) if *led == file), "{lead:?}");
        assert!(!preview.refresh_cross_references(), "it shows what the file holds");
        std::fs::remove_file(&file).unwrap();
        assert!(preview.refresh_cross_references());
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("앞 문단 ?"));
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("앞 문단 "));
        let _ = std::fs::remove_dir(&folder);
    }

    /// A reference naming the other document from this one's folder (`.\sub\other.hwpx`, as
    /// Hangul 2024's 절대 경로↔상대 경로 writes it, 12-18) is read from the folder of the file the
    /// document was opened from, keeps 새 창으로 and leads to the whole path.
    #[test]
    fn a_reference_from_the_document_s_folder_reads_there_and_keeps_how_it_opens() {
        let folder = std::env::temp_dir().join(format!("jueony-app-relative-reference-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        let other = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference-other.hwpx");
        std::fs::write(folder.join("sub").join("other.hwpx"), other).unwrap();
        let mut preview = Preview::new().unwrap();
        for unit in "앞 문단 ".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert!(preview.committed_unit(13));
        // Saved beside `sub`, the document has the folder such a path is read from.
        preview.save_new_file(folder.join("main.hwpx")).unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let start = TextPosition { paragraph: first, byte: "앞 문단 ".len() };
        assert!(preview.place_body_caret(start));
        let reference = crate::cross_reference_dialog::Reference {
            kind: 6, content: 0, target: ".\\sub\\other.hwpx?갈피2".into(), shown: "2".into(), link: true, open: 2,
        };
        let rect = preview.editor.caret_rect(preview.version, start).unwrap();
        assert_eq!(preview.insert_cross_reference(&reference), Ok(()));
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("앞 문단 2"));
        assert!(!preview.refresh_cross_references(), "it shows the page the file in sub holds");
        let y = rect.y + rect.height / 2.0;
        let lead = (0..30).find_map(|step| preview.linked_cross_reference_from_at(rect.x + f64::from(step), y)).map(|(_, lead)| lead);
        let whole = folder.join("sub").join("other.hwpx");
        assert!(matches!(&lead, Some(ReferenceLead::OtherDocument { path, at: Some(_), open: 2 }) if *path == whole), "{lead:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// 클릭 on a 하이퍼링크로 연결 reference finds where it starts and its target; on the
    /// text beside it, nothing.
    #[test]
    fn a_click_on_a_linked_reference_finds_its_target() {
        use jueony_editor_native::{DocumentSourceLocation, StoryPosition};
        let mut preview = Preview::new().unwrap();
        for unit in "참조 ".encode_utf16() {
            preview.committed_unit(unit);
        }
        assert!(preview.committed_unit(13));
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 1 }, None).unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: first, byte: "참조 ".len() };
        let rect = preview.editor.caret_rect(preview.version, TextPosition { paragraph: first, byte: 0 }).unwrap();
        assert!(preview.place_body_caret(at));
        let table = preview.reference_targets()[0][0].clone();
        let reference = crate::cross_reference_dialog::Reference { kind: 0, content: 1, target: table.target, shown: "1".into(), link: true, open: 0 };
        preview.insert_cross_reference(&reference).unwrap();
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("참조 1"));
        let story = |at: TextPosition| StoryPosition { paragraph: DocumentSourceLocation::Body(at.paragraph), byte: at.byte };
        let y = rect.y + rect.height / 2.0;
        let hits: Vec<_> = (0..200).filter_map(|step| preview.linked_cross_reference_from_at(rect.x + f64::from(step), y)).collect();
        assert!(!hits.is_empty());
        let place = preview.editor.cross_reference_targets(preview.version).unwrap().into_iter().find(|item| item.kind == 0).unwrap().at;
        assert!(hits.iter().all(|hit| *hit == (story(at), ReferenceLead::Here(story(place)))), "{hits:?}");
        assert_eq!(preview.linked_cross_reference_from_at(rect.x + 1.0, y), None, "on 참조");
    }
}
