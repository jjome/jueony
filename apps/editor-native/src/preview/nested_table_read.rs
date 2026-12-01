use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{EditReceipt, Jueony, NestedCaptionDirection, NestedCellAddress, NestedCellTextMatch,
    NestedVerticalCaption, TextPosition, is_manual_nested_hangul_caption_end_change, is_nested_caption_end_change,
    workspaces::{ThreadId, WorkspaceId}};

use crate::agent_review::{AgentEditError, preflight_document, verify_copy};
use crate::agent_review::{AgentReviewText, document_error, next_paragraph_style::NextStyleScope, verify_bound_source};
#[path = "nested_word_hwp_readback.rs"]
mod nested_word_hwp_readback;
#[path = "nested_caption_lifecycle.rs"]
mod nested_caption_lifecycle;
#[path = "deep_nested_target.rs"]
mod deep_nested_target;
#[path = "nested_cell_agent.rs"]
mod nested_cell_agent;
#[path = "nested_span_agent.rs"]
mod nested_span_agent;
pub(crate) use nested_caption_lifecycle::NestedCaptionCommand;
pub(crate) use nested_cell_agent::NestedCellTextReview;
pub(crate) use nested_span_agent::NestedSpanReview;

use super::{DocumentError, DocumentVersion, Preview, body_style_selection};

/// A local read handle. The caller must supply the current workspace and thread
/// again on use, from the live workspace session.
pub(crate) struct NestedTableReadTarget {
    editor: Arc<()>,
    workspace: WorkspaceId,
    thread: ThreadId,
    version: DocumentVersion,
    page: u32,
    address: NestedCellAddress,
}

pub(crate) struct NestedWordReview {
    target: NestedTableReadTarget,
    found: NestedCellTextMatch,
    source: String,
    replacement: String,
}

pub(crate) struct ApprovedNestedWord(NestedWordReview);

pub(crate) struct PositionedNestedCaptionTarget {
    direction: jueony_editor_native::NestedCaptionDirection,
    scope: NextStyleScope,
    owner: Arc<()>,
    version: DocumentVersion,
    page: u32,
    address: NestedCellAddress,
    byte: usize,
    file: (PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint),
    layout: jueony_editor_native::PageLayout,
    source: String,
}

pub(crate) struct PositionedNestedCaptionReview {
    target: PositionedNestedCaptionTarget,
    replacement: String,
    operation: PositionedNestedCaptionOperation,
}

enum PositionedNestedCaptionOperation {
    EqualLength,
    TopHangulEnd,
    BottomAsciiEnd,
    /// Adds a caption where none exists. The target source is empty.
    Create,
    /// Deletes the whole stored caption. The replacement is empty.
    Remove,
}

impl PositionedNestedCaptionTarget {
    pub(crate) fn source(&self) -> &str { &self.source }
    pub(crate) fn direction(&self) -> jueony_editor_native::NestedCaptionDirection { self.direction }
}

impl PositionedNestedCaptionReview {
    pub(crate) fn direction(&self) -> jueony_editor_native::NestedCaptionDirection { self.target.direction }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured(&self.owner());
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The caption of the nested table cell and its text, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured(&self.owner()).units
    }

    /// The page, body paragraph and owner cell path of the caption.
    fn owner(&self) -> String {
        let target = &self.target;
        let side = nested_caption_label(target.direction);
        let anchor = target.address.anchor;
        match target.address.path.as_slice() {
            [parent, cell] => format!("{}쪽 · 구역 {} · 본문 문단 {} · 부모 셀 {}행 {}열 · 중첩 셀 {}행 {}열 · {side} 캡션",
                target.page + 1, anchor.section + 1, anchor.index + 1,
                u32::from(parent.row) + 1, u32::from(parent.column) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            steps => {
                // Deeper captions name every owner cell from the body table to the selected cell.
                let chain = steps.iter().map(|step| format!("{}행 {}열", u32::from(step.row) + 1, u32::from(step.column) + 1))
                    .collect::<Vec<_>>().join(" › ");
                format!("{}쪽 · 구역 {} · 본문 문단 {} · 중첩 깊이 {} · 부모 셀 경로 {chain} · {side} 캡션",
                    target.page + 1, anchor.section + 1, anchor.index + 1, steps.len().saturating_sub(1))
            }
        }
    }

    /// Writes the caption text after its owner line and places its unit at the owner.
    fn structured(&self, owner: &str) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let describe = |text: &str| {
            if text.is_empty() { return "\n캡션 없음".to_owned(); }
            let lines = text.split('\n').count();
            let characters = text.chars().filter(|&ch| ch != '\n' && ch != '\r').count();
            format!("\n캡션 문구: {lines}줄 · {characters}자\n{text}")
        };
        let value = |caption: &str| {
            let mut lines = caption.lines();
            let first = lines.next().unwrap_or_default().to_owned();
            match lines.count() {
                0 => first,
                more => format!("{first} 외 {more}줄"),
            }
        };
        let (source, replacement) = (self.target.source.as_str(), self.replacement.as_str());
        // Adding or deleting a whole caption is an insertion or a deletion, not a replacement.
        let unit = match self.operation {
            PositionedNestedCaptionOperation::Create => StructureUnit::insert(StructureKind::Object, owner, &value(replacement)),
            PositionedNestedCaptionOperation::Remove => StructureUnit::delete(StructureKind::Object, owner, &value(source)),
            _ => StructureUnit::replace(StructureKind::Object, owner, &value(source), &value(replacement)),
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(unit).both(owner).sides(&describe(source), &describe(replacement));
        text.finish()
    }

    fn apply_to(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, DocumentError> {
        let target = &self.target;
        let (page, address, source, replacement) = (target.page, &target.address, &target.source, &self.replacement);
        match self.operation {
            PositionedNestedCaptionOperation::EqualLength => {
                editor.replace_positioned_nested_caption(version, page, address, source, replacement, target.direction)
            }
            PositionedNestedCaptionOperation::TopHangulEnd => {
                editor.change_nested_top_caption_hangul_end(version, page, address, source, replacement)
            }
            PositionedNestedCaptionOperation::BottomAsciiEnd => {
                editor.change_nested_bottom_caption_end(version, page, address, source, replacement)
            }
            PositionedNestedCaptionOperation::Create | PositionedNestedCaptionOperation::Remove => {
                let NestedCaptionDirection::Vertical(direction) = target.direction else {
                    return Err(DocumentError::Unsupported);
                };
                if matches!(self.operation, PositionedNestedCaptionOperation::Create) {
                    editor.create_nested_vertical_caption(version, page, address, direction, replacement)
                } else {
                    editor.remove_nested_vertical_caption(version, page, address, direction, source)
                }
            }
        }
    }
}

impl NestedWordReview {
    pub(crate) fn description(&self) -> String {
        format!("{}\n리비전 {}\n\n기존 문구: {}\n바꿀 문구: {}", self.target.word_location(),
            self.target.version.revision, self.source, self.replacement)
    }

    pub(crate) fn respond(self, approved: bool) -> Option<ApprovedNestedWord> {
        approved.then_some(ApprovedNestedWord(self))
    }
}

impl NestedTableReadTarget {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn selected_address(&self) -> &NestedCellAddress {
        &self.address
    }

    pub(crate) fn description(&self) -> String {
        format!("{}\n\n선택한 셀 문단을 이 창에 읽기 전용으로 표시할까요?", self.location())
    }

    fn location(&self) -> String {
        let (page, anchor) = (u64::from(self.page) + 1, self.address.anchor);
        if let [parent, cell] = self.address.path.as_slice() {
            return format!("{page}쪽 · 구역 {} · 문단 {}의 중첩 표\n부모 셀 {}행 {}열 · 부모 문단 {}\n선택 셀 {}행 {}열 · 문단 {}",
                anchor.section + 1, anchor.index + 1,
                u32::from(parent.row) + 1, u32::from(parent.column) + 1, parent.paragraph + 1,
                u32::from(cell.row) + 1, u32::from(cell.column) + 1, cell.paragraph + 1);
        }
        // A caption target two or more tables deep names every owner cell from the body table down.
        let last = self.address.path.len().saturating_sub(1);
        let mut lines = vec![format!("{page}쪽 · 구역 {} · 문단 {}의 중첩 표 · 중첩 깊이 {last}",
            anchor.section + 1, anchor.index + 1)];
        for (level, step) in self.address.path.iter().enumerate() {
            let owner = if level == 0 { "본문 표".to_owned() } else { format!("{level}단계 중첩 표") };
            let role = if level == last { "선택 셀" } else { "부모 셀" };
            lines.push(format!("{owner} 컨트롤 {} · {role} {}행 {}열 · 문단 {}", step.control + 1,
                u32::from(step.row) + 1, u32::from(step.column) + 1, step.paragraph + 1));
        }
        lines.join("\n")
    }

    fn word_location(&self) -> String {
        let [parent, cell] = self.address.path.as_slice() else { return self.location() };
        format!("{}\n본문 표 컨트롤 위치 {} · 중첩 표 컨트롤 위치 {}",
            self.location(), parent.control + 1, cell.control + 1)
    }
}

fn exact_nested_word_match(
    matches: impl IntoIterator<Item = NestedCellTextMatch>, address: &NestedCellAddress,
    bytes: std::ops::Range<usize>,
) -> Option<NestedCellTextMatch> {
    let mut matching = matches.into_iter()
        .filter(|item| item.address() == address && item.bytes() == bytes);
    let found = matching.next()?;
    matching.next().is_none().then_some(found)
}

impl Preview {
    #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub(crate) fn change_agent_caption_test_font(&mut self) -> Result<(), DocumentError> {
        let paragraph = jueony_editor_native::Paragraph { section: 0, index: 1 };
        let version = self.editor.set_body_font_size(self.version, jueony_editor_native::TextRange {
            paragraph, bytes: 0.."다".len(),
        }, 1400)?;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph, byte: 0 } }));
        Ok(())
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub(crate) fn deny_agent_caption_test_edit(&mut self, path: PathBuf) {
        self.editor.bind_workspace_edit_policy(self.version, None, path);
        assert_eq!(self.editor.check_document_edit_policy(self.version), Err(DocumentError::ProtectedDocument));
    }

    pub(crate) fn capture_agent_positioned_nested_caption(
        &self, scope: NextStyleScope, direction: Option<jueony_editor_native::NestedCaptionDirection>,
    ) -> Result<PositionedNestedCaptionTarget, AgentEditError> {
        if !matches!(scope, (Some(_), Some((Some(_), _)))) {
            return Err(AgentEditError::ChangedContext);
        }
        // A table two or more levels deep is bound through its owner chain, as for creation and removal.
        let (page, address) = self.selected_caption_address().map_err(document_error)?;
        let focus = self.active_cell_view().ok_or(AgentEditError::ChangedContext)?;
        let (_, byte) = body_style_selection::nested_text_position(&focus.path, focus.location).ok_or(AgentEditError::ChangedContext)?;
        let (direction, source) = self.read_nested_caption_in_direction(self.version, page, &address, direction)
            .map_err(document_error)?;
        if source.chars().take(257).count() > 256 { return Err(AgentEditError::ProtectedRange); }
        self.editor.check_document_edit_policy(self.version).map_err(document_error)?;
        verify_bound_source(&self.editor, self.version)?;
        Ok(PositionedNestedCaptionTarget {
            direction, scope, owner: self.editor.review_identity(), version: self.version, page, address, byte,
            file: self.view_source().map_err(|_| AgentEditError::SourceUnavailable)?,
            layout: self.editor.page_layout(self.version, page..page + 1).map_err(document_error)?,
            source: source.to_owned(),
        })
    }

    pub(crate) fn prepare_agent_positioned_nested_caption(
        &self, scope: NextStyleScope, target: PositionedNestedCaptionTarget, replacement: String,
    ) -> Result<PositionedNestedCaptionReview, AgentEditError> {
        if replacement == target.source || replacement.trim() != replacement || replacement.chars().any(char::is_control) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let operation = if replacement.chars().map(char::len_utf16).eq(target.source.chars().map(char::len_utf16)) {
            PositionedNestedCaptionOperation::EqualLength
        } else {
            match target.direction {
                NestedCaptionDirection::Vertical(NestedVerticalCaption::Top)
                    if is_manual_nested_hangul_caption_end_change(&target.source, &replacement) =>
                    PositionedNestedCaptionOperation::TopHangulEnd,
                NestedCaptionDirection::Vertical(NestedVerticalCaption::Bottom)
                    if is_nested_caption_end_change(&target.source, &replacement) =>
                    PositionedNestedCaptionOperation::BottomAsciiEnd,
                _ => return Err(AgentEditError::InvalidReplacement),
            }
        };
        let review = PositionedNestedCaptionReview { target, replacement, operation };
        self.check_agent_positioned_nested_caption(scope, &review)?;
        let target = &review.target;
        let bytes = self.editor.encode_document(target.version, self.preferred_format())
            .map_err(|_| AgentEditError::PreflightSave)?;
        let mut copy = jueony_editor_native::open();
        let version = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        review.apply_to(&mut copy, version).map_err(document_error)?;
        Ok(review)
    }

    pub(crate) fn check_agent_positioned_nested_caption(&self, scope: NextStyleScope, review: &PositionedNestedCaptionReview)
        -> Result<(), AgentEditError>
    {
        let expected = &review.target;
        if scope != expected.scope || self.version != expected.version
            || !Arc::ptr_eq(&self.editor.review_identity(), &expected.owner)
        {
            return Err(AgentEditError::ChangedContext);
        }
        let current = match (&review.operation, expected.direction) {
            (PositionedNestedCaptionOperation::Create, NestedCaptionDirection::Vertical(direction)) =>
                self.capture_agent_nested_caption_lifecycle(scope, direction, true)?,
            (PositionedNestedCaptionOperation::Remove, NestedCaptionDirection::Vertical(direction)) =>
                self.capture_agent_nested_caption_lifecycle(scope, direction, false)?,
            (PositionedNestedCaptionOperation::Create | PositionedNestedCaptionOperation::Remove, _) =>
                return Err(AgentEditError::ChangedContext),
            _ => self.capture_agent_positioned_nested_caption(scope, Some(expected.direction))?,
        };
        if current.page != expected.page || current.address != expected.address || current.byte != expected.byte
            || current.source != expected.source || current.layout != expected.layout || current.file != expected.file
        {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    pub(crate) fn apply_agent_positioned_nested_caption(&mut self, scope: NextStyleScope, review: PositionedNestedCaptionReview)
        -> Result<bool, AgentEditError>
    {
        self.check_agent_positioned_nested_caption(scope, &review)?;
        let target = &review.target;
        let version = review.apply_to(&mut self.editor, target.version).map_err(document_error)?;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: target.address.anchor, byte: 0 } }));
        Ok(version != target.version)
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn advance_nested_read_test_revision(&mut self) -> Result<(), DocumentError> {
        let receipt = self.editor.replace_all_nested_cell_text(self.version, "오른쪽", "새내용")?;
        self.version = receipt.version;
        Ok(())
    }

    /// Prepares an exact replacement of the selected cell's single plain paragraph.
    pub(crate) fn review_nested_word(
        &self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, replacement: &str,
    ) -> Result<NestedWordReview, DocumentError> {
        let source = self.read_nested_table_target(&target, workspace, thread)?;
        let plain_line = |text: &str| {
            text.chars().take(65).count() <= 64
                && text.split(' ').all(|word| !word.is_empty() && word.chars().all(char::is_alphanumeric))
        };
        if !plain_line(source) || !plain_line(replacement) || source == replacement {
            return Err(DocumentError::InvalidRange);
        }
        let matches = self.editor.find_nested_cell_text(target.version, source)?;
        let found = exact_nested_word_match(matches.matches, &target.address, 0..source.len())
            .ok_or(DocumentError::Unsupported)?;
        Ok(NestedWordReview {
            target, found, source: source.to_owned(), replacement: replacement.to_owned(),
        })
    }

    pub(crate) fn apply_nested_word(
        &mut self, approved: ApprovedNestedWord, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<(), DocumentError> {
        self.apply_nested_word_with_save(approved, workspace, thread, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        })
    }

    fn apply_nested_word_with_save(
        &mut self, approved: ApprovedNestedWord, workspace: WorkspaceId, thread: ThreadId,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<(), DocumentError> {
        let NestedWordReview { target, found, source, replacement } = approved.0;
        if self.read_nested_table_target(&target, workspace, thread)? != source {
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
                save(copy, version, path)?;
                published.set(true);
                Ok(())
            },
            |copy, version, reopened, saved| {
                let strict = verify_copy(copy, version, reopened, saved);
                if strict.is_err() && published.get() && format == jueony_editor_native::DocumentFormat::Hwp {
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

    pub(crate) fn has_nested_read_selection(&self) -> bool {
        self.active_cell_view().is_some_and(|focus| !focus.path.owners().is_empty())
    }

    fn selected_single_nested_read_address(&self) -> Result<(u32, NestedCellAddress), DocumentError> {
        let focus = self.active_cell_view().ok_or(DocumentError::InvalidRange)?;
        if focus.path.owners().len() != 1 || focus.text_anchor.is_some() {
            return Err(DocumentError::Unsupported);
        }
        if focus.caret.is_none_or(|caret| caret.page_index != focus.page) {
            return Err(DocumentError::InvalidPageRange);
        }
        let (address, byte) = body_style_selection::nested_text_position(&focus.path, focus.location)
            .ok_or(DocumentError::InvalidRange)?;
        let text = self.editor.nested_cell_text(self.version, &address)?;
        if !text.is_char_boundary(byte) {
            return Err(DocumentError::InvalidRange);
        }
        Ok((focus.page, address))
    }

    pub(crate) fn capture_nested_table_read(
        &self, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<NestedTableReadTarget, DocumentError> {
        let (page, address) = self.selected_single_nested_read_address()?;
        Ok(NestedTableReadTarget {
            editor: self.editor.review_identity(), workspace, thread, version: self.version, page, address,
        })
    }

    pub(crate) fn inspect_nested_vertical_caption_creation(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, direction: NestedVerticalCaption,
    ) -> Result<(), DocumentError> {
        self.read_nested_table_target(target, workspace, thread)?;
        self.editor.inspect_nested_vertical_caption_creation(target.version, target.page, &target.address, direction)
    }

    pub(crate) fn apply_nested_vertical_caption_creation(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, direction: NestedVerticalCaption, text: &str,
    ) -> Result<(), DocumentError> {
        self.read_nested_table_target(&target, workspace, thread)?;
        let version = self.editor.create_nested_vertical_caption(target.version, target.page, &target.address, direction, text)?;
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn inspect_nested_vertical_caption_removal(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, direction: NestedVerticalCaption,
    ) -> Result<String, DocumentError> {
        self.read_nested_table_target(target, workspace, thread)?;
        self.editor.inspect_nested_vertical_caption_removal(target.version, target.page, &target.address, direction)
    }

    pub(crate) fn apply_nested_vertical_caption_removal(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, direction: NestedVerticalCaption, source: &str,
    ) -> Result<(), DocumentError> {
        self.read_nested_table_target(&target, workspace, thread)?;
        let version = self.editor.remove_nested_vertical_caption(target.version, target.page, &target.address, direction, source)?;
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn apply_positioned_nested_caption(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
        source: &str, replacement: &str, direction: jueony_editor_native::NestedCaptionDirection,
    ) -> Result<(), DocumentError> {
        if self.read_positioned_nested_caption_target(&target, workspace, thread, direction)? != source {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.replace_positioned_nested_caption(target.version, target.page, &target.address, source, replacement, direction)?;
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn read_nested_top_caption_end_target(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<&str, DocumentError> {
        self.read_nested_table_target(target, workspace, thread)?;
        self.editor.read_nested_top_caption_for_end_edit(target.version, target.page, &target.address)
    }

    pub(crate) fn apply_nested_top_caption_end(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
        source: &str, replacement: &str,
    ) -> Result<(), DocumentError> {
        if self.read_nested_top_caption_end_target(&target, workspace, thread)? != source {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.change_nested_top_caption_end(target.version, target.page, &target.address, source, replacement)?;
        let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn apply_nested_top_caption_hangul_end(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, source: &str, replacement: &str,
    ) -> Result<(), DocumentError> {
        use jueony_editor_native::{NestedCaptionDirection, NestedVerticalCaption};
        if self.read_positioned_nested_caption_target(&target, workspace, thread,
            NestedCaptionDirection::Vertical(NestedVerticalCaption::Top))? != source
        {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.change_nested_top_caption_hangul_end(
            target.version, target.page, &target.address, source, replacement)?;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: target.address.anchor, byte: 0 } }));
        Ok(())
    }

    pub(crate) fn apply_nested_bottom_caption_end(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId, source: &str, replacement: &str,
    ) -> Result<(), DocumentError> {
        use jueony_editor_native::{NestedCaptionDirection, NestedVerticalCaption};
        if self.read_positioned_nested_caption_target(&target, workspace, thread,
            NestedCaptionDirection::Vertical(NestedVerticalCaption::Bottom))? != source
        {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.change_nested_bottom_caption_end(
            target.version, target.page, &target.address, source, replacement)?;
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: target.address.anchor, byte: 0 } }));
        Ok(())
    }

    pub(crate) fn preview_nested_caption_macro(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
        request: Result<String, &jueony_editor_native::macro_replay::DocumentMacro>, bottom: bool,
    ) -> Result<jueony_editor_native::macro_replay::NestedCaptionProposal, jueony_editor_native::macro_replay::ReplayError> {
        use jueony_editor_native::macro_replay::{NestedCaptionProposal, ReplayError};
        self.read_nested_table_target(target, workspace, thread).map_err(|_| ReplayError::ChangedNestedCaption)?;
        let format = self.preferred_format();
        match request {
            Ok(replacement) if bottom => NestedCaptionProposal::preview_bottom(&self.editor, target.version, target.page, &target.address, format, replacement),
            Err(recipe) if bottom => recipe.preview_recorded_bottom_caption(&self.editor, target.version, target.page, &target.address, format),
            Ok(replacement) => NestedCaptionProposal::preview(&self.editor, target.version, target.page, &target.address, format, replacement),
            Err(recipe) => recipe.preview_recorded_nested_caption(&self.editor, target.version, target.page, &target.address, format),
        }
    }

    pub(crate) fn apply_nested_caption_macro<P>(
        &mut self, target: NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
        approved: jueony_editor_native::macro_replay::ApprovedNestedCaption,
        publish: Option<impl FnOnce(&jueony_editor_native::macro_replay::DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<(), P>, jueony_editor_native::macro_replay::ReplayError> {
        use jueony_editor_native::macro_replay::ReplayError;
        self.read_nested_table_target(&target, workspace, thread).map_err(|_| ReplayError::ChangedNestedCaption)?;
        match approved.apply(&mut self.editor, target.version, &target.address, publish)? {
            Ok(version) => {
                let caret = TextPosition { paragraph: target.address.anchor, byte: 0 };
                self.apply_edit(Ok(EditReceipt { version, caret }));
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(error)),
        }
    }

    pub(crate) fn read_positioned_nested_caption_target(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
        direction: jueony_editor_native::NestedCaptionDirection,
    ) -> Result<&str, DocumentError> {
        self.read_nested_table_target(target, workspace, thread)?;
        self.editor.read_positioned_nested_caption(target.version, target.page, &target.address, direction)
    }

    pub(crate) fn capture_nested_caption_direction(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
        direction: Option<jueony_editor_native::NestedCaptionDirection>,
    ) -> Result<(jueony_editor_native::NestedCaptionDirection, &str), DocumentError> {
        self.read_nested_table_target(target, workspace, thread)?;
        self.read_nested_caption_in_direction(target.version, target.page, &target.address, direction)
    }

    fn read_nested_caption_in_direction(
        &self, version: DocumentVersion, page: u32, address: &NestedCellAddress, direction: Option<jueony_editor_native::NestedCaptionDirection>,
    ) -> Result<(jueony_editor_native::NestedCaptionDirection, &str), DocumentError> {
        use jueony_editor_native::NestedCaptionDirection;
        let read = |direction| self.editor.read_positioned_nested_caption(version, page, address, direction)
            .map(|text| (direction, text));
        match direction {
            Some(direction) => read(direction),
            None => read(NestedCaptionDirection::Left).or_else(|_| read(NestedCaptionDirection::Right)),
        }
    }

    pub(crate) fn read_nested_caption_target(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<&str, DocumentError> {
        self.read_nested_table_target(target, workspace, thread)?;
        self.editor.read_nested_table_caption(target.version, target.page, &target.address)
    }

    pub(crate) fn read_nested_table_target(
        &self, target: &NestedTableReadTarget, workspace: WorkspaceId, thread: ThreadId,
    ) -> Result<&str, DocumentError> {
        if !Arc::ptr_eq(&self.editor.review_identity(), &target.editor) || self.version != target.version
            || workspace != target.workspace || thread != target.thread
        {
            return Err(DocumentError::StaleVersion);
        }
        // A depth-one target never matches a deeper selection, and a deep caption target is
        // re-bound through its owner chain and painted frames.
        let (page, address) = self.selected_caption_address().map_err(|_| DocumentError::StaleVersion)?;
        if page != target.page || address != target.address {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.nested_cell_text(self.version, &target.address)
    }
}

pub(crate) fn nested_caption_label(direction: jueony_editor_native::NestedCaptionDirection) -> &'static str {
    use jueony_editor_native::{NestedCaptionDirection::*, NestedVerticalCaption};
    match direction {
        Vertical(NestedVerticalCaption::Top) => "위쪽",
        Vertical(NestedVerticalCaption::Bottom) => "아래쪽",
        Left => "왼쪽",
        Right => "오른쪽",
    }
}

fn preflight_error(error: AgentEditError) -> DocumentError {
    match error {
        AgentEditError::SourceChanged | AgentEditError::SourceUnavailable => DocumentError::StaleVersion,
        AgentEditError::Engine(error) => error,
        _ => DocumentError::EngineFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n006_nested_read_rechecks_workspace_editor_and_cell() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("nested.hwpx");
        let bytes = include_bytes!("../../tests/fixtures/g132-nested-span.hwpx");
        std::fs::write(&path, bytes).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();

        let mut preview = Preview::new().unwrap();
        preview.open_file(path.clone()).unwrap();
        let point = |preview: &mut Preview, text| {
            let rect = preview.page().unwrap().text.iter().find(|run| run.text == text).unwrap().bounds;
            assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
        };
        point(&mut preview, "왼쪽");
        let target = preview.capture_nested_table_read(workspace, thread).unwrap();
        assert_eq!(target.address.path.len(), 2);
        assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Ok("왼쪽"));
        assert_eq!(preview.read_nested_table_target(&target, other_workspace, thread), Err(DocumentError::StaleVersion));
        point(&mut preview, "오른쪽");
        assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));

        let right = preview.capture_nested_table_read(workspace, thread).unwrap();
        assert_eq!(right.address.anchor, target.address.anchor);
        assert_eq!(right.address.path[0], target.address.path[0]);
        assert_ne!(right.address.path[1], target.address.path[1]);

        let edited = preview.editor.replace_all_nested_cell_text(preview.version, "오른쪽", "새내용").unwrap();
        assert_ne!(edited.version, target.version);
        preview.version = edited.version;
        assert_eq!(preview.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));

        let mut other = Preview::new().unwrap();
        other.open_file(path.clone()).unwrap();
        point(&mut other, "왼쪽");
        assert_eq!(other.read_nested_table_target(&target, workspace, thread), Err(DocumentError::StaleVersion));
        assert_eq!(std::fs::read(path).unwrap(), bytes.as_slice());
    }

    fn equal_words_in_nested_tables(same_parent: bool) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};

        let seed = include_bytes!("../../tests/fixtures/g132-nested-span.hwpx");
        let mut archive = zip::ZipArchive::new(Cursor::new(seed)).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            output.start_file(entry.name(), zip::write::SimpleFileOptions::default()
                .compression_method(entry.compression())).unwrap();
            if entry.name() == "Contents/section0.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let start = xml.match_indices("<hp:tbl ").nth(1).unwrap().0;
                let end = start + xml[start..].find("</hp:tbl>").unwrap() + "</hp:tbl>".len();
                let mut twin = xml[start..end].replacen("id=\"1\"", "id=\"3\"", 1);
                let marker = twin.find("폭기준").unwrap();
                let cell = twin[..marker].rfind("<hp:tc ").unwrap();
                let protect = cell + twin[cell..marker].find("protect=\"0\"").unwrap();
                twin.replace_range(protect..protect + "protect=\"0\"".len(), "protect=\"1\"");
                let twin = twin.replace("폭기준", "보호기준");
                let neighbor = "<hp:t>이웃셀</hp:t>";
                assert_eq!(xml.matches(neighbor).count(), 1);
                if same_parent {
                    xml.insert_str(end, &twin);
                } else {
                    xml = xml.replace(neighbor, &format!("{twin}{neighbor}"));
                }
                output.write_all(xml.as_bytes()).unwrap();
            } else {
                std::io::copy(&mut entry, &mut output).unwrap();
            }
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn n006_word_review_distinguishes_sibling_controls_in_one_parent_paragraph() {
        let mut editor = jueony_editor_native::open();
        let bytes = equal_words_in_nested_tables(true);
        let version = editor.open_document(&bytes).unwrap();
        let source = "왼쪽";
        let found = editor.find_nested_cell_text(version, source).unwrap().matches;
        let [first, second] = found.as_slice() else { panic!("expected two whole-cell matches") };
        assert_eq!((first.address().path.len(), second.address().path.len()), (2, 2));
        let address = second.address().clone();
        assert_eq!(first.address().anchor, address.anchor);
        assert_eq!(first.address().path[0], address.path[0]);
        assert_ne!(first.address().path[1].control, address.path[1].control);
        let mut leaf = address.path[1];
        leaf.control = first.address().path[1].control;
        assert_eq!(first.address().path[1], leaf);
        let review = |matched: &NestedCellTextMatch| NestedWordReview {
            target: NestedTableReadTarget {
                editor: editor.review_identity(),
                workspace: serde_json::from_str("1").unwrap(),
                thread: serde_json::from_str("1").unwrap(),
                version, page: 0, address: matched.address().clone(),
            },
            found: matched.clone(), source: source.to_owned(), replacement: "가쪽".into(),
        };
        assert_eq!(review(first).target.description(), review(second).target.description());
        assert_ne!(review(first).description(), review(second).description());
        assert_eq!(exact_nested_word_match(found.iter().cloned(), &address, 0..source.len()).as_ref(), Some(second));
        assert!(exact_nested_word_match([first.clone(), first.clone()], &address, 0..source.len()).is_none());
        assert!(exact_nested_word_match([second.clone(), second.clone()], &address, 0..source.len()).is_none());
        assert!(exact_nested_word_match(found.iter().cloned(), &address, 0..1).is_none());
    }

    #[test]
    fn n006_sibling_hwpx_render_focus_and_word_approval_keep_exact_control() {
        sibling_render_focus_and_word_approval(jueony_editor_native::DocumentFormat::Hwpx, "hwpx");
    }

    #[test]
    fn n006_sibling_hwp_render_focus_and_word_approval_keep_exact_control() {
        sibling_render_focus_and_word_approval(jueony_editor_native::DocumentFormat::Hwp, "hwp");
    }

    fn sibling_render_focus_and_word_approval(format: jueony_editor_native::DocumentFormat, extension: &str) {
        let folder = tempfile::tempdir().unwrap();
        let source_path = folder.path().join(format!("siblings.{extension}"));
        let seed = equal_words_in_nested_tables(true);
        let bytes = if format == jueony_editor_native::DocumentFormat::Hwp {
            let mut author = jueony_editor_native::open();
            let version = author.open_document(&seed).unwrap();
            author.encode_document(version, format)
                .expect("HWP synthesis must preserve the sibling source")
        } else {
            seed
        };
        std::fs::write(&source_path, &bytes).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(source_path.clone()).unwrap();
        assert_eq!(preview.preferred_format(), format);
        let original = preview.version;
        let page = preview.page().unwrap();
        let words: Vec<_> = page.text.iter().filter(|run| run.text == "왼쪽").map(|run| run.bounds).collect();
        let [first, second] = words.as_slice() else {
            panic!("same-parent {format:?} must render two word witnesses on the selected page, got {words:?}");
        };
        let protected = page.text.iter().find(|run| run.text == "보호기준")
            .expect("protected sibling cell must remain visible").bounds;
        let point = |preview: &mut Preview, bounds: &jueony_editor_native::PageRect| {
            assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some(),
                "rendered word must be independently selectable at {bounds:?}");
        };
        point(&mut preview, first);
        let first_target = preview.capture_nested_table_read(workspace, thread).unwrap();
        let first_address = first_target.address.clone();
        assert_eq!(preview.read_nested_table_target(&first_target, workspace, thread), Ok("왼쪽"));
        let first_review = preview.review_nested_word(first_target, workspace, thread, "가쪽").unwrap();
        let first_description = first_review.description();
        let approval = first_review.respond(true).unwrap();

        point(&mut preview, second);
        let second_target = preview.capture_nested_table_read(workspace, thread).unwrap();
        let second_address = second_target.address.clone();
        assert_eq!(first_address.path[0], second_address.path[0]);
        assert_ne!(first_address.path[1].control, second_address.path[1].control,
            "two painted words must resolve to different controls");
        assert_eq!(preview.read_nested_table_target(&second_target, workspace, thread), Ok("왼쪽"));
        let second_review = preview.review_nested_word(second_target, workspace, thread, "가쪽").unwrap();
        assert_ne!(first_description, second_review.description());
        assert_eq!(preview.apply_nested_word(approval, workspace, thread), Err(DocumentError::StaleVersion));

        // Derive the protected address from the second control, even when hit testing refuses it.
        let mut protected_address = second_address.clone();
        protected_address.path[1].row = 1;
        assert_eq!(preview.editor.nested_cell_text(original, &protected_address), Err(DocumentError::Unsupported));
        let _ = preview.begin_text_drag(protected.x + protected.width / 2.0, protected.y + protected.height / 2.0);
        assert!(preview.capture_nested_table_read(workspace, thread).is_err(),
            "protected hit must not produce a new word proposal or reuse the previous selection");
        assert_eq!(preview.version, original);
        assert_eq!(std::fs::read(&source_path).unwrap(), bytes);

        point(&mut preview, second);
        let target = preview.capture_nested_table_read(workspace, thread).unwrap();
        let approved = preview.review_nested_word(target, workspace, thread, "가쪽").unwrap().respond(true).unwrap();
        preview.apply_nested_word(approved, workspace, thread)
            .unwrap_or_else(|error| panic!("{format:?} sibling word approval/edit preflight: {error:?}"));
        assert_eq!(preview.version.revision, original.revision + 1);
        let output = folder.path().join(format!("approved.{extension}"));
        preview.save_new_file(output.clone()).unwrap();
        let mut reopened = jueony_editor_native::open();
        let saved = reopened.open_file(output).unwrap();
        assert_eq!(reopened.nested_cell_text(saved, &first_address), Ok("왼쪽"));
        assert_eq!(reopened.nested_cell_text(saved, &second_address), Ok("가쪽"));
        assert_eq!(reopened.nested_cell_text(saved, &protected_address), Err(DocumentError::Unsupported));
        assert_eq!(std::fs::read(source_path).unwrap(), bytes);
    }

    #[test]
    fn n006_equal_words_in_distinct_parents_keep_approval_bound_in_both_formats() {
        use jueony_editor_native::{DocumentFormat, open};

        let folder = tempfile::tempdir().unwrap();
        let mut reader = open();
        let seed = reader.open_document(&equal_words_in_nested_tables(false)).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("twins.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(input.clone()).unwrap();
            let mut marks: Vec<_> = preview.page().unwrap().text.iter()
                .filter(|run| run.text == "왼쪽").map(|run| run.bounds).collect();
            marks.sort_by(|left, right| left.x.total_cmp(&right.x));
            let [first, second] = marks.as_slice() else { panic!("{format:?}: expected two identical words") };
            let point = |preview: &mut Preview, mark: &jueony_editor_native::PageRect| {
                assert!(preview.begin_text_drag(mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).is_some());
            };
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            point(&mut preview, second);
            let target = preview.capture_nested_table_read(workspace, thread).unwrap();
            let address = target.address.clone();
            let mut protected = address.clone();
            protected.path[1].row = 1;
            assert_eq!(preview.editor.nested_cell_text(original, &protected), Err(DocumentError::Unsupported));
            let request = |preview: &Preview| {
                let target = preview.capture_nested_table_read(workspace, thread).unwrap();
                preview.review_nested_word(target, workspace, thread, "가쪽").unwrap()
            };
            assert!(request(&preview).respond(false).is_none());
            let approval = request(&preview).respond(true).unwrap();
            point(&mut preview, first);
            let neighbor = preview.capture_nested_table_read(workspace, thread).unwrap().address;
            assert_eq!(address.anchor, neighbor.anchor);
            assert_ne!(address.path[0], neighbor.path[0]);
            assert_eq!(address.path[1], neighbor.path[1]);
            assert_eq!(preview.apply_nested_word(approval, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, original);
            preview.restore_history(false);
            assert_eq!(preview.version, original);

            point(&mut preview, second);
            let approved = request(&preview).respond(true).unwrap();
            let save_called = std::cell::Cell::new(false);
            assert_eq!(preview.apply_nested_word_with_save(approved, workspace, thread, |copy, version, path| {
                save_called.set(true);
                assert_eq!(copy.nested_cell_text(version, &address), Ok("가쪽"));
                if format == DocumentFormat::Hwp {
                    let layout = copy.page_layout(version, 0..1).unwrap();
                    let page = &layout.pages[0];
                    let mut altered = page.clone();
                    let unrelated = altered.table_cells.iter_mut()
                        .find(|cell| cell.table.anchor.index > address.anchor.index).unwrap();
                    unrelated.bounds.y -= 4.0;
                    assert!(!nested_word_hwp_readback::matches(page, &altered, &address));
                }
                std::fs::write(&path, b"occupied synthetic target").unwrap();
                assert_eq!(copy.save_new_file(version, path), Err(jueony_editor_native::FileError::TargetExists));
                Err(AgentEditError::PreflightSave)
            }), Err(DocumentError::EngineFailure));
            assert!(save_called.get(), "{format:?}: expected injected save failure");
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            preview.restore_history(false);
            assert_eq!(preview.version, original);
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            let approved = request(&preview).respond(true).unwrap();
            preview.apply_nested_word(approved, workspace, thread).unwrap();
            assert_eq!(preview.version.revision, original.revision + 1);
            let copy = folder.path().join(format!("approved.{ext}"));
            preview.save_new_file(copy.clone()).unwrap();
            let reopened = reader.open_file(copy).unwrap();
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("가쪽"));
            assert_eq!(reader.nested_cell_text(reopened, &neighbor), Ok("왼쪽"));
            assert_eq!(reader.nested_cell_text(reopened, &protected), Err(DocumentError::Unsupported));
            assert!(reader.page_layout(reopened, 0..1).unwrap().pages[0].text.iter().any(|run| run.text == "보호기준"));
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            let undone = preview.version;
            preview.restore_history(false);
            assert_eq!(preview.version, undone);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }

    #[test]
    fn n006_original_read_and_approval_stay_stale_after_one_undo_in_both_formats() {
        use jueony_editor_native::{DocumentFormat, open};

        let folder = tempfile::tempdir().unwrap();
        let mut reader = open();
        let seed = reader.open_document(&equal_words_in_nested_tables(false)).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let thread = serde_json::from_str("1").unwrap();
        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("twins.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(input.clone()).unwrap();
            let original = preview.version;
            let initial = preview.editor.page_layout(original, 0..1).unwrap();
            let mut marks: Vec<_> = preview.page().unwrap().text.iter()
                .filter(|run| run.text == "왼쪽").map(|run| run.bounds).collect();
            marks.sort_by(|left, right| left.x.total_cmp(&right.x));
            let [first, second] = marks.as_slice() else { panic!("{format:?}: expected two identical words") };
            let point = |preview: &mut Preview, mark: &jueony_editor_native::PageRect| {
                assert!(preview.begin_text_drag(mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).is_some());
            };
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            point(&mut preview, second);
            let target = preview.capture_nested_table_read(workspace, thread).unwrap();
            let address = target.address.clone();
            let mut protected = address.clone();
            protected.path[1].row = 1;
            assert_eq!(preview.editor.nested_cell_text(original, &protected), Err(DocumentError::Unsupported));
            let request = |preview: &Preview| {
                let target = preview.capture_nested_table_read(workspace, thread).unwrap();
                preview.review_nested_word(target, workspace, thread, "가쪽").unwrap()
            };
            let original_read = preview.capture_nested_table_read(workspace, thread).unwrap();
            assert_eq!(preview.read_nested_table_target(&original_read, workspace, thread), Ok("왼쪽"));
            let old_approval = request(&preview).respond(true).unwrap();
            point(&mut preview, first);
            let neighbor = preview.capture_nested_table_read(workspace, thread).unwrap().address;
            assert_eq!(address.anchor, neighbor.anchor);
            assert_ne!(address.path[0], neighbor.path[0]);
            assert_eq!(address.path[1], neighbor.path[1]);
            point(&mut preview, second);
            let approved = request(&preview).respond(true).unwrap();
            preview.apply_nested_word(approved, workspace, thread).unwrap();
            assert_eq!(preview.version.revision, original.revision + 1);
            let copy = folder.path().join(format!("approved.{ext}"));
            preview.save_new_file(copy.clone()).unwrap();
            let reopened = reader.open_file(copy).unwrap();
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("가쪽"));
            assert_eq!(reader.nested_cell_text(reopened, &neighbor), Ok("왼쪽"));
            assert_eq!(reader.nested_cell_text(reopened, &protected), Err(DocumentError::Unsupported));
            assert!(reader.page_layout(reopened, 0..1).unwrap().pages[0].text.iter().any(|run| run.text == "보호기준"));
            let before = preview.editor.page_layout(preview.version, 0..1).unwrap();
            let after = reader.page_layout(reopened, 0..1).unwrap();
            let content = |page: &jueony_editor_native::DocumentPage| {
                let mut words = page.text.iter().map(|run| run.text.clone()).collect::<Vec<_>>();
                words.sort();
                let cells = page.table_cells.iter().map(|cell| (cell.table, cell.row, cell.column))
                    .collect::<Vec<_>>();
                (words, cells)
            };
            let (mut expected_words, expected_cells) = content(&initial.pages[0]);
            let word = expected_words.iter_mut().find(|word| word.as_str() == "왼쪽").unwrap();
            *word = "가쪽".to_owned();
            expected_words.sort();
            let expected = (expected_words, expected_cells);
            assert_eq!(content(&before.pages[0]), expected);
            assert_eq!(content(&after.pages[0]), expected);
            let restored = preview.version.revision + 1;
            preview.restore_history(false);
            let undone = preview.version;
            assert_eq!(undone.revision, restored);
            assert_eq!(preview.editor.encode_document(undone, format).unwrap(), original_bytes);
            point(&mut preview, second);
            let current = preview.capture_nested_table_read(workspace, thread).unwrap();
            assert_eq!(current.address, address);
            assert_eq!(preview.read_nested_table_target(&current, workspace, thread), Ok("왼쪽"));
            assert_eq!(preview.read_nested_table_target(&original_read, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(preview.apply_nested_word(old_approval, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, undone);
            assert_eq!(preview.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(preview.editor.encode_document(undone, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }

    #[test]
    fn n006_approved_word_preserves_exact_parent_path_in_both_formats() {
        use jueony_editor_native::{DocumentFormat, open};
        let fixture = include_bytes!("../../tests/fixtures/g132-nested-span.hwpx");
        let folder = tempfile::tempdir().unwrap();
        let mut reader = open();
        let seed = reader.open_document(fixture).unwrap();
        let workspace = serde_json::from_str("1").unwrap();
        let other_workspace = serde_json::from_str("2").unwrap();
        let thread = serde_json::from_str("1").unwrap();

        for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
            let input = folder.path().join(format!("source.{ext}"));
            let bytes = reader.encode_document(seed, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(input.clone()).unwrap();
            let point = |preview: &mut Preview, word| {
                let rect = preview.page().unwrap().text.iter().find(|run| run.text == word).unwrap().bounds;
                assert!(preview.begin_text_drag(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).is_some());
            };
            point(&mut preview, "오른쪽");
            let neighbor = preview.capture_nested_table_read(workspace, thread).unwrap().address;
            point(&mut preview, "왼쪽");
            let target = preview.capture_nested_table_read(workspace, thread).unwrap();
            let address = target.address.clone();
            assert_eq!(address.path[0], neighbor.path[0]);
            assert_ne!(address.path[1], neighbor.path[1]);
            let original = preview.version;
            let original_bytes = preview.editor.encode_document(original, format).unwrap();
            let request = |preview: &Preview| {
                let target = preview.capture_nested_table_read(workspace, thread).unwrap();
                preview.review_nested_word(target, workspace, thread, "가쪽").unwrap()
            };
            assert!(request(&preview).respond(false).is_none());
            let wrong_scope = request(&preview).respond(true).unwrap();
            assert_eq!(preview.apply_nested_word(wrong_scope, other_workspace, thread), Err(DocumentError::StaleVersion));
            let wrong_cell = request(&preview).respond(true).unwrap();
            point(&mut preview, "오른쪽");
            assert_eq!(preview.apply_nested_word(wrong_cell, workspace, thread), Err(DocumentError::StaleVersion));
            assert_eq!(preview.version, original);

            point(&mut preview, "왼쪽");
            let confirmed = request(&preview).respond(true).unwrap();
            preview.apply_nested_word(confirmed, workspace, thread).unwrap();
            assert_eq!(preview.version.revision, original.revision + 1);
            let copy = folder.path().join(format!("copy.{ext}"));
            preview.save_new_file(copy.clone()).unwrap();
            let reopened = reader.open_file(copy).unwrap();
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("가쪽"));
            assert_eq!(reader.nested_cell_text(reopened, &neighbor), Ok("오른쪽"));
            preview.restore_history(false);
            assert_eq!(preview.editor.encode_document(preview.version, format).unwrap(), original_bytes);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }
}
