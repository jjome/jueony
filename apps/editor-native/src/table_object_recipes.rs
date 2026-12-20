//! NR-23 N038: table and object commands recorded after schema 38.
//!
//! A cell command stores the cell address, the anchor paragraph, the cell text
//! and the table grid it was reviewed on, with the value it replaces. An object
//! command stores the owning paragraph, the object address and the paragraph it
//! replaces. Replay rereads every stored value and refuses a different target.
//! Recording publishes the recipe before the edit is committed, so a failed
//! publication restores the document and its history.
use super::{BTreeMap, Command, DocumentMacro, ReplayError, cell_geometry, check_approval, document_error};
use crate::{
    BodyObjectAddress, BodyObjectStory, CellParagraph, DocumentError, DocumentFormat, DocumentVersion, Jueony,
    PageLength, Paragraph, ReplaceBodyObjectText, TableAddress,
};
use std::sync::Arc;

const MAX_OBJECT_TEXT_BYTES: usize = 16 * 1024;

fn recipe_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

fn cell_label(cell: CellParagraph) -> String {
    format!(
        "구역 {} · 문단 {} · 표 {} · {}행 {}열",
        cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
        u32::from(cell.row) + 1, u32::from(cell.column) + 1,
    )
}

fn color_label(color: Option<[u8; 3]>) -> String {
    color.map_or_else(|| "배경 없음".to_owned(), |[red, green, blue]| format!("#{red:02X}{green:02X}{blue:02X}"))
}

fn margins_label([left, right, top, bottom]: [i16; 4]) -> String {
    format!("왼쪽 {left} / 오른쪽 {right} / 위 {top} / 아래 {bottom} HWPUNIT")
}

fn valid_margins(margins: [i16; 4]) -> bool {
    margins.iter().all(|value| *value >= 0)
}

fn supported_object_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_OBJECT_TEXT_BYTES
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

fn read_table_margins(
    editor: &Jueony, version: DocumentVersion, table: TableAddress, inner: bool,
) -> Result<[i16; 4], ReplayError> {
    if inner {
        editor.table_default_padding(version, table).map_err(recipe_error)
    } else {
        editor.table_outer_margin(version, table).map_err(recipe_error)
    }
}

/// The reviewed cell: its address, anchor paragraph, first paragraph and table grid.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellSource {
    target: CellParagraph,
    anchor: String,
    text: String,
    geometry: [u8; 32],
}

impl CellSource {
    fn read(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<Self, ReplayError> {
        if target.paragraph != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        Ok(Self {
            target,
            anchor: editor.paragraph(version, target.table.anchor).map_err(recipe_error)?.to_owned(),
            text: editor.cell_paragraph(version, target).map_err(recipe_error)?.to_owned(),
            geometry: cell_geometry(editor, version, target)?,
        })
    }
}

/// A solid cell background, or its removal.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellFillChange {
    source: CellSource,
    before: Option<[u8; 3]>,
    after: Option<[u8; 3]>,
}

/// Explicit cell margins, or `None` to inherit the table default again.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellPaddingChange {
    source: CellSource,
    table_default: [i16; 4],
    before: Option<[i16; 4]>,
    after: Option<[i16; 4]>,
}

/// The declared width and height of one cell on a simple grid.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellSizeChange {
    source: CellSource,
    before: (PageLength, PageLength),
    after: (PageLength, PageLength),
}

/// The outer margin of a table, or the default padding its cells inherit.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct TableMarginsChange {
    source: CellSource,
    inner: bool,
    before: [i16; 4],
    after: [i16; 4],
}

/// One paragraph of a text box or of an object caption.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct ObjectTextChange {
    anchor: Paragraph,
    control: usize,
    caption: bool,
    paragraph: usize,
    anchor_text: String,
    before: String,
    after: String,
}

impl ObjectTextChange {
    fn owner(&self) -> BodyObjectAddress {
        BodyObjectAddress { anchor: self.anchor, control: self.control }
    }

    fn story(&self) -> BodyObjectStory {
        if self.caption { BodyObjectStory::Caption } else { BodyObjectStory::TextBox }
    }

    fn replacement(&self, version: DocumentVersion) -> ReplaceBodyObjectText<'_> {
        ReplaceBodyObjectText {
            version, owner: self.owner(), story: self.story(), paragraph: self.paragraph,
            bytes: 0..self.before.len(), replacement: &self.after,
        }
    }
}

/// The value a table or object command will set on its reviewed target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableObjectRequest<'a> {
    CellFill { cell: CellParagraph, color: Option<[u8; 3]> },
    CellPadding { cell: CellParagraph, padding: Option<[i16; 4]> },
    CellSize { cell: CellParagraph, size: (PageLength, PageLength) },
    TableMargins { cell: CellParagraph, inner: bool, margins: [i16; 4] },
    ObjectText { owner: BodyObjectAddress, story: BodyObjectStory, paragraph: usize, text: &'a str },
}

/// The selected cell or object a stored table or object command is replayed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableObjectTarget {
    Cell(CellParagraph),
    Object(BodyObjectAddress),
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum TableObjectChange {
    Fill(CellFillChange),
    Padding(CellPaddingChange),
    Size(CellSizeChange),
    Margins(TableMarginsChange),
    ObjectText(ObjectTextChange),
}

impl TableObjectChange {
    fn from_command(command: &Command) -> Option<Self> {
        Some(match command {
            Command::SetCellFill(change) => Self::Fill(change.clone()),
            Command::SetCellPadding(change) => Self::Padding(change.clone()),
            Command::SetCellSize(change) => Self::Size(change.clone()),
            Command::SetTableMargins(change) => Self::Margins(change.clone()),
            Command::ReplaceObjectText(change) => Self::ObjectText(change.clone()),
            _ => return None,
        })
    }

    fn into_command(self) -> Command {
        match self {
            Self::Fill(change) => Command::SetCellFill(change),
            Self::Padding(change) => Command::SetCellPadding(change),
            Self::Size(change) => Command::SetCellSize(change),
            Self::Margins(change) => Command::SetTableMargins(change),
            Self::ObjectText(change) => Command::ReplaceObjectText(change),
        }
    }

    fn error(&self) -> ReplayError {
        match self {
            Self::Fill(_) => ReplayError::ChangedCellFill,
            Self::Padding(_) => ReplayError::ChangedCellPadding,
            Self::Size(_) => ReplayError::ChangedCellSize,
            Self::Margins(_) => ReplayError::ChangedTableMargins,
            Self::ObjectText(_) => ReplayError::ChangedObjectText,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Fill(_) => "표 셀 배경",
            Self::Padding(_) => "표 셀 안 여백",
            Self::Size(_) => "표 셀 크기",
            Self::Margins(change) if change.inner => "표 기본 안 여백",
            Self::Margins(_) => "표 바깥 여백",
            Self::ObjectText(change) if change.caption => "개체 캡션 문단",
            Self::ObjectText(_) => "글상자 문단",
        }
    }

    fn target(&self) -> TableObjectTarget {
        match self {
            Self::Fill(change) => TableObjectTarget::Cell(change.source.target),
            Self::Padding(change) => TableObjectTarget::Cell(change.source.target),
            Self::Size(change) => TableObjectTarget::Cell(change.source.target),
            Self::Margins(change) => TableObjectTarget::Cell(change.source.target),
            Self::ObjectText(change) => TableObjectTarget::Object(change.owner()),
        }
    }

    fn request(&self) -> TableObjectRequest<'_> {
        match self {
            Self::Fill(change) => TableObjectRequest::CellFill { cell: change.source.target, color: change.after },
            Self::Padding(change) => TableObjectRequest::CellPadding { cell: change.source.target, padding: change.after },
            Self::Size(change) => TableObjectRequest::CellSize { cell: change.source.target, size: change.after },
            Self::Margins(change) => TableObjectRequest::TableMargins {
                cell: change.source.target, inner: change.inner, margins: change.after,
            },
            Self::ObjectText(change) => TableObjectRequest::ObjectText {
                owner: change.owner(), story: change.story(), paragraph: change.paragraph, text: &change.after,
            },
        }
    }

    fn valid(&self) -> bool {
        match self {
            Self::Fill(change) => change.source.target.paragraph == 0 && change.before != change.after,
            Self::Padding(change) => change.source.target.paragraph == 0 && change.before != change.after
                && valid_margins(change.table_default) && change.before.is_none_or(valid_margins)
                && change.after.is_none_or(valid_margins),
            Self::Size(change) => change.source.target.paragraph == 0 && change.before != change.after
                && change.after.0.0 > 0 && change.after.1.0 > 0,
            Self::Margins(change) => change.source.target.paragraph == 0 && change.before != change.after
                && valid_margins(change.before) && valid_margins(change.after),
            Self::ObjectText(change) => change.before != change.after && supported_object_text(&change.after)
                && change.before.len() <= MAX_OBJECT_TEXT_BYTES && change.control.checked_add(1).is_some(),
        }
    }

    fn capture(editor: &Jueony, version: DocumentVersion, request: &TableObjectRequest<'_>) -> Result<Self, ReplayError> {
        let change = match *request {
            TableObjectRequest::CellFill { cell, color } => Self::Fill(CellFillChange {
                source: CellSource::read(editor, version, cell)?,
                before: editor.cell_fill(version, cell).map_err(recipe_error)?,
                after: color,
            }),
            TableObjectRequest::CellPadding { cell, padding } => {
                let current = editor.table_cell_padding(version, cell).map_err(recipe_error)?;
                Self::Padding(CellPaddingChange {
                    source: CellSource::read(editor, version, cell)?,
                    table_default: current.table_default,
                    before: current.custom.then_some(current.stored),
                    after: padding,
                })
            }
            TableObjectRequest::CellSize { cell, size } => Self::Size(CellSizeChange {
                source: CellSource::read(editor, version, cell)?,
                before: editor.table_cell_size(version, cell).map_err(recipe_error)?,
                after: size,
            }),
            TableObjectRequest::TableMargins { cell, inner, margins } => Self::Margins(TableMarginsChange {
                source: CellSource::read(editor, version, cell)?,
                inner,
                before: read_table_margins(editor, version, cell.table, inner)?,
                after: margins,
            }),
            TableObjectRequest::ObjectText { owner, .. } if owner.is_inner() => return Err(ReplayError::ChangedObjectText),
            TableObjectRequest::ObjectText { owner, story, paragraph, text } => Self::ObjectText(ObjectTextChange {
                anchor: owner.anchor,
                control: owner.control,
                caption: story == BodyObjectStory::Caption,
                paragraph,
                anchor_text: editor.paragraph(version, owner.anchor).map_err(recipe_error)?.to_owned(),
                before: editor.body_object_text(version, owner, story, paragraph).map_err(recipe_error)?.to_owned(),
                after: text.to_owned(),
            }),
        };
        if !change.valid() {
            return Err(change.error());
        }
        Ok(change)
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        if Self::capture(editor, version, &self.request())? != *self {
            return Err(self.error());
        }
        Ok(())
    }

    /// Whether the document already holds the value this change sets.
    fn applied(&self, editor: &Jueony, version: DocumentVersion) -> Result<bool, ReplayError> {
        Ok(match self {
            Self::Fill(change) => editor.cell_fill(version, change.source.target).map_err(recipe_error)? == change.after,
            Self::Padding(change) => {
                let current = editor.table_cell_padding(version, change.source.target).map_err(recipe_error)?;
                current.custom.then_some(current.stored) == change.after
            }
            Self::Size(change) => editor.table_cell_size(version, change.source.target).map_err(recipe_error)? == change.after,
            Self::Margins(change) =>
                read_table_margins(editor, version, change.source.target.table, change.inner)? == change.after,
            Self::ObjectText(change) => editor
                .body_object_text(version, change.owner(), change.story(), change.paragraph)
                .map_err(recipe_error)? == change.after,
        })
    }

    fn edit(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        match self {
            Self::Fill(change) => editor.set_cell_fill(version, change.source.target, change.after),
            Self::Padding(change) => editor.set_table_cell_padding(version, change.source.target, change.after),
            Self::Size(change) => editor.set_table_cell_size(version, change.source.target, change.after),
            Self::Margins(change) if change.inner =>
                editor.set_table_default_padding(version, change.source.target.table, change.after),
            Self::Margins(change) => editor.set_table_outer_margin(version, change.source.target.table, change.after),
            Self::ObjectText(change) => editor.replace_body_object_text(change.replacement(version)),
        }.map_err(recipe_error)
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        self.edit(editor, version)
    }

    /// Applies the change to a private copy and confirms that the value survives saving and reopening.
    fn preflight(&self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<(), ReplayError> {
        let bytes = editor.encode_document(version, format).map_err(recipe_error)?;
        let mut copy = crate::open();
        let source = copy.open_document(&bytes).map_err(recipe_error)?;
        let edited = self.edit(&mut copy, source)?;
        if edited == source || !self.applied(&copy, edited)? {
            return Err(self.error());
        }
        let saved = copy.encode_document(edited, format).map_err(recipe_error)?;
        let reopened = copy.open_document(&saved).map_err(recipe_error)?;
        if !self.applied(&copy, reopened)? {
            return Err(self.error());
        }
        if let TableObjectTarget::Cell(cell) = self.target() {
            let text = editor.cell_paragraph(version, cell).map_err(recipe_error)?;
            if copy.cell_paragraph(reopened, cell).map_err(recipe_error)? != text {
                return Err(self.error());
            }
        }
        Ok(())
    }

    fn review_text(&self) -> (String, String) {
        match self {
            Self::Fill(change) => {
                let label = cell_label(change.source.target);
                (format!("{label}\n셀 배경 {}", color_label(change.before)),
                    format!("{label}\n셀 배경 {}", color_label(change.after)))
            }
            Self::Padding(change) => {
                let label = cell_label(change.source.target);
                let describe = |padding: Option<[i16; 4]>| match padding {
                    Some(units) => format!("{label}\n셀 안 여백 지정\n{}", margins_label(units)),
                    None => format!("{label}\n표 기본 안 여백 사용\n{}", margins_label(change.table_default)),
                };
                (describe(change.before), describe(change.after))
            }
            Self::Size(change) => {
                let label = cell_label(change.source.target);
                let describe = |(width, height): (PageLength, PageLength)|
                    format!("{label}\n너비 {} × 높이 {} HWPUNIT", width.0, height.0);
                (describe(change.before), describe(change.after))
            }
            Self::Margins(change) => {
                let cell = change.source.target;
                let label = format!(
                    "구역 {} · 문단 {} · 표 {} · {}",
                    cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
                    if change.inner { "기본 안 여백" } else { "바깥 여백" },
                );
                (format!("{label}\n{}", margins_label(change.before)), format!("{label}\n{}", margins_label(change.after)))
            }
            Self::ObjectText(change) => {
                let label = format!(
                    "구역 {} · 문단 {} · 개체 {} · {} {}번째 문단",
                    change.anchor.section + 1, change.anchor.index + 1, change.control + 1,
                    if change.caption { "캡션" } else { "글상자" }, change.paragraph + 1,
                );
                (format!("{label}\n{}", change.before), format!("{label}\n{}", change.after))
            }
        }
    }
}

pub struct TableObjectProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: TableObjectChange,
}

impl TableObjectProposal {
    /// Reviews the request on the current document and on a saved private copy in `format`.
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, format: DocumentFormat, request: TableObjectRequest<'_>,
    ) -> Result<Self, ReplayError> {
        let change = TableObjectChange::capture(editor, version, &request)?;
        change.preflight(editor, version, format)?;
        Ok(Self { owner: editor.host_identity(), version, change })
    }

    pub fn target(&self) -> TableObjectTarget {
        self.change.target()
    }

    /// A short Korean name of the reviewed command.
    pub fn label(&self) -> &'static str {
        self.change.label()
    }

    pub fn review_text(&self) -> (String, String) {
        self.change.review_text()
    }

    pub fn approve(self) -> ApprovedTableObjectEdit {
        ApprovedTableObjectEdit(self)
    }
}

pub struct ApprovedTableObjectEdit(TableObjectProposal);

impl ApprovedTableObjectEdit {
    pub fn target(&self) -> TableObjectTarget {
        self.0.change.target()
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.0.change.check(editor, version)
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        self.0.change.edit(editor, version)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version)?;
        let change = self.0.change;
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![change.clone().into_command()] };
        let commit = || publish(&recipe);
        match &change {
            TableObjectChange::Fill(fill) =>
                editor.set_cell_fill_with_recording(version, fill.source.target, fill.after, commit),
            TableObjectChange::Padding(padding) =>
                editor.set_table_cell_padding_with_recording(version, padding.source.target, padding.after, commit),
            TableObjectChange::Size(size) =>
                editor.set_table_cell_size_with_recording(version, size.source.target, size.after, commit),
            TableObjectChange::Margins(margins) => editor.set_table_margins_with_recording(
                version, margins.source.target.table, margins.inner, margins.after, commit,
            ),
            TableObjectChange::ObjectText(text) =>
                editor.replace_body_object_text_with_recording(text.replacement(version), commit),
        }.map_err(recipe_error)
    }
}

/// Whether a stored table or object command is well formed.
pub(super) fn valid_command(command: &Command) -> bool {
    TableObjectChange::from_command(command).is_some_and(|change| change.valid())
}

/// The JSON exchange name of a stored table or object command.
pub(super) fn exchange_label(command: &Command) -> Option<&'static str> {
    TableObjectChange::from_command(command).filter(TableObjectChange::valid).map(|change| change.label())
}

/// Replays a stored command in a private copy, such as a reviewed business-form copy.
pub(super) fn apply_command_to_copy(
    command: &Command, editor: &mut Jueony, version: DocumentVersion,
) -> Result<DocumentVersion, ReplayError> {
    TableObjectChange::from_command(command).ok_or(ReplayError::ChangedTableTarget)?.apply(editor, version)
}

impl DocumentMacro {
    /// The Korean name of a single stored table or object command, when this is one.
    pub fn table_object_recording_label(&self) -> Option<&'static str> {
        let [command] = self.commands.as_slice() else { return None };
        if !self.variables.is_empty() {
            return None;
        }
        exchange_label(command)
    }

    /// Whether the stored command is replayed on an object instead of a table cell.
    pub fn is_object_text_recording(&self) -> bool {
        matches!(self.commands.as_slice(), [Command::ReplaceObjectText(_)])
    }

    /// The object a stored text-box or caption command was recorded on.
    pub fn recorded_object_text_target(&self) -> Option<(BodyObjectAddress, BodyObjectStory, usize)> {
        let [Command::ReplaceObjectText(change)] = self.commands.as_slice() else { return None };
        Some((change.owner(), change.story(), change.paragraph))
    }

    /// Prepares a fresh approval of the stored command on the selected cell or object.
    pub fn preview_recorded_table_object(
        &self, editor: &Jueony, version: DocumentVersion, format: DocumentFormat, target: TableObjectTarget,
    ) -> Result<TableObjectProposal, ReplayError> {
        let [command] = self.commands.as_slice() else { return Err(ReplayError::ChangedTableTarget) };
        let stored = TableObjectChange::from_command(command).ok_or(ReplayError::ChangedTableTarget)?;
        if !self.variables.is_empty() || !stored.valid() || stored.target() != target {
            return Err(stored.error());
        }
        let proposal = TableObjectProposal::preview(editor, version, format, stored.request())?;
        if proposal.change != stored {
            return Err(stored.error());
        }
        Ok(proposal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellTextRange, ReplaceCellText, TextPosition, open};

    thread_local! {
        /// Why each refused preview in this test was refused, for the "at least one format" message.
        static REFUSALS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn refusals() -> String {
        REFUSALS.with(|list| list.borrow().join("; "))
    }

    fn refuse(reason: String) {
        eprintln!("{reason}");
        REFUSALS.with(|list| list.borrow_mut().push(reason));
    }

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn table_fixture(format: DocumentFormat) -> (Vec<u8>, CellParagraph, CellParagraph) {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let table = seed.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let mut version = table.version;
        for (paragraph, replacement) in [(cell, "대상 셀"), (neighbor, "이웃 🙂")] {
            version = seed.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        (seed.encode_document(version, format).unwrap(), cell, neighbor)
    }

    /// Records the request, checks rollback on a failed publication, one undo step,
    /// the stored schema and a replay on a separate copy that is saved and reopened.
    fn record_and_replay(
        format: DocumentFormat, bytes: &[u8], request: TableObjectRequest<'_>, neighbor: Option<CellParagraph>,
    ) -> Option<DocumentMacro> {
        let mut editor = open();
        let version = editor.open_document(bytes).unwrap();
        let pristine = editor.encode_document(version, format).unwrap();
        let proposal = match TableObjectProposal::preview(&editor, version, format, request) {
            Ok(proposal) => proposal,
            // A file format whose engine port or saved copy does not keep the value is refused before any edit.
            Err(error) => {
                refuse(format!("{format:?} {request:?}: {error:?}"));
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: untouched");
                assert_eq!(editor.encode_document(version, format).unwrap(), pristine, "{format:?}: untouched bytes");
                return None;
            }
        };
        let target = proposal.target();
        let (before, after) = proposal.review_text();
        assert_ne!(before, after, "{format:?}");
        let neighbor_text = neighbor.map(|cell| editor.cell_paragraph(version, cell).unwrap().to_owned());

        let rejected = proposal.approve().record(&mut editor, version, |_| Err::<(), &str>("publish")).unwrap();
        assert_eq!(rejected, Err("publish"), "{format:?}");
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}: rollback keeps history");
        assert_eq!(editor.encode_document(version, format).unwrap(), pristine, "{format:?}: rollback keeps the document bytes");

        let mut saved = None;
        let edited = TableObjectProposal::preview(&editor, version, format, request).unwrap().approve()
            .record(&mut editor, version, |recipe| {
                saved = Some(recipe.clone());
                Ok::<(), ()>(())
            }).unwrap().unwrap();
        let recipe = saved.unwrap();
        assert!(recipe.table_object_recording_label().is_some(), "{format:?}");
        #[cfg(windows)]
        {
            assert!(recipe.is_valid_recording());
            assert_eq!(recipe.recording_schema(), 39);
            assert!(recipe.manual_exchange_label().is_some());
            let json = serde_json::to_vec(&recipe).unwrap();
            assert_eq!(serde_json::from_slice::<DocumentMacro>(&json).unwrap(), recipe);
        }
        assert_ne!(edited, version, "{format:?}");
        assert!(recipe.preview_recorded_table_object(&editor, edited, format, target).is_err(),
            "{format:?}: an already changed target is refused");
        if let (Some(cell), Some(text)) = (neighbor, &neighbor_text) {
            assert_eq!(editor.cell_paragraph(edited, cell).unwrap(), text, "{format:?}: neighbor kept");
        }
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{format:?}: one undo step");
        assert!(recipe.preview_recorded_table_object(&editor, undone, format, target).is_ok(),
            "{format:?}: the restored target accepts the recipe again");

        let mut copy = open();
        let source = copy.open_document(bytes).unwrap();
        let stale = recipe.preview_recorded_table_object(&copy, source, format, target).unwrap().approve();
        let replayed = recipe.preview_recorded_table_object(&copy, source, format, target).unwrap().approve()
            .apply(&mut copy, source).unwrap();
        assert!(stale.apply(&mut copy, replayed).is_err(), "{format:?}: stale approval");
        let reopened = copy.encode_document(replayed, format).unwrap();
        let reopened = copy.open_document(&reopened).unwrap();
        assert!(recipe.preview_recorded_table_object(&copy, reopened, format, target).is_err(),
            "{format:?}: the reopened copy keeps the replayed value");
        if let (Some(cell), Some(text)) = (neighbor, &neighbor_text) {
            assert_eq!(copy.cell_paragraph(reopened, cell).unwrap(), text, "{format:?}: reopened neighbor");
        }
        Some(recipe)
    }

    #[test]
    fn n038_cell_fill_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            let (bytes, cell, neighbor) = table_fixture(format);
            let request = TableObjectRequest::CellFill { cell, color: Some([0xFF, 0xF2, 0xCC]) };
            let Some(recipe) = record_and_replay(format, &bytes, request, Some(neighbor)) else { continue };
            recorded += 1;
            assert_eq!(recipe.table_object_recording_label(), Some("표 셀 배경"));

            // The neighbor has other text, so the same recipe never applies to it.
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            assert!(recipe.preview_recorded_table_object(&editor, version, format, TableObjectTarget::Cell(neighbor)).is_err());
            let unchanged = TableObjectRequest::CellFill { cell, color: editor.cell_fill(version, cell).unwrap() };
            assert!(matches!(TableObjectProposal::preview(&editor, version, format, unchanged),
                Err(ReplayError::ChangedCellFill)), "{format:?}: an unchanged color is not a command");
            let (staged, staged_version) = recipe.stage(&bytes, &BTreeMap::new()).unwrap();
            assert_eq!(staged.cell_fill(staged_version, cell).unwrap(), Some([0xFF, 0xF2, 0xCC]), "{format:?}: staged copy");
        }
        assert!(recorded > 0, "cell fill must be recordable in at least one file format; refused: {}", refusals());
    }

    #[test]
    fn n038_cell_padding_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            let (bytes, cell, neighbor) = table_fixture(format);
            let request = TableObjectRequest::CellPadding { cell, padding: Some([400, 500, 100, 200]) };
            let Some(recipe) = record_and_replay(format, &bytes, request, Some(neighbor)) else { continue };
            recorded += 1;
            assert_eq!(recipe.table_object_recording_label(), Some("표 셀 안 여백"));
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let negative = TableObjectRequest::CellPadding { cell, padding: Some([-1, 0, 0, 0]) };
            assert!(matches!(TableObjectProposal::preview(&editor, version, format, negative),
                Err(ReplayError::ChangedCellPadding)), "{format:?}: negative margins are refused");
        }
        assert!(recorded > 0, "cell padding must be recordable in at least one file format; refused: {}", refusals());
    }

    #[test]
    fn n038_cell_size_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            let (bytes, cell, neighbor) = table_fixture(format);
            let mut probe = open();
            let version = probe.open_document(&bytes).unwrap();
            let (width, height) = probe.table_cell_size(version, cell).unwrap();
            let request = TableObjectRequest::CellSize { cell, size: (width, PageLength(height.0 + 1500)) };
            if let Some(recipe) = record_and_replay(format, &bytes, request, Some(neighbor)) {
                recorded += 1;
                assert_eq!(recipe.table_object_recording_label(), Some("표 셀 크기"));
            }
            let empty = TableObjectRequest::CellSize { cell, size: (PageLength(0), height) };
            assert!(matches!(TableObjectProposal::preview(&probe, version, format, empty),
                Err(ReplayError::ChangedCellSize)), "{format:?}: an empty width is refused");
        }
        assert!(recorded > 0, "cell size must be recordable in at least one file format; refused: {}", refusals());
    }

    #[test]
    fn n038_table_margin_recipes_record_replay_and_roll_back() {
        for inner in [false, true] {
            let mut recorded = 0;
            for format in FORMATS {
                let (bytes, cell, neighbor) = table_fixture(format);
                let mut probe = open();
                let version = probe.open_document(&bytes).unwrap();
                let [left, right, top, bottom] = read_table_margins(&probe, version, cell.table, inner).unwrap();
                let request = TableObjectRequest::TableMargins {
                    cell, inner, margins: [left + 360, right, top + 180, bottom],
                };
                if let Some(recipe) = record_and_replay(format, &bytes, request, Some(neighbor)) {
                    recorded += 1;
                    assert_eq!(recipe.table_object_recording_label(),
                        Some(if inner { "표 기본 안 여백" } else { "표 바깥 여백" }));
                }
            }
            assert!(recorded > 0, "table margins (inner {inner}) must be recordable in at least one file format; refused: {}", refusals());
        }
    }

    #[cfg(windows)]
    #[test]
    fn n038_cell_fill_recipe_publishes_to_the_workspace_and_exchanges_as_json() {
        use crate::macro_store::{MacroStore, MacroStoreError};
        use crate::workspaces::{WorkspaceCommand, WorkspaceStore};

        let scratch = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "표 명령 교환" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let receiver_path = scratch.path().join("receiver");
        std::fs::create_dir(&receiver_path).unwrap();
        let sender = MacroStore::open(scratch.path()).unwrap();
        let receiver = MacroStore::open(&receiver_path).unwrap();
        let color = Some([0xE2, 0xEF, 0xDA]);
        let mut exchanged = 0;
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let (bytes, cell, _) = table_fixture(format);
            let name = format!("셀 배경 {extension}");
            let definition = sender.save(workspace, &name, "전", "후").unwrap();
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let request = TableObjectRequest::CellFill { cell, color };
            let Ok(proposal) = TableObjectProposal::preview(&editor, version, format, request) else { continue };
            let original = editor.cell_fill(version, cell).unwrap();
            let edited = proposal.approve()
                .record(&mut editor, version, |recipe| sender.insert_recording_for_reviewed_definition(&definition, recipe))
                .unwrap().unwrap();
            let recipe = sender.load_recording(workspace, &name).unwrap().expect("published with the edit");
            assert_eq!(recipe.recording_schema(), 39, "{format:?}");
            assert_eq!(editor.cell_fill(edited, cell).unwrap(), color, "{format:?}");

            // The name now holds a recording, so a second publication fails and the edit is rolled back.
            let undone = editor.undo(edited).unwrap();
            let refused = TableObjectProposal::preview(&editor, undone, format, request).unwrap().approve()
                .record(&mut editor, undone, |recipe| sender.insert_recording_for_reviewed_definition(&definition, recipe))
                .unwrap();
            assert!(matches!(refused, Err(MacroStoreError::NameInUse)), "{format:?}");
            assert_eq!(editor.cell_fill(undone, cell).unwrap(), original, "{format:?}: rolled back");
            assert_eq!(sender.load_recording(workspace, &name).unwrap().as_ref(), Some(&recipe), "{format:?}");

            let json = scratch.path().join(format!("cell-fill-{extension}.json"));
            let destination = receiver.save(workspace, &name, "전", "후").unwrap();
            sender.export_manual_recording(workspace, &name, &recipe, &json).unwrap();
            let reviewed = MacroStore::preview_manual_import(&json, workspace).unwrap();
            assert_eq!(reviewed.label(), "표 셀 배경", "{format:?}");
            receiver.import_manual_recording_for_reviewed_definition(&json, workspace, &reviewed, &destination).unwrap();
            let loaded = receiver.load_recording(workspace, &name).unwrap().unwrap();
            assert_eq!(loaded, recipe, "{format:?}");

            let mut copy = open();
            let source = copy.open_document(&bytes).unwrap();
            let replayed = loaded.preview_recorded_table_object(&copy, source, format, TableObjectTarget::Cell(cell))
                .unwrap().approve().apply(&mut copy, source).unwrap();
            assert_eq!(copy.cell_fill(replayed, cell).unwrap(), color, "{format:?}: imported recipe replays");
            exchanged += 1;
        }
        assert!(exchanged > 0, "cell fill must be exchangeable in at least one file format");
    }

    /// The text every story paragraph of `object-stories` holds.
    const STORY_TEXT: &str = "가😀다";

    /// Finds the caption or text box paragraph that holds `STORY_TEXT` in the leading body paragraphs.
    /// A table caption starts with a "표 " paragraph that holds its auto number, and the wrapper
    /// refuses to replace text in a story paragraph with a control, so that paragraph is skipped.
    fn object_story(editor: &Jueony, version: DocumentVersion, story: BodyObjectStory) -> Option<(BodyObjectAddress, usize, String)> {
        (0..8).find_map(|index| {
            let anchor = Paragraph { section: 0, index };
            let owners = editor.body_object_owners(version, anchor, story).ok()?;
            owners.into_iter().find_map(|owner| (0..4).find_map(|paragraph| {
                let text = editor.body_object_text(version, owner, story, paragraph).ok()?;
                (text == STORY_TEXT).then(|| (owner, paragraph, text.to_owned()))
            }))
        })
    }

    /// `object-stories` holds a direct table with a caption and a direct text box, each with "가😀다".
    #[test]
    fn n038_object_text_recipes_record_and_replay_on_caption_and_text_box_fixtures() {
        let fixtures = [
            (DocumentFormat::Hwp, include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ];
        for story in [BodyObjectStory::Caption, BodyObjectStory::TextBox] {
            let mut recorded = 0;
            for (format, fixture) in fixtures {
                let mut seed = open();
                let source = seed.open_document(fixture).unwrap();
                let bytes = seed.encode_document(source, format).unwrap();
                let version = seed.open_document(&bytes).unwrap();
                let Some((owner, paragraph, before)) = object_story(&seed, version, story) else {
                    refuse(format!("{format:?}: no {story:?} paragraph holding {STORY_TEXT:?} in the leading body paragraphs"));
                    continue;
                };
                let other_story = if story == BodyObjectStory::Caption { BodyObjectStory::TextBox } else { BodyObjectStory::Caption };
                let other = object_story(&seed, version, other_story);
                let request = TableObjectRequest::ObjectText { owner, story, paragraph, text: "가한글𐐷다" };
                let Some(recipe) = record_and_replay(format, &bytes, request, None) else { continue };
                recorded += 1;
                assert!(recipe.is_object_text_recording(), "{format:?} {story:?}");
                assert_eq!(recipe.recorded_object_text_target(), Some((owner, story, paragraph)));
                assert_eq!(recipe.table_object_recording_label(),
                    Some(if story == BodyObjectStory::Caption { "개체 캡션 문단" } else { "글상자 문단" }));

                // The staged copy changes only the recorded paragraph; the other object keeps its text.
                let (staged, staged_version) = recipe.stage(&bytes, &BTreeMap::new()).unwrap();
                assert_eq!(staged.body_object_text(staged_version, owner, story, paragraph).unwrap(), "가한글𐐷다");
                if let Some((other_owner, other_paragraph, other_text)) = other {
                    assert_eq!(staged.body_object_text(staged_version, other_owner, other_story, other_paragraph).unwrap(),
                        other_text, "{format:?} {story:?}: the other object is kept");
                }

                // A copy whose object already reads differently is refused before any edit.
                let mut changed = open();
                let base = changed.open_document(&bytes).unwrap();
                let altered = changed.replace_body_object_text(ReplaceBodyObjectText {
                    version: base, owner, story, paragraph, bytes: 0..before.len(), replacement: "다른 문구",
                }).unwrap();
                assert!(recipe.preview_recorded_table_object(&changed, altered, format, TableObjectTarget::Object(owner)).is_err(),
                    "{format:?} {story:?}: a different object text is refused");
            }
            assert!(recorded > 0, "{story:?} text must be recordable in at least one file format; refused: {}", refusals());
        }
    }

    #[test]
    fn n038_object_text_recipe_refuses_a_missing_object_without_editing() {
        for format in FORMATS {
            let (bytes, cell, _) = table_fixture(format);
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let owner = BodyObjectAddress { anchor: cell.table.anchor, control: 7 };
            let request = TableObjectRequest::ObjectText {
                owner, story: BodyObjectStory::TextBox, paragraph: 0, text: "새 문구",
            };
            assert!(TableObjectProposal::preview(&editor, version, format, request).is_err(), "{format:?}");
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}");
        }
    }
}
