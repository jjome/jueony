use super::*;
use crate::find_dialog::FindScope;
use jueony_editor_native::{
    CellReplacementReceipt, CellSearchFragment, CellSearchLocation, CellTextMatch, NestedCellTextMatch,
};

// 서식 찾기 and the searches outside the body and cells.
#[path = "preview/story_search.rs"]
mod story_search;
pub(crate) use story_search::place_name;

#[derive(Clone, PartialEq)]
enum Match {
    Direct(CellTextMatch),
    Nested(NestedCellTextMatch),
    Story(jueony_editor_native::story_edits::StoryAddress, Range<usize>),
}

impl Match {
    fn location_and_bytes(&self) -> (CellSearchLocation<'_>, Range<usize>) {
        match self {
            Self::Direct(found) => (CellSearchLocation::Direct(found.range().paragraph), found.range().bytes.clone()),
            Self::Nested(found) => (CellSearchLocation::Nested(found.address()), found.bytes()),
            Self::Story(..) => unreachable!("a story search marks its place itself"),
        }
    }
}

pub(super) struct CellSearch {
    version: DocumentVersion,
    scope: FindScope,
    query: String,
    selected: Match,
    fragments: Vec<CellSearchFragment>,
}

impl Preview {
    pub(crate) fn clear_cell_search(&mut self) {
        self.cell_search = None;
    }

    pub(crate) fn hide_cell_search_highlight(&mut self) {
        if let Some(search) = &mut self.cell_search {
            search.fragments.clear();
        }
    }

    pub(crate) fn cell_search_fragments(&self) -> &[CellSearchFragment] {
        self.cell_search.as_ref().filter(|search| search.version == self.version)
            .map_or(&[], |search| search.fragments.as_slice())
    }

    pub(crate) fn find_in_scope(
        &mut self, scope: FindScope, query: &str, direction: FindDirection,
    ) -> Option<[BodyCaretRect; 2]> {
        if Self::searches_stories(scope, query) {
            return self.find_story(scope, query, direction);
        }
        if scope == FindScope::Body {
            self.clear_cell_search();
            return self.find_body(query, direction);
        }
        let found: Result<Vec<_>, _> = match scope {
            FindScope::DirectCells => self.editor.find_cell_text(self.version, query)
                .map(|result| result.matches.into_iter().map(Match::Direct).collect()),
            FindScope::NestedCells => self.editor.find_nested_cell_text(self.version, query)
                .map(|result| result.matches.into_iter().map(Match::Nested).collect()),
            _ => unreachable!("the body and the stories have their own searches"),
        };
        let Ok(matches) = found else {
            self.show_notice("표 셀을 검색하지 못했습니다.");
            return None;
        };
        if matches.is_empty() {
            self.clear_cell_search();
            self.show_notice("편집 가능한 표 셀에 일치하는 문구가 없습니다.");
            return None;
        }
        let current = self.active_cell_search(scope, query)
            .and_then(|search| matches.iter().position(|found| *found == search.selected));
        let last = matches.len() - 1;
        let index = match direction {
            FindDirection::Forward => current.map_or(0, |index| (index + 1) % matches.len()),
            FindDirection::Backward => current.filter(|index| *index != 0).map_or(last, |index| index - 1),
        };
        let selected = matches[index].clone();
        let (location, bytes) = selected.location_and_bytes();
        let fragments = match self.editor.cell_search_fragments(self.version, location, bytes) {
            Ok(fragments) => fragments,
            Err(_) => {
                self.show_notice("표 셀 검색 결과 위치를 표시하지 못했습니다.");
                return None;
            }
        };
        let edge = match direction {
            FindDirection::Forward => fragments.first(),
            FindDirection::Backward => fragments.last(),
        };
        let bounds = edge.and_then(|fragment| {
            let page_index = fragment.page_index;
            if !self.page().is_some_and(|page| page.index == page_index) {
                self.page = Some(document_page(&self.editor, self.version, page_index).ok()?);
            }
            let rect = fragment.bounds;
            let start = BodyCaretRect { page_index, x: rect.x, y: rect.y, height: rect.height, turned: false };
            Some([start, BodyCaretRect { x: rect.x + rect.width, ..start }])
        });
        self.cancel_pending_input();
        // The found text is the cell's block, so the caret is there when the search ends.
        let (place, bytes) = match selected.location_and_bytes() {
            (CellSearchLocation::Direct(cell), bytes) => (jueony_editor_native::CommentParagraph::Story(jueony_editor_native::StoryParagraph::Cell(cell)), bytes),
            (CellSearchLocation::Nested(address), bytes) => (jueony_editor_native::CommentParagraph::NestedCell(address.clone()), bytes),
        };
        self.select_text_place(&place, &bytes);
        self.cell_search = Some(CellSearch { version: self.version, scope, query: query.to_owned(), selected, fragments });
        self.show_notice(if bounds.is_some() {
            format!("표 셀 일치 항목 {} / {}", index + 1, matches.len())
        } else {
            "표 셀 일치 항목을 찾았지만 쪽에서 위치를 표시할 수 없습니다.".to_owned()
        });
        bounds
    }

    fn active_cell_search(&self, scope: FindScope, query: &str) -> Option<&CellSearch> {
        self.cell_search.as_ref().filter(|search| {
            search.version == self.version && search.scope == scope && search.query == query
        })
    }

    pub(crate) fn replace_in_scope(
        &mut self, scope: FindScope, query: &str, replacement: &str,
    ) -> Option<[BodyCaretRect; 2]> {
        if Self::searches_stories(scope, query) {
            return self.replace_story(scope, query, replacement);
        }
        if scope == FindScope::Body {
            self.clear_cell_search();
            return self.replace_search_match(query, replacement);
        }
        let Some(search) = self.active_cell_search(scope, query).filter(|search| !search.fragments.is_empty()) else {
            return self.find_in_scope(scope, query, FindDirection::Forward);
        };
        let result = match search.selected.clone() {
            Match::Direct(found) => self.editor.replace_cell_match(found, query, replacement),
            Match::Nested(found) => self.editor.replace_nested_cell_match(found, query, replacement),
            Match::Story(..) => return self.replace_story(scope, query, replacement),
        };
        self.apply_cell_search_edit(result);
        None
    }

    pub(crate) fn replace_all_in_scope(&mut self, scope: FindScope, query: &str, replacement: &str) {
        if Self::searches_stories(scope, query) {
            return self.replace_all_stories(scope, query, replacement);
        }
        let result = match scope {
            FindScope::Body => {
                self.clear_cell_search();
                return self.replace_all_search_matches(query, replacement);
            }
            FindScope::DirectCells => self.editor.replace_all_cell_text(self.version, query, replacement),
            FindScope::NestedCells => self.editor.replace_all_nested_cell_text(self.version, query, replacement),
            _ => return,
        };
        self.apply_cell_search_edit(result);
    }

    fn apply_cell_search_edit(&mut self, result: Result<CellReplacementReceipt, DocumentError>) {
        match result {
            Ok(receipt) if receipt.replaced == 0 => self.show_notice("바꿀 표 셀 문구가 없습니다."),
            Ok(receipt) => {
                self.clear_cell_search();
                self.cancel_pending_input();
                self.cell_focus = None;
                self.cell_view = None;
                self.selection.clear();
                self.refresh_story_page(receipt.version);
                self.show_notice(format!("표 셀 문구 {}개를 바꿨습니다.", receipt.replaced));
            }
            Err(DocumentError::TooManyMatches) => self.show_notice("일치 항목이 너무 많습니다. 문구를 더 구체적으로 입력하세요."),
            Err(_) => self.show_notice("표 셀 문구를 바꾸지 못했습니다."),
        }
    }
}
