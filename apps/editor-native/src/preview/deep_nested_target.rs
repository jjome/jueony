//! Target identification for a cell nested two or more tables deep.
//!
//! A depth-one target is named by its parent cell and its own cell. Deeper cells repeat the same
//! row and column numbers and often the same text at every level, so an approval is bound to:
//!
//! 1. the whole owner chain of the model address, from the body paragraph to the selected cell;
//! 2. one painted rectangle per level on the current page, and a caret that the address projects
//!    back to the place the user selected;
//! 3. a fingerprint of the chain and the leaf text, which the confirmation shows and which is
//!    derived again before reading or editing.
//!
//! Caption commands bind a deeper table through `selected_caption_address`; the engine proves
//! caption placement along the whole owner chain.

use std::sync::Arc;

use sha2::{Digest, Sha256};

use jueony_editor_native::{EditReceipt, NestedCellAddress, NestedCellTextMatch, PageRect, TextPosition,
    view_preferences::{CellTablePath, CellViewLocation}, workspaces::{ThreadId, WorkspaceId}};

use crate::agent_review::{AgentEditError, preflight_document, verify_copy};

use super::{DocumentError, DocumentVersion, Preview, body_style_selection, exact_nested_word_match,
    nested_word_hwp_readback, preflight_error};

/// Tolerance in device-independent pixels for comparing painted positions.
const PAINT_SLACK: f64 = 0.5;

/// A read or edit handle for one cell at nesting depth two or more.
pub(crate) struct DeepNestedTarget {
    editor: Arc<()>,
    workspace: WorkspaceId,
    thread: ThreadId,
    version: DocumentVersion,
    page: u32,
    address: NestedCellAddress,
    /// Painted rectangles from the outermost owner cell to the selected cell.
    frames: Vec<PageRect>,
    fingerprint: [u8; 32],
}

pub(crate) struct DeepNestedWordReview {
    target: DeepNestedTarget,
    found: NestedCellTextMatch,
    source: String,
    replacement: String,
}

pub(crate) struct ApprovedDeepNestedWord(DeepNestedWordReview);

struct SelectedDeepCell {
    page: u32,
    address: NestedCellAddress,
    frames: Vec<PageRect>,
}

fn chain_fingerprint(address: &NestedCellAddress, text: &str) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(b"jueony/deep-nested-target/1\0");
    for value in [address.anchor.section, address.anchor.index, address.path.len()] {
        digest.update((value as u64).to_le_bytes());
    }
    for step in &address.path {
        for value in [step.control as u64, u64::from(step.row), u64::from(step.column), step.paragraph as u64] {
            digest.update(value.to_le_bytes());
        }
    }
    digest.update((text.len() as u64).to_le_bytes());
    digest.update(text.as_bytes());
    digest.finalize().into()
}

fn plain_line(text: &str) -> bool {
    text.chars().take(65).count() <= 64
        && text.split(' ').all(|word| !word.is_empty() && word.chars().all(char::is_alphanumeric))
}

impl DeepNestedTarget {
    /// The number of tables between the body table and the selected cell.
    pub(crate) fn depth(&self) -> usize {
        self.address.path.len().saturating_sub(1)
    }

    /// Twelve hexadecimal digits of the chain fingerprint, for the confirmation and for logs.
    pub(crate) fn fingerprint_label(&self) -> String {
        self.fingerprint[..6].iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// One line per level, from the body table to the selected cell.
    pub(crate) fn chain(&self) -> String {
        let anchor = self.address.anchor;
        let mut lines = vec![format!("{}쪽 · 구역 {} · 본문 문단 {} · 중첩 깊이 {}",
            u64::from(self.page) + 1, anchor.section + 1, anchor.index + 1, self.depth())];
        let last = self.address.path.len().saturating_sub(1);
        for (level, step) in self.address.path.iter().enumerate() {
            let owner = if level == 0 { "본문 표".to_owned() } else { format!("{level}단계 중첩 표") };
            let role = if level == last { "선택 셀" } else { "부모 셀" };
            lines.push(format!("{owner} 컨트롤 {} · {role} {}행 {}열 · 문단 {}",
                step.control + 1, u32::from(step.row) + 1, u32::from(step.column) + 1, step.paragraph + 1));
        }
        lines.push(format!("식별 지문 {}", self.fingerprint_label()));
        lines.join("\n")
    }

    pub(crate) fn description(&self) -> String {
        format!("{}\n리비전 {}\n\n선택한 셀 문단을 이 창에 읽기 전용으로 표시할까요?", self.chain(), self.version.revision)
    }

    #[cfg(test)]
    pub(crate) fn selected_address(&self) -> &NestedCellAddress {
        &self.address
    }
}

impl DeepNestedWordReview {
    pub(crate) fn description(&self) -> String {
        format!("{}\n리비전 {}\n\n기존 문구: {}\n바꿀 문구: {}", self.target.chain(),
            self.target.version.revision, self.source, self.replacement)
    }

    pub(crate) fn respond(self, approved: bool) -> Option<ApprovedDeepNestedWord> {
        approved.then_some(ApprovedDeepNestedWord(self))
    }
}

impl Preview {
    pub(crate) fn has_deep_nested_selection(&self) -> bool {
        self.active_cell_view().is_some_and(|focus| focus.path.owners().len() >= 2)
    }

    /// Resolves the caret to a model chain and proves that every level is painted on this page.
    fn selected_deep_nested_cell(&self) -> Result<SelectedDeepCell, DocumentError> {
        // Names the refused check in test builds, so a failing run shows which proof step stopped.
        let refuse = |_stage: &str| {
            #[cfg(test)]
            eprintln!("deep nested selection refused: {_stage}");
            DocumentError::Unsupported
        };
        let focus = self.active_cell_view().ok_or(DocumentError::InvalidRange)?;
        let owners = focus.path.owners();
        if owners.len() < 2 || focus.text_anchor.is_some() || focus.input_field.is_some() {
            return Err(refuse("not a caret two or more tables deep"));
        }
        let caret = focus.caret.filter(|caret| caret.page_index == focus.page).ok_or(DocumentError::InvalidPageRange)?;
        let CellViewLocation::Caret { cell, .. } = focus.location else { return Err(DocumentError::InvalidRange) };
        let (address, byte) = body_style_selection::nested_text_position(&focus.path, focus.location)
            .ok_or(DocumentError::InvalidRange)?;
        let text = self.editor.nested_cell_text(self.version, &address).map_err(|error| {
            #[cfg(test)]
            eprintln!("deep nested selection refused: the model address does not resolve: {error:?}");
            error
        })?;
        if !text.is_char_boundary(byte) {
            return Err(DocumentError::InvalidRange);
        }
        let resolver = self.editor.cell_view_resolver(self.version)?;
        let mut frames = Vec::with_capacity(owners.len() + 1);
        for level in 0..=owners.len() {
            let table = CellTablePath::new(focus.path.root(), &owners[..level])
                .map_err(|_| refuse(&format!("owner chain path at level {level}")))?;
            let at = owners.get(level).map_or(cell, |owner| owner.cell);
            let Some((painted, bounds)) = resolver.block(&table, at, at) else {
                return Err(refuse(&format!("no painted frame at level {level}")));
            };
            let [bounds] = bounds.as_slice() else {
                return Err(refuse(&format!("{} painted frames at level {level}", bounds.len())));
            };
            if painted != focus.page {
                return Err(DocumentError::InvalidPageRange);
            }
            frames.push(*bounds);
        }
        // The address must project back to the selected caret, whose top-left lies in its own painted
        // cell, as the depth-one cell view requires. A line taller than a fixed row may run past the
        // cell's bottom edge, so the caret's height is not bound to the frame.
        let projected = resolver.caret(&focus.path, focus.location).ok_or_else(|| refuse("no projected caret"))?;
        let leaf = frames[frames.len() - 1];
        let near = |left: f64, right: f64| (left - right).abs() <= PAINT_SLACK;
        if projected.page_index != caret.page_index || !near(projected.x, caret.x) || !near(projected.y, caret.y)
            || caret.x < leaf.x - PAINT_SLACK || caret.x > leaf.x + leaf.width + PAINT_SLACK
            || caret.y < leaf.y - PAINT_SLACK || caret.y > leaf.y + leaf.height + PAINT_SLACK
        {
            return Err(refuse(&format!(
                "projected caret ({}, {}) against selected ({}, {}, height {}) in cell ({}, {}, {}, {})",
                projected.x, projected.y, caret.x, caret.y, caret.height, leaf.x, leaf.y, leaf.width, leaf.height,
            )));
        }
        Ok(SelectedDeepCell { page: focus.page, address, frames })
    }

    /// The page and model address of a selected cell two or more tables deep, after the same
    /// chain and painted-frame proof as a deep read.
    pub(super) fn selected_deep_nested_address(&self) -> Result<(u32, NestedCellAddress), DocumentError> {
        self.selected_deep_nested_cell().map(|cell| (cell.page, cell.address))
    }

    pub(crate) fn capture_deep_nested_target(
        &self, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<DeepNestedTarget, DocumentError> {
        let SelectedDeepCell { page, address, frames } = self.selected_deep_nested_cell()?;
        let fingerprint = chain_fingerprint(&address, self.editor.nested_cell_text(self.version, &address)?);
        Ok(DeepNestedTarget {
            editor: self.editor.review_identity(), workspace, thread, version: self.version, page, address, frames, fingerprint,
        })
    }

    /// Reads the leaf only while the editor, scope, revision, chain, frames and fingerprint all still match.
    pub(crate) fn read_deep_nested_target(
        &self, target: &DeepNestedTarget, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<&str, DocumentError> {
        if !Arc::ptr_eq(&self.editor.review_identity(), &target.editor) || self.version != target.version
            || workspace != target.workspace || thread != target.thread
        {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.selected_deep_nested_cell().map_err(|_| DocumentError::StaleVersion)?;
        if current.page != target.page || current.address != target.address || current.frames != target.frames {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.editor.nested_cell_text(self.version, &target.address)?;
        if chain_fingerprint(&target.address, text) != target.fingerprint {
            return Err(DocumentError::StaleVersion);
        }
        Ok(text)
    }

    /// Prepares an exact replacement of the selected deep cell's single plain paragraph.
    pub(crate) fn review_deep_nested_word(
        &self, target: DeepNestedTarget, workspace: WorkspaceId, thread: ThreadId, replacement: &str,
    ) -> Result<DeepNestedWordReview, DocumentError> {
        let source = self.read_deep_nested_target(&target, workspace, thread)?;
        if !plain_line(source) || !plain_line(replacement) || source == replacement {
            return Err(DocumentError::InvalidRange);
        }
        let matches = self.editor.find_nested_cell_text(target.version, source)?;
        let found = exact_nested_word_match(matches.matches, &target.address, 0..source.len())
            .ok_or(DocumentError::Unsupported)?;
        let source = source.to_owned();
        Ok(DeepNestedWordReview { target, found, source, replacement: replacement.to_owned() })
    }

    /// Proves the replacement on a saved and reopened copy, then edits the open document once.
    pub(crate) fn apply_deep_nested_word(
        &mut self, approved: ApprovedDeepNestedWord, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<(), DocumentError> {
        let DeepNestedWordReview { target, found, source, replacement } = approved.0;
        if self.read_deep_nested_target(&target, workspace, thread)? != source {
            return Err(DocumentError::StaleVersion);
        }
        let address = &target.address;
        let format = self.preferred_format();
        let published = std::cell::Cell::new(false);
        preflight_document(
            &self.editor, target.version, format,
            |copy, version| {
                let matches = copy.find_nested_cell_text(version, &source).map_err(AgentEditError::Engine)?;
                let candidate = exact_nested_word_match(matches.matches, address, found.bytes())
                    .ok_or(AgentEditError::PreflightReadback)?;
                let edited = copy.replace_nested_cell_match(candidate, &source, &replacement)
                    .map_err(AgentEditError::Engine)?;
                if edited.replaced != 1
                    || copy.nested_cell_text(edited.version, address) != Ok(replacement.as_str())
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(edited.version)
            },
            |copy, version, path| {
                copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)?;
                published.set(true);
                Ok(())
            },
            |copy, version, reopened, saved| {
                let strict = verify_copy(copy, version, reopened, saved);
                if strict.is_err() && published.get() && format == jueony_editor_native::DocumentFormat::Hwp {
                    // The same bounded HWP readback shift that the depth-one replacement accepts.
                    let before = copy.page_layout(version, target.page..target.page + 1).map_err(AgentEditError::Engine)?;
                    let after = reopened.page_layout(saved, target.page..target.page + 1).map_err(AgentEditError::Engine)?;
                    if before.total_pages != after.total_pages
                        || !nested_word_hwp_readback::matches(&before.pages[0], &after.pages[0], address)
                    {
                        return strict;
                    }
                    for page in (0..before.total_pages).filter(|&page| page != target.page) {
                        if copy.page_layout(version, page..page + 1) != reopened.page_layout(saved, page..page + 1) {
                            return strict;
                        }
                    }
                } else {
                    strict?;
                }
                if reopened.nested_cell_text(saved, address) != copy.nested_cell_text(version, address) {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        ).map_err(preflight_error)?;
        let receipt = self.editor.replace_nested_cell_match(found, &source, &replacement)?;
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph,
        view_preferences::{CellCoordinate, NestedTableOwner}};

    const FIXTURE: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/nested-cell-state.hwpx"));

    /// Owners of the depth-one table and of the depth-two table inside it.
    const OWNERS: [NestedTableOwner; 2] = [
        NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
        NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
    ];

    /// Places the caret through the painted position of a model cell, as a click does.
    fn point(preview: &mut Preview, owners: &[NestedTableOwner], row: u16, column: u16) {
        let root = (0..8).find_map(|index| {
            preview.editor.tables(preview.version, Paragraph { section: 0, index }).ok()?.into_iter().next()
        }).expect("outer table");
        let table = CellTablePath::new(root, owners).unwrap();
        let location = CellViewLocation::Caret { cell: CellCoordinate { row, column }, paragraph: 0, byte: 0 };
        let caret = preview.editor.cell_view_resolver(preview.version).unwrap().caret(&table, location)
            .expect("the cell must be painted");
        assert!(preview.begin_text_drag(caret.x + 1.0, caret.y + caret.height / 2.0).is_some(),
            "row {row} column {column} at depth {} must be selectable", owners.len());
    }

    fn sources(folder: &std::path::Path) -> Vec<(DocumentFormat, std::path::PathBuf, Vec<u8>)> {
        let mut author = jueony_editor_native::open();
        let seed = author.open_document(FIXTURE).unwrap();
        [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")].into_iter().map(|(format, extension)| {
            let bytes = author.encode_document(seed, format).unwrap();
            let path = folder.join(format!("deep.{extension}"));
            std::fs::write(&path, &bytes).unwrap();
            (format, path, bytes)
        }).collect()
    }

    #[test]
    fn n006_chain_fingerprint_separates_levels_cells_and_text() {
        let anchor = Paragraph { section: 0, index: 1 };
        let step = |control, row, column| jueony_editor_native::CellPathStep { control, row, column, paragraph: 0 };
        let deep = NestedCellAddress { anchor, path: vec![step(0, 0, 1), step(0, 1, 0), step(0, 0, 1)] };
        let shallow = NestedCellAddress { anchor, path: vec![step(0, 0, 1), step(0, 0, 1)] };
        let sibling = NestedCellAddress { anchor, path: vec![step(0, 0, 1), step(1, 1, 0), step(0, 0, 1)] };
        let other_anchor = NestedCellAddress { anchor: Paragraph { section: 0, index: 2 }, path: deep.path.clone() };
        let base = chain_fingerprint(&deep, "오른쪽");
        assert_eq!(base, chain_fingerprint(&deep.clone(), "오른쪽"));
        for other in [&shallow, &sibling, &other_anchor] {
            assert_ne!(base, chain_fingerprint(other, "오른쪽"));
        }
        assert_ne!(base, chain_fingerprint(&deep, "오른쪽 "));
        assert!(plain_line("가 나 다") && !plain_line("가  나") && !plain_line("") && !plain_line("셀🙂"));
    }

    #[test]
    fn n006_deep_target_binds_chain_frames_and_fingerprint_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        for (format, path, bytes) in sources(folder.path()) {
            let mut preview = Preview::new().unwrap();
            preview.open_file(path.clone()).unwrap();
            assert_eq!(preview.preferred_format(), format);
            let original = preview.version;

            // A depth-one cell keeps the existing handle and is refused by the deep one.
            point(&mut preview, &OWNERS[..1], 0, 1);
            assert!(!preview.has_deep_nested_selection());
            assert!(preview.capture_nested_table_read(workspace, thread).is_ok());
            assert_eq!(preview.capture_deep_nested_target(workspace, thread).err(), Some(DocumentError::Unsupported));

            point(&mut preview, &OWNERS, 0, 0);
            assert!(preview.has_deep_nested_selection());
            assert!(preview.capture_nested_table_read(workspace, thread).is_err(), "{format:?}: depth-one handle");
            let first = preview.capture_deep_nested_target(workspace, thread).unwrap();
            assert_eq!((first.depth(), first.address.path.len(), first.frames.len()), (2, 3, 3));
            assert_eq!(first.address.path[1].row, 1);
            assert_eq!((first.address.path[2].row, first.address.path[2].column), (0, 0));
            assert_eq!(preview.read_deep_nested_target(&first, workspace, thread), Ok("중첩 셀🙂"));
            let description = first.description();
            for part in ["중첩 깊이 2", "본문 표 컨트롤", "1단계 중첩 표", "2단계 중첩 표", "선택 셀 1행 1열", "식별 지문", "리비전"] {
                assert!(description.contains(part), "{format:?}: {part} in {description}");
            }
            assert_eq!(preview.read_deep_nested_target(&first, other_workspace, thread), Err(DocumentError::StaleVersion));

            // The same row, column and word one level up or beside it is a different target.
            point(&mut preview, &OWNERS, 0, 1);
            assert_eq!(preview.read_deep_nested_target(&first, workspace, thread), Err(DocumentError::StaleVersion));
            let second = preview.capture_deep_nested_target(workspace, thread).unwrap();
            assert_eq!(preview.read_deep_nested_target(&second, workspace, thread), Ok("오른쪽"));
            assert_ne!(first.fingerprint, second.fingerprint);
            assert_ne!(first.chain(), second.chain());
            assert_eq!(second.address.path[..2], first.address.path[..2]);
            let mut upper = second.address.clone();
            upper.path.remove(1);
            assert_eq!(preview.editor.nested_cell_text(original, &upper), Ok("오른쪽"));
            assert_ne!(chain_fingerprint(&upper, "오른쪽"), second.fingerprint);

            // A new revision invalidates the handle even when the caret stays in place.
            let edited = preview.editor.replace_all_nested_cell_text(preview.version, "둘째 왼쪽", "둘째 가쪽").unwrap();
            preview.version = edited.version;
            assert_eq!(preview.read_deep_nested_target(&second, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn n006_deep_word_replacement_changes_only_the_selected_level_in_both_formats() {
        let folder = tempfile::tempdir().unwrap();
        let mut reader = jueony_editor_native::open();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        for (format, path, bytes) in sources(folder.path()) {
            let mut preview = Preview::new().unwrap();
            preview.open_file(path.clone()).unwrap();
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let count = |page: &jueony_editor_native::DocumentPage, word: &str| {
                page.text.iter().filter(|run| run.text == word).count()
            };
            assert_eq!(count(preview.page().unwrap(), "오른쪽"), 3, "{format:?}: one word per level");

            point(&mut preview, &OWNERS, 0, 1);
            let request = |preview: &Preview| {
                let target = preview.capture_deep_nested_target(workspace, thread).unwrap();
                preview.review_deep_nested_word(target, workspace, thread, "깊은쪽").unwrap()
            };
            let review = request(&preview);
            let address = review.target.selected_address().clone();
            let mut upper = address.clone();
            upper.path.remove(1);
            for part in ["중첩 깊이 2", "식별 지문", "기존 문구: 오른쪽", "바꿀 문구: 깊은쪽"] {
                assert!(review.description().contains(part), "{format:?}: {part}");
            }
            assert!(review.respond(false).is_none());
            let target = preview.capture_deep_nested_target(workspace, thread).unwrap();
            assert_eq!(preview.review_deep_nested_word(target, workspace, thread, "깊은 🙂").err(), Some(DocumentError::InvalidRange));

            // Another scope or another selected cell must not consume the approval.
            let wrong_scope = request(&preview).respond(true).unwrap();
            assert_eq!(preview.apply_deep_nested_word(wrong_scope, other_workspace, thread), Err(DocumentError::StaleVersion));
            let wrong_cell = request(&preview).respond(true).unwrap();
            point(&mut preview, &OWNERS, 1, 0);
            assert_eq!(preview.apply_deep_nested_word(wrong_cell, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, original);
            preview.restore_history(false);
            assert_eq!(preview.version, original);

            point(&mut preview, &OWNERS, 0, 1);
            let approved = request(&preview).respond(true).unwrap();
            preview.apply_deep_nested_word(approved, workspace, thread)
                .unwrap_or_else(|error| panic!("{format:?} deep word approval: {error:?}"));
            assert_eq!(preview.version.revision, original.revision + 1);
            let output = folder.path().join(format!("approved.{}", if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" }));
            preview.save_new_file(output.clone()).unwrap();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.nested_cell_text(saved, &address), Ok("깊은쪽"));
            assert_eq!(reader.nested_cell_text(saved, &upper), Ok("오른쪽"));
            let page = &reader.page_layout(saved, 0..1).unwrap().pages[0];
            assert_eq!((count(page, "오른쪽"), count(page, "깊은쪽")), (2, 1));
            // The renderer may paint an emoji as its own run, so read the page text in paint order.
            let painted: String = page.text.iter().map(|run| run.text.as_str()).collect();
            for kept in ["중첩 셀🙂", "표 앞"] {
                assert!(painted.contains(kept), "{format:?}: {kept} in {painted}");
            }

            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }
}
