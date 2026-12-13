//! Agent approval for adding or deleting one plain vertical caption of a depth-one nested table.
//!
//! The request reuses the positioned caption review. The model never receives the caption,
//! the table address, or the file name; it only confirms slot 0 of a fixed tool.

use jueony_editor_native::{DocumentPage, NestedCaptionDirection, NestedCellAddress, NestedVerticalCaption,
    workspaces::{ThreadId, WorkspaceId}};

use crate::agent_review::{AgentEditError, document_error, next_paragraph_style::NextStyleScope, verify_bound_source};

use super::{DocumentError, NestedTableReadTarget, PositionedNestedCaptionOperation, PositionedNestedCaptionReview,
    PositionedNestedCaptionTarget, Preview, body_style_selection};

/// What an AI menu command asks of the selected nested table caption.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NestedCaptionCommand {
    /// Replace an existing caption. `None` selects the visible left or right caption.
    Replace(Option<NestedVerticalCaption>),
    Create(NestedVerticalCaption),
    Remove(NestedVerticalCaption),
}

/// A new caption is one trimmed line of at most 160 characters without control or object characters.
pub(crate) fn is_new_nested_caption_line(text: &str) -> bool {
    !text.is_empty() && text.trim() == text && text.chars().take(161).count() <= 160
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{fffc}' | '\u{2028}' | '\u{2029}'))
}

/// Every run and cell that existed on the smaller page must still exist on the larger one,
/// and the runs that only the larger page has must spell the caption in paint order.
fn only_caption_differs(without: &DocumentPage, with: &DocumentPage, caption: &str) -> bool {
    let cells = |page: &DocumentPage| page.table_cells.iter().map(|cell| (cell.table, cell.row, cell.column)).collect::<Vec<_>>();
    if cells(without) != cells(with) || without.tables.len() != with.tables.len() {
        return false;
    }
    let mut kept: Vec<&str> = without.text.iter().map(|run| run.text.as_str()).filter(|text| !text.is_empty()).collect();
    let mut extra = String::new();
    for run in with.text.iter().filter(|run| !run.text.is_empty()) {
        match kept.iter().position(|text| *text == run.text) {
            Some(index) => { kept.swap_remove(index); }
            None => extra.push_str(&run.text),
        }
    }
    let visible = |text: &str| text.chars().filter(|ch| !ch.is_whitespace()).collect::<String>();
    kept.is_empty() && visible(&extra) == visible(caption)
}

impl PositionedNestedCaptionReview {
    /// The direction and whether the review creates a caption, for creation and removal only.
    pub(crate) fn lifecycle(&self) -> Option<(NestedVerticalCaption, bool)> {
        let NestedCaptionDirection::Vertical(direction) = self.target.direction else { return None };
        match self.operation {
            PositionedNestedCaptionOperation::Create => Some((direction, true)),
            PositionedNestedCaptionOperation::Remove => Some((direction, false)),
            _ => None,
        }
    }

    /// The fixed request text of a creation or removal review.
    pub(crate) fn lifecycle_prompt(&self) -> Option<&'static str> {
        self.lifecycle().map(|(direction, create)| {
            jueony_editor_native::model_runtime::OpenAiResponses::nested_caption_lifecycle_wire(direction, create).0
        })
    }
}

impl Preview {
    /// The selected nested cell for a caption command: a depth-one cell, or a cell two or more
    /// tables deep bound by its whole owner chain and painted frames.
    pub(super) fn selected_caption_address(&self) -> Result<(u32, NestedCellAddress), DocumentError> {
        match self.selected_single_nested_read_address() {
            Ok(found) => Ok(found),
            Err(_) => self.selected_deep_nested_address(),
        }
    }

    /// Test-only: the page point one DIP inside the start of the single cell two tables deep
    /// whose text is `text`, through the resolver's painted caret, as the deep target tests click.
    #[cfg(test)]
    pub(crate) fn deep_cell_start_point(&self, text: &str) -> Option<(f64, f64)> {
        use jueony_editor_native::{TableAddress, view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, NestedTableOwner}};
        let found = self.editor.find_nested_cell_text(self.version, text).ok()?.matches;
        let mut deep = found.iter().filter(|item| item.address().path.len() == 3);
        let address = deep.next()?.address().clone();
        if deep.next().is_some() {
            return None;
        }
        let owners = address.path.windows(2).map(|pair| Some(NestedTableOwner {
            cell: CellCoordinate { row: pair[0].row, column: pair[0].column },
            paragraph: u32::try_from(pair[0].paragraph).ok()?, control: u32::try_from(pair[1].control).ok()?,
        })).collect::<Option<Vec<_>>>()?;
        let table = CellTablePath::new(TableAddress { anchor: address.anchor, control: address.path[0].control }, &owners).ok()?;
        let leaf = address.path.last()?;
        let location = CellViewLocation::Caret {
            cell: CellCoordinate { row: leaf.row, column: leaf.column }, paragraph: u32::try_from(leaf.paragraph).ok()?, byte: 0,
        };
        let caret = self.editor.cell_view_resolver(self.version).ok()?.caret(&table, location)?;
        Some((caret.x + 1.0, caret.y + caret.height / 2.0))
    }

    /// A manual caption creation or removal handle for the selected nested cell at any depth.
    /// Reading and word replacement keep the depth-one `capture_nested_table_read`.
    pub(crate) fn capture_nested_caption_target(
        &self, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<NestedTableReadTarget, DocumentError> {
        let (page, address) = self.selected_caption_address()?;
        Ok(NestedTableReadTarget {
            editor: self.editor.review_identity(), workspace, thread, version: self.version, page, address,
        })
    }

    /// Binds a caption creation or removal to the selected nested table.
    /// `source` is empty for a creation and the stored caption for a removal.
    pub(crate) fn capture_agent_nested_caption_lifecycle(
        &self, scope: NextStyleScope, direction: NestedVerticalCaption, create: bool,
    ) -> Result<PositionedNestedCaptionTarget, AgentEditError> {
        if !matches!(scope, (Some(_), Some((Some(_), _)))) {
            return Err(AgentEditError::ChangedContext);
        }
        let (page, address) = self.selected_caption_address().map_err(document_error)?;
        let focus = self.active_cell_view().ok_or(AgentEditError::ChangedContext)?;
        let (_, byte) = body_style_selection::nested_text_position(&focus.path, focus.location)
            .ok_or(AgentEditError::ChangedContext)?;
        let source = if create {
            self.editor.inspect_nested_vertical_caption_creation(self.version, page, &address, direction)
                .map_err(document_error)?;
            String::new()
        } else {
            let source = self.editor.inspect_nested_vertical_caption_removal(self.version, page, &address, direction)
                .map_err(document_error)?;
            if source.is_empty() { return Err(AgentEditError::ProtectedRange); }
            source
        };
        self.editor.check_document_edit_policy(self.version).map_err(document_error)?;
        verify_bound_source(&self.editor, self.version)?;
        Ok(PositionedNestedCaptionTarget {
            direction: NestedCaptionDirection::Vertical(direction), scope, owner: self.editor.review_identity(),
            version: self.version, page, address, byte,
            file: self.view_source().map_err(|_| AgentEditError::SourceUnavailable)?,
            layout: self.editor.page_layout(self.version, page..page + 1).map_err(document_error)?,
            source,
        })
    }

    /// Seals the review and proves it on a discarded copy of the current document.
    /// `text` is the new caption for a creation and `None` for a removal.
    pub(crate) fn prepare_agent_nested_caption_lifecycle(
        &self, scope: NextStyleScope, target: PositionedNestedCaptionTarget, text: Option<String>,
    ) -> Result<PositionedNestedCaptionReview, AgentEditError> {
        let (operation, replacement) = match text {
            Some(text) if target.source.is_empty() && is_new_nested_caption_line(&text) =>
                (PositionedNestedCaptionOperation::Create, text),
            None if !target.source.is_empty() => (PositionedNestedCaptionOperation::Remove, String::new()),
            _ => return Err(AgentEditError::InvalidReplacement),
        };
        let review = PositionedNestedCaptionReview { target, replacement, operation };
        self.check_agent_positioned_nested_caption(scope, &review)?;
        let target = &review.target;
        let format = self.preferred_format();
        let bytes = self.editor.encode_document(target.version, format)
            .map_err(|_| AgentEditError::PreflightSave)?;
        // The host creates and removes captions only in a writable bound source file,
        // so the proof runs on a scratch file copy rather than on bytes.
        let scratch = tempfile::tempdir().map_err(|_| AgentEditError::PreflightSave)?;
        let path = scratch.path().join(match format {
            jueony_editor_native::DocumentFormat::Hwp => "review.hwp",
            jueony_editor_native::DocumentFormat::Hwpx => "review.hwpx",
        });
        std::fs::write(&path, &bytes).map_err(|_| AgentEditError::PreflightSave)?;
        let mut copy = jueony_editor_native::open();
        let version = copy.open_file(path).map_err(|_| AgentEditError::PreflightReadback)?;
        let before = copy.page_layout(version, target.page..target.page + 1).map_err(document_error)?;
        let leaf = copy.nested_cell_text(version, &target.address).map_err(document_error)?.to_owned();
        let edited = review.apply_to(&mut copy, version).map_err(document_error)?;
        let after = copy.page_layout(edited, target.page..target.page + 1).map_err(document_error)?;
        let ([old], [new]) = (before.pages.as_slice(), after.pages.as_slice()) else {
            return Err(AgentEditError::PreflightReadback);
        };
        let preserved = match review.operation {
            PositionedNestedCaptionOperation::Create => only_caption_differs(old, new, &review.replacement),
            _ => only_caption_differs(new, old, &target.source),
        };
        if edited == version || before.total_pages != after.total_pages || !preserved
            || copy.nested_cell_text(edited, &target.address) != Ok(leaf.as_str())
        {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(review)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Jueony, NestedCellAddress};

    #[allow(dead_code)]
    mod fixture {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
    }

    fn first_nested_cell(editor: &Jueony, version: jueony_editor_native::DocumentVersion) -> NestedCellAddress {
        let found = editor.find_nested_cell_text(version, "왼쪽").unwrap().matches;
        let [found] = found.as_slice() else { panic!("expected one first nested cell, got {}", found.len()) };
        found.address().clone()
    }

    #[test]
    fn n006_new_caption_line_rejects_blank_long_and_control_text() {
        assert!(is_new_nested_caption_line("표 1. 예산"));
        assert!(is_new_nested_caption_line(&"가".repeat(160)));
        for refused in ["", " 앞 공백", "뒤 공백 ", "두\n줄", "탭\t문자", "개체\u{fffc}", "줄\u{2028}분리"] {
            assert!(!is_new_nested_caption_line(refused), "{refused:?}");
        }
        assert!(!is_new_nested_caption_line(&"가".repeat(161)));
    }

    #[test]
    fn n006_caption_difference_requires_every_other_run_and_cell() {
        // Caption creation needs a writable bound source file.
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("captionless.hwpx");
        std::fs::write(&path, fixture::isolated_captionless_nested_table()).unwrap();
        let mut editor = jueony_editor_native::open();
        let version = editor.open_file(path).unwrap();
        let address = first_nested_cell(&editor, version);
        let before = editor.page_layout(version, 0..1).unwrap();
        let created = editor.create_nested_vertical_caption(version, 0, &address, NestedVerticalCaption::Bottom, "아래 설명").unwrap();
        let after = editor.page_layout(created, 0..1).unwrap();
        let (without, with) = (&before.pages[0], &after.pages[0]);
        assert!(only_caption_differs(without, with, "아래 설명"));
        assert!(!only_caption_differs(without, with, "다른 설명"));
        assert!(!only_caption_differs(with, without, "아래 설명"));
        let mut missing_neighbor = with.clone();
        let neighbor = missing_neighbor.text.iter().position(|run| run.text == "오른쪽").unwrap();
        missing_neighbor.text.remove(neighbor);
        assert!(!only_caption_differs(without, &missing_neighbor, "아래 설명"));
        let mut missing_cell = with.clone();
        missing_cell.table_cells.pop().unwrap();
        assert!(!only_caption_differs(without, &missing_cell, "아래 설명"));
    }

    /// The isolated fixture with its body (outer) table set as Hangul 2024 makes a Ctrl+N,T table
    /// (12-13): split at a page edge (`CELL`) with 제목 줄 자동 반복 and no title cell.
    fn outer_split_like_hangul(seed: &[u8]) -> Vec<u8> {
        use std::io::{Read, Write};
        let mut input = zip::ZipArchive::new(std::io::Cursor::new(seed)).unwrap();
        let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
                .compression_method(entry.compression())).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let xml = String::from_utf8(bytes).unwrap();
                // The body table is the first table of the section.
                let attributes = r#"pageBreak="NONE" repeatHeader="0""#;
                assert!(xml.contains(attributes));
                bytes = xml.replacen(attributes, r#"pageBreak="CELL" repeatHeader="1""#, 1).into_bytes();
            }
            output.write_all(&bytes).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    /// A caption made for a table in a cell of Hangul 2024's Ctrl+N,T table (splits at a page
    /// edge, 제목 줄 자동 반복 with no title cell, 12-13) is made as in the same table set not to
    /// split: the same page, read back from the saved file, and the outer table keeps both
    /// settings, in both formats.
    #[test]
    fn nested_caption_is_made_in_a_table_split_like_hanguls_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let plain = fixture::isolated_captionless_nested_table();
        let split = outer_split_like_hangul(&plain);
        let mut editor = jueony_editor_native::open();
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let mut results = Vec::new();
            for (name, seed) in [("split", &split), ("plain", &plain)] {
                let seeded = editor.open_document(seed).unwrap();
                let path = folder.path().join(format!("{name}.{ext}"));
                std::fs::write(&path, editor.encode_document(seeded, format).unwrap()).unwrap();
                let version = editor.open_file(path).unwrap();
                let address = first_nested_cell(&editor, version);
                let outer = jueony_editor_native::TableAddress { anchor: address.anchor, control: address.path[0].control };
                let created = editor.create_nested_vertical_caption(version, 0, &address, NestedVerticalCaption::Bottom, "아래 설명")
                    .unwrap_or_else(|error| panic!("{name} {format:?}: {error:?}"));
                let reopened = editor.open_document(&editor.encode_document(created, format).unwrap()).unwrap();
                assert_eq!(editor.inspect_nested_vertical_caption_removal(reopened, 0, &address, NestedVerticalCaption::Bottom).as_deref(),
                    Ok("아래 설명"), "{name} {format:?}");
                let pagination = editor.table_pagination(reopened, outer).unwrap();
                results.push((pagination, editor.page_layout(reopened, 0..1).unwrap()));
            }
            let [(split_pagination, split_layout), (plain_pagination, plain_layout)] = results.as_slice() else { unreachable!() };
            assert_eq!(split_layout, plain_layout, "{format:?}");
            assert_eq!((split_pagination.page_break, split_pagination.repeat_header), (jueony_editor_native::TablePageBreak::Row, true), "{format:?}");
            assert_eq!((plain_pagination.page_break, plain_pagination.repeat_header), (jueony_editor_native::TablePageBreak::None, false), "{format:?}");
        }
    }

    /// Selects the first nested cell through the painted word, as the window does.
    fn open_selected(path: std::path::PathBuf) -> Preview {
        let mut preview = Preview::new().unwrap();
        preview.open_file(path).unwrap();
        let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
        preview
    }

    fn agent_scope() -> NextStyleScope {
        (crate::document_tabs::DocumentTabId::new(1), Some((Some(serde_json::from_str("1").unwrap()), 1)))
    }

    #[test]
    fn n006_agent_bottom_caption_creation_and_removal_round_trip_in_both_formats() {
        lifecycle_round_trip(NestedVerticalCaption::Bottom);
    }

    #[test]
    fn n006_agent_top_caption_creation_and_removal_round_trip_in_both_formats() {
        lifecycle_round_trip(NestedVerticalCaption::Top);
    }

    fn lifecycle_round_trip(direction: NestedVerticalCaption) {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_captionless_nested_table()).unwrap();
        let scope = agent_scope();
        let other_scope: NextStyleScope = (scope.0, Some((Some(serde_json::from_str("2").unwrap()), 1)));
        let caption = "새 캡션 설명";
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("{direction:?}-source.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = open_selected(input.clone());
            assert_eq!(preview.preferred_format(), format);
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let initial = preview.editor.page_layout(original, 0..1).unwrap();

            // Nothing to delete yet, and a creation needs a valid single line.
            assert!(preview.capture_agent_nested_caption_lifecycle(scope, direction, false).is_err());
            let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true).unwrap();
            assert_eq!(target.source(), "");
            assert!(matches!(preview.prepare_agent_nested_caption_lifecycle(scope, target, Some(" 공백".into())),
                Err(AgentEditError::InvalidReplacement)));
            let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true).unwrap();
            assert!(matches!(preview.prepare_agent_nested_caption_lifecycle(scope, target, None),
                Err(AgentEditError::InvalidReplacement)));
            assert_eq!(preview.version, original);

            // A review made for another workspace or an older revision is refused without history.
            let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true).unwrap();
            let address = target.address.clone();
            let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, Some(caption.into())).unwrap();
            assert_eq!(review.lifecycle(), Some((direction, true)));
            let comparison = review.comparison();
            assert!(comparison.before.contains("캡션 없음") && comparison.after.contains(caption));
            assert!(preview.check_agent_positioned_nested_caption(other_scope, &review).is_err());
            assert!(preview.apply_agent_positioned_nested_caption(other_scope, review).is_err());
            assert_eq!(preview.version, original);
            preview.restore_history(false);
            assert_eq!(preview.version, original);

            let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true).unwrap();
            let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, Some(caption.into())).unwrap();
            assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
            assert_eq!(preview.version.revision, original.revision + 1);
            let created = folder.path().join(format!("{direction:?}-created.{ext}"));
            preview.save_new_file(created.clone()).unwrap();
            let reopened = reader.open_file(created.clone()).unwrap();
            assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).as_deref(), Ok(caption));
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
            let saved = reader.page_layout(reopened, 0..1).unwrap();
            assert_eq!(saved.total_pages, 1);
            assert!(only_caption_differs(&initial.pages[0], &saved.pages[0], caption));
            let other = match direction { NestedVerticalCaption::Top => NestedVerticalCaption::Bottom, _ => NestedVerticalCaption::Top };
            assert!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, other).is_err());

            // One undo restores the captionless bytes, and the consumed review cannot be replayed.
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(&input).unwrap(), bytes);

            // Removal starts from the saved copy that the creation produced.
            let created_bytes = std::fs::read(&created).unwrap();
            let mut preview = open_selected(created.clone());
            let with_caption = preview.version;
            let with_caption_bytes = preview.editor.encode_document(with_caption, format).unwrap();
            assert!(preview.capture_agent_nested_caption_lifecycle(scope, direction, true).is_err());
            assert!(preview.capture_agent_nested_caption_lifecycle(scope, other, false).is_err());
            let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, false).unwrap();
            assert_eq!(target.source(), caption);
            let stale = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();
            let comparison = stale.comparison();
            assert!(comparison.before.contains(caption) && comparison.after.contains("캡션 없음"));
            let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, false).unwrap();
            let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();
            assert_eq!(review.lifecycle(), Some((direction, false)));
            assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
            assert_eq!(preview.version.revision, with_caption.revision + 1);
            assert!(preview.apply_agent_positioned_nested_caption(scope, stale).is_err(), "{format:?}: second approval");
            assert_eq!(preview.version.revision, with_caption.revision + 1);
            let removed = folder.path().join(format!("{direction:?}-removed.{ext}"));
            preview.save_new_file(removed.clone()).unwrap();
            let reopened = reader.open_file(removed).unwrap();
            assert!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).is_err());
            assert!(reader.inspect_nested_vertical_caption_creation(reopened, 0, &address, direction).is_ok());
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
            let cleared = reader.page_layout(reopened, 0..1).unwrap();
            assert!(only_caption_differs(&cleared.pages[0], &saved.pages[0], caption));
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), with_caption_bytes);
            assert_eq!(std::fs::read(&created).unwrap(), created_bytes);
        }
    }

    #[test]
    fn n006_agent_caption_lifecycle_keeps_later_pages_of_a_multi_page_document_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_captionless_nested_table_with_following_body(80)).unwrap();
        let scope = agent_scope();
        let caption = "Nested note";
        for direction in [NestedVerticalCaption::Bottom, NestedVerticalCaption::Top] {
            for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
                let input = folder.path().join(format!("{direction:?}-pages.{ext}"));
                let bytes = reader.encode_document(seed, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                let mut preview = open_selected(input.clone());
                let before = preview.editor.page_layout(preview.version, 0..1).unwrap();
                let pages = before.total_pages;
                assert!(pages >= 2, "{format:?}: the fixture must continue on a second page");
                let later = preview.editor.page_layout(preview.version, 1..pages).unwrap().pages;
                let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true)
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} creation target: {error:?}"));
                let address = target.address.clone();
                let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, Some(caption.into()))
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} creation copy: {error:?}"));
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let created = folder.path().join(format!("{direction:?}-pages-created.{ext}"));
                preview.save_new_file(created.clone()).unwrap();
                let reopened = reader.open_file(created.clone()).unwrap();
                assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).as_deref(), Ok(caption));
                let after = reader.page_layout(reopened, 0..1).unwrap();
                assert_eq!(after.total_pages, pages, "{direction:?}/{format:?}");
                assert!(only_caption_differs(&before.pages[0], &after.pages[0], caption), "{direction:?}/{format:?}");
                assert_eq!(reader.page_layout(reopened, 1..pages).unwrap().pages, later, "{direction:?}/{format:?}: later pages");

                let mut preview = open_selected(created);
                let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, false).unwrap();
                let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let removed = folder.path().join(format!("{direction:?}-pages-removed.{ext}"));
                preview.save_new_file(removed.clone()).unwrap();
                let reopened = reader.open_file(removed).unwrap();
                assert!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).is_err());
                assert_eq!(reader.page_layout(reopened, 1..pages).unwrap().pages, later,
                    "{direction:?}/{format:?}: later pages after removal");
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
            }
        }
    }

    /// Shows page `page` (zero-based) and selects the first nested cell painted there.
    fn open_selected_on(path: std::path::PathBuf, page: u32) -> Preview {
        let mut preview = Preview::new().unwrap();
        preview.open_file(path).unwrap();
        for _ in 0..page {
            assert!(preview.browse_page(crate::page::PageDirection::Next).unwrap());
        }
        assert_eq!(preview.page().unwrap().index, page);
        let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
        preview
    }

    #[test]
    fn n006_agent_caption_lifecycle_on_a_table_after_two_pages_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_captionless_nested_table_after_two_pages()).unwrap();
        let scope = agent_scope();
        let caption = "Nested note";
        for direction in [NestedVerticalCaption::Bottom, NestedVerticalCaption::Top] {
            for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
                let input = folder.path().join(format!("{direction:?}-third.{ext}"));
                let bytes = reader.encode_document(seed, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                let mut preview = open_selected_on(input.clone(), 2);
                let pages = preview.editor.page_layout(preview.version, 0..1).unwrap().total_pages;
                assert_eq!(pages, 3, "{format:?}: the table must start on the third page");
                let earlier = preview.editor.page_layout(preview.version, 0..2).unwrap().pages;
                let before = preview.editor.page_layout(preview.version, 2..3).unwrap();
                let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true)
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} third-page creation target: {error:?}"));
                assert_eq!(target.page, 2);
                let address = target.address.clone();
                let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, Some(caption.into()))
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} third-page creation copy: {error:?}"));
                assert!(review.comparison().after.starts_with("3쪽"), "{}", review.comparison().after);
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let created = folder.path().join(format!("{direction:?}-third-created.{ext}"));
                preview.save_new_file(created.clone()).unwrap();
                let reopened = reader.open_file(created.clone()).unwrap();
                assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 2, &address, direction).as_deref(), Ok(caption));
                assert_eq!(reader.page_layout(reopened, 0..2).unwrap().pages, earlier, "{direction:?}/{format:?}: earlier pages");
                let after = reader.page_layout(reopened, 2..3).unwrap();
                assert_eq!(after.total_pages, 3, "{direction:?}/{format:?}");
                assert!(only_caption_differs(&before.pages[0], &after.pages[0], caption), "{direction:?}/{format:?}");

                let mut preview = open_selected_on(created, 2);
                let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, false)
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} third-page removal target: {error:?}"));
                let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let removed = folder.path().join(format!("{direction:?}-third-removed.{ext}"));
                preview.save_new_file(removed.clone()).unwrap();
                let reopened = reader.open_file(removed).unwrap();
                assert!(reader.inspect_nested_vertical_caption_removal(reopened, 2, &address, direction).is_err());
                assert_eq!(reader.page_layout(reopened, 0..2).unwrap().pages, earlier,
                    "{direction:?}/{format:?}: earlier pages after removal");
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
            }
        }
    }

    /// Selects the start of the "왼쪽" cell of the copy two tables deep.
    fn open_deep_selected(path: std::path::PathBuf) -> Preview {
        let mut preview = Preview::new().unwrap();
        preview.open_file(path).unwrap();
        // Clicks the start of the cell through the resolver's painted caret, as the deep target tests do.
        let (x, y) = preview.deep_cell_start_point("왼쪽").expect("the copy two tables deep must be painted");
        assert!(preview.begin_text_drag(x, y).is_some());
        // Tells a click that missed the deep cell apart from a refused deep proof.
        assert!(preview.has_deep_nested_selection(), "the click at ({x}, {y}) is not two tables deep");
        preview
    }

    #[test]
    fn n006_manual_caption_target_reaches_a_two_level_table_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_two_level_nested_table()).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        let bottom = NestedVerticalCaption::Bottom;
        let caption = "Nested note";
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("manual-deep.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = open_deep_selected(input.clone());
            // Reading and word replacement keep their depth-one handle.
            assert!(preview.capture_nested_table_read(workspace, thread).is_err(), "{format:?}");
            let target = preview.capture_nested_caption_target(workspace, thread).unwrap();
            assert_eq!(target.address.path.len(), 3);
            let address = target.address.clone();
            let description = target.description();
            for part in ["중첩 깊이 2", "부모 셀", "2단계 중첩 표", "선택 셀 1행 1열"] {
                assert!(description.contains(part), "{format:?}: {part} in {description}");
            }
            assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Ok("왼쪽"));
            assert_eq!(preview.read_nested_table_target(&target, other_workspace, thread), Err(DocumentError::StaleVersion));
            preview.inspect_nested_vertical_caption_creation(&target, workspace, thread, bottom).unwrap();
            // The same word one level up is a different cell, so the handle becomes stale.
            let shallow = preview.page().unwrap().text.iter().filter(|run| run.text == "왼쪽")
                .min_by(|left, right| left.bounds.x.total_cmp(&right.bounds.x)).unwrap().bounds;
            assert!(preview.begin_text_drag(shallow.x + shallow.width / 2.0, shallow.y + shallow.height / 2.0).is_some());
            assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));
            let original = preview.version;
            assert!(preview.apply_nested_vertical_caption_creation(target, workspace, thread, bottom, caption).is_err());
            assert_eq!(preview.version, original);

            let mut preview = open_deep_selected(input.clone());
            let target = preview.capture_nested_caption_target(workspace, thread).unwrap();
            preview.apply_nested_vertical_caption_creation(target, workspace, thread, bottom, caption)
                .unwrap_or_else(|error| panic!("{format:?} manual deep caption: {error:?}"));
            let created = folder.path().join(format!("manual-deep-created.{ext}"));
            preview.save_new_file(created.clone()).unwrap();
            let reopened = reader.open_file(created.clone()).unwrap();
            assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, bottom).as_deref(), Ok(caption));

            let mut preview = open_deep_selected(created);
            let target = preview.capture_nested_caption_target(workspace, thread).unwrap();
            let source = preview.inspect_nested_vertical_caption_removal(&target, workspace, thread, bottom).unwrap();
            assert_eq!(source, caption);
            preview.apply_nested_vertical_caption_removal(target, workspace, thread, bottom, &source).unwrap();
            let removed = folder.path().join(format!("manual-deep-removed.{ext}"));
            preview.save_new_file(removed.clone()).unwrap();
            let reopened = reader.open_file(removed).unwrap();
            assert!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, bottom).is_err());
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
        }
    }

    #[test]
    fn n006_agent_caption_lifecycle_on_a_two_level_nested_table_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_two_level_nested_table()).unwrap();
        let scope = agent_scope();
        let caption = "Nested note";
        for direction in [NestedVerticalCaption::Bottom, NestedVerticalCaption::Top] {
            for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
                let input = folder.path().join(format!("{direction:?}-deep.{ext}"));
                let bytes = reader.encode_document(seed, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                let mut preview = open_deep_selected(input.clone());
                assert!(preview.has_deep_nested_selection(), "{format:?}: the copy must be two tables deep");
                let original_bytes = preview.editor.encode_document(preview.version, format).unwrap();
                let before = preview.editor.page_layout(preview.version, 0..1).unwrap();
                let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, true)
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep creation target: {error:?}"));
                assert_eq!(target.address.path.len(), 3);
                let address = target.address.clone();
                let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, Some(caption.into()))
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep creation copy: {error:?}"));
                let comparison = review.comparison();
                assert!(comparison.after.contains("중첩 깊이 2") && comparison.after.contains(caption), "{}", comparison.after);
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let created = folder.path().join(format!("{direction:?}-deep-created.{ext}"));
                preview.save_new_file(created.clone()).unwrap();
                let reopened = reader.open_file(created.clone()).unwrap();
                assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).as_deref(), Ok(caption));
                assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
                let after = reader.page_layout(reopened, 0..1).unwrap();
                assert!(only_caption_differs(&before.pages[0], &after.pages[0], caption), "{direction:?}/{format:?}");
                preview.restore_history(false);
                assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);

                let mut preview = open_deep_selected(created);
                let target = preview.capture_agent_nested_caption_lifecycle(scope, direction, false)
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep removal target: {error:?}"));
                assert_eq!(target.source(), caption);
                let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let removed = folder.path().join(format!("{direction:?}-deep-removed.{ext}"));
                preview.save_new_file(removed.clone()).unwrap();
                let reopened = reader.open_file(removed).unwrap();
                assert!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).is_err());
                assert!(reader.inspect_nested_vertical_caption_creation(reopened, 0, &address, direction).is_ok());
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
            }
        }
    }

    /// Manual 1834/1826 and AI 1835/1832 change the text of a caption two tables deep.
    /// The equal-length replacement permutes the same characters, so the centered run keeps its width.
    #[test]
    fn n006_caption_text_edits_reach_a_two_level_table_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_two_level_nested_table()).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        let scope = agent_scope();
        let cases = [
            (NestedVerticalCaption::Bottom, "Note", "Notes", "Noet"),
            (NestedVerticalCaption::Top, "표 설명", "표 설명서", "설명 표"),
        ];
        for (direction, caption, manual, agent) in cases {
            let side = NestedCaptionDirection::Vertical(direction);
            for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
                let input = folder.path().join(format!("{direction:?}-text.{ext}"));
                std::fs::write(&input, reader.encode_document(seed, format).unwrap()).unwrap();
                let mut preview = open_deep_selected(input);
                let target = preview.capture_nested_caption_target(workspace, thread).unwrap();
                let address = target.address.clone();
                assert_eq!(address.path.len(), 3, "{direction:?}/{format:?}");
                preview.apply_nested_vertical_caption_creation(target, workspace, thread, direction, caption)
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep caption: {error:?}"));
                let created = folder.path().join(format!("{direction:?}-text-created.{ext}"));
                preview.save_new_file(created.clone()).unwrap();
                let created_bytes = std::fs::read(&created).unwrap();
                let base = reader.open_file(created.clone()).unwrap();
                assert_eq!(reader.read_positioned_nested_caption(base, 0, &address, side), Ok(caption), "{direction:?}/{format:?}");
                let cells = reader.page_layout(base, 0..1).unwrap().pages[0].table_cells.clone();

                // Manual: the window's caption handle, direction read and end edit.
                let mut preview = open_deep_selected(created.clone());
                let original = preview.editor.encode_document(preview.version, format).unwrap();
                let target = preview.capture_nested_caption_target(workspace, thread).unwrap();
                let (found, source) = preview.capture_nested_caption_direction(&target, workspace, thread, Some(side))
                    .map(|(found, source)| (found, source.to_owned()))
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep caption read: {error:?}"));
                assert_eq!((found, source.as_str()), (side, caption));
                let applied = match direction {
                    NestedVerticalCaption::Bottom => preview.apply_nested_bottom_caption_end(target, workspace, thread, caption, manual),
                    NestedVerticalCaption::Top => preview.apply_nested_top_caption_hangul_end(target, workspace, thread, caption, manual),
                };
                applied.unwrap_or_else(|error| panic!("{direction:?}/{format:?} manual deep caption edit: {error:?}"));
                let edited = folder.path().join(format!("{direction:?}-text-manual.{ext}"));
                preview.save_new_file(edited.clone()).unwrap();
                let reopened = reader.open_file(edited).unwrap();
                assert_eq!(reader.read_positioned_nested_caption(reopened, 0, &address, side), Ok(manual), "{direction:?}/{format:?}");
                assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
                assert_eq!(reader.page_layout(reopened, 0..1).unwrap().pages[0].table_cells, cells, "{direction:?}/{format:?}: cells");
                preview.restore_history(false);
                assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original);

                // AI: the same owner chain binds the equal-length review.
                let mut preview = open_deep_selected(created.clone());
                let target = preview.capture_agent_positioned_nested_caption(scope, Some(side))
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep agent target: {error:?}"));
                assert_eq!((target.address.path.len(), target.source()), (3, caption));
                let review = preview.prepare_agent_positioned_nested_caption(scope, target, agent.into())
                    .unwrap_or_else(|error| panic!("{direction:?}/{format:?} deep agent copy: {error:?}"));
                let comparison = review.comparison();
                assert!(comparison.after.contains("중첩 깊이 2") && comparison.after.contains(agent), "{}", comparison.after);
                assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
                let edited = folder.path().join(format!("{direction:?}-text-agent.{ext}"));
                preview.save_new_file(edited.clone()).unwrap();
                let reopened = reader.open_file(edited).unwrap();
                assert_eq!(reader.read_positioned_nested_caption(reopened, 0, &address, side), Ok(agent), "{direction:?}/{format:?}");
                assert_eq!(reader.page_layout(reopened, 0..1).unwrap().pages[0].table_cells, cells, "{direction:?}/{format:?}: cells");
                assert_eq!(std::fs::read(&created).unwrap(), created_bytes);
            }
        }
    }

    #[test]
    fn n006_agent_bottom_caption_removal_rejects_a_moved_caret_and_keeps_neighbor_cells_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(&fixture::isolated_removable_bottom_caption()).unwrap();
        let scope = agent_scope();
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("bottom.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = open_selected(input.clone());
            let original = preview.version;
            let initial = preview.editor.page_layout(original, 0..1).unwrap();
            let target = preview.capture_agent_nested_caption_lifecycle(scope, NestedVerticalCaption::Bottom, false).unwrap();
            assert_eq!(target.source(), "Nested proof");
            let address = target.address.clone();
            assert!(preview.capture_agent_nested_caption_lifecycle(scope, NestedVerticalCaption::Top, false).is_err());
            let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();

            // Moving the caret to the neighbor cell invalidates the review.
            let neighbor = preview.page().unwrap().text.iter().find(|run| run.text == "오른쪽").unwrap().bounds;
            assert!(preview.begin_text_drag(neighbor.x + neighbor.width / 2.0, neighbor.y + neighbor.height / 2.0).is_some());
            assert!(preview.apply_agent_positioned_nested_caption(scope, review).is_err());
            assert_eq!(preview.version, original);

            let mut preview = open_selected(input.clone());
            let target = preview.capture_agent_nested_caption_lifecycle(scope, NestedVerticalCaption::Bottom, false).unwrap();
            let review = preview.prepare_agent_nested_caption_lifecycle(scope, target, None).unwrap();
            assert_eq!(preview.apply_agent_positioned_nested_caption(scope, review).map_err(|error| error.to_string()), Ok(true));
            let output = folder.path().join(format!("bottom-removed.{ext}"));
            preview.save_new_file(output.clone()).unwrap();
            let reopened = reader.open_file(output).unwrap();
            let saved = reader.page_layout(reopened, 0..1).unwrap();
            assert!(only_caption_differs(&saved.pages[0], &initial.pages[0], "Nested proof"));
            assert!(!saved.pages[0].text.iter().any(|run| run.text == "Nested proof"));
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"));
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
        }
    }
}
