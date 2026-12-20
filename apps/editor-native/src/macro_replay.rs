use std::collections::BTreeMap;
use std::sync::Arc;
#[path = "section_columns_recording.rs"]
mod section_columns_recording;
pub use section_columns_recording::{ApprovedSectionColumns, SectionColumnsProposal};
use section_columns_recording::SectionColumnsChange;
#[path = "master_line_recording.rs"]
mod master_line_recording;
pub use master_line_recording::{ApprovedMasterLineRecording, MasterLineProposal};
use master_line_recording::{MasterLineChange, MasterLineSource};
#[path = "nested_caption_recording.rs"]
mod nested_caption_recording;
pub use nested_caption_recording::{ApprovedNestedCaption, NestedCaptionProposal};
use nested_caption_recording::NestedCaptionChange;
#[path = "png_placement_recording.rs"]
mod png_placement_recording;
pub use png_placement_recording::{ApprovedPngPlacement, PngPlacementProposal};
use png_placement_recording::PngPlacementChange;
#[path = "section_line_numbers_recording.rs"]
mod section_line_numbers_recording;
pub use section_line_numbers_recording::{ApprovedSectionLineNumbers, SectionLineNumbersProposal};
use section_line_numbers_recording::SectionLineNumbersChange;
#[path = "section_tabs_recording.rs"]
mod section_tabs_recording;
pub use section_tabs_recording::{ApprovedSectionTabs, SectionTabsProposal};
use section_tabs_recording::SectionTabsChange;
#[path = "cell_bold_recording.rs"]
mod cell_bold_recording;
pub use cell_bold_recording::{ApprovedCellBold, CellBoldProposal};
use cell_bold_recording::CellBoldChange;
#[path = "cell_center_recording.rs"]
mod cell_center_recording;
pub use cell_center_recording::CellAlignmentProposal;
pub type CellCenterProposal = CellAlignmentProposal;
use cell_center_recording::{CellCenterChange, CellSideAlignmentChange};
#[path = "cell_vertical_alignment_recording.rs"]
mod cell_vertical_alignment_recording;
pub use cell_vertical_alignment_recording::CellVerticalAlignmentProposal;
use cell_vertical_alignment_recording::CellVerticalAlignmentChange;
#[path = "rectangle_resize_recording.rs"]
mod rectangle_resize_recording;
pub use rectangle_resize_recording::{ApprovedRectangleResize, RectangleResizeProposal};
#[path = "rectangle_size_recording.rs"]
mod rectangle_size_recording;
pub use rectangle_size_recording::{ApprovedRectangleSize, RectangleSizeProposal};
use rectangle_size_recording::RectangleSize;
#[path = "simple_table_row_recording.rs"]
mod simple_table_row_recording;
#[path = "simple_table_column_recording.rs"]
mod simple_table_column_recording;
#[path = "empty_table_row_recording.rs"]
pub mod empty_table_row_recording;
pub use simple_table_column_recording::{ApprovedSimpleTableColumn, SimpleTableColumnRecipe, SimpleTableColumnReview};
pub use simple_table_row_recording::{SimpleTableRowRecipe, SimpleTableRowReview, ApprovedSimpleTableRow};
use rectangle_resize_recording::RectangleResize;
#[path = "section_page_recipes.rs"]
mod section_page_recipes;
pub use section_page_recipes::{
    ApprovedMasterLineCreation, ApprovedSectionPageBorder, ApprovedSectionParityBackground,
    MasterLineCreationProposal, SectionPageBorderProposal, SectionParityBackgroundProposal,
};
use section_page_recipes::{MasterLineCreation, SectionPageBorderChange, SectionParityBackgroundChange};
#[path = "table_object_recipes.rs"]
mod table_object_recipes;
pub use table_object_recipes::{ApprovedTableObjectEdit, TableObjectProposal, TableObjectRequest, TableObjectTarget};
use table_object_recipes::{CellFillChange, CellPaddingChange, CellSizeChange, ObjectTextChange, TableMarginsChange};
#[path = "section_structure_recipes.rs"]
mod section_structure_recipes;
pub use section_structure_recipes::{
    ApprovedSectionStructureEdit, RecordedTarget, SectionStructureProposal, SectionStructureRequest,
};
use section_structure_recipes::{
    PageHideChange, PageNumberChange, SectionBreakChange, SectionGradientChange, SectionMergeChange, SectionPngChange,
};
#[path = "nested_object_recipes.rs"]
mod nested_object_recipes;
pub use nested_object_recipes::{ApprovedNestedObjectEdit, NestedObjectProposal, NestedObjectRequest};
use nested_object_recipes::{
    EquationScriptChange, InlinePictureResizeChange, NestedCellTextChange, NestedTableSpanChange, RectangleFillChange, TableSpanChange,
};
use sha2::{Digest, Sha256};

use crate::{DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, SectionPageSetup, TextRange};
use crate::{CellParagraph, CellTextPosition, CellTextRange, ReplaceCellText};
use crate::macro_recipe::{BodyReplacementRecipe, MacroRecipeError, document_error, valid_variable_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(rename_all = "snake_case"))]
pub enum VariableType {
    Text,
    Integer,
    Boolean,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    Recipe(MacroRecipeError),
    InvalidVariable(String),
    ChangedText,
    ChangedSectionPageSetup,
    ChangedSectionBackground,
    ChangedMasterPosition,
    ChangedSectionTabs,
    ChangedSectionColumns,
    ChangedMasterLine,
    ChangedNestedCaption,
    ChangedSectionLineNumbers,
    ChangedAlignmentTarget,
    ChangedParagraphStyle,
    InvalidTableSize,
    ChangedTableTarget,
    ChangedCellText,
    ChangedCellBold,
    ChangedCellCenter,
    ChangedCellVerticalAlignment,
    MissingCellGeometry,
    ChangedCellGeometry,
    ChangedTableRowBreak,
    ChangedInlinePng,
    ChangedRectangle,
    MissingMatch,
    ChangedSectionPageBorder,
    ChangedSectionParityBackground,
    ChangedCellFill,
    ChangedCellPadding,
    ChangedCellSize,
    ChangedTableMargins,
    ChangedObjectText,
    ChangedPageNumber,
    ChangedPageHide,
    ChangedSectionStructure,
    ChangedTableSpan,
    ChangedNestedCellText,
    ChangedEquation,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct DocumentMacro {
    variables: BTreeMap<String, VariableType>,
    commands: Vec<Command>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields))]
enum Command {
    Replace {
        section: usize,
        paragraph: usize,
        start: usize,
        end: usize,
        paragraph_before: String,
        replacement: String,
    },
    ReplaceAll { needle: String, replacement: String },
    SetSectionPageSetup(SectionPageSetupChange),
    SetSectionTabs(SectionTabsChange),
    SetSectionColumns(SectionColumnsChange),
    ReplaceMasterLine(MasterLineChange),
    DeleteMasterLine(MasterLineSource),
    NestedTopCaptionEnd(NestedCaptionChange),
    NestedTopHangulCaptionEnd(NestedCaptionChange),
    NestedBottomCaptionEnd(NestedCaptionChange),
    SetSectionLineNumbers(SectionLineNumbersChange),
    SetSectionBackground(SectionBackgroundChange),
    SetMasterPosition(MasterPositionChange),
    CenterParagraph(CenterParagraphRecipe),
    AlignParagraph { source: CenterParagraphRecipe, target: crate::ParagraphAlignment },
    SetParagraphStyle(ParagraphStyleChange),
    InsertBlankTable(BlankTableRecipe),
    ReplaceCellParagraph(CellParagraphChange),
    SetCellBold(CellBoldChange),
    CenterTableCell(CellCenterChange),
    AlignTableCell(CellSideAlignmentChange),
    SetCellVerticalAlignment(CellVerticalAlignmentChange),
    SetTableRowBreak(TableRowBreakChange),
    SetTableCellBreak(TableRowBreakChange),
    SetTableNoBreak(TableRowBreakChange),
    EnableTableHeadingRepeat(TableRowBreakChange),
    DisableTableHeadingRepeat(TableRowBreakChange),
    ResizeInlinePng(InlinePngResize),
    MakePngInline(PngPlacementChange),
    ResizeRectangleAxis(RectangleResize),
    ResizeRectangleSize(RectangleSize),
    InsertSimpleTableRow(SimpleTableRowRecipe),
    InsertSimpleTableColumn(SimpleTableColumnRecipe),
    InsertLeftTableColumn(SimpleTableColumnRecipe),
    DeleteEmptyTableColumn(SimpleTableColumnRecipe),
    DeleteEmptyTableRow(empty_table_row_recording::EmptyTableRowRecipe),
    SetSectionPageBorder(SectionPageBorderChange),
    SetSectionParityBackground(SectionParityBackgroundChange),
    CreateMasterLine(MasterLineCreation),
    SetCellFill(CellFillChange),
    SetCellPadding(CellPaddingChange),
    SetCellSize(CellSizeChange),
    SetTableMargins(TableMarginsChange),
    ReplaceObjectText(ObjectTextChange),
    SetPageNumberPosition(PageNumberChange),
    SetPageHide(PageHideChange),
    SetSectionGradient(SectionGradientChange),
    SetSectionPngBackground(SectionPngChange),
    InsertSectionBreak(SectionBreakChange),
    MergeSections(SectionMergeChange),
    EditTableSpan(TableSpanChange),
    ReplaceNestedCellText(NestedCellTextChange),
    ReplaceEquationScript(EquationScriptChange),
    EditNestedTableSpan(NestedTableSpanChange),
    // NR-23 3차 N038: the plain fill of one direct body rectangle.
    SetRectangleFill(RectangleFillChange),
    // NR-23 3차 N038: the size of one inline PNG, JPEG or BMP picture.
    ResizeInlinePicture(InlinePictureResizeChange),
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct CellParagraphChange {
    pub target: CellParagraph,
    pub anchor_text: String,
    pub before: String,
    pub after: String,
    #[cfg_attr(windows, serde(default, skip_serializing_if = "Option::is_none"))]
    geometry: Option<[u8; 32]>,
}

fn cell_geometry(
    editor: &Jueony, version: DocumentVersion, target: CellParagraph,
) -> Result<[u8; 32], ReplayError> {
    let caret = editor.cell_caret_rect(version, CellTextPosition { paragraph: target, byte: 0 })
        .map_err(|error| ReplayError::Recipe(document_error(error)))?;
    let index = caret.page_index;
    let layout = editor.page_layout(version, index..index + 1)
        .map_err(|error| ReplayError::Recipe(document_error(error)))?;
    let page = layout.pages.first().ok_or(ReplayError::MissingCellGeometry)?;
    let mut regions: Vec<_> = page.table_cells.iter().filter(|cell| cell.table == target.table)
        .map(|cell| (cell.row, cell.column,
            [cell.bounds.x, cell.bounds.y, cell.bounds.width, cell.bounds.height].map(f64::to_bits)))
        .collect();
    if !regions.iter().any(|(row, column, _)| (*row, *column) == (target.row, target.column)) {
        return Err(ReplayError::MissingCellGeometry);
    }
    regions.sort_unstable();
    let mut digest = Sha256::new();
    digest.update(index.to_le_bytes());
    for (row, column, bounds) in regions {
        digest.update(row.to_le_bytes());
        digest.update(column.to_le_bytes());
        for value in bounds {
            digest.update(value.to_le_bytes());
        }
    }
    Ok(digest.finalize().into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
struct TableRowBreakChange {
    target: CellParagraph,
    anchor: String,
    text: String,
    geometry: [u8; 32],
    before: u8,
    header_rows: u16,
    repeat_header: bool,
}

impl TableRowBreakChange {
    fn valid_for(&self, mode: crate::TablePageBreak) -> bool {
        self.target.paragraph == 0 && match mode {
            crate::TablePageBreak::Row => self.before < 2,
            crate::TablePageBreak::Cell => self.before == 2,
            crate::TablePageBreak::None => matches!(self.before, 1 | 2),
        }
    }

    fn read(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<Self, ReplayError> {
        let error = |e| ReplayError::Recipe(document_error(e));
        if target.paragraph != 0 || editor.tables(version, target.table.anchor).map_err(error)? != [target.table] {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        let settings = editor.table_pagination(version, target.table).map_err(error)?;
        Ok(Self {
            target,
            anchor: editor.paragraph(version, target.table.anchor).map_err(error)?.to_owned(),
            text: editor.cell_paragraph(version, target).map_err(error)?.to_owned(),
            geometry: cell_geometry(editor, version, target)?,
            before: match settings.page_break {
                crate::TablePageBreak::None => 0,
                crate::TablePageBreak::Cell => 1,
                crate::TablePageBreak::Row => 2,
            },
            header_rows: settings.header_rows,
            repeat_header: settings.repeat_header,
        })
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph, mode: crate::TablePageBreak,
    ) -> Result<Self, ReplayError> {
        let change = Self::read(editor, version, target)?;
        if !change.valid_for(mode) {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        Ok(change)
    }

    fn valid_heading_repeat(&self, enabled: bool) -> bool {
        self.target.paragraph == 0 && self.before == 2 && self.header_rows > 0 && self.repeat_header != enabled
    }

    fn check_heading_repeat(&self, editor: &Jueony, version: DocumentVersion, enabled: bool) -> Result<(), ReplayError> {
        if !self.valid_heading_repeat(enabled) || Self::read(editor, version, self.target)? != *self {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        Ok(())
    }

    fn heading_repeat_settings(&self) -> crate::TablePagination {
        crate::TablePagination { repeat_header: !self.repeat_header, ..self.settings() }
    }

    fn apply_heading_repeat(&self, editor: &mut Jueony, version: DocumentVersion, enabled: bool) -> Result<DocumentVersion, ReplayError> {
        self.check_heading_repeat(editor, version, enabled)?;
        editor.set_table_pagination(version, self.target.table, self.heading_repeat_settings())
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    fn settings(&self) -> crate::TablePagination {
        self.settings_for(crate::TablePageBreak::Row)
    }

    fn settings_for(&self, page_break: crate::TablePageBreak) -> crate::TablePagination {
        crate::TablePagination {
            page_break,
            header_rows: self.header_rows,
            repeat_header: self.repeat_header,
        }
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion, mode: crate::TablePageBreak) -> Result<(), ReplayError> {
        if Self::capture(editor, version, self.target, mode)? != *self {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        Ok(())
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion, mode: crate::TablePageBreak) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version, mode)?;
        editor.set_table_pagination(version, self.target.table, self.settings_for(mode))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct TableRowBreakProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: TableRowBreakChange,
    mode: crate::TablePageBreak,
}

impl TableRowBreakProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<Self, ReplayError> {
        Self::preview_mode(editor, version, target, crate::TablePageBreak::Row)
    }

    pub fn preview_cell_break(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<Self, ReplayError> {
        Self::preview_mode(editor, version, target, crate::TablePageBreak::Cell)
    }

    pub fn preview_mode(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph, mode: crate::TablePageBreak,
    ) -> Result<Self, ReplayError> {
        Ok(Self { owner: editor.host_identity(), version, change: TableRowBreakChange::capture(editor, version, target, mode)?, mode })
    }

    pub fn review(&self) -> (crate::TablePageBreak, crate::TablePageBreak) {
        let before = match self.change.before {
            0 => crate::TablePageBreak::None,
            1 => crate::TablePageBreak::Cell,
            _ => crate::TablePageBreak::Row,
        };
        (before, self.mode)
    }

    pub fn approve(self) -> ApprovedTableRowBreak {
        ApprovedTableRowBreak(self)
    }
}

pub struct ApprovedTableRowBreak(TableRowBreakProposal);

impl ApprovedTableRowBreak {
    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        #[cfg(windows)]
        let _source = crate::macro_recipe::hold_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.0.change.apply(editor, version, self.0.mode)
    }

    pub fn record<E>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        #[cfg(windows)]
        let _source = crate::macro_recipe::hold_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        let mode = self.0.mode;
        change.check(editor, version, mode)?;
        let (table, settings) = (change.target.table, change.settings_for(mode));
        let command = match mode {
            crate::TablePageBreak::Row => Command::SetTableRowBreak(change),
            crate::TablePageBreak::Cell => Command::SetTableCellBreak(change),
            crate::TablePageBreak::None => Command::SetTableNoBreak(change),
        };
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![command] };
        editor.set_table_row_break_with_recording(version, table, settings, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

/// Changes repetition of existing heading rows in a table already split by row.
pub struct TableHeadingRepeatProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: TableRowBreakChange,
}

impl TableHeadingRepeatProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<Self, ReplayError> {
        Self::preview_change(editor, version, target, Some(true))
    }

    pub fn preview_toggle(editor: &Jueony, version: DocumentVersion, target: CellParagraph) -> Result<Self, ReplayError> {
        Self::preview_change(editor, version, target, None)
    }

    fn preview_change(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph, enabled: Option<bool>,
    ) -> Result<Self, ReplayError> {
        let change = TableRowBreakChange::read(editor, version, target)?;
        if !change.valid_heading_repeat(enabled.unwrap_or(!change.repeat_header)) {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        Ok(Self { owner: editor.host_identity(), version, change })
    }

    pub fn review(&self) -> [crate::TablePagination; 2] {
        [self.change.settings(), self.change.heading_repeat_settings()]
    }

    pub fn approve(self) -> ApprovedTableHeadingRepeat {
        ApprovedTableHeadingRepeat(self)
    }
}

pub struct ApprovedTableHeadingRepeat(TableHeadingRepeatProposal);

impl ApprovedTableHeadingRepeat {
    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        let change = &self.0.change;
        change.check_heading_repeat(editor, version, !change.repeat_header)
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        #[cfg(windows)]
        let _source = crate::macro_recipe::hold_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        editor.set_table_pagination(version, change.target.table, change.heading_repeat_settings())
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn record<E>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, ReplayError> {
        self.check(editor, version)?;
        #[cfg(windows)]
        let _source = crate::macro_recipe::hold_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        let (table, settings) = (change.target.table, change.heading_repeat_settings());
        let command = if settings.repeat_header {
            Command::EnableTableHeadingRepeat(change)
        } else {
            Command::DisableTableHeadingRepeat(change)
        };
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![command] };
        editor.set_table_row_break_with_recording(version, table, settings, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
struct InlinePngResize {
    anchor: Paragraph,
    control: usize,
    anchor_text: String,
    png_digest: [u8; 32],
    before: (crate::PageLength, crate::PageLength),
    after: (crate::PageLength, crate::PageLength),
}

impl InlinePngResize {
    fn owner(&self) -> crate::BodyObjectAddress {
        crate::BodyObjectAddress { anchor: self.anchor, control: self.control }
    }

    fn valid(&self) -> bool {
        self.after.0.0 > 0 && self.after.1.0 > 0 && self.before != self.after
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, target: crate::BodyObjectAddress,
        after: (crate::PageLength, crate::PageLength),
    ) -> Result<Self, ReplayError> {
        let error = |e| ReplayError::Recipe(document_error(e));
        if target.is_inner() {
            return Err(ReplayError::ChangedInlinePng);
        }
        let layout = editor.page_layout(version, 0..1).map_err(error)?;
        let [page] = layout.pages.as_slice() else { return Err(ReplayError::ChangedInlinePng) };
        let [picture] = page.pictures.as_slice() else { return Err(ReplayError::ChangedInlinePng) };
        if layout.total_pages != 1 || !picture.inline || picture.owner != Some(target) {
            return Err(ReplayError::ChangedInlinePng);
        }
        let change = Self {
            anchor: target.anchor, control: target.control,
            anchor_text: editor.paragraph(version, target.anchor).map_err(error)?.to_owned(),
            png_digest: Sha256::digest(&picture.png).into(),
            before: editor.inline_png_size(version, target).map_err(error)?,
            after,
        };
        if !change.valid() {
            return Err(ReplayError::ChangedInlinePng);
        }
        Ok(change)
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        if Self::capture(editor, version, self.owner(), self.after)? != *self {
            return Err(ReplayError::ChangedInlinePng);
        }
        Ok(())
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        editor.resize_inline_png(version, self.owner(), self.after).map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct InlinePngResizeProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: InlinePngResize,
}

impl InlinePngResizeProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, target: crate::BodyObjectAddress,
        after: (crate::PageLength, crate::PageLength),
    ) -> Result<Self, ReplayError> {
        Ok(Self { owner: editor.host_identity(), version, change: InlinePngResize::capture(editor, version, target, after)? })
    }

    pub fn review(&self) -> [(crate::PageLength, crate::PageLength); 2] {
        [self.change.before, self.change.after]
    }

    pub fn approve(self) -> ApprovedInlinePngResize { ApprovedInlinePngResize(self) }
}

pub struct ApprovedInlinePngResize(InlinePngResizeProposal);

impl ApprovedInlinePngResize {
    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        #[cfg(windows)]
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.0.change.apply(editor, version)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        #[cfg(windows)]
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        change.check(editor, version)?;
        let (owner, after) = (change.owner(), change.after);
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::ResizeInlinePng(change)] };
        editor.resize_inline_png_with_recording(version, owner, after, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
struct ParagraphStyleChange {
    paragraph: Paragraph,
    text: String,
    before: (u8, String),
    before_alignment: crate::ParagraphAlignment,
    after: (u8, String),
}

impl ParagraphStyleChange {
    fn valid(&self) -> bool {
        !self.text.is_empty() && self.before.0 != self.after.0
            && !self.before.1.trim().is_empty() && !self.after.1.trim().is_empty()
    }

    fn capture(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, after: (u8, &str)) -> Result<Self, ReplayError> {
        let error = |err| ReplayError::Recipe(document_error(err));
        let styles = editor.paragraph_style_declarations(version).map_err(error)?;
        if !styles.iter().any(|(id, name)| (*id, name.as_str()) == after) {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        let before = editor.paragraph_style(version, paragraph).map_err(error)?;
        let previous = styles.into_iter().find(|(id, _)| *id == before).ok_or(ReplayError::ChangedParagraphStyle)?;
        let change = Self {
            paragraph,  before: previous,
            text: editor.paragraph(version, paragraph).map_err(error)?.to_owned(),
            before_alignment: editor.paragraph_alignment(version, paragraph).map_err(error)?,
            after: (after.0, after.1.to_owned()),
        };
        if !change.valid() {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        Ok(change)
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        if Self::capture(editor, version, self.paragraph, (self.after.0, &self.after.1))? != *self {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        Ok(())
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        editor.set_paragraph_style(version, self.paragraph, self.after.0).map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct ParagraphStyleProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: ParagraphStyleChange,
}

impl ParagraphStyleProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, style: (u8, &str)) -> Result<Self, ReplayError> {
        Ok(Self { owner: editor.host_identity(), version, change: ParagraphStyleChange::capture(editor, version, paragraph, style)? })
    }

    pub fn review(&self) -> [(u8, &str); 2] {
        [(self.change.before.0, &self.change.before.1), (self.change.after.0, &self.change.after.1)]
    }

    pub fn approve(self) -> ApprovedParagraphStyle {
        ApprovedParagraphStyle(self)
    }
}

pub struct ApprovedParagraphStyle(ParagraphStyleProposal);

impl ApprovedParagraphStyle {
    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        self.0.change.apply(editor, version)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        let change = self.0.change;
        change.check(editor, version)?;
        let (paragraph, style) = (change.paragraph, change.after.0);
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetParagraphStyle(change)] };
        editor.set_paragraph_style_with_recording(version, paragraph, style, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl CellParagraphChange {
    fn request(&self, editor: &Jueony, version: DocumentVersion) -> Result<ReplaceCellText<'_>, ReplayError> {
        let anchor = editor.paragraph(version, self.target.table.anchor)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?;
        let cell = editor.cell_paragraph(version, self.target)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?;
        if anchor != self.anchor_text || cell != self.before {
            return Err(ReplayError::ChangedCellText);
        }
        let geometry = self.geometry.ok_or(ReplayError::MissingCellGeometry)?;
        if cell_geometry(editor, version, self.target)? != geometry {
            return Err(ReplayError::ChangedCellGeometry);
        }
        Ok(ReplaceCellText {
            version,
            range: CellTextRange { paragraph: self.target, bytes: 0..self.before.len() },
            replacement: &self.after,
        })
    }
    fn apply(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let request = self.request(editor, version)?;
        editor.replace_cell_text(request).map(|receipt| receipt.version).map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct CellParagraphProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: CellParagraphChange,
}

impl CellParagraphProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph, after: &str,
    ) -> Result<Self, ReplayError> {
        let anchor_text = editor.paragraph(version, target.table.anchor)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?.to_owned();
        let before = editor.cell_paragraph(version, target)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?.to_owned();
        Ok(Self {
            owner: editor.host_identity(),
            version,
            change: CellParagraphChange {
                target, anchor_text, before, after: after.into(),
                geometry: Some(cell_geometry(editor, version, target)?),
            },
        })
    }

    pub fn review(&self) -> &CellParagraphChange {
        &self.change
    }

    pub fn approve(self) -> ApprovedCellParagraph {
        ApprovedCellParagraph(self)
    }
}

pub struct ApprovedCellParagraph(CellParagraphProposal);

impl ApprovedCellParagraph {
    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion,
        publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::ReplaceCellParagraph(self.0.change)] };
        let [Command::ReplaceCellParagraph(change)] = recipe.commands.as_slice() else { unreachable!() };
        let request = change.request(editor, version)?;
        editor.replace_cell_text_with_recording(request, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn target(&self) -> CellParagraph {
        self.0.change.target
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct SectionPageSetupChange {
    pub section: usize,
    pub before: SectionPageSetup,
    pub after: SectionPageSetup,
}

impl SectionPageSetupChange {
    fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let current = editor.section_page_setup(version, self.section)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?;
        if current != self.before {
            return Err(ReplayError::ChangedSectionPageSetup);
        }
        editor.set_section_page_setup(version, self.section, self.after)
            .map_err(|error| ReplayError::Recipe(document_error(error)))
    }
}

pub struct SectionPageSetupProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionPageSetupChange,
}

impl SectionPageSetupProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, section: usize, after: SectionPageSetup,
    ) -> Result<Self, ReplayError> {
        let before = editor.section_page_setup(version, section)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?;
        Ok(Self {
            owner: editor.host_identity(),
            version,
            change: SectionPageSetupChange { section, before, after },
        })
    }

    pub fn review(&self) -> SectionPageSetupChange {
        self.change
    }

    pub fn approve(self) -> ApprovedSectionPageSetup {
        ApprovedSectionPageSetup(self)
    }
}

pub struct ApprovedSectionPageSetup(SectionPageSetupProposal);

impl ApprovedSectionPageSetup {
    pub fn section(&self) -> usize {
        self.0.change.section
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.0.change.apply(editor, version)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        if editor.section_page_setup(version, change.section).map_err(document_error).map_err(ReplayError::Recipe)? != change.before {
            return Err(ReplayError::ChangedSectionPageSetup);
        }
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetSectionPageSetup(change)] };
        editor.set_section_page_setup_with_recording(version, change.section, change.after, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct SectionBackgroundChange {
    pub section: usize,
    pub before: Option<[u8; 3]>,
    pub after: Option<[u8; 3]>,
}

impl SectionBackgroundChange {
    fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        if editor.section_solid_background(version, self.section).map_err(document_error).map_err(ReplayError::Recipe)? != self.before {
            return Err(ReplayError::ChangedSectionBackground);
        }
        editor.set_section_solid_background(version, self.section, self.after)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct SectionBackgroundProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionBackgroundChange,
}

impl SectionBackgroundProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, section: usize, after: Option<[u8; 3]>) -> Result<Self, ReplayError> {
        let before = editor.section_solid_background(version, section).map_err(document_error).map_err(ReplayError::Recipe)?;
        if before == after {
            return Err(ReplayError::ChangedSectionBackground);
        }
        Ok(Self { owner: editor.host_identity(), version, change: SectionBackgroundChange { section, before, after } })
    }

    pub fn review(&self) -> SectionBackgroundChange { self.change }

    pub fn approve(self) -> ApprovedSectionBackground { ApprovedSectionBackground(self) }
}

pub struct ApprovedSectionBackground(SectionBackgroundProposal);

impl ApprovedSectionBackground {
    pub fn section(&self) -> usize { self.0.change.section }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        if editor.section_solid_background(version, change.section).map_err(document_error).map_err(ReplayError::Recipe)? != change.before {
            return Err(ReplayError::ChangedSectionBackground);
        }
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetSectionBackground(change)] };
        editor.set_section_solid_background_with_recording(version, change.section, change.after, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    /// Applies the reviewed solid background without creating a macro recording.
    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let proposal = self.0;
        check_approval(&proposal.owner, proposal.version, editor, version)?;
        proposal.change.apply(editor, version)
    }
}

/// Moves one supported shared master line, guarded by its original text and position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct MasterPositionChange {
    pub section: usize,
    pub before: crate::PageLength,
    pub after: crate::PageLength,
    text_digest: [u8; 32],
}

impl MasterPositionChange {
    fn valid_offsets(self) -> bool {
        self.before != self.after && self.after.0 <= i32::MAX as u32 / 2
    }

    fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let checked = MasterPositionProposal::preview(editor, version, self.section, self.after)?;
        if checked.change != self {
            return Err(ReplayError::ChangedMasterPosition);
        }
        editor.set_section_master_position(version, self.section, self.after).map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct MasterPositionProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: MasterPositionChange,
}

impl MasterPositionProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, section: usize, after: crate::PageLength) -> Result<Self, ReplayError> {
        let before = editor.section_master_position(version, section).map_err(document_error).map_err(ReplayError::Recipe)?;
        let text = editor.section_master_line(version, section).map_err(document_error).map_err(ReplayError::Recipe)?
            .ok_or(ReplayError::ChangedMasterPosition)?;
        let setup = editor.section_page_setup(version, section).map_err(document_error).map_err(ReplayError::Recipe)?;
        let width = match setup.orientation {
            crate::PageOrientation::Portrait => setup.paper_width,
            crate::PageOrientation::Landscape => setup.paper_height,
        };
        let change = MasterPositionChange { section, before, after, text_digest: Sha256::digest(text.as_bytes()).into() };
        if !change.valid_offsets() || after.0 >= width.0 {
            return Err(ReplayError::ChangedMasterPosition);
        }
        Ok(Self { owner: editor.host_identity(), version, change })
    }

    pub fn review(&self) -> MasterPositionChange { self.change }

    pub fn approve(self) -> ApprovedMasterPosition { ApprovedMasterPosition(self) }
}

pub struct ApprovedMasterPosition(MasterPositionProposal);


impl ApprovedMasterPosition {
    pub fn apply_with_recording<E>(
        self, editor: &mut Jueony, version: DocumentVersion,
        publish: impl FnOnce(&DocumentMacro) -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, ReplayError> {
        let proposal = self.0;
        check_approval(&proposal.owner, proposal.version, editor, version)?;
        let change = proposal.change;
        if MasterPositionProposal::preview(editor, version, change.section, change.after)?.change != change {
            return Err(ReplayError::ChangedMasterPosition);
        }
        let recipe = DocumentMacro {
            variables: BTreeMap::new(),
            commands: vec![Command::SetMasterPosition(change)],
        };
        editor.set_master_position_with_recording(version, change.section, change.after, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let proposal = self.0;
        check_approval(&proposal.owner, proposal.version, editor, version)?;
        proposal.change.apply(editor, version)
    }
}

/// A blank table anchored to a specific empty body paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct BlankTableRecipe {
    paragraph: Paragraph,
    rows: u16,
    columns: u16,
    width: Option<crate::PageLength>,
}

impl BlankTableRecipe {
    fn valid_size(self) -> bool {
        (1..=256).contains(&self.rows) && (1..=256).contains(&self.columns)
            && u32::from(self.rows) * u32::from(self.columns) <= 4096
            && self.width.is_none_or(|width| width.0 > 0)
    }

    fn check_target(self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        let read_error = |error| ReplayError::Recipe(document_error(error));
        if !self.valid_size() {
            return Err(ReplayError::InvalidTableSize);
        }
        if !editor.paragraph(version, self.paragraph).map_err(read_error)?.is_empty()
            || !editor.tables(version, self.paragraph).map_err(read_error)?.is_empty()
        {
            return Err(ReplayError::ChangedTableTarget);
        }
        Ok(())
    }

    fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check_target(editor, version)?;
        let at = crate::TextPosition { paragraph: self.paragraph, byte: 0 };
        let result = match self.width {
            Some(width) => editor.insert_table_with_width(version, at, self.rows, self.columns, width)
                .map(|receipt| receipt.version),
            None => editor.insert_table(version, at, self.rows, self.columns),
        };
        result.map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct BlankTableProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    recipe: BlankTableRecipe,
}

impl BlankTableProposal {
    pub fn review(&self) -> (Paragraph, u16, u16, Option<crate::PageLength>) {
        (self.recipe.paragraph, self.recipe.rows, self.recipe.columns, self.recipe.width)
    }

    pub fn approve(self) -> ApprovedBlankTable {
        ApprovedBlankTable(self)
    }
}

pub struct ApprovedBlankTable(BlankTableProposal);

impl ApprovedBlankTable {
    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion, at: crate::TextPosition) -> Result<DocumentVersion, ReplayError> {
        let proposal = self.0;
        check_approval(&proposal.owner, proposal.version, editor, version)?;
        if at.paragraph != proposal.recipe.paragraph || at.byte != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        proposal.recipe.apply(editor, version)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
struct CenterParagraphRecipe {
    paragraph: Paragraph,
    before_text: String,
    before_alignment: crate::ParagraphAlignment,
}

fn supported_extra_alignment(target: crate::ParagraphAlignment) -> bool {
    use crate::ParagraphAlignment::{Distribute, Justify, Left, Right};
    matches!(target, Left | Right | Justify | Distribute)
}

impl CenterParagraphRecipe {
    fn check(&self, editor: &Jueony, version: DocumentVersion, target: crate::ParagraphAlignment) -> Result<(), ReplayError> {
        let failure = |error| ReplayError::Recipe(document_error(error));
        if self.before_alignment == target || self.before_text.is_empty()
            || editor.paragraph(version, self.paragraph).map_err(failure)? != self.before_text
            || editor.paragraph_alignment(version, self.paragraph).map_err(failure)? != self.before_alignment
            || !editor.tables(version, self.paragraph).map_err(failure)?.is_empty()
        {
            return Err(ReplayError::ChangedAlignmentTarget);
        }
        Ok(())
    }

    fn apply(&self, editor: &mut Jueony, version: DocumentVersion, target: crate::ParagraphAlignment) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version, target)?;
        editor.set_paragraph_alignment(version, self.paragraph, target)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

pub struct CenterParagraphProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    recipe: CenterParagraphRecipe,
    target: crate::ParagraphAlignment,
}

impl CenterParagraphProposal {
    pub fn review(&self) -> (Paragraph, &str, crate::ParagraphAlignment) {
        (self.recipe.paragraph, &self.recipe.before_text, self.recipe.before_alignment)
    }

    pub fn target(&self) -> crate::ParagraphAlignment { self.target }

    pub fn approve(self) -> ApprovedCenterParagraph {
        ApprovedCenterParagraph(self)
    }
}

pub struct ApprovedCenterParagraph(CenterParagraphProposal);

impl ApprovedCenterParagraph {
    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion, paragraph: Paragraph) -> Result<DocumentVersion, ReplayError> {
        let proposal = self.0;
        check_approval(&proposal.owner, proposal.version, editor, version)?;
        if proposal.recipe.paragraph != paragraph {
            return Err(ReplayError::ChangedAlignmentTarget);
        }
        #[cfg(windows)]
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        proposal.recipe.apply(editor, version, proposal.target)
    }
}

fn plain_single_line_insertion(text: &str) -> bool {
    const MAX_INSERTION_BYTES: usize = 16 * 1024;
    !text.is_empty() && text.len() <= MAX_INSERTION_BYTES
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

pub struct BodySelectionProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    range: TextRange,
    before: String,
    after: String,
}

impl BodySelectionProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, range: TextRange, expected: &str, after: &str,
    ) -> Result<Self, ReplayError> {
        let paragraph = editor.paragraph(version, range.paragraph)
            .map_err(|error| ReplayError::Recipe(document_error(error)))?;
        if expected == after || paragraph.get(range.bytes.clone()) != Some(expected) {
            return Err(ReplayError::ChangedText);
        }
        if range.bytes.is_empty() {
            if !plain_single_line_insertion(after) {
                return Err(ReplayError::ChangedText);
            }
            let failure = |error| ReplayError::Recipe(document_error(error));
            let plain_body = editor.editable_body_addresses_in_section(version, range.paragraph.section)
                .map_err(failure)?.any(|address| address == range.paragraph)
                && editor.tables(version, range.paragraph).map_err(failure)?.is_empty();
            let at = range.bytes.start;
            let legacy_tab = after.chars().count() == 1
                && (paragraph[..at].ends_with('\t') || paragraph[at..].starts_with('\t'));
            if !plain_body && !legacy_tab {
                return Err(ReplayError::ChangedText);
            }
        }
        Ok(Self { owner: editor.host_identity(), version, range, before: expected.into(), after: after.into() })
    }

    pub fn review(&self) -> (&str, &str) {
        (&self.before, &self.after)
    }

    pub fn approve(self) -> ApprovedBodySelection {
        ApprovedBodySelection(self)
    }
}

pub struct ApprovedBodySelection(BodySelectionProposal);

impl ApprovedBodySelection {
    pub fn range(&self) -> &TextRange {
        &self.0.range
    }
}

impl DocumentMacro {
    pub fn preview_recorded_paragraph_style(
        &self, editor: &Jueony, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<ParagraphStyleProposal, ReplayError> {
        let [Command::SetParagraphStyle(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedParagraphStyle);
        };
        if !self.variables.is_empty() || paragraph != change.paragraph {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        let proposal = ParagraphStyleProposal::preview(editor, version, paragraph, (change.after.0, &change.after.1))?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedParagraphStyle);
        }
        Ok(proposal)
    }

    pub fn preview_recorded_inline_png_resize(
        &self, editor: &Jueony, version: DocumentVersion, target: crate::BodyObjectAddress,
    ) -> Result<InlinePngResizeProposal, ReplayError> {
        let [Command::ResizeInlinePng(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedInlinePng);
        };
        if !self.variables.is_empty() || target != change.owner() {
            return Err(ReplayError::ChangedInlinePng);
        }
        let proposal = InlinePngResizeProposal::preview(editor, version, target, change.after)?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedInlinePng);
        }
        Ok(proposal)
    }

    pub fn preview_recorded_table_heading_repeat(
        &self, editor: &Jueony, version: DocumentVersion, target: CellParagraph,
    ) -> Result<TableHeadingRepeatProposal, ReplayError> {
        let (change, enabled) = match self.commands.as_slice() {
            [Command::EnableTableHeadingRepeat(change)] => (change, true),
            [Command::DisableTableHeadingRepeat(change)] => (change, false),
            _ => return Err(ReplayError::ChangedTableRowBreak),
        };
        if !self.variables.is_empty() || target != change.target {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        let proposal = TableHeadingRepeatProposal::preview_change(editor, version, target, Some(enabled))?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        Ok(proposal)
    }

    pub fn preview_recorded_table_row_break(
        &self, editor: &Jueony, v: DocumentVersion, target: CellParagraph,
    ) -> Result<TableRowBreakProposal, ReplayError> {
        let (change, mode) = match self.commands.as_slice() {
            [Command::SetTableRowBreak(change)] => (change, crate::TablePageBreak::Row),
            [Command::SetTableCellBreak(change)] => (change, crate::TablePageBreak::Cell),
            [Command::SetTableNoBreak(change)] => (change, crate::TablePageBreak::None),
            _ => return Err(ReplayError::ChangedTableRowBreak),
        };
        if !self.variables.is_empty() || target != change.target {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        let proposal = TableRowBreakProposal::preview_mode(editor, v, target, mode)?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedTableRowBreak);
        }
        Ok(proposal)
    }

    pub fn center_paragraph(
        editor: &Jueony, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<Self, ReplayError> {
        Self::align_paragraph(editor, version, paragraph, crate::ParagraphAlignment::Center)
    }

    pub fn align_paragraph(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, target: crate::ParagraphAlignment) -> Result<Self, ReplayError> {
        if target == crate::ParagraphAlignment::Split {
            return Err(ReplayError::ChangedAlignmentTarget);
        }
        let failure = |error| ReplayError::Recipe(document_error(error));
        let recipe = CenterParagraphRecipe {
            paragraph,
            before_text: editor.paragraph(version, paragraph).map_err(failure)?.into(),
            before_alignment: editor.paragraph_alignment(version, paragraph).map_err(failure)?,
        };
        recipe.check(editor, version, target)?;
        let command = if target == crate::ParagraphAlignment::Center {
            Command::CenterParagraph(recipe)
        } else {
            Command::AlignParagraph { source: recipe, target }
        };
        Ok(Self { variables: BTreeMap::new(), commands: vec![command] })
    }

    pub fn preview_center_paragraph(
        &self, editor: &Jueony, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<CenterParagraphProposal, ReplayError> {
        let (recipe, target) = match self.commands.as_slice() {
            [Command::CenterParagraph(recipe)] => (recipe, crate::ParagraphAlignment::Center),
            [Command::AlignParagraph { source, target }] if supported_extra_alignment(*target) => (source, *target),
            _ => return Err(ReplayError::ChangedAlignmentTarget),
        };
        if !self.variables.is_empty() || recipe.paragraph != paragraph {
            return Err(ReplayError::ChangedAlignmentTarget);
        }
        recipe.check(editor, version, target)?;
        Ok(CenterParagraphProposal { owner: editor.host_identity(), version, recipe: recipe.clone(), target })
    }
    pub fn preview_recorded_cell(
        &self, editor: &Jueony, version: DocumentVersion, target: CellParagraph,
    ) -> Result<CellParagraphProposal, ReplayError> {
        let [Command::ReplaceCellParagraph(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedCellText);
        };
        if !self.variables.is_empty() || change.target != target {
            return Err(ReplayError::ChangedCellText);
        }
        let geometry = change.geometry.ok_or(ReplayError::MissingCellGeometry)?;
        let proposal = CellParagraphProposal::preview(editor, version, target, &change.after)?;
        if proposal.change.before != change.before || proposal.change.anchor_text != change.anchor_text {
            return Err(ReplayError::ChangedCellText);
        }
        if proposal.change.geometry != Some(geometry) {
            return Err(ReplayError::ChangedCellGeometry);
        }
        Ok(proposal)
    }
    pub fn blank_table(
        editor: &Jueony, version: DocumentVersion, at: crate::TextPosition,
        dimensions: crate::TableDimensions, width: Option<crate::PageLength>,
    ) -> Result<Self, ReplayError> {
        let recipe = BlankTableRecipe {
            paragraph: at.paragraph, rows: dimensions.rows, columns: dimensions.columns, width,
        };
        if at.byte != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        recipe.check_target(editor, version)?;
        Ok(Self { variables: BTreeMap::new(), commands: vec![Command::InsertBlankTable(recipe)] })
    }

    pub fn preview_blank_table(
        &self, editor: &Jueony, version: DocumentVersion, at: crate::TextPosition,
    ) -> Result<BlankTableProposal, ReplayError> {
        let [Command::InsertBlankTable(recipe)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedTableTarget);
        };
        if !self.variables.is_empty() || at.paragraph != recipe.paragraph || at.byte != 0 {
            return Err(ReplayError::ChangedTableTarget);
        }
        recipe.check_target(editor, version)?;
        Ok(BlankTableProposal { owner: editor.host_identity(), version, recipe: *recipe })
    }
    pub fn preview_recorded_background(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionBackgroundProposal, ReplayError> {
        // Another section is a changed target before it is read, even when it does not exist.
        if matches!(self.commands.as_slice(), [Command::SetSectionBackground(change)] if change.section != section) {
            return Err(ReplayError::ChangedSectionBackground);
        }
        let (recorded, proposal) = self.preview_background_at_selected_section(editor, version, section)?;
        if recorded != section {
            return Err(ReplayError::ChangedSectionBackground);
        }
        Ok(proposal)
    }

    pub fn preview_background_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<(usize, SectionBackgroundProposal), ReplayError> {
        let [Command::SetSectionBackground(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionBackground);
        };
        if !self.variables.is_empty() {
            return Err(ReplayError::ChangedSectionBackground);
        }
        let proposal = SectionBackgroundProposal::preview(editor, version, section, change.after)?;
        if proposal.review().before != change.before {
            return Err(ReplayError::ChangedSectionBackground);
        }
        Ok((change.section, proposal))
    }

    pub fn record_section_background(
        &mut self, editor: &mut Jueony, version: DocumentVersion, approved: ApprovedSectionBackground,
    ) -> Result<DocumentVersion, ReplayError> {
        let change = approved.0.change;
        let updated = approved.apply(editor, version)?;
        if updated != version {
            self.commands.push(Command::SetSectionBackground(change));
        }
        Ok(updated)
    }
    pub fn preview_recorded_master_position(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<MasterPositionProposal, ReplayError> {
        let [Command::SetMasterPosition(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedMasterPosition);
        };
        if !self.variables.is_empty() || section != change.section {
            return Err(ReplayError::ChangedMasterPosition);
        }
        let proposal = MasterPositionProposal::preview(editor, version, section, change.after)?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedMasterPosition);
        }
        Ok(proposal)
    }

    pub fn record_master_position(
        &mut self, editor: &mut Jueony, version: DocumentVersion, approved: ApprovedMasterPosition,
    ) -> Result<DocumentVersion, ReplayError> {
        let change = approved.0.change;
        let updated = approved.apply(editor, version)?;
        self.commands.push(Command::SetMasterPosition(change));
        Ok(updated)
    }

    pub fn preview_recorded_body(
        &self, editor: &Jueony, version: DocumentVersion, selected: TextRange,
    ) -> Result<BodySelectionProposal, ReplayError> {
        let [Command::Replace { section, paragraph, start, end, paragraph_before, replacement }] =
            self.commands.as_slice() else { return Err(ReplayError::ChangedText) };
        let expected_range = TextRange {
            paragraph: Paragraph { section: *section, index: *paragraph },
            bytes: *start..*end,
        };
        if !self.variables.is_empty() || selected != expected_range
            || editor.paragraph(version, selected.paragraph)
                .map_err(|error| ReplayError::Recipe(document_error(error)))? != paragraph_before
        {
            return Err(ReplayError::ChangedText);
        }
        let expected = paragraph_before.get(selected.bytes.clone()).ok_or(ReplayError::ChangedText)?;
        BodySelectionProposal::preview(editor, version, selected, expected, replacement)
    }

    pub fn record_approved_body(
        &mut self, editor: &mut Jueony, version: DocumentVersion, approved: ApprovedBodySelection,
    ) -> Result<DocumentVersion, ReplayError> {
        let proposal = approved.0;
        check_approval(&proposal.owner, proposal.version, editor, version)?;
        #[cfg(windows)]
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        self.record_replace(editor, ReplaceText { version, range: proposal.range, replacement: &proposal.after })
    }
    /// Prepares a fresh approval for a stored, single-section command.
    pub fn preview_recorded_section(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionPageSetupProposal, ReplayError> {
        let (recorded, proposal) = self.preview_section_paper_at_selected_section(editor, version, section)?;
        if recorded != section {
            return Err(ReplayError::ChangedSectionPageSetup);
        }
        Ok(proposal)
    }

    /// Prepare an exact before/after review for the section explicitly selected by the editor.
    pub fn preview_section_paper_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, selected: usize,
    ) -> Result<(usize, SectionPageSetupProposal), ReplayError> {
        let [Command::SetSectionPageSetup(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionPageSetup);
        };
        let proposal = SectionPageSetupProposal::preview(editor, version, selected, change.after)?;
        if proposal.review().before != change.before {
            return Err(ReplayError::ChangedSectionPageSetup);
        }
        Ok((change.section, proposal))
    }
    pub fn record_cell_paragraph(
        &mut self, editor: &mut Jueony, current: DocumentVersion, approved: ApprovedCellParagraph,
    ) -> Result<DocumentVersion, ReplayError> {
        let proposal = approved.0;
        check_approval(&proposal.owner, proposal.version, editor, current)?;
        let updated = proposal.change.apply(editor, current)?;
        if updated != current {
            self.commands.push(Command::ReplaceCellParagraph(proposal.change));
        }
        Ok(updated)
    }

    /// Apply one approved change and record it only after the document port commits it.
    pub fn record_section_page_setup(
        &mut self, editor: &mut Jueony, current: DocumentVersion, approved: ApprovedSectionPageSetup,
    ) -> Result<DocumentVersion, ReplayError> {
        let proposal = approved.0;
        check_approval(&proposal.owner, proposal.version, editor, current)?;
        let updated = proposal.change.apply(editor, current)?;
        if updated != current {
            self.commands.push(Command::SetSectionPageSetup(proposal.change));
        }
        Ok(updated)
    }

    #[cfg(windows)]
    pub(crate) fn recording_schema(&self) -> u32 {
        self.commands.iter().map(|command| match command {
            Command::Replace { .. } | Command::ReplaceAll { .. } => 1,
            Command::SetSectionPageSetup(_) => 2,
            Command::SetSectionTabs(_) => 21,
            Command::SetSectionColumns(_) => 23,
            Command::ReplaceMasterLine(_) => 24,
            Command::DeleteMasterLine(_) => 25,
            Command::NestedTopCaptionEnd(_) => 26,
            Command::NestedTopHangulCaptionEnd(_) => 27,
            Command::NestedBottomCaptionEnd(_) => 28,
            Command::SetSectionLineNumbers(_) => 22,
            Command::SetSectionBackground(_) => 5,
            Command::SetMasterPosition(_) => 8,
            Command::SetTableRowBreak(_) => 9,
            Command::SetTableCellBreak(_) => 34,
            Command::SetTableNoBreak(_) => 35,
            Command::EnableTableHeadingRepeat(_) => 12,
            Command::DisableTableHeadingRepeat(_) => 33,
            Command::ResizeInlinePng(_) => 10,
            Command::MakePngInline(_) => 37,
            Command::ResizeRectangleAxis(_) => 13,
            Command::ResizeRectangleSize(_) => 29,
            Command::InsertSimpleTableRow(_) => 14,
            Command::InsertSimpleTableColumn(_) => 16,
            Command::InsertLeftTableColumn(_) => 30,
            Command::DeleteEmptyTableColumn(_) => 17,
            Command::DeleteEmptyTableRow(_) => 18,
            Command::SetCellBold(_) => 19,
            Command::CenterTableCell(_) => 31,
            Command::AlignTableCell(_) => 32,
            Command::SetCellVerticalAlignment(_) => 36,
            Command::SetParagraphStyle(_) => 11,
            Command::CenterParagraph(_) => 7,
            Command::AlignParagraph { .. } => 15,
            Command::InsertBlankTable(_) => 6,
            Command::ReplaceCellParagraph(change) => if change.geometry.is_some() { 4 } else { 3 },
            Command::SetSectionPageBorder(_) | Command::SetSectionParityBackground(_) | Command::CreateMasterLine(_) => 38,
            Command::SetCellFill(_) | Command::SetCellPadding(_) | Command::SetCellSize(_)
            | Command::SetTableMargins(_) | Command::ReplaceObjectText(_) => 39,
            Command::SetPageNumberPosition(_) | Command::SetPageHide(_) | Command::SetSectionGradient(_)
            | Command::SetSectionPngBackground(_) | Command::InsertSectionBreak(_) | Command::MergeSections(_) => 40,
            Command::EditTableSpan(_) | Command::ReplaceNestedCellText(_) | Command::ReplaceEquationScript(_) => 41,
            Command::EditNestedTableSpan(_) => 42,
            Command::SetRectangleFill(_) | Command::ResizeInlinePicture(_) => 43,
        }).max().unwrap_or(1)
    }

    pub fn declare_variable(&mut self, name: &str, kind: VariableType) -> Result<(), ReplayError> {
        if !valid_variable_name(name) || self.variables.contains_key(name) {
            return Err(ReplayError::InvalidVariable(name.into()));
        }
        self.variables.insert(name.into(), kind);
        Ok(())
    }

    /// Execute and record a successful body edit using its pre-edit paragraph as a guard.
    pub fn record_replace(
        &mut self,
        editor: &mut Jueony,
        edit: ReplaceText<'_>,
    ) -> Result<DocumentVersion, ReplayError> {
        let paragraph_before = editor.paragraph(edit.version, edit.range.paragraph)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        let command = Command::Replace {
            section: edit.range.paragraph.section,
            paragraph: edit.range.paragraph.index,
            start: edit.range.bytes.start,
            end: edit.range.bytes.end,
            paragraph_before: paragraph_before.to_owned(),
            replacement: edit.replacement.into(),
        };
        let before = edit.version;
        let after = editor.replace_text(edit)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        if before != after {
            self.commands.push(command);
        }
        Ok(after)
    }

    pub fn add_replacement(&mut self, needle: &str, replacement: &str) -> Result<(), ReplayError> {
        BodyReplacementRecipe::new(needle, replacement).map_err(ReplayError::Recipe)?;
        self.commands.push(Command::ReplaceAll {
            needle: needle.into(),
            replacement: replacement.into(),
        });
        Ok(())
    }

    #[cfg(windows)]
    pub(crate) fn manual_exchange_label(&self) -> Option<&'static str> {
        if !self.variables.is_empty() || !self.is_valid_recording() {
            return None;
        }
        match self.commands.as_slice() {
            [Command::Replace { start, end, paragraph_before, replacement, .. }] => {
                let before = paragraph_before.get(*start..*end)?;
                if before == replacement || replacement.chars().any(char::is_control) {
                    return None;
                }
                if start == end && !plain_single_line_insertion(replacement) {
                    return None;
                }
                Some("본문 단일 범위 편집")
            }
            [Command::CenterTableCell(_)] => Some("표 셀 가운데 정렬"),
            [Command::AlignTableCell(change)] => change.exchange_label(),
            [Command::SetCellVerticalAlignment(change)] => Some(change.exchange_label()),
            [Command::InsertSimpleTableRow(_)] => Some("표에 빈 행 삽입"),
            [Command::InsertSimpleTableColumn(_)] => Some("표 오른쪽에 빈 열 삽입"),
            [Command::InsertLeftTableColumn(_)] => Some("표 왼쪽에 빈 열 삽입"),
            [Command::DeleteEmptyTableColumn(_)] => Some("표의 빈 열 삭제"),
            [Command::DeleteEmptyTableRow(_)] => Some("표의 빈 행 삭제"),
            [Command::CenterParagraph(_)] => Some("가운데 정렬"),
            [Command::AlignParagraph { target, .. }] => match target {
                crate::ParagraphAlignment::Left => Some("왼쪽 정렬"),
                crate::ParagraphAlignment::Right => Some("오른쪽 정렬"),
                crate::ParagraphAlignment::Justify => Some("양쪽 정렬"),
                crate::ParagraphAlignment::Distribute => Some("배분 정렬"),
                _ => None,
            },
            [Command::SetSectionPageBorder(_)] => Some("구역 쪽 테두리 표시"),
            [Command::SetSectionParityBackground(_)] => Some("구역 홀짝 쪽 배경"),
            [Command::CreateMasterLine(_)] => Some("바탕쪽 한 줄 만들기"),
            [command] => table_object_recipes::exchange_label(command)
                .or_else(|| section_structure_recipes::exchange_label(command))
                .or_else(|| nested_object_recipes::exchange_label(command)),
            _ => None,
        }
    }

    #[cfg(windows)]
    pub(crate) fn is_valid_recording(&self) -> bool {
        self.variables.keys().all(|name| valid_variable_name(name))
            && self.commands.iter().all(|command| match command {
                Command::Replace { start, end, paragraph_before, .. } => {
                    start <= end
                        && paragraph_before.is_char_boundary(*start)
                        && paragraph_before.is_char_boundary(*end)
                }
                Command::ReplaceAll { needle, replacement } => {
                    BodyReplacementRecipe::new(needle, replacement)
                        .is_ok_and(|recipe| recipe.variables_declared_in(&self.variables))
                }
                Command::SetSectionPageSetup(change) => change.before != change.after,
                Command::SetSectionLineNumbers(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::SetSectionColumns(_) => self.commands.len() == 1 && self.variables.is_empty(),
                Command::ReplaceMasterLine(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::DeleteMasterLine(source) => self.commands.len() == 1 && self.variables.is_empty() && source.valid(),
                Command::NestedTopCaptionEnd(change) | Command::NestedBottomCaptionEnd(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(false),
                Command::NestedTopHangulCaptionEnd(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(true),
                Command::SetSectionTabs(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::SetSectionBackground(change) => change.before != change.after,
                Command::SetMasterPosition(change) => change.valid_offsets(),
                Command::SetTableRowBreak(change) => self.variables.is_empty() && change.valid_for(crate::TablePageBreak::Row),
                Command::SetTableCellBreak(change) => self.commands.len() == 1 && self.variables.is_empty()
                    && change.valid_for(crate::TablePageBreak::Cell),
                Command::SetTableNoBreak(change) => self.commands.len() == 1 && self.variables.is_empty()
                    && change.valid_for(crate::TablePageBreak::None),
                Command::EnableTableHeadingRepeat(change) => self.variables.is_empty() && change.valid_heading_repeat(true),
                Command::DisableTableHeadingRepeat(change) => self.variables.is_empty() && change.valid_heading_repeat(false),
                Command::ResizeInlinePng(change) => self.variables.is_empty() && change.valid(),
                Command::MakePngInline(_) => self.commands.len() == 1 && self.variables.is_empty(),
                Command::ResizeRectangleAxis(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::ResizeRectangleSize(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::InsertSimpleTableRow(_) | Command::InsertSimpleTableColumn(_) | Command::InsertLeftTableColumn(_) | Command::DeleteEmptyTableColumn(_) | Command::DeleteEmptyTableRow(_) => self.commands.len() == 1 && self.variables.is_empty(),
                Command::SetParagraphStyle(change) => self.variables.is_empty() && change.valid(),
                Command::AlignParagraph { source, target } => supported_extra_alignment(*target) && !source.before_text.is_empty() && source.before_alignment != *target,
                Command::CenterParagraph(recipe) => !recipe.before_text.is_empty() && recipe.before_alignment != crate::ParagraphAlignment::Center,
                Command::InsertBlankTable(recipe) => recipe.valid_size(),
                Command::ReplaceCellParagraph(change) => change.before != change.after,
                Command::SetCellBold(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::CenterTableCell(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::AlignTableCell(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::SetCellVerticalAlignment(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::SetSectionPageBorder(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::SetSectionParityBackground(change) => self.commands.len() == 1 && self.variables.is_empty() && change.valid(),
                Command::CreateMasterLine(creation) => self.commands.len() == 1 && self.variables.is_empty() && creation.valid(),
                Command::SetCellFill(_) | Command::SetCellPadding(_) | Command::SetCellSize(_)
                | Command::SetTableMargins(_) | Command::ReplaceObjectText(_) =>
                    self.commands.len() == 1 && self.variables.is_empty() && table_object_recipes::valid_command(command),
                Command::SetPageNumberPosition(_) | Command::SetPageHide(_) | Command::SetSectionGradient(_)
                | Command::SetSectionPngBackground(_) | Command::InsertSectionBreak(_) | Command::MergeSections(_) =>
                    self.commands.len() == 1 && self.variables.is_empty() && section_structure_recipes::valid_command(command),
                Command::EditTableSpan(_) | Command::ReplaceNestedCellText(_) | Command::ReplaceEquationScript(_)
                | Command::EditNestedTableSpan(_) | Command::SetRectangleFill(_)
                | Command::ResizeInlinePicture(_) =>
                    self.commands.len() == 1 && self.variables.is_empty() && nested_object_recipes::valid_command(command),
            })
    }

    pub fn replay(
        &self,
        source: &[u8],
        format: DocumentFormat,
        values: &BTreeMap<String, String>,
    ) -> Result<Vec<u8>, ReplayError> {
        let (editor, version) = self.stage(source, values)?;
        editor.encode_document(version, format)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))
    }

    /// Replays in a private editor so a failing command cannot leave partial edits.
    pub(crate) fn stage(
        &self,
        source: &[u8],
        values: &BTreeMap<String, String>,
    ) -> Result<(Jueony, DocumentVersion), ReplayError> {
        for (name, kind) in &self.variables {
            let valid = values.get(name).is_some_and(|value| match kind {
                VariableType::Text => !value.chars().any(char::is_control),
                VariableType::Integer => value.parse::<i64>().is_ok(),
                VariableType::Boolean => matches!(value.as_str(), "true" | "false"),
            });
            if !valid {
                return Err(ReplayError::InvalidVariable(name.clone()));
            }
        }
        for name in values.keys() {
            if !self.variables.contains_key(name) {
                return Err(ReplayError::InvalidVariable(name.clone()));
            }
        }

        let mut editor = crate::open();
        let mut version = editor.open_document(source)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        for command in &self.commands {
            version = match command {
                Command::Replace { section, paragraph, start, end, paragraph_before, replacement } => {
                    let range = TextRange {
                        paragraph: Paragraph { section: *section, index: *paragraph },
                        bytes: *start..*end,
                    };
                    let current = editor.paragraph(version, range.paragraph)
                        .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
                    if current != paragraph_before.as_str() {
                        return Err(ReplayError::ChangedText);
                    }
                    editor.replace_text(ReplaceText { version, range, replacement })
                        .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?
                }
                Command::ReplaceAll { needle, replacement } => {
                    let recipe = BodyReplacementRecipe::new(needle, replacement)
                        .map_err(ReplayError::Recipe)?;
                    let proposal = recipe.preview(&editor, version, values)
                        .map_err(ReplayError::Recipe)?;
                    if proposal.review().matches == 0 {
                        return Err(ReplayError::MissingMatch);
                    }
                    proposal.approve().apply(&mut editor, version)
                        .map_err(ReplayError::Recipe)?.version
                }
                Command::SetSectionPageSetup(change) => change.apply(&mut editor, version)?,
                Command::SetSectionLineNumbers(_) => return Err(ReplayError::ChangedSectionLineNumbers),
                Command::SetSectionColumns(_) => return Err(ReplayError::ChangedSectionColumns),
                Command::ReplaceMasterLine(_) | Command::DeleteMasterLine(_) => return Err(ReplayError::ChangedMasterLine),
                Command::NestedTopCaptionEnd(_) | Command::NestedTopHangulCaptionEnd(_) | Command::NestedBottomCaptionEnd(_) => return Err(ReplayError::ChangedNestedCaption),
                Command::SetSectionTabs(change) if self.commands.len() == 1 && self.variables.is_empty() =>
                    change.apply_to_copy(&mut editor, version)?,
                Command::SetSectionTabs(_) => return Err(ReplayError::ChangedSectionTabs),
                Command::SetSectionBackground(change) => change.apply(&mut editor, version)?,
                Command::SetMasterPosition(change) => change.apply(&mut editor, version)?,
                Command::SetTableRowBreak(change) => change.apply(&mut editor, version, crate::TablePageBreak::Row)?,
                Command::SetTableCellBreak(change) => change.apply(&mut editor, version, crate::TablePageBreak::Cell)?,
                Command::SetTableNoBreak(change) => change.apply(&mut editor, version, crate::TablePageBreak::None)?,
                Command::EnableTableHeadingRepeat(change) => change.apply_heading_repeat(&mut editor, version, true)?,
                Command::DisableTableHeadingRepeat(change) => change.apply_heading_repeat(&mut editor, version, false)?,
                Command::ResizeInlinePng(change) => change.apply(&mut editor, version)?,
                Command::MakePngInline(_) => return Err(ReplayError::ChangedInlinePng),
                Command::ResizeRectangleAxis(_) | Command::ResizeRectangleSize(_) => return Err(ReplayError::ChangedRectangle),
                Command::InsertSimpleTableRow(_) | Command::InsertSimpleTableColumn(_) | Command::InsertLeftTableColumn(_) | Command::DeleteEmptyTableColumn(_) | Command::DeleteEmptyTableRow(_) => return Err(ReplayError::ChangedTableTarget),
                Command::SetParagraphStyle(change) => change.apply(&mut editor, version)?,
                Command::CenterParagraph(recipe) => recipe.apply(&mut editor, version, crate::ParagraphAlignment::Center)?,
                Command::AlignParagraph { source, target } if supported_extra_alignment(*target) => source.apply(&mut editor, version, *target)?,
                Command::AlignParagraph { .. } => return Err(ReplayError::ChangedAlignmentTarget),
                Command::InsertBlankTable(recipe) => recipe.apply(&mut editor, version)?,
                Command::ReplaceCellParagraph(change) => change.apply(&mut editor, version)?,
                Command::SetCellBold(_) => return Err(ReplayError::ChangedCellBold),
                Command::CenterTableCell(_) | Command::AlignTableCell(_) => return Err(ReplayError::ChangedCellCenter),
                Command::SetCellVerticalAlignment(_) => return Err(ReplayError::ChangedCellVerticalAlignment),
                Command::SetSectionPageBorder(change) => change.apply_to_copy(&mut editor, version)?,
                Command::SetSectionParityBackground(change) => change.apply_to_copy(&mut editor, version)?,
                Command::CreateMasterLine(creation) => creation.apply_to_copy(&mut editor, version)?,
                Command::SetCellFill(_) | Command::SetCellPadding(_) | Command::SetCellSize(_)
                | Command::SetTableMargins(_) | Command::ReplaceObjectText(_) =>
                    table_object_recipes::apply_command_to_copy(command, &mut editor, version)?,
                Command::SetPageNumberPosition(_) | Command::SetPageHide(_) | Command::SetSectionGradient(_)
                | Command::SetSectionPngBackground(_) | Command::InsertSectionBreak(_) | Command::MergeSections(_) =>
                    section_structure_recipes::apply_command_to_copy(command, &mut editor, version)?,
                Command::EditTableSpan(_) | Command::ReplaceNestedCellText(_) | Command::ReplaceEquationScript(_)
                | Command::EditNestedTableSpan(_) | Command::SetRectangleFill(_)
                | Command::ResizeInlinePicture(_) =>
                    nested_object_recipes::apply_command_to_copy(command, &mut editor, version)?,
            };
        }
        Ok((editor, version))
    }
}

fn check_approval(owner: &Arc<()>, version: DocumentVersion, editor: &Jueony, current: DocumentVersion) -> Result<(), ReplayError> {
    if !Arc::ptr_eq(owner, &editor.host_identity()) || version.document != current.document {
        return Err(ReplayError::Recipe(MacroRecipeError::StaleDocument));
    }
    if version != current {
        return Err(ReplayError::Recipe(MacroRecipeError::StaleRevision));
    }
    Ok(())
}

#[cfg(test)]
mod section_tests {
    use super::*;
    use crate::business_form::BusinessForm;
    use crate::{DocumentError, PageLength, open};

    #[test]
    fn nr23_section_setup_approval_and_form_replay_in_both_formats() {
        let empty = BTreeMap::new();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join(format!("source.{ext}"));
            let output = dir.path().join(format!("output.{ext}"));
            let mut original = open();
            let version = original.create_document().unwrap();
            original.save_new_file(version, source.clone()).unwrap();
            let bytes = std::fs::read(&source).unwrap();

            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let before = editor.section_page_setup(version, 0).unwrap();
            let mut after = before;
            after.margins.left = PageLength(before.margins.left.0 + 700);
            let preview = || SectionPageSetupProposal::preview(&editor, version, 0, after).unwrap();
            assert_eq!(preview().review(), SectionPageSetupChange { section: 0, before, after });
            drop(preview());
            let approved = preview().approve();
            let concurrent = preview().approve();
            let forged_current = preview().approve();
            let foreign = preview().approve();
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

            let mut other = open();
            let other_version = other.open_document(&bytes).unwrap();
            assert_ne!(other_version.document, version.document);
            assert_eq!(other_version.revision, version.revision);
            let mut recording = DocumentMacro::default();
            assert_eq!(recording.record_section_page_setup(&mut other, other_version, foreign),
                Err(ReplayError::Recipe(MacroRecipeError::StaleDocument)));
            assert_eq!(other.section_page_setup(other_version, 0).unwrap(), before);
            assert_eq!(other.undo(other_version), Err(DocumentError::HistoryUnavailable));

            let edited = recording.record_section_page_setup(&mut editor, version, approved).unwrap();
            assert_eq!(edited.revision, version.revision + 1);
            for (current, stale) in [(edited, concurrent), (version, forged_current)] {
                assert_eq!(recording.record_section_page_setup(&mut editor, current, stale),
                    Err(ReplayError::Recipe(MacroRecipeError::StaleRevision)));
            }
            assert_eq!(editor.section_page_setup(edited, 0).unwrap(), after);
            assert_eq!(recording.commands.len(), 1);
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.section_page_setup(undone, 0).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.section_page_setup(redone, 0).unwrap(), after);

            let invalid = SectionPageSetup { paper_width: PageLength(1), ..after };
            let rejected = SectionPageSetupProposal::preview(&editor, redone, 0, invalid).unwrap().approve();
            assert_eq!(recording.record_section_page_setup(&mut editor, redone, rejected),
                Err(ReplayError::Recipe(MacroRecipeError::Document(DocumentError::InvalidPageGeometry))));
            assert_eq!(recording.commands.len(), 1);

            let (mut staged, staged_version) = recording.stage(&bytes, &empty).unwrap();
            assert_eq!(staged.section_page_setup(staged_version, 0).unwrap(), after);
            let undone = staged.undo(staged_version).unwrap();
            assert_eq!(staged.section_page_setup(undone, 0).unwrap(), before);
            assert_eq!(staged.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = staged.redo(undone).unwrap();
            assert_eq!(staged.section_page_setup(redone, 0).unwrap(), after);

            let incompatible = staged.encode_document(redone, format).unwrap();
            assert_eq!(recording.replay(&incompatible, format, &empty), Err(ReplayError::ChangedSectionPageSetup));
            let form = BusinessForm::new(bytes.clone(), recording);
            let review = form.preview(&empty).unwrap();
            let reviewed = other.open_document(&review.document_bytes(format).unwrap()).unwrap();
            assert_eq!(other.section_page_setup(reviewed, 0).unwrap(), after);
            review.approve().save_new_file(output.clone()).unwrap();
            let saved = other.open_file(output).unwrap();
            assert_eq!(other.section_page_setup(saved, 0).unwrap(), after);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    }
}

#[cfg(windows)]
#[path = "manual_macro_model.rs"]
pub mod manual_model;
