//! 찾기 and 찾아 바꾸기 over every paragraph of the document with 글자 모양, 문단 모양 and 스타일:
//! the body, cells, 각주/미주, 머리말/꼬리말, 글상자, captions, 숨은 설명 and 메모.

use super::*;
use crate::find_formats::{self, Formats};
use jueony_editor_native::annotations::MemoView;
use jueony_editor_native::{CommentParagraph, search};
use jueony_editor_native::story_edits::{
    StoryAddress, StoryCharacterFormat, StoryEdit, StoryFormat, StoryKind, StoryParagraphFormat, StoryParagraphInfo,
};

thread_local! {
    /// The place the search found last before it ended in an editor of its own: 다시 찾기 goes on
    /// from there.
    static ENTERED: std::cell::RefCell<Option<(jueony_editor_native::DocumentId, StoryAddress, Range<usize>)>> = const { std::cell::RefCell::new(None) };
}

/// One place the search found.
#[derive(Clone)]
struct Found {
    info: usize,
    bytes: Range<usize>,
}

/// Hangul's name for where a paragraph stands.
pub(crate) fn place_name(kind: StoryKind) -> &'static str {
    match kind {
        StoryKind::Body => "본문",
        StoryKind::Cell => "표 셀",
        StoryKind::TextBox => "글상자",
        StoryKind::Caption => "캡션",
        StoryKind::Footnote => "각주",
        StoryKind::Endnote => "미주",
        StoryKind::Header => "머리말",
        StoryKind::Footer => "꼬리말",
        StoryKind::HiddenComment => "숨은 설명",
        StoryKind::Memo => "메모",
        StoryKind::MasterPage => "바탕쪽",
    }
}

fn in_scope(scope: FindScope, kind: StoryKind) -> bool {
    match scope {
        FindScope::Body => kind == StoryKind::Body,
        FindScope::DirectCells | FindScope::NestedCells => kind == StoryKind::Cell,
        FindScope::Notes => matches!(kind, StoryKind::Footnote | StoryKind::Endnote),
        FindScope::HeadersFooters => matches!(kind, StoryKind::Header | StoryKind::Footer | StoryKind::MasterPage),
        FindScope::TextBoxes => kind == StoryKind::TextBox,
        FindScope::Everywhere => true,
    }
}

/// Where a place stands for going on from the body caret: its body paragraph, then the body text
/// before what the paragraph holds.
fn order(place: &StoryAddress, start: usize) -> (usize, usize, bool, usize) {
    let inside = !place.steps.is_empty() || place.master.is_some();
    (place.section, if place.master.is_some() { usize::MAX } else { place.root }, inside, start)
}

impl Preview {
    /// Whether this search goes over the stories rather than the plain body or cell search.
    pub(super) fn searches_stories(scope: FindScope, query: &str) -> bool {
        find_formats::active() || find_formats::has_specials(query)
            || matches!(scope, FindScope::Notes | FindScope::HeadersFooters | FindScope::TextBoxes | FindScope::Everywhere)
    }

    fn story_found(&self, infos: &[StoryParagraphInfo], scope: FindScope, query: &str, formats: &Formats) -> Option<Vec<Found>> {
        let (needle, at_end) = find_formats::expanded(query);
        let by_text = !formats.any_text && !(needle.is_empty() && !at_end);
        let mut found: Vec<Found> = Vec::new();
        let chosen = |info: &StoryParagraphInfo| in_scope(scope, info.kind);
        if by_text {
            for (index, info) in infos.iter().enumerate().filter(|(_, info)| chosen(info)) {
                if needle.is_empty() {
                    // Only a paragraph's end: the paragraph itself.
                    found.push(Found { info: index, bytes: 0..info.text.len() });
                    continue;
                }
                found.extend(search::search_matches(&info.text, &needle).into_iter()
                    .filter(|bytes| !at_end || bytes.end == info.text.len()).map(|bytes| Found { info: index, bytes }));
            }
            if formats.find == StoryFormat::default() {
                return Some(found);
            }
            let ranges: Vec<(StoryAddress, Range<usize>)> = found.iter().map(|found| (infos[found.info].place.clone(), found.bytes.clone())).collect();
            let fits = self.editor.story_format_matches(self.version, &ranges, &formats.find).ok()?;
            return Some(found.into_iter().zip(fits).filter(|(_, fits)| *fits).map(|(found, _)| found).collect());
        }
        if formats.find == StoryFormat::default() {
            return Some(found);
        }
        // 찾을 내용 무시: whole paragraphs by their own format, then the runs with the characters'.
        let of_paragraph = StoryFormat { character: StoryCharacterFormat::default(), ..formats.find.clone() };
        let character_style = formats.find.style.filter(|id| {
            self.editor.story_styles(self.version).unwrap_or_default().iter().any(|(style, _, character)| style == id && *character)
        });
        let by_characters = formats.find.character != StoryCharacterFormat::default() || character_style.is_some();
        let paragraph_part = StoryFormat { style: of_paragraph.style.filter(|_| character_style.is_none()), ..of_paragraph };
        let mut rows: Vec<usize> = (0..infos.len()).filter(|index| chosen(&infos[*index]) && !infos[*index].text.is_empty()).collect();
        if paragraph_part != StoryFormat::default() {
            let ranges: Vec<_> = rows.iter().map(|index| (infos[*index].place.clone(), 0..0)).collect();
            let fits = self.editor.story_format_matches(self.version, &ranges, &paragraph_part).ok()?;
            rows = rows.into_iter().zip(fits).filter(|(_, fits)| *fits).map(|(index, _)| index).collect();
        }
        if !by_characters {
            return Some(rows.into_iter().map(|index| Found { info: index, bytes: 0..infos[index].text.len() }).collect());
        }
        let wanted = StoryFormat { character: formats.find.character.clone(), paragraph: StoryParagraphFormat::default(), style: character_style };
        for index in rows {
            let info = &infos[index];
            let ranges: Vec<_> = info.text.char_indices().map(|(at, ch)| (info.place.clone(), at..at + ch.len_utf8())).collect();
            let fits = self.editor.story_format_matches(self.version, &ranges, &wanted).ok()?;
            let mut run: Option<Range<usize>> = None;
            for ((_, bytes), fits) in ranges.into_iter().zip(fits) {
                run = match (run, fits) {
                    (Some(run), true) => Some(run.start..bytes.end),
                    (None, true) => Some(bytes),
                    (Some(run), false) => {
                        found.push(Found { info: index, bytes: run });
                        None
                    }
                    (None, false) => None,
                };
            }
            found.extend(run.map(|bytes| Found { info: index, bytes }));
        }
        Some(found)
    }

    pub(super) fn find_story(&mut self, scope: FindScope, query: &str, direction: FindDirection) -> Option<[BodyCaretRect; 2]> {
        let from = match self.active_cell_search(scope, query).map(|search| &search.selected) {
            Some(Match::Story(place, bytes)) => Some((place.clone(), bytes.clone())),
            _ => None,
        };
        self.find_story_from(scope, query, direction, from)
    }

    /// The next place after `from`, or after the body caret.
    fn find_story_from(
        &mut self, scope: FindScope, query: &str, direction: FindDirection, from: Option<(StoryAddress, Range<usize>)>,
    ) -> Option<[BodyCaretRect; 2]> {
        let formats = find_formats::current();
        let Ok(infos) = self.editor.story_paragraphs(self.version) else {
            self.show_notice("문서를 검색하지 못했습니다.");
            return None;
        };
        let Some(found) = self.story_found(&infos, scope, query, &formats) else {
            self.show_notice("문서를 검색하지 못했습니다.");
            return None;
        };
        if found.is_empty() {
            self.clear_cell_search();
            self.show_notice("일치하는 문구나 서식이 없습니다.");
            return None;
        }
        let forward = direction == FindDirection::Forward;
        let at = |found: &Found| order(&infos[found.info].place, found.bytes.start);
        let last = found.len() - 1;
        let index = match &from {
            Some((place, bytes)) => {
                let here = found.iter().position(|found| infos[found.info].place == *place && found.bytes == *bytes);
                match (here, forward) {
                    (Some(here), true) => (here + 1) % found.len(),
                    (Some(here), false) => here.checked_sub(1).unwrap_or(last),
                    // The place itself changed: the first after it, in document order.
                    (None, true) => {
                        let row = infos.iter().position(|info| info.place == *place).unwrap_or(0);
                        found.iter().position(|found| (found.info, found.bytes.start) >= (row, bytes.end)).unwrap_or(0)
                    }
                    (None, false) => last,
                }
            }
            None => {
                let selected = self.selection.anchor().unwrap_or(self.caret);
                let (first, end) = ordered(self.caret, selected);
                if forward {
                    let caret = (end.paragraph.section, end.paragraph.index, false, end.byte);
                    found.iter().position(|found| at(found) >= caret).unwrap_or(0)
                } else {
                    let caret = (first.paragraph.section, first.paragraph.index, false, first.byte);
                    found.iter().rposition(|found| at(found) < caret).unwrap_or(last)
                }
            }
        };
        let info = infos[found[index].info].clone();
        let bytes = found[index].bytes.clone();
        self.cancel_pending_input();
        let bounds = self.show_story_place(&info, &bytes, forward);
        let fragments = match &bounds {
            Some((_, fragments)) => fragments.clone(),
            None => Vec::new(),
        };
        self.cell_search = Some(CellSearch {
            version: self.version, scope, query: query.to_owned(), selected: Match::Story(info.place.clone(), bytes.clone()), fragments,
        });
        if bounds.is_some() {
            // Cells and text boxes take the caret at once; the other places when the search ends.
            self.select_found_text(&info, &bytes);
        }
        let place = place_name(info.kind);
        self.show_notice(match bounds {
            Some(_) => format!("{place}에서 찾았습니다. {} / {}", index + 1, found.len()),
            None => format!("{place}에 있지만 쪽에서 위치를 표시할 수 없습니다. {} / {}", index + 1, found.len()),
        });
        bounds.map(|(bounds, _)| bounds)
    }

    /// Selects found text in a cell (merged and nested ones too) as the block the next key works on,
    /// and chooses the text box that holds it. The page shown stays.
    fn select_found_text(&mut self, info: &StoryParagraphInfo, bytes: &Range<usize>) {
        if !matches!(info.kind, StoryKind::Cell | StoryKind::TextBox) {
            return;
        }
        let Ok(Some(place)) = self.editor.story_text_place(self.version, &info.place) else { return };
        self.select_text_place(&place, bytes);
    }

    /// The same for a caret address; false where no caret stands.
    pub(super) fn select_text_place(&mut self, place: &CommentParagraph, bytes: &Range<usize>) -> bool {
        use jueony_editor_native::clip_model::ClipSpot;
        use jueony_editor_native::StoryParagraph;
        match place {
            CommentParagraph::Story(StoryParagraph::Cell(paragraph)) => {
                let caret = CellTextPosition { paragraph: *paragraph, byte: bytes.end };
                self.editor.cell_caret_rect(self.version, caret).is_ok() && self.set_cell_selection(caret, bytes.start).is_some()
            }
            CommentParagraph::NestedCell(address) => {
                let Some((path, location)) = clip_piece::view_path(&ClipSpot::nested(address, bytes.end)) else { return false };
                let Ok(anchor) = u32::try_from(bytes.start) else { return false };
                self.set_nested_text_selection(path, location, anchor).is_some()
            }
            CommentParagraph::Story(StoryParagraph::TextBox { owner, .. }) => {
                let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
                let Some(index) = self.page().filter(|page| page.text_boxes.iter().any(|item| item.owner == *owner)).map(|page| page.index) else {
                    return false;
                };
                if self.set_pointer_selection(caret, caret).is_none() {
                    return false;
                }
                self.text_box_focus = Some((self.version, index, *owner));
                true
            }
            _ => false,
        }
    }

    /// The place found last in a 머리말/꼬리말, 바탕쪽, 숨은 설명 or 각주/미주, whose caret is on a
    /// screen of its own: what it is, where, and the bytes found there.
    pub(crate) fn found_story(&self) -> Option<(StoryKind, StoryAddress, Range<usize>)> {
        let search = self.cell_search.as_ref().filter(|search| search.version == self.version)?;
        let Match::Story(place, bytes) = &search.selected else { return None };
        let info = self.editor.story_paragraphs(self.version).ok()?.into_iter().find(|info| info.place == *place)?;
        (!matches!(info.kind, StoryKind::Body | StoryKind::Cell)).then(|| (info.kind, place.clone(), bytes.clone()))
    }

    /// The search ends at `place`, whose editor opens now.
    pub(crate) fn keep_entered_place(&self, place: &StoryAddress, bytes: &Range<usize>) {
        ENTERED.set(Some((self.version.document, place.clone(), bytes.clone())));
    }

    /// 다시 찾기 after the search ended in a story's editor: it goes on from the place found there.
    pub(crate) fn go_on_from_entered_place(&mut self, scope: FindScope, query: &str) {
        let Some((document, place, bytes)) = ENTERED.take() else { return };
        if document == self.version.document && self.active_cell_search(scope, query).is_none() {
            self.cell_search = Some(CellSearch {
                version: self.version, scope, query: query.to_owned(), selected: Match::Story(place, bytes), fragments: Vec::new(),
            });
        }
    }

    /// The caption a place found stands in, for its editing screen.
    pub(crate) fn caption_of_story(&self, place: &StoryAddress) -> Option<jueony_editor_native::TextBoxPlace> {
        self.editor.story_caption_place(self.version, place).ok().flatten()
    }

    /// The memo a paragraph of one belongs to, with the found bytes as UTF-16 units of the text its
    /// box shows, whose lines end in CR LF.
    pub(crate) fn memo_of_story(&self, place: &StoryAddress, bytes: &Range<usize>) -> Option<(MemoView, Range<usize>)> {
        let (&(control, _, line), holder) = place.steps.split_last()?;
        let holder = StoryAddress { steps: holder.to_vec(), ..place.clone() };
        let memos = self.annotations();
        let at = self.editor.story_text_place(self.version, &holder).ok().flatten();
        let memo = match at {
            Some(at) => memos.memos.iter().find(|memo| memo.place.paragraph == at && memo.place.control == control)?,
            // A holder no caret address names: the memo is known by its text alone, when only one has it.
            None => {
                let text = self.memo_text_at(place)?;
                let mut same = memos.memos.iter().filter(|memo| memo.text == text && memo.place.control == control);
                same.next().filter(|_| same.next().is_none())?
            }
        };
        Some((memo.clone(), shown_units(&memo.text, line, bytes)?))
    }

    /// The whole text of the memo `place` is a paragraph of.
    fn memo_text_at(&self, place: &StoryAddress) -> Option<String> {
        let (last, holder) = place.steps.split_last()?;
        let infos = self.editor.story_paragraphs(self.version).ok()?;
        let lines: Vec<&str> = infos.iter().filter(|info| {
            (info.place.section, info.place.master, info.place.root) == (place.section, place.master, place.root)
                && info.place.steps.split_last().is_some_and(|(own, above)| above == holder && (own.0, own.1) == (last.0, last.1))
        }).map(|info| info.text.as_str()).collect();
        Some(lines.join("\n"))
    }

    /// Selects `bytes` of body paragraph `index`, on the editing screen a found place opened.
    pub(crate) fn select_screen_text(&mut self, index: usize, bytes: Range<usize>) -> Option<[BodyCaretRect; 2]> {
        self.select_search_range(&TextRange { paragraph: Paragraph { section: 0, index }, bytes }, true).ok()
    }

    /// The byte of body paragraph `anchor` its control `control` stands at.
    pub(crate) fn body_control_byte(&self, anchor: Paragraph, control: usize) -> Option<usize> {
        self.editor.story_paragraphs(self.version).ok()?.iter()
            .find(|info| info.kind == StoryKind::Body && info.place.section == anchor.section && info.place.root == anchor.index)?
            .controls.iter().find(|known| known.slot == control).map(|known| known.byte)
    }

    /// Puts the body caret at control `control` of `anchor`: at a note's mark.
    pub(crate) fn stand_at_control(&mut self, anchor: Paragraph, control: usize) -> bool {
        let Some(byte) = self.body_control_byte(anchor, control) else { return false };
        let caret = TextPosition { paragraph: anchor, byte };
        self.set_pointer_selection(caret, caret).is_some()
    }

    /// Shows the page a place is on: body text is selected, anything else marked.
    pub(crate) fn show_story_place(
        &mut self, info: &StoryParagraphInfo, bytes: &Range<usize>, forward: bool,
    ) -> Option<([BodyCaretRect; 2], Vec<CellSearchFragment>)> {
        let anchor = Paragraph { section: info.place.section, index: info.place.root };
        if info.kind == StoryKind::Body {
            let range = TextRange { paragraph: anchor, bytes: bytes.clone() };
            return self.select_search_range(&range, forward).ok().map(|bounds| (bounds, Vec::new()));
        }
        // The caret goes to the text a memo is over; its box beside the page shows the words.
        if info.kind == StoryKind::Memo
            && let Some((memo, _)) = self.memo_of_story(&info.place, bytes)
            && self.go_to_annotation(&memo.place, memo.bytes.start)
            && let Some(caret) = self.annotation_caret_rect()
        {
            return Some(([caret; 2], Vec::new()));
        }
        let fragments = match info.cell {
            Some((owner, control, row, column)) => {
                let table = jueony_editor_native::TableAddress { anchor: Paragraph { section: owner.section, index: owner.paragraph }, control };
                let paragraph = info.place.steps.last().map_or(0, |step| step.2);
                let cell = jueony_editor_native::CellParagraph { table, row, column, paragraph };
                self.editor.cell_search_fragments(self.version, CellSearchLocation::Direct(cell), bytes.clone()).unwrap_or_default()
            }
            None => Vec::new(),
        };
        let fragments = if fragments.is_empty() { self.drawn_text(info, bytes) } else { fragments };
        let edge = if forward { fragments.first() } else { fragments.last() }.cloned();
        let Some(fragment) = edge else {
            // Nothing drawn to mark: the page of the paragraph that holds it.
            if let Ok(rect) = self.editor.caret_rect(self.version, TextPosition { paragraph: anchor, byte: 0 }) {
                self.page = document_page(&self.editor, self.version, rect.page_index).ok().or_else(|| self.page.take());
            }
            return None;
        };
        if !self.page().is_some_and(|page| page.index == fragment.page_index) {
            self.page = Some(document_page(&self.editor, self.version, fragment.page_index).ok()?);
        }
        let start = BodyCaretRect { page_index: fragment.page_index, x: fragment.bounds.x, y: fragment.bounds.y, height: fragment.bounds.height, turned: false };
        Some(([start, BodyCaretRect { x: start.x + fragment.bounds.width, ..start }], fragments))
    }

    /// Where the text of a note, 머리말, 글상자 or other story is drawn: on the page shown, the page
    /// of its paragraph or the last one (미주).
    fn drawn_text(&self, info: &StoryParagraphInfo, bytes: &Range<usize>) -> Vec<CellSearchFragment> {
        let Some(wanted) = info.text.get(bytes.clone()).map(str::trim).filter(|wanted| !wanted.is_empty()) else { return Vec::new() };
        let anchor = TextPosition { paragraph: Paragraph { section: info.place.section, index: info.place.root }, byte: 0 };
        let home = self.editor.caret_rect(self.version, anchor).ok().map(|rect| rect.page_index);
        let last = self.page_count().ok().and_then(|count| count.checked_sub(1));
        let shown = self.page().map(|page| page.index);
        let repeats = matches!(info.kind, StoryKind::Header | StoryKind::Footer | StoryKind::MasterPage);
        let pages = if repeats { [shown, home, last] } else { [home, last, shown] };
        for index in pages.into_iter().flatten() {
            let Ok(page) = document_page(&self.editor, self.version, index) else { continue };
            for (run, text) in page.text.iter().enumerate() {
                let Some(start) = text.text.find(wanted) else { continue };
                // Body text of the same words is not the place looked for.
                let middle = (text.bounds.x + text.bounds.width / 2.0, text.bounds.y + text.bounds.height / 2.0);
                let in_body = self.editor.hit_test_body(self.version, index, middle.0, middle.1).ok().flatten()
                    .and_then(|at| self.editor.paragraph(self.version, at.paragraph).ok().map(|text| text.contains(wanted)));
                if in_body == Some(true) && info.kind != StoryKind::TextBox {
                    continue;
                }
                let count = text.text.chars().count().max(1) as f64;
                let before = text.text[..start].chars().count() as f64;
                let width = wanted.chars().count() as f64;
                let units = |part: &str| part.encode_utf16().count() as u32;
                let from = units(&text.text[..start]);
                let bounds = jueony_editor_native::PageRect {
                    x: text.bounds.x + text.bounds.width * before / count, width: text.bounds.width * width / count, ..text.bounds
                };
                return vec![CellSearchFragment { page_index: index, run, utf16: from..from + units(wanted), bounds }];
            }
        }
        Vec::new()
    }

    /// Marks `fragments` on the page, as a place found is.
    pub(crate) fn mark_found(&mut self, place: &StoryAddress, bytes: Range<usize>, fragments: Vec<CellSearchFragment>) {
        self.cell_search = Some(CellSearch {
            version: self.version, scope: FindScope::Everywhere, query: String::new(), selected: Match::Story(place.clone(), bytes), fragments,
        });
    }

    /// 바꾸기 of the place found, then the next one; without one found it finds the first.
    pub(super) fn replace_story(&mut self, scope: FindScope, query: &str, replacement: &str) -> Option<[BodyCaretRect; 2]> {
        let formats = find_formats::current();
        let selected = match self.active_cell_search(scope, query).map(|search| &search.selected) {
            Some(Match::Story(place, bytes)) => Some((place.clone(), bytes.clone())),
            _ => None,
        };
        let Some((place, bytes)) = selected else { return self.find_story(scope, query, FindDirection::Forward) };
        let Ok(infos) = self.editor.story_paragraphs(self.version) else { return None };
        let text = infos.iter().find(|info| info.place == place).map(|info| info.text.clone())?;
        let change = story_change(&text, bytes.clone(), replacement, &formats);
        let length = change.1.as_ref().map_or(change.0.len(), String::len);
        let end = change.0.start + length;
        let edit = StoryEdit::Replace { changes: vec![(place.clone(), change.0, change.1)], format: formats.replace };
        match self.editor.apply_story_edit(self.version, &edit) {
            Ok((version, _)) => {
                self.after_story_edit(version);
                let next = self.find_story_from(scope, query, FindDirection::Forward, Some((place, end..end)));
                let more = self.notice().map(str::to_owned).unwrap_or_default();
                self.show_notice(format!("1개를 바꿨습니다. {more}"));
                next
            }
            Err(_) => {
                self.show_notice("이 위치의 글이나 서식은 바꿀 수 없습니다.");
                None
            }
        }
    }

    pub(super) fn replace_all_stories(&mut self, scope: FindScope, query: &str, replacement: &str) {
        let formats = find_formats::current();
        let found = self.editor.story_paragraphs(self.version).ok()
            .and_then(|infos| self.story_found(&infos, scope, query, &formats).map(|found| (infos, found)));
        let Some((infos, found)) = found else { return self.show_notice("문서를 검색하지 못했습니다.") };
        if found.is_empty() {
            return self.show_notice("바꿀 문구나 서식이 없습니다.");
        }
        let mut changes: Vec<(StoryAddress, Range<usize>, Option<String>)> = Vec::with_capacity(found.len());
        for (index, one) in found.iter().enumerate() {
            let info = &infos[one.info];
            let mut change = story_change(&info.text, one.bytes.clone(), replacement, &formats);
            // A corrected 조사 may not run into the next place.
            let runs_on = found.get(index + 1).is_some_and(|next| next.info == one.info && next.bytes.start < change.0.end);
            if runs_on {
                change = (one.bytes.clone(), change.1.map(|_| find_formats::expanded(replacement).0));
            }
            changes.push((info.place.clone(), change.0, change.1));
        }
        match self.editor.apply_story_edit(self.version, &StoryEdit::Replace { changes, format: formats.replace }) {
            Ok((version, outcome)) => {
                self.after_story_edit(version);
                let kept = if outcome.kept > 0 { format!(" 바꿀 수 없는 {}개는 그대로 두었습니다.", outcome.kept) } else { String::new() };
                self.show_notice(format!("{}개를 바꿨습니다.{kept}", outcome.changed));
            }
            Err(_) => self.show_notice("문구나 서식을 바꾸지 못했습니다."),
        }
    }

    /// Takes `version` after a story edit: the caret stays in its paragraph, its text's end at most.
    pub(crate) fn after_story_edit(&mut self, version: DocumentVersion) {
        self.clear_cell_search();
        self.cancel_pending_input();
        self.cell_focus = None;
        self.cell_view = None;
        self.selection.clear();
        let mut caret = self.caret;
        let length = loop {
            match self.editor.paragraph(version, caret.paragraph) {
                Ok(text) => {
                    let mut byte = caret.byte.min(text.len());
                    while !text.is_char_boundary(byte) {
                        byte -= 1;
                    }
                    break byte;
                }
                // The paragraph went: the last one left before it.
                Err(_) if caret.paragraph.index > 0 => caret = TextPosition { paragraph: Paragraph { index: caret.paragraph.index - 1, ..caret.paragraph }, byte: usize::MAX },
                Err(_) if caret.paragraph.section > 0 => {
                    let section = caret.paragraph.section - 1;
                    caret = TextPosition { paragraph: Paragraph { section, index: self.section_paragraphs(version, section).saturating_sub(1) }, byte: usize::MAX };
                }
                Err(_) => break 0,
            }
        };
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { byte: length, ..caret } }));
    }

    fn section_paragraphs(&self, version: DocumentVersion, section: usize) -> usize {
        (0..).take_while(|index| self.editor.paragraph(version, Paragraph { section, index: *index }).is_ok()).count()
    }
}

/// `bytes` of line `line` of `text` in UTF-16 units of the same text with CR LF between its lines.
fn shown_units(text: &str, line: usize, bytes: &Range<usize>) -> Option<Range<usize>> {
    let units = |part: &str| part.encode_utf16().count();
    let before: usize = text.split('\n').take(line).map(|line| units(line) + 2).sum();
    let line = text.split('\n').nth(line)?;
    let start = before + units(line.get(..bytes.start)?);
    Some(start..start + units(line.get(bytes.clone())?))
}

fn ordered(left: TextPosition, right: TextPosition) -> (TextPosition, TextPosition) {
    let key = |at: TextPosition| (at.paragraph.section, at.paragraph.index, at.byte);
    if key(left) <= key(right) { (left, right) } else { (right, left) }
}

/// What a found range becomes: its text (None keeps it) with the 조사 after it corrected.
fn story_change(text: &str, bytes: Range<usize>, replacement: &str, formats: &Formats) -> (Range<usize>, Option<String>) {
    let (replacement, _) = find_formats::expanded(replacement);
    let gives_format = formats.replace != StoryFormat::default();
    if formats.keep_text || (replacement.is_empty() && gives_format) {
        return (bytes, None);
    }
    let (bytes, replacement) = search::particle_corrected(text, bytes, &replacement);
    (bytes, Some(replacement))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_words_of_a_memo_are_named_as_its_box_shows_them() {
        let text = "첫 줄\nab 다시";
        assert_eq!(shown_units(text, 0, &(0..3)), Some(0..1));
        // `첫 줄` and its CR LF are five units.
        assert_eq!(shown_units(text, 1, &(3..9)), Some(8..10));
        assert_eq!(shown_units(text, 2, &(0..0)), None);
        assert_eq!(shown_units("📝메모", 0, &(4..10)), Some(2..4));
    }

    #[test]
    fn words_in_captions_and_memos_are_replaced_in_one_undo_with_their_formats() {
        use jueony_editor_native::annotations::AnnotationEdit;
        use jueony_editor_native::story_edits::{StoryCharacterFormat, StoryFormat};
        let mut preview = Preview::new().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        for unit in "본문 낱말".encode_utf16() {
            let _ = preview.committed_unit(unit);
        }
        let memo = AnnotationEdit::InsertMemo {
            paragraph: CommentParagraph::Body(first), bytes: 0.."본문".len(), last: None, word: false, text: "앞줄\n굵은 낱말".into(), author: "가".into(),
            created: 134_000_000_000_000_000,
        };
        preview.apply_annotation(&memo, None).unwrap();
        let infos = preview.editor.story_paragraphs(preview.version).unwrap();
        let line = infos.iter().find(|info| info.kind == StoryKind::Memo && info.text.ends_with("낱말")).expect("the memo's second line").clone();
        let at = "굵은 ".len();
        let bold = StoryFormat { character: StoryCharacterFormat { bold: Some(true), ..Default::default() }, ..Default::default() };
        let edit = StoryEdit::Replace { changes: vec![(line.place.clone(), at..line.text.len(), None)], format: bold.clone() };
        let (version, _) = preview.editor.apply_story_edit(preview.version, &edit).unwrap();
        preview.after_story_edit(version);

        let (found, units) = preview.memo_of_story(&line.place, &(at..line.text.len())).expect("the memo of its line");
        assert_eq!((found.text.as_str(), units), ("앞줄\n굵은 낱말", 7..9));
        let before = preview.version;
        preview.replace_all_in_scope(FindScope::Everywhere, "낱말", "말");
        let text = |preview: &Preview| preview.editor.story_paragraphs(preview.version).unwrap().into_iter().map(|info| info.text).collect::<Vec<_>>();
        assert!(text(&preview).iter().any(|text| text == "굵은 말") && text(&preview).iter().all(|text| !text.contains("낱말")));
        assert_eq!(preview.editor.story_format_matches(preview.version, &[(line.place.clone(), at..at + 3)], &bold).unwrap(), vec![true]);
        assert_ne!(preview.version, before);
        let version = preview.editor.undo(preview.version).unwrap();
        assert_eq!(preview.editor.story_paragraphs(version).unwrap().iter().filter(|info| info.text.contains("낱말")).count(), 2, "one undo brings both back");
    }
}
