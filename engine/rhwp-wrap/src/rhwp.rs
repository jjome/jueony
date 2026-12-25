mod outline_scheme;
mod memos;
mod annotations;
mod annotation_edits;
mod fields;
mod form_objects;
mod hyperlinks;
mod object_links;
pub(crate) mod svg_raster;
mod picture_tools;
pub use picture_tools::{read_linked_pictures_on_open, DocumentPicture, DocumentVideo, NewPicture, NewVideo, PictureAssetChange, PictureSource, VectorPiece};
pub(crate) mod link_places;
mod document_link;
mod tracking;
mod kept_versions;
pub use tracking::{DocumentDifference, KeptVersion, TrackedChange, TrackingChoice, TrackingSession, TrackingView};
mod compatible_document;
#[cfg(test)]
mod text_wrap;
mod new_number;
mod page_number_field;
pub use page_number_field::PageNumberText;
pub(crate) mod control_codes;
mod character_conversion;
pub use character_conversion::convert_characters;
mod character_replacement;
mod story_flow;
mod story_edit;
mod story_change;
mod story_block;
pub use story_edit::{StoryAddress, StoryCharacterFormat, StoryControl, StoryEdit, StoryEditOutcome, StoryField, StoryFormat, StoryKind, StoryLine, StoryLineTabs, StoryParagraphFormat, StoryParagraphInfo, STORY_CONTROL_LABELS};
mod bookmarks;
mod body_objects;
mod cell_geometry;
mod cell_paragraphs;
mod cell_page_numbers;
mod cell_fields;
mod cell_view;
mod body_paste;
mod cell_find;
mod cell_search_geometry;
pub use cell_search_geometry::ReadBodySectionSpan;
mod nested_cell;
mod body_fonts;
mod body_metrics;
mod body_effects;
mod character_style;
mod character_style_link;
mod columns;
mod header_footer;
pub use header_footer::{DirectStoryForm, DirectStoryFormParagraph, DirectStoryFormTarget};
pub(crate) mod header_footer_view;
pub(crate) mod story_evidence;
mod master_page;
mod story_screens;
mod text_box_screen;
mod caption_screen;
mod note_screens;
mod page_number_beside;
mod page_background;
mod page_background_png;
pub(super) mod page_border_policy;
pub(super) mod section_settings;
mod section_selection;
mod text_direction;
mod numbering_preview;
mod page_break;
mod column_break;
mod multi_column_break;
#[cfg(test)]
mod column_zones;
#[cfg(test)]
mod parallel_columns;
#[cfg(test)]
mod parallel_objects;
mod plain_character_shape;
mod text_format;
pub use text_format::{CharacterChange, CharacterLook, FormatTarget, ParagraphChange, ParagraphHead, ParagraphLook};
mod style_set;
pub use style_set::StyleSetEntry;
mod list_definition;
pub use list_definition::{NewList, NumberingSpec, NUMBER_FORMAT_COUNT};
pub use outline_scheme::OutlineScheme;
mod story_object;
pub use story_object::StoryObject;
mod notes;
mod cell_endnote_view;
pub(super) mod line_numbers;
pub(super) mod presentation;

mod page_setup;
mod section_tabs;
mod section_content;
mod section_merge;
mod section_remove;
pub(super) mod page_hide;
pub(super) mod page_remove;
pub(super) mod page_paper_paste;
mod paragraph_alignment;
mod style_order_all;
mod memory_style_import;
mod outline_binding;
mod pictures;
mod section_break;
mod objects;
mod cell_text_box;
mod nested_group_edit;
mod group_shape_hit;
mod deep_group;
mod deep_group_edit;
mod rectangle_fill;
pub(super) mod page_number_position;
pub(super) mod rectangle_fragment;
mod preservation;
mod sources;
mod body_format_copy;
mod cell_format_copy;
mod ole_frame;
pub use ole_frame::OleFrame;
mod object_look;
pub use object_look::{
    ObjectEquation, ObjectFill, ObjectGradient, ObjectKind, ObjectLine, ObjectLook, ObjectPicture, ObjectShadow, ObjectTextBox,
    PictureGlowLook, PictureReflectionLook, PictureShadowLook,
};
mod object_turns;
mod object_arrange;
mod box_links;
pub use object_arrange::ObjectAlignment;
mod table_caption_create;
mod table_placement_edit;
mod table_flip;
mod table_ops;
mod table_shape;
mod document_insert;
pub(super) mod clip_piece;
mod cell_properties;
pub use cell_properties::{CellDiagonal, CellFill, CellLook, CellSettings, CellsAt, CellsEdit, CellsState, GalleryPart, TableGallery, TableMargins};
mod object_caption;
pub use object_caption::{CaptionEdit, CaptionPlace};
pub use document_insert::DocumentInsertOptions;
mod document_copies;
pub use document_copies::{CopyPart, document_copy};
mod compound_file;
pub use compound_file::compound_streams;
mod drawn_copy;
pub use drawn_copy::objects_as_pictures;
mod document_translation;
pub use document_translation::{translated_document, translation_texts};
mod table_border;
pub use table_border::TableBorder;
pub use cell_fill::TableGradient;
pub use page_border_fill::{PageBorderEntry, PageBorderLine, PageBorderSetting, PageFill, PageFillPicture};
pub use table_flip::TableFlip;
pub use table_ops::{CellStart, TableGrid, TableGridCell, TableOp, TableOpOutcome, TableResize};
pub use table_placement_edit::{TablePlacementState, TablePosition};
mod body_form_table;
pub use body_form_table::{FlatTableForm, FormSourceParagraph};
mod table_calculation;
mod table_dates;
mod table_fill;
mod table_formula_fill;
mod table_thousands;
mod table_integers;
mod table_nested;
mod table_cell_size;
mod table_outer_margin;
mod table_cell_padding;
mod cell_bold;
mod cell_fill;
mod table_picture_fill;
mod page_border_fill;
mod mail_merge;
pub mod document_security;
mod table_formula_at;
pub(crate) mod cell_formula;
mod table_in_cell;
#[cfg(test)]
mod new_table_cell_shapes_tests;
#[cfg(test)]
mod text_to_table_tests;
#[cfg(test)]
mod layout_parity_tests;
mod ole_object;
mod page_objects;
mod inner_address;
mod equation_edit;
mod drawn_content;
mod legacy_chart;
mod ink_metafile;
mod ole_edit;
pub use ole_object::BodyOleObject;
mod document_details;
pub use document_details::{DocumentFont, DocumentPictureFile};
mod document_summary;
pub use document_summary::DocumentSummary;
pub use mail_merge::{MailMergeField, ADDRESS_BOOK_FIELDS as MAIL_MERGE_ADDRESS_FIELDS, address_book_command as mail_merge_address_command};
mod field_input;
mod xml_form;
pub use xml_form::{XmlFieldSpec, XmlFormEdit, XmlFormField, XmlFormPart, XmlFormPlace, XmlFormStep, XmlFormStreams};
mod reading_content;
pub use reading_content::{ReadingBlock, ReadingCell, ReadingContent, ReadingInline, ReadingNote, ReadingParagraph, ReadingStyle};
pub use field_input::{FieldInput, LocalMoment, date_code_text};
mod contents_marks;
pub use contents_marks::ContentsMarks;
mod cell_vertical_alignment;
mod cell_alignment;
mod table_pagination;
mod table_rows;
mod table_spans;
mod table_columns;
mod table_creation;
mod table_to_text;
mod text_to_table;
mod cell_subdivision;
pub(crate) mod table_projection;
mod body_line_range;
mod ruby;
mod run_effects;
mod modify_target;
mod modify_data;
mod hidden_comment;
mod story_hidden_comment;
mod cell_notes;
mod char_overlap;
mod char_overlap_story;

/// A paragraph whose only controls are 글자 겹치기 and 숨은 설명: the caret and typing work
/// around them.
pub(crate) fn paragraph_holds_only_overlaps(paragraph: &Paragraph) -> bool {
    char_overlap_story::marks_only(paragraph)
}
/// A cell paragraph whose controls are 각주/미주 marks, with or without 글자 겹치기 and 숨은 설명.
pub(crate) fn paragraph_holds_notes(paragraph: &Paragraph) -> bool {
    cell_notes::notes_and_marks(paragraph)
}
pub(crate) mod cross_reference;
mod note_shape;
pub(super) mod object_geometry;
mod object_group;
mod object_group_inner;
mod shape_outlines;

use ::rhwp::model::{
    control::Control,
    paragraph::{ColumnBreakType, Paragraph},
    style::{CharShape, UnderlineType},
    table::{Cell, Table},
};
use ::rhwp::paint::layer_tree::{GroupKind, LayerNode, LayerNodeKind};
use ::rhwp::parser::{detect_format, parse_document_with_metadata, FileFormat, ParseError};
use ::rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType, TableNode};
use ::rhwp::DocumentCore;
use std::cmp::Reverse;
use std::ops::Range;
use std::sync::{Arc, Weak};

use crate::{
    AppliedCellEdit, AppliedEdit, BodyCharacterFormat, BodyHitTestError, BodyParagraph, BodyUnderline, CaretRect,
    CaretRectError, CellParagraph, CellTextPosition, CellTextRange, CharacterFormat,
    CharacterFormatQueryError, CheckpointError,
    CreateDocumentError, DocumentEdit, DocumentFormat, EditDocumentError, EditableBodyParagraph,
    EncodeDocumentError,
    FontSlant, FontWeight, LayoutDocumentError, NewDocument,
    OpenDocumentError, Page, PageLayout,
    PageRange, PageTextRun, PdfExportError, ReadDocumentError, Rect, TableAddress,
    TableCellRegion, TextPosition, TextRange,
};

pub(super) struct EngineDocument {
    core: DocumentCore,
    checkpoints: Vec<CheckpointEntry>,
    opened_format: Option<DocumentFormat>,
    page_hide_identity: Arc<()>,
    bound_hwpx_body_ids: Option<Vec<u32>>,
    bound_hwpx_column_ids: Option<Arc<table_columns::HwpxColumnIds>>,
    /// The folder 상호 참조 paths starting with `.` are read from (`Document::set_reference_folder`).
    reference_folder: std::sync::Mutex<Option<std::path::PathBuf>>,
    /// 변경 내용 추적: the whole document while the view hides a part of it.
    track: tracking::TrackState,
    /// Where the last typing in a 누름틀 ended, when that is the field's end: more goes in there.
    field_typing: Option<TextPosition>,
}

pub(super) struct EngineCheckpoint(Arc<()>);

struct CheckpointEntry {
    snapshot: u32,
    token: Weak<()>,
    bound_hwpx_column_ids: Option<Arc<table_columns::HwpxColumnIds>>,
    tracked: Option<Arc<::rhwp::model::document::Document>>,
}

impl EngineDocument {
    pub(super) fn create(settings: NewDocument) -> Result<Self, CreateDocumentError> {
        crate::chart_draw::install();
        let mut core = DocumentCore::new_empty();
        match settings {
            NewDocument::A4Portrait => core
                .create_blank_document_native()
                .map_err(|_| CreateDocumentError)?,
        };
        Ok(Self { core, checkpoints: Vec::new(), page_hide_identity: Arc::new(()), opened_format: None, bound_hwpx_body_ids: None, bound_hwpx_column_ids: None, reference_folder: Default::default(), track: Default::default(), field_typing: None })
    }

    pub(super) fn open(bytes: &[u8]) -> Result<Self, OpenDocumentError> {
        crate::chart_draw::install();
        let format = match detect_format(bytes) {
            FileFormat::Hwp => DocumentFormat::Hwp,
            FileFormat::Hwpx => DocumentFormat::Hwpx,
            FileFormat::Empty => return Err(OpenDocumentError::InvalidDocument),
            FileFormat::DrmProtected => return Err(OpenDocumentError::ProtectedDocument),
            _ => return Err(OpenDocumentError::UnsupportedFormat),
        };
        let mut core = DocumentCore::from_bytes(bytes).map_err(|_| classify_open_failure(bytes))?;
        let header = &core.document().header;
        if header.distribution || header.encrypted {
            return Err(OpenDocumentError::ProtectedDocument);
        }
        ole_edit::normalize_ole_aspects(&mut core);
        if !core.document().history_versions().is_empty() {
            core.document_mut().mirror_history();
        }
        picture_tools::read_links_on_open(&mut core);
        core.fold_hwpx_charts();
        // 금칙 문자 사용자 설정 reaches the lines the file stored, as in Hangul.
        core.reflow_custom_line_break_violations();
        Ok(Self { core, checkpoints: Vec::new(), page_hide_identity: Arc::new(()), opened_format: Some(format), bound_hwpx_body_ids: None, bound_hwpx_column_ids: None, reference_folder: Default::default(), track: Default::default(), field_typing: None })
    }

    pub(super) fn breaks_line_break_rule(&self) -> bool {
        self.core.has_custom_line_break_violations()
    }

    pub(super) fn apply_line_break_rule(&mut self) -> usize {
        self.core.reflow_custom_line_break_violations()
    }

    pub(super) fn paragraph_text(&self, paragraph: BodyParagraph) -> Result<&str, ReadDocumentError> {
        body_paragraph(&self.core, paragraph)
            .map(|paragraph| paragraph.text.as_str())
            .ok_or(ReadDocumentError::ParagraphNotFound)
    }

    pub(super) fn editable_body_paragraphs(&self) -> impl Iterator<Item = EditableBodyParagraph<'_>> + '_ {
        (0..self.core.document().sections.len()).flat_map(|section| self.editable_body_paragraphs_in_section(section))
    }

    /// The body paragraphs 찾기 looks in: also those that hold objects beside their text.
    pub(super) fn searchable_body_paragraphs(&self) -> impl Iterator<Item = EditableBodyParagraph<'_>> + '_ {
        self.core.document().sections.iter().enumerate().flat_map(move |(section, body)| {
            body.paragraphs.iter().enumerate().filter_map(move |(paragraph, source)| {
                let at = BodyParagraph { section, paragraph };
                (supports_plain_body_edit(source) || body_objects::with_objects(&self.core, at).is_ok())
                    .then_some(EditableBodyParagraph { paragraph: at, text: source.text.as_str() })
            })
        })
    }

    pub(super) fn single_section_body_edge(&self, end: bool) -> Option<TextPosition> {
        if self.core.document().sections.len() != 1 {
            return None;
        }
        self.body_document_edge(end)
    }

    pub(super) fn body_document_edge(&self, end: bool) -> Option<TextPosition> {
        let sections = &self.core.document().sections;
        let section_index = if end { sections.len().checked_sub(1)? } else { 0 };
        let section = sections.get(section_index)?;
        let index = if end { section.paragraphs.len().checked_sub(1)? } else { 0 };
        let paragraph = section.paragraphs.get(index)?;
        let at = BodyParagraph { section: section_index, paragraph: index };
        (supports_plain_body_edit(paragraph) || body_objects::with_objects(&self.core, at).is_ok()).then_some(TextPosition {
            paragraph: at,
            byte: if end { paragraph.text.len() } else { 0 },
        })
    }

    pub(super) fn editable_body_paragraphs_in_section(&self, section: usize) -> impl Iterator<Item = EditableBodyParagraph<'_>> + '_ {
        self.core.document().sections.get(section).into_iter().flat_map(move |body| {
            body.paragraphs.iter().enumerate().filter_map(move |(paragraph, source)| {
                supports_plain_body_edit(source).then_some(EditableBodyParagraph {
                    paragraph: BodyParagraph { section, paragraph },
                    text: source.text.as_str(),
                })
            })
        })
    }

    pub(super) fn tables_in_paragraph(
        &self,
        anchor: BodyParagraph,
    ) -> Result<Vec<TableAddress>, ReadDocumentError> {
        let paragraph = body_paragraph(&self.core, anchor)
            .ok_or(ReadDocumentError::ParagraphNotFound)?;
        Ok(paragraph.controls.iter().enumerate().filter_map(|(control, object)| {
            matches!(object, Control::Table(_)).then_some(TableAddress { anchor, control })
        }).collect())
    }

    pub(super) fn cell_paragraph_text(
        &self,
        paragraph: CellParagraph,
    ) -> Result<&str, ReadDocumentError> {
        let cell = resolve_typing_cell_paragraph(&self.core, paragraph)
            .map_err(|_| ReadDocumentError::ParagraphNotFound)?;
        Ok(cell.paragraph.text.as_str())
    }

    pub(super) fn view_cell(
        &self, root: TableAddress, owners: &[crate::NestedTableOwner], row: u16, column: u16,
    ) -> Option<&Cell> {
        cell_origin(self.view_table(root, owners)?, row, column)
    }

    fn view_table(&self, root: TableAddress, owners: &[crate::NestedTableOwner]) -> Option<&Table> {
        let mut table = body_table(&self.core, root)?;
        for owner in owners {
            let paragraph = cell_origin(table, owner.row, owner.column)?.paragraphs.get(owner.paragraph)?;
            let Control::Table(nested) = paragraph.controls.get(owner.control)? else { return None };
            table = nested;
        }
        Some(table)
    }

    pub(super) fn replace_cell_text(
        &mut self,
        range: CellTextRange,
        replacement: &str,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        if let Some(edit) = self.type_at_cell_prompt(&range, replacement)? {
            return Ok(edit);
        }
        self.atomic_edit(|core| Self::replace_cell_text_in(core, range, replacement))
    }

    fn replace_cell_text_in(
        core: &mut DocumentCore, range: CellTextRange, replacement: &str,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        Self::replace_cell_text_beside(core, range, replacement, true)
    }

    /// Replaces cell text; with `after_rubies`, text typed where a 덧말 sits goes after it, as in
    /// the body (Hangul leaves the caret after the 덧말 it puts in, 12-15), and otherwise before.
    pub(super) fn replace_cell_text_beside(
        core: &mut DocumentCore, range: CellTextRange, replacement: &str, after_rubies: bool,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        Self::replace_cell_text_keeping(core, range, replacement, after_rubies, false)
    }

    /// Erases `range` of a cell paragraph keeping a 각주/미주 mark at its start: for the character
    /// after a mark erased (BackSpace or Delete there) and a block chosen from a mark's back side.
    /// Hangul 2024 (12-18, a nested cell's `가[각주]나`) kept the note when a block from the mark's
    /// back side over 나 was deleted, and took it with a block from its front side.
    pub(super) fn erase_cell_text_after_marks(&mut self, range: CellTextRange) -> Result<AppliedCellEdit, EditDocumentError> {
        self.atomic_edit(|core| Self::replace_cell_text_keeping(core, range, "", true, true))
    }

    /// [`Self::erase_cell_text_after_marks`] with `replacement` typed where the block was, after
    /// the mark kept at its start, as one edit: a block chosen from a mark's back side typed over
    /// (Hangul 2024, 12-18: the note stays and the text goes after it, as in a nested cell).
    pub(super) fn replace_cell_text_after_marks(&mut self, range: CellTextRange, replacement: &str) -> Result<AppliedCellEdit, EditDocumentError> {
        self.atomic_edit(|core| {
            let target = range.paragraph;
            let start = range.bytes.start;
            let (_, paragraph) = cell_notes::cell_paragraph(core, target)?;
            let scalar = paragraph.text.get(..start).ok_or(EditDocumentError::InvalidRange)?.chars().count();
            // Only a mark standing at the block's start is kept; without one the block is typed
            // over as any other.
            if !cell_notes::note_controls(paragraph).iter().any(|&(position, _)| position == scalar) {
                return Self::replace_cell_text_keeping(core, range, replacement, true, false);
            }
            let erased = Self::replace_cell_text_keeping(core, range.clone(), "", true, true)?;
            if replacement.is_empty() {
                return Ok(erased);
            }
            let (index, paragraph) = cell_notes::cell_paragraph(core, target)?;
            if replacement.chars().any(char::is_control) {
                return Err(EditDocumentError::InvalidRange);
            }
            let mut expected = paragraph.text.clone();
            expected.insert_str(start, replacement);
            let TableAddress { anchor, control } = target.table;
            core.insert_text_after_control_in_cell_native(anchor.section, anchor.paragraph, control, index, target.paragraph, scalar, replacement)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (_, paragraph) = cell_notes::cell_paragraph(core, target)?;
            if paragraph.text != expected {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(AppliedCellEdit { changed: true, caret: CellTextPosition { paragraph: target, byte: start + replacement.len() } })
        })
    }

    fn replace_cell_text_keeping(
        core: &mut DocumentCore, range: CellTextRange, replacement: &str, after_rubies: bool, keep_first_marks: bool,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        let target = range.paragraph;
        let resolved = resolve_typing_cell_paragraph(core, target)?;
        if resolved.cell.cell_protect() || resolved.cell.field_name.is_some() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if cell_fields::is_field_paragraph(resolved.paragraph) {
            return cell_fields::replace_field_cell_text(core, range, replacement);
        }
        if cell_page_numbers::holds(resolved.paragraph) {
            let (before, selected) = replacement_source(&resolved.paragraph.text, &range.bytes, replacement)?;
            let first = before.chars().count();
            let last = first + selected.chars().count();
            let changed = selected != replacement;
            let byte = range.bytes.start + replacement.len();
            if changed {
                let place = cell_page_numbers::cell_place(core, target)?;
                cell_page_numbers::replace(core, &place, (first, last), replacement)?;
            }
            return Ok(AppliedCellEdit { changed, caret: CellTextPosition { paragraph: target, byte } });
        }
        if has_unmapped_annotations(resolved.paragraph) && !is_text_with_formula(resolved.paragraph) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let original = resolved.paragraph.text.as_str();
        let (before, selected) = replacement_source(original, &range.bytes, replacement)?;
        let (first, last) = (before.chars().count(), before.chars().count() + selected.chars().count());
        // A block holding 각주/미주 marks takes them away with its text, without asking (Hangul
        // 2024, 12-18: Delete, BackSpace or typing over such a block in a cell).
        let held_notes = cell_notes::marks_in_block(resolved.paragraph, first + usize::from(keep_first_marks), last);
        if !held_notes.is_empty() {
            let cell_index = resolved.index;
            let TableAddress { anchor, control } = target.table;
            for index in held_notes.into_iter().rev() {
                core.delete_note_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, target.paragraph, index)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            return Self::replace_cell_text_keeping(core, range, replacement, after_rubies, keep_first_marks);
        }
        // An edit over a 덧말 itself is refused, as in the body; next to it, it is not.
        if resolved.paragraph.control_text_positions().iter().any(|&slot| first < slot && slot < last) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let caret = CellTextPosition {
            paragraph: target,
            byte: range.bytes.start + replacement.len(),
        };
        let changed = selected != replacement;
        if changed {
            let start = before.chars().count();
            let count = selected.chars().count();
            let cell_index = resolved.index;
            let TableAddress { anchor, control } = target.table;
            let mut expected = original.to_owned();
            expected.replace_range(range.bytes, replacement);
            // 덧말 at the edit's ends are put where the body puts them (12-14/15): those at its start
            // before the typed text (after it with `after_rubies` off, typing on a 덧말's front
            // side), those at its end after it.
            let (leading, trailing) = if replacement.is_empty() {
                (Vec::new(), Vec::new())
            } else {
                let at_end = if count != 0 { ruby::rubies_at(resolved.paragraph, start + count) } else { Vec::new() };
                (ruby::rubies_at(resolved.paragraph, start), at_end)
            };
            let length = replacement.chars().count();
            let mut moved: Vec<(usize, usize)> = leading.iter().map(|&index| (index, if after_rubies { start } else { start + length }))
                .chain(trailing.iter().map(|&index| (index, start + length)))
                .collect();
            moved.sort_by_key(|(index, _)| *index);
            let rubies: Vec<_> = moved.iter().filter_map(|&(index, to)| match resolved.paragraph.controls.get(index) {
                Some(Control::Ruby(ruby)) => Some((ruby.clone(), to)),
                _ => None,
            }).collect();
            if rubies.len() != moved.len() {
                return Err(EditDocumentError::EditFailed);
            }
            // 글자 겹치기 at the start stay before the typed text: the caret there is after them.
            let held_overlaps = if replacement.is_empty() { 0 } else { char_overlap_story::overlaps_at(resolved.paragraph, start) };
            // So do 숨은 설명: Hangul's caret after one stands right after it.
            let held_comments = if replacement.is_empty() { 0 } else { story_hidden_comment::comments_at(resolved.paragraph, start) };

            if count != 0 {
                core.delete_text_in_cell_native(
                    anchor.section, anchor.paragraph, control, cell_index,
                    target.paragraph, start, count,
                ).map_err(|_| EditDocumentError::EditFailed)?;
            }
            if !replacement.is_empty() {
                core.insert_text_in_cell_native(
                    anchor.section, anchor.paragraph, control, cell_index,
                    target.paragraph, start, replacement,
                ).map_err(|_| EditDocumentError::EditFailed)?;
            }
            for &(index, _) in moved.iter().rev() {
                core.delete_ruby_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, target.paragraph, index)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            // Those going to the start first, so each group keeps its order.
            for (ruby, to) in rubies.iter().filter(|(_, to)| *to == start).chain(rubies.iter().filter(|(_, to)| *to != start)) {
                core.insert_ruby_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, target.paragraph, *to, ruby.clone())
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if held_overlaps > 0 {
                char_overlap_story::hold_cell_overlaps(
                    core, (anchor.section, anchor.paragraph, control, cell_index, target.paragraph), start, held_overlaps,
                    target,
                )?;
            }
            if held_comments > 0 {
                story_hidden_comment::hold_cell_comments(
                    core, (anchor.section, anchor.paragraph, control, cell_index, target.paragraph), start, held_comments, crate::StoryParagraph::Cell(target),
                )?;
            }
            if !moved.is_empty() {
                let paragraph = resolve_typing_cell_paragraph(core, target).map_err(|_| EditDocumentError::EditFailed)?.paragraph;
                let placed = |to: usize| ruby::rubies_at(paragraph, to).len();
                let wanted = |to: usize| rubies.iter().filter(|(_, at)| *at == to).count();
                if placed(start) < wanted(start) || placed(start + length) < wanted(start + length) {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            let after = resolve_typing_cell_paragraph(core, target)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if after.index != cell_index || after.paragraph.text != expected {
                return Err(EditDocumentError::EditFailed);
            }
        }
        Ok(AppliedCellEdit { changed, caret })
    }

    pub(super) fn apply(&mut self, edit: DocumentEdit<'_>) -> Result<AppliedEdit, EditDocumentError> {
        if let Some(done) = self.apply_beside_page_numbers(&edit).or_else(|| self.apply_beside_spans(&edit)) {
            return done;
        }
        match edit {
            DocumentEdit::ReplaceText { range, replacement } => {
                self.replace_text(range, replacement)
            }
            DocumentEdit::SplitParagraph { at } => match self.split_paragraph(at) {
                Err(EditDocumentError::UnsupportedContent) => self.split_beside_objects(at),
                done => done,
            },
            DocumentEdit::JoinParagraphs { first } => match self.join_paragraphs(first) {
                Err(EditDocumentError::UnsupportedContent) => self.join_beside_objects(first),
                done => done,
            },
            DocumentEdit::InsertTable { at, rows, columns } => self.insert_table(at, rows, columns),
            DocumentEdit::InsertInputField { at, guide } => self.insert_input_field(at, guide),
            DocumentEdit::InsertMemo { at, text, author } => self.insert_memo(at, text, author),
            DocumentEdit::InsertFormObject { at, kind } => self.insert_form_object(at, kind),
            DocumentEdit::InsertShape { at, kind, size, offset, text } => self.insert_shape(at, kind, size, offset, text),
            DocumentEdit::InsertHyperlink { range, uri } => self.insert_hyperlink(range, uri),
            DocumentEdit::InsertProofMark { range, kind, text } => self.insert_proof_mark(range, kind, text),
            DocumentEdit::MakeManuscript { columns, rows, cell, color } => self.make_manuscript(columns, rows, cell.0, color)
                .map(|_| AppliedEdit { changed: true, affected_from: BodyParagraph { section: 0, paragraph: 0 }, insertion_end: None }),
            DocumentEdit::InsertRuby { range, main, ruby, below, style } => self.insert_ruby(range, main, ruby, below, style),
            DocumentEdit::EditRuby { at, main, ruby, below, style } => self.edit_ruby(at, main, ruby, below, style),
            DocumentEdit::RemoveRuby { at } => self.remove_ruby(at),
            DocumentEdit::DeleteRuby { at } => self.delete_ruby(at),
            DocumentEdit::TypeBeforeRuby { at, text } => self.type_before_ruby(at, text),
            DocumentEdit::InsertNewNumber { at, kind, start } => self.insert_new_number(at, kind, start),
            DocumentEdit::RemoveControlCodes { range, kinds } => self.remove_control_codes(range, kinds),
            DocumentEdit::ConvertCharacters { start, end, conversion } => self.convert_characters(start, end, conversion),
            DocumentEdit::ConvertCellCharacters { span, conversion } => self.convert_cell_characters(span, conversion),
            DocumentEdit::ReplaceCharacters { replacements } => self.replace_characters(replacements),
            DocumentEdit::ReplaceStoryCharacters { replacements } => self.replace_story_characters(replacements),
            DocumentEdit::SetObjectLock { object, locked } => self.set_object_lock(object, locked),
            DocumentEdit::SetObjectLink { object, command } => self.set_object_link(object, command),
            DocumentEdit::ConvertTabularText { start, end } => self.convert_tabular_text(start, end, &crate::TableDelimiter::Tab, false),
            DocumentEdit::ConvertTableToText { table } => self.convert_table_to_text(table, &crate::TableDelimiter::Tab),
            DocumentEdit::ConvertDelimitedText { start, end, delimiter, keep_delimiter } =>
                self.convert_tabular_text(start, end, &delimiter, keep_delimiter),
            DocumentEdit::ConvertTableToDelimitedText { table, delimiter } => self.convert_table_to_text(table, &delimiter),
        }
    }

    pub(super) fn set_body_character_format(
        &mut self,
        range: TextRange,
        format: CharacterFormat,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let mut properties = Vec::new();
        if let Some(weight) = format.weight {
            properties.push(format!("\"bold\":{}", weight == FontWeight::Bold));
        }
        if let Some(slant) = format.slant {
            properties.push(format!("\"italic\":{}", slant == FontSlant::Italic));
        }
        let properties = (!properties.is_empty()).then(|| format!("{{{}}}", properties.join(",")));
        self.apply_body_format(range, properties.as_deref(), None, |shape| {
            let current = character_format_from_flags(shape.bold, shape.italic);
            Ok(format.weight.is_none_or(|weight| current.weight == weight)
                && format.slant.is_none_or(|slant| current.slant == slant))
        })
    }

    pub(super) fn set_body_strike(&mut self, range: TextRange, enabled: bool)
        -> Result<AppliedEdit, EditDocumentError>
    {
        let properties = if enabled { r#"{"strikethrough":true}"# } else { r#"{"strikethrough":false}"# };
        let mods = ::rhwp::model::style::CharShapeMods { strikethrough: Some(enabled), ..Default::default() };
        self.apply_body_format(range, Some(properties), Some(mods), |shape| {
            simple_strike(shape).map(|current| current == enabled).ok_or(EditDocumentError::UnsupportedContent)
        })
    }

    pub(super) fn body_strike_at(&self, at: TextPosition) -> Result<Option<bool>, CharacterFormatQueryError> {
        self.body_character_shape_at(at).map(simple_strike)
    }

    pub(super) fn set_body_text_color(&mut self, range: TextRange, rgb: [u8; 3])
        -> Result<AppliedEdit, EditDocumentError>
    {
        let [red, green, blue] = rgb;
        let expected = u32::from_le_bytes([red, green, blue, 0]);
        let properties = serde_json::json!({ "textColor": format!("#{red:02X}{green:02X}{blue:02X}") }).to_string();
        let mods = ::rhwp::model::style::CharShapeMods { text_color: Some(expected), ..Default::default() };
        self.apply_body_format(range, Some(&properties), Some(mods), |shape| {
            if shape.text_color >> 24 != 0 || simple_strike(shape).is_none() {
                return Err(EditDocumentError::UnsupportedContent);
            }
            Ok(shape.text_color == expected)
        })
    }

    pub(super) fn body_text_color_at(&self, at: TextPosition) -> Result<[u8; 4], CharacterFormatQueryError> {
        Ok(self.body_character_shape_at(at)?.text_color.to_le_bytes())
    }

    /// 형광펜: the shade behind the text. White means none, as in Hangul.
    pub(super) fn set_body_shade_color(&mut self, range: TextRange, rgb: [u8; 3])
        -> Result<AppliedEdit, EditDocumentError>
    {
        let [red, green, blue] = rgb;
        let expected = u32::from_le_bytes([red, green, blue, 0]);
        let properties = serde_json::json!({ "shadeColor": format!("#{red:02X}{green:02X}{blue:02X}") }).to_string();
        let mods = ::rhwp::model::style::CharShapeMods { shade_color: Some(expected), ..Default::default() };
        self.apply_body_format(range, Some(&properties), Some(mods), |shape| Ok(shape.shade_color & 0x00FF_FFFF == expected))
    }

    pub(super) fn body_shade_color_at(&self, at: TextPosition) -> Result<[u8; 4], CharacterFormatQueryError> {
        Ok(self.body_character_shape_at(at)?.shade_color.to_le_bytes())
    }

    pub(super) fn body_script_at(&self, at: TextPosition) -> Result<crate::BodyScript, CharacterFormatQueryError> {
        body_script(self.body_character_shape_at(at)?).ok_or(CharacterFormatQueryError::UnsupportedContent)
    }

    pub(super) fn set_body_script(&mut self, range: TextRange, script: crate::BodyScript)
        -> Result<AppliedEdit, EditDocumentError>
    {
        let superscript = script == crate::BodyScript::Superscript;
        let subscript = script == crate::BodyScript::Subscript;
        let properties = serde_json::json!({ "superscript": superscript, "subscript": subscript }).to_string();
        let mods = ::rhwp::model::style::CharShapeMods {
            superscript: Some(superscript), subscript: Some(subscript), ..Default::default()
        };
        self.apply_body_format(range, Some(&properties), Some(mods), |shape| {
            body_script(shape).map(|current| current == script).ok_or(EditDocumentError::UnsupportedContent)
        })
    }

    pub(super) fn set_body_font_size(
        &mut self, range: TextRange, size: i32,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if !(100..=20_000).contains(&size) {
            return Err(EditDocumentError::InvalidRange);
        }
        let properties = serde_json::json!({ "fontSize": size }).to_string();
        let mods = ::rhwp::model::style::CharShapeMods { base_size: Some(size), ..Default::default() };
        self.apply_body_format(range, Some(&properties), Some(mods), |shape| Ok(shape.base_size == size))
    }

    pub(super) fn body_font_size_at(&self, at: TextPosition) -> Result<i32, CharacterFormatQueryError> {
        Ok(self.body_character_shape_at(at)?.base_size)
    }

    pub(super) fn set_body_underline(
        &mut self,
        range: TextRange,
        enabled: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (expected, properties) = if enabled {
            (BodyUnderline::Single, r##"{"underlineType":"Bottom","underlineShape":0,"underlineColor":"#000000"}"##)
        } else {
            (BodyUnderline::Off, r#"{"underlineType":"None"}"#)
        };
        self.apply_body_format(range, Some(properties), None, |shape| match shape_underline(shape) {
            BodyUnderline::Other => Err(EditDocumentError::UnsupportedContent),
            current => Ok(current == expected),
        })
    }

    fn apply_body_format(
        &mut self,
        range: TextRange,
        properties: Option<&str>,
        exact_mods: Option<::rhwp::model::style::CharShapeMods>,
        matches: impl Fn(&CharShape) -> Result<bool, EditDocumentError>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let paragraph = formattable_paragraph(&self.core, target)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let mut result = AppliedEdit { changed: false, affected_from: target, insertion_end: None };
        let Some(properties) = properties.filter(|_| !selected.is_empty()) else {
            return Ok(result);
        };

        let start = before.chars().count();
        let end = start + selected.chars().count();
        if character_shapes_match(&self.core, paragraph, start..end, &matches)? {
            return Ok(result);
        }

        let expected_text = paragraph.text.clone();
        let expected_shapes = exact_mods.map(|mods| {
            let ids: Vec<_> = (0..paragraph.text.chars().count())
                .map(|index| paragraph.char_shape_id_at(index).unwrap_or(0)).collect();
            let mut selected_shapes = std::collections::HashMap::new();
            for &id in &ids[start..end] {
                let source = character_shape(&self.core, id).ok_or(EditDocumentError::UnsupportedContent)?;
                selected_shapes.entry(id).or_insert_with(|| mods.apply_to(source));
            }
            Ok::<_, EditDocumentError>((ids, selected_shapes))
        }).transpose()?;
        self.atomic_edit(|core| {
            core.apply_char_format_native(target.section, target.paragraph, start, end, properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::EditFailed)?;
            if paragraph.text != expected_text
                || !character_shapes_match(core, paragraph, start..end, &matches)
                    .map_err(|_| EditDocumentError::EditFailed)?
            {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some((ids, selected_shapes)) = &expected_shapes {
                for (index, &old) in ids.iter().enumerate() {
                    let current = paragraph.char_shape_id_at(index).unwrap_or(0);
                    let preserved = if (start..end).contains(&index) {
                        character_shape(core, current) == selected_shapes.get(&old)
                    } else {
                        current == old
                    };
                    if !preserved {
                        return Err(EditDocumentError::EditFailed);
                    }
                }
            }
            Ok(())
        })?;
        result.changed = true;
        Ok(result)
    }

    pub(super) fn body_range_has_single_character_shape(&self, range: TextRange) -> Result<bool, EditDocumentError> {
        let paragraph = body_paragraph(&self.core, range.paragraph).ok_or(EditDocumentError::InvalidRange)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        if selected.is_empty() { return Ok(true); }
        let start = before.chars().count();
        let id = paragraph.char_shape_id_at(start).unwrap_or(0);
        character_shape_ids_match(&self.core, paragraph, start..start + selected.chars().count(), |candidate, _| Ok(candidate == id))
    }

    pub(super) fn body_font_range_ids(&self, range: TextRange) -> Result<([u16; 7], [bool; 7]), EditDocumentError> {
        let paragraph = formattable_paragraph(&self.core, range.paragraph)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let start = before.chars().count();
        let count = selected.chars().count();
        if count == 0 { return Err(EditDocumentError::InvalidRange); }
        let mut first = None;
        let mut mixed = [false; 7];
        character_shape_ids_match(&self.core, paragraph, start..start + count, |_, shape| {
            let first: &[u16; 7] = first.get_or_insert(shape.font_ids);
            for (slot, (&original, found)) in first.iter().zip(shape.font_ids).enumerate() {
                mixed[slot] |= original != found;
            }
            Ok(true)
        })?;
        Ok((first.ok_or(EditDocumentError::UnsupportedContent)?, mixed))
    }

    pub(super) fn body_character_format_at(
        &self,
        position: TextPosition,
    ) -> Result<BodyCharacterFormat, CharacterFormatQueryError> {
        let shape = self.body_character_shape_at(position)?;
        Ok(character_format_from_flags(shape.bold, shape.italic))
    }

    pub(super) fn body_underline_at(
        &self,
        position: TextPosition,
    ) -> Result<BodyUnderline, CharacterFormatQueryError> {
        self.body_character_shape_at(position).map(shape_underline)
    }

    fn body_character_shape_at(&self, position: TextPosition) -> Result<&CharShape, CharacterFormatQueryError> {
        let unsupported = CharacterFormatQueryError::UnsupportedContent;
        let paragraph = formattable_paragraph(&self.core, position.paragraph)
            .map_err(|error| match error {
                EditDocumentError::ParagraphNotFound => CharacterFormatQueryError::ParagraphNotFound,
                _ => unsupported,
            })?;
        let (before, after) = paragraph.text.split_at_checked(position.byte)
            .ok_or(CharacterFormatQueryError::InvalidPosition)?;
        let scalar = before.chars().count().saturating_sub(usize::from(after.is_empty()));
        if (!paragraph.text.is_empty() && scalar >= paragraph.char_offsets.len())
            || !paragraph.char_shapes.is_sorted_by_key(|shape| shape.start_pos)
        {
            return Err(unsupported);
        }
        let shape_id = paragraph.char_shape_id_at(scalar).unwrap_or(0);
        character_shape(&self.core, shape_id).ok_or(unsupported)
    }

    fn replace_text(
        &mut self,
        range: TextRange,
        replacement: &str,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.replace_text_with_rollback(range, replacement, None)
    }

    pub(super) fn replace_body_text_recorded(
        &mut self, range: TextRange, replacement: &str,
    ) -> Result<(AppliedEdit, EngineCheckpoint), EditDocumentError> {
        let checkpoint = self.checkpoint().map_err(|_| EditDocumentError::EditFailed)?;
        // This checkpoint was captured immediately above, before any mutation.
        let snapshot = self.checkpoints.last().expect("new checkpoint is last").snapshot;
        match self.replace_text_with_rollback(range, replacement, Some(snapshot)) {
            Ok(edit) => Ok((edit, checkpoint)),
            Err(error) => {
                self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
                Err(error)
            }
        }
    }

    fn replace_text_with_rollback(
        &mut self, range: TextRange, replacement: &str, snapshot: Option<u32>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if let Some(edit) = self.edit_in_field(&range, replacement, snapshot)? {
            return Ok(edit);
        }
        match self.replace_simple_text_with_rollback(range.clone(), replacement, snapshot) {
            Err(EditDocumentError::UnsupportedContent) => self.replace_beside_objects(range, replacement, snapshot),
            done => done,
        }
    }

    fn replace_simple_text_with_rollback(
        &mut self, range: TextRange, replacement: &str, snapshot: Option<u32>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        // Text typed where a 글자 겹치기 sits goes after it, also at a paragraph's end.
        if !replacement.is_empty() && self.char_overlaps_before(&range) > 0 {
            return self.replace_text_after_overlaps(range, replacement, snapshot);
        }
        // So does text typed where a 숨은 설명 sits (Hangul 2024 types after it, 12-17).
        if !replacement.is_empty() && self.hidden_comments_at(&range) > 0 {
            return self.replace_text_after_hidden_comments(range, replacement, snapshot);
        }
        self.replace_plain_text_with_rollback(range, replacement, snapshot)
    }

    fn replace_plain_text_with_rollback(
        &mut self, range: TextRange, replacement: &str, snapshot: Option<u32>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        // A caret right on a field's edge (just after a new link) types plain text beside it.
        if range.bytes.is_empty() && !replacement.is_empty()
            && matches!(typable_paragraph(&self.core, target, &range.bytes), Err(EditDocumentError::UnsupportedContent))
        {
            if let Some(edit) = self.insert_beside_field(range.clone(), replacement, snapshot)? {
                return Ok(edit);
            }
        }
        let owner = typable_paragraph(&self.core, target, &range.bytes)?;
        // 쪽 번호 in the text: the ones the edit covers go, and text after one keeps clear of it.
        let numbers = page_number_field::holds_numbers(owner).then(|| {
            let place = |byte: usize| owner.text.get(..byte).map_or(0, |prefix| prefix.chars().count());
            page_number_field::numbers_in(owner, place(range.bytes.start), place(range.bytes.end))
        });
        let original = owner.text.as_str();
        // Body typing also takes the core's line-break character (Shift+Enter, 강제 줄 나누기),
        // both as new text and in the text it replaces; other paths keep refusing it.
        let (before, selected) = if replacement.contains('\n') || original.get(range.bytes.clone()).is_some_and(|text| text.contains('\n')) {
            let checked = |text: &str| text.chars().all(|ch| !ch.is_control() || ch == '\t' || ch == '\n');
            let before = original.get(..range.bytes.start).ok_or(EditDocumentError::InvalidRange)?;
            let selected = original.get(range.bytes.clone()).ok_or(EditDocumentError::InvalidRange)?;
            if !checked(replacement) || !checked(selected) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            (before, selected)
        } else {
            replacement_source(original, &range.bytes, replacement)?
        };

        let insertion_end = Some(TextPosition {
            paragraph: target,
            byte: range.bytes.start + replacement.len(),
        });
        let changed = selected != replacement;
        if changed {
            let start = before.chars().count();
            let count = selected.chars().count();
            let mut expected = original.to_owned();
            expected.replace_range(range.bytes, replacement);

            let after_table = body_paragraph(&self.core, target).is_some_and(table_first_paragraph);
            let apply = |core: &mut DocumentCore| {
                if after_table && start == 0 && !replacement.is_empty() {
                    // Text at the start of a table's paragraph goes after the table, as in Hangul.
                    replace_body_scalars(core, target, 0..count, "")?;
                    core.insert_text_at_caret_native(target.section, target.paragraph, 0, true, replacement)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                } else {
                    replace_body_scalars(core, target, start..start + count, replacement)?;
                }
                if after_table && !body_paragraph(core, target).is_some_and(table_first_paragraph) {
                    return Err(EditDocumentError::EditFailed);
                }
                if let Some(gone) = &numbers {
                    if page_number_field::settle(core, target, gone, start, Some(start)) {
                        core.relayout_section_body_native(target.section);
                    }
                }
                require_body_text(core, target, &expected)
            };
            if let Some(snapshot) = snapshot {
                Self::apply_with_rollback(&mut self.core, snapshot, apply)?;
            } else {
                self.atomic_edit(apply)?;
            }
        }

        Ok(AppliedEdit {
            changed,
            affected_from: target,
            insertion_end,
        })
    }

    /// Typing with the caret on a field's edge: the new text goes outside the field (after a
    /// field that ends there, before one that starts there), and every field keeps its span.
    /// None when the caret is not on such an edge, so the usual refusal stands.
    fn insert_beside_field(
        &mut self, range: TextRange, replacement: &str, snapshot: Option<u32>,
    ) -> Result<Option<AppliedEdit>, EditDocumentError> {
        use ::rhwp::model::control::CTRL_CHAR_CODE_UNITS;
        let target = range.paragraph;
        let Some(paragraph) = body_paragraph(&self.core, target) else { return Ok(None) };
        let only_fields = paragraph.controls.iter().all(|control| {
            matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Field(_) | Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::Equation(_))
        });
        let Some(at) = paragraph.text.get(..range.bytes.start).map(|prefix| prefix.chars().count()) else { return Ok(None) };
        let fields: Vec<(usize, usize)> = paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).collect();
        let on_edge = fields.iter().any(|&(start, end)| start == at || end == at);
        let inside = fields.iter().any(|&(start, end)| start == end || (start < at && at < end));
        if !only_fields || !on_edge || inside || replacement.chars().any(char::is_control)
            || has_unmapped_paragraph_metadata(paragraph) || !form_objects::edit_keeps_forms(paragraph, at, at)
        {
            return Ok(None);
        }
        // Where the new text's code units start: after the end marks of fields ending here,
        // before the start marks of fields starting here.
        let offsets = paragraph.char_offsets.clone();
        let chars: Vec<char> = paragraph.text.chars().collect();
        if offsets.len() != chars.len() {
            return Ok(None);
        }
        let ends_here = fields.iter().filter(|&&(_, end)| end == at).count() as u32;
        let starts_here = fields.iter().filter(|&&(start, _)| start == at).count() as u32;
        let base = match at {
            0 => match offsets.first() {
                Some(&first) => first.checked_sub((ends_here + starts_here) * CTRL_CHAR_CODE_UNITS),
                None => return Ok(None),
            },
            _ => Some(offsets[at - 1] + chars[at - 1].len_utf16() as u32),
        };
        let Some(base) = base else { return Ok(None) };
        if at < chars.len() && offsets[at] != base + (ends_here + starts_here) * CTRL_CHAR_CODE_UNITS {
            // Something other than field marks sits on this edge.
            return Ok(None);
        }
        let new_start = base + ends_here * CTRL_CHAR_CODE_UNITS;
        let added = replacement.encode_utf16().count() as u32;
        let added_chars = replacement.chars().count();
        let mut expected_offsets: Vec<u32> = offsets[..at].to_vec();
        let mut next = new_start;
        for ch in replacement.chars() {
            expected_offsets.push(next);
            next += ch.len_utf16() as u32;
        }
        expected_offsets.extend(offsets[at..].iter().map(|offset| offset + added));
        let expected_fields: Vec<(usize, usize)> = fields.iter().map(|&(start, end)| {
            if start >= at { (start + added_chars, end + added_chars) } else { (start, end) }
        }).collect();
        let expected_count = paragraph.char_count + added;
        let mut expected_text = paragraph.text.clone();
        expected_text.insert_str(range.bytes.start, replacement);
        let apply = |core: &mut DocumentCore| {
            replace_body_scalars(core, target, at..at, replacement)?;
            require_body_text(core, target, &expected_text)?;
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph)).ok_or(EditDocumentError::EditFailed)?;
            if paragraph.field_ranges.len() != expected_fields.len() || paragraph.char_offsets.len() != expected_offsets.len() {
                return Err(EditDocumentError::EditFailed);
            }
            for (field, &(start, end)) in paragraph.field_ranges.iter_mut().zip(&expected_fields) {
                field.start_char_idx = start;
                field.end_char_idx = end;
            }
            paragraph.char_offsets = expected_offsets;
            paragraph.char_count = expected_count;
            Ok(())
        };
        if let Some(snapshot) = snapshot {
            Self::apply_with_rollback(&mut self.core, snapshot, apply)?;
        } else {
            self.atomic_edit(apply)?;
        }
        Ok(Some(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: Some(TextPosition { paragraph: target, byte: range.bytes.start + replacement.len() }),
        }))
    }

    pub(super) fn replace_body_text_ranges(
        &mut self,
        ranges: &[TextRange],
        replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        if ranges.is_empty() {
            return Ok(0);
        }
        if replacement.chars().any(char::is_control) {
            return Err(EditDocumentError::UnsupportedContent);
        }

        let mut ordered: Vec<_> = ranges.iter().collect();
        ordered.sort_unstable_by_key(|range| {
            (range.paragraph.section, range.paragraph.paragraph, Reverse(range.bytes.start))
        });
        let mut plans = Vec::new();
        for group in ordered.chunk_by(|left, right| left.paragraph == right.paragraph) {
            let target = group[0].paragraph;
            let original = &structurally_editable_paragraph(&self.core, target)?.text;
            if let Some(plan) = BodyReplacementPlan::prepare(target, original, group, replacement)? {
                plans.push(plan);
            }
        }
        let count = plans.iter().map(|plan| plan.scalar_ranges.len()).sum();
        if count == 0 {
            return Ok(0);
        }
        self.atomic_edit(|core| {
            plans.into_iter().try_for_each(|plan| plan.apply(core, replacement))
        })?;
        Ok(count)
    }

    fn split_paragraph(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let first = at.paragraph;
        // Enter also splits a line holding 누름틀, links or form objects away from them; the
        // core moves each with its text, and the count is checked after the split.
        let original = match structurally_editable_paragraph(&self.core, first) {
            Err(EditDocumentError::UnsupportedContent) => typable_paragraph(&self.core, first, &(at.byte..at.byte))
                .ok()
                .filter(|paragraph| !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t'))
                .ok_or(EditDocumentError::UnsupportedContent)?,
            other => other?,
        };
        let inline_marks = |paragraph: &Paragraph| {
            paragraph.controls.iter().filter(|control| matches!(control, Control::Field(_) | Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::AutoNumber(_) | Control::Equation(_))).count()
        };
        let numbered = page_number_field::holds_numbers(original);
        let original_marks = (inline_marks(original), original.field_ranges.len());
        let (prefix, suffix) = original
            .text
            .split_at_checked(at.byte)
            .ok_or(EditDocumentError::InvalidRange)?;
        let offset = prefix.chars().count();
        let offset = if numbered { section_content::split_offset(original, offset) } else { offset };
        let prefix = prefix.to_owned();
        let suffix = suffix.to_owned();
        let original_count = self.core.document().sections[first.section].paragraphs.len();
        let next = BodyParagraph {
            paragraph: first.paragraph + 1,
            ..first
        };
        let next_style = suffix.is_empty().then(|| self.next_body_style_shapes(original.style_id)).flatten();
        let next_meta = next_style.map(|(style_id, para_shape_id, _)| {
            let mut planned = original.clone().split_at(offset).capture_meta();
            planned.style_id = style_id;
            planned.para_shape_id = para_shape_id;
            planned
        });

        self.atomic_edit(|core| {
            core.split_paragraph_native(first.section, first.paragraph, offset, next_meta)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if numbered {
                let first_changed = page_number_field::settle(core, first, &[], 0, None);
                if page_number_field::settle(core, next, &[], 0, None) || first_changed {
                    core.relayout_section_body_native(first.section);
                }
            }
            if let Some((_, _, character)) = next_style {
                core.set_char_shape_id_native(next.section, next.paragraph, 0, 0, u32::from(character))
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let paragraphs = &core.document().sections[first.section].paragraphs;
            if paragraphs.len() != original_count + 1
                || paragraphs[first.paragraph].text != prefix
                || paragraphs[next.paragraph].text != suffix
                || (inline_marks(&paragraphs[first.paragraph]) + inline_marks(&paragraphs[next.paragraph]),
                    paragraphs[first.paragraph].field_ranges.len() + paragraphs[next.paragraph].field_ranges.len())
                    != original_marks
            {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some((style, shape, character)) = next_style {
                let inserted = &paragraphs[next.paragraph];
                if inserted.style_id != style || inserted.para_shape_id != shape
                    || !matches!(inserted.char_shapes.as_slice(), [run]
                        if run.start_pos == 0 && run.char_shape_id == u32::from(character))
                {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(())
        })?;

        Ok(AppliedEdit {
            changed: true,
            affected_from: first,
            insertion_end: Some(TextPosition {
                paragraph: next,
                byte: 0,
            }),
        })
    }

    fn join_paragraphs(&mut self, first: BodyParagraph) -> Result<AppliedEdit, EditDocumentError> {
        let previous = marked_paragraph(&self.core, first)?;
        let next = BodyParagraph {
            paragraph: first.paragraph + 1,
            ..first
        };
        let following = marked_paragraph(&self.core, next)?;
        let numbered = page_number_field::holds_numbers(previous) || page_number_field::holds_numbers(following);
        let joint = previous.text.chars().count();
        if !following.controls.iter().all(|control| matches!(control, Control::Field(_) | Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::AutoNumber(_) | Control::Equation(_)))
            || following.column_type != ColumnBreakType::None
            || following.raw_break_type != 0
            || following.numbering_restart.is_some()
            || following.style_id != previous.style_id
            || following.para_shape_id != previous.para_shape_id
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let original_count = self.core.document().sections[first.section].paragraphs.len();
        let insertion_end = Some(TextPosition {
            paragraph: first,
            byte: previous.text.len(),
        });
        let mut expected = previous.text.clone();
        expected.push_str(&following.text);
        let (a, b) = (inline_mark_count(previous), inline_mark_count(following));
        let marks = (a.0 + b.0, a.1 + b.1);

        self.atomic_edit(|core| {
            core.merge_paragraph_native(first.section, next.paragraph)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if numbered && page_number_field::settle(core, first, &[], 0, Some(joint)) {
                core.relayout_section_body_native(first.section);
            }
            let paragraphs = &core.document().sections[first.section].paragraphs;
            if paragraphs.len() != original_count - 1 || paragraphs[first.paragraph].text != expected
                || inline_mark_count(&paragraphs[first.paragraph]) != marks
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;

        Ok(AppliedEdit {
            changed: true,
            affected_from: first,
            insertion_end,
        })
    }

    fn insert_memo(&mut self, at: TextPosition, text: &str, author: &str) -> Result<AppliedEdit, EditDocumentError> {
        let target = at.paragraph;
        let body = editable_paragraph(&self.core, target)?.text.as_str();
        let start = body
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        let refused = |text: &str| text.is_empty() || text.chars().any(char::is_control);
        if refused(text) || refused(author) || text.encode_utf16().count() > 4000 {
            return Err(EditDocumentError::EditFailed);
        }
        let _ = start;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos() as u64 / 100);
        self.edit_annotation(&crate::AnnotationEdit::InsertMemo {
            paragraph: crate::CommentParagraph::Body(target), bytes: at.byte..at.byte, last: None, word: false, text: text.to_owned(), author: author.to_owned(),
            created: now + 116_444_736_000_000_000,
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: None,
        })
    }

    fn insert_input_field(&mut self, at: TextPosition, guide: &str) -> Result<AppliedEdit, EditDocumentError> {
        match self.insert_plain_input_field(at, guide) {
            Err(EditDocumentError::UnsupportedContent) => {
                // Beside objects it is made on its own and moved in, as pictures are.
                self.make_and_move_in(at, |document, blank| document.insert_plain_input_field(blank, guide).map(|_| ()))?;
                Ok(AppliedEdit { changed: true, affected_from: at.paragraph, insertion_end: None })
            }
            done => done,
        }
    }

    fn insert_plain_input_field(&mut self, at: TextPosition, guide: &str) -> Result<AppliedEdit, EditDocumentError> {
        if guide.chars().any(char::is_control) || guide.chars().count() > 256 {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = at.paragraph;
        let text = editable_paragraph(&self.core, target)?.text.as_str();
        let start = text
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        self.atomic_edit(|core| {
            core.insert_click_here_field_at(target.section, target.paragraph, start, guide, "", "", true)
                .map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: None,
        })
    }

    fn insert_table(
        &mut self,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if rows == 0 || !(1..=256).contains(&columns) {
            return Err(EditDocumentError::InvalidTableSize);
        }
        let target = at.paragraph;
        let text = editable_paragraph(&self.core, target)?.text.as_str();
        let start = text
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        self.atomic_edit(|core| {
            let reply = core.create_table_native(target.section, target.paragraph, start, rows, columns)
                .map_err(|_| EditDocumentError::EditFailed)?;
            // Placed from the column and numbered as a table, as Hangul 2024 makes body tables.
            let fields = reply.trim().strip_prefix("{\"ok\":true,").and_then(|reply| reply.strip_suffix('}'));
            let mut fields = fields.into_iter().flat_map(|fields| fields.split(','));
            let paragraph = fields.next().and_then(|field| scalar_json_field::<usize>(field, "\"paraIdx\""));
            let control = fields.next().and_then(|field| scalar_json_field::<usize>(field, "\"controlIdx\""));
            let made = paragraph.zip(control).and_then(|(paragraph, control)| {
                core.document_mut().sections.get_mut(target.section)?.paragraphs.get_mut(paragraph)?.controls.get_mut(control)
            });
            match made {
                Some(Control::Table(table)) => table_creation::place_like_hangul(table),
                _ => return Err(EditDocumentError::EditFailed),
            }
            // 여러 단 구역의 표 만들기는 이 길로 온다. 한글 2024 는 여기서도 쪽 경계에서 나누는
            // 표를 만든다(12-17 실측: 평행 두 단의 20행 표가 단 끝에서 나뉘어 다음 쪽 같은 단에 이어짐).
            let columns = core.document().sections.get(target.section).is_some_and(|section| {
                section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
                    .any(|control| matches!(control, Control::ColumnDef(definition) if definition.column_count > 1))
            });
            if let (true, Some(paragraph), Some(control)) = (columns, paragraph, control) {
                let attrs = match core.document().sections.get(target.section)
                    .and_then(|section| section.paragraphs.get(paragraph)).and_then(|found| found.controls.get(control))
                {
                    Some(Control::Table(table)) => (table.attr, table.common.attr),
                    _ => return Err(EditDocumentError::EditFailed),
                };
                core.set_table_properties_native(target.section, paragraph, control, r#"{"pageBreak":2,"repeatHeader":true}"#)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                let made = core.document_mut().sections.get_mut(target.section)
                    .and_then(|section| section.paragraphs.get_mut(paragraph)).and_then(|found| found.controls.get_mut(control));
                if let Some(Control::Table(table)) = made {
                    table_creation::split_at_page_edge_like_hangul(table);
                    (table.attr, table.common.attr) = attrs;
                }
                // A table split over columns or pages stores the height of its first part, as
                // Hangul 2024 does (12-17: 20 rows after 30 lines in two 신문 or 평행 columns → 16666).
                let address = TableAddress { anchor: BodyParagraph { section: target.section, paragraph }, control };
                text_to_table::fit_split_table_height(core, address)?;
            }
            Ok(())
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: None,
        })
    }

    fn atomic_edit<Outcome>(
        &mut self,
        apply: impl FnOnce(&mut DocumentCore) -> Result<Outcome, EditDocumentError>,
    ) -> Result<Outcome, EditDocumentError> {
        self.prune_checkpoints();
        let snapshot = self.core.save_snapshot_native();
        let result = Self::apply_with_rollback(&mut self.core, snapshot, apply);
        self.core.discard_snapshot_native(snapshot);
        result
    }

    fn apply_with_rollback<Outcome>(
        core: &mut DocumentCore, snapshot: u32,
        apply: impl FnOnce(&mut DocumentCore) -> Result<Outcome, EditDocumentError>,
    ) -> Result<Outcome, EditDocumentError> {
        let result = apply(core);
        if result.is_err() && core.restore_snapshot_native(snapshot).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        result
    }

    pub(super) fn checkpoint(&mut self) -> Result<EngineCheckpoint, CheckpointError> {
        self.prune_checkpoints();
        // One slot stays available to roll back an edit without evicting active history.
        if self.checkpoints.len() >= DocumentCore::MAX_SNAPSHOTS - 1 {
            return Err(CheckpointError::CapacityReached);
        }
        let token = Arc::new(());
        self.checkpoints.push(CheckpointEntry {
            snapshot: self.core.save_snapshot_native(),
            token: Arc::downgrade(&token),
            bound_hwpx_column_ids: self.bound_hwpx_column_ids.clone(),
            tracked: self.track.full.clone(),
        });
        Ok(EngineCheckpoint(token))
    }

    pub(super) fn restore_checkpoint(&mut self, checkpoint: &EngineCheckpoint) -> Result<(), CheckpointError> {
        let index = self.checkpoint_index(checkpoint)?;
        self.core.restore_snapshot_native(self.checkpoints[index].snapshot)
            .map_err(|_| CheckpointError::RestoreFailed)?;
        self.bound_hwpx_column_ids = self.checkpoints[index].bound_hwpx_column_ids.clone();
        self.restore_tracked(self.checkpoints[index].tracked.clone());
        Ok(())
    }

    pub(super) fn discard_checkpoint(&mut self, checkpoint: &EngineCheckpoint) -> Result<(), CheckpointError> {
        let index = self.checkpoint_index(checkpoint)?;
        let entry = self.checkpoints.swap_remove(index);
        self.core.discard_snapshot_native(entry.snapshot);
        Ok(())
    }

    fn checkpoint_index(&self, checkpoint: &EngineCheckpoint) -> Result<usize, CheckpointError> {
        self.checkpoints.iter()
            .position(|entry| std::ptr::eq(entry.token.as_ptr(), Arc::as_ptr(&checkpoint.0)))
            .ok_or(CheckpointError::InvalidCheckpoint)
    }

    fn prune_checkpoints(&mut self) {
        self.checkpoints.retain(|entry| {
            if entry.token.strong_count() != 0 {
                return true;
            }
            self.core.discard_snapshot_native(entry.snapshot);
            false
        });
    }

    pub(super) fn page_after_caret(
        &self, position: TextPosition, displayed: u32,
    ) -> Result<(Option<CaretRect>, PageLayout), LayoutDocumentError> {
        let caret = self.caret_rect(position).ok();
        let index = caret.as_ref().map_or(displayed, |rect| rect.page_index);
        let total_pages = self.core.page_count();
        if index >= total_pages {
            return Err(LayoutDocumentError::InvalidPageRange);
        }
        let page = self.project_page_inner(index, true, index == displayed && caret.is_some())?;
        Ok((caret, PageLayout { total_pages, pages: vec![page] }))
    }

    pub(super) fn layout(&self, range: PageRange) -> Result<PageLayout, LayoutDocumentError> {
        let total_pages = self.core.page_count();
        if range.0.start > range.0.end || range.0.end > total_pages {
            return Err(LayoutDocumentError::InvalidPageRange);
        }

        let mut pages = Vec::new();
        for index in range.0 {
            pages.push(self.project_page(index, true)?);
        }
        Ok(PageLayout { total_pages, pages })
    }

    fn project_page(&self, index: u32, include_content: bool) -> Result<Page, LayoutDocumentError> {
        self.project_page_inner(index, include_content, false)
    }

    fn project_page_inner(&self, index: u32, include_content: bool, reuse_tree: bool) -> Result<Page, LayoutDocumentError> {
        let tree = if reuse_tree {
            self.core.reuse_cached_page_render_tree(index)
        } else {
            self.core.build_page_render_tree(index)
        }.map_err(|_| LayoutDocumentError::LayoutFailed)?;
        let size = page_rect(tree.root.bbox);
        let rectangles = include_content.then(|| objects::preview_basic_rectangles(&self.core, &tree.root, size)).flatten();
        let (basic_rectangle, basic_rectangle_pair, basic_rectangle_triple, basic_rectangle_set) = match rectangles {
            Some(objects::BasicRectangles::Single(rectangle)) => (Some(rectangle), None, None, Vec::new()),
            Some(objects::BasicRectangles::Pair(pair)) => (None, Some(pair), None, Vec::new()),
            Some(objects::BasicRectangles::Triple(triple)) => (None, None, Some(triple), Vec::new()),
            Some(objects::BasicRectangles::Set(set)) => (None, None, None, set),
            None => (None, None, None, Vec::new()),
        };
        let mut page = Page {
            png_background: self.project_png_background(index, &tree.root),
            gradient_background: tree.root.children.iter().find_map(|node| {
                let RenderNodeType::PageBackground(background) = &node.node_type else { return None };
                let gradient = background.gradient.as_ref()?;
                let bounds = page_rect(node.bbox);
                if gradient.gradient_type != 1 || bounds.width <= 0.0 || bounds.height <= 0.0
                    || gradient.colors.len() != gradient.positions.len() || gradient.colors.len() < 2
                {
                    return None;
                }
                let (x1, y1, x2, y2) = ::rhwp::renderer::linear_gradient_axis(
                    gradient.angle, bounds.x, bounds.y, bounds.width, bounds.height,
                );
                Some(crate::PageGradientPaint {
                    bounds, start: (x1, y1), end: (x2, y2),
                    stops: gradient.positions.iter().copied().zip(gradient.colors.iter().copied().map(page_background::rgb)).collect(),
                })
            }),
            solid_background: tree.root.children.iter().find_map(|node| {
                let RenderNodeType::PageBackground(background) = &node.node_type else { return None };
                // A picture is painted over its colour (Hangul 2024, 12-17).
                if background.gradient.is_some() {
                    return None;
                }
                let [r, g, b, _] = background.background_color?.to_le_bytes();
                Some((page_rect(node.bbox), [r, g, b]))
            }),
            index, size, text: Vec::new(), note_marks: Vec::new(), tables: Vec::new(), table_cells: Vec::new(), merged_cells: Vec::new(),
            cell_backgrounds: Vec::new(),
            paragraph_backgrounds: Vec::new(),
            paragraph_borders: Vec::new(),
            pictures: Vec::new(),
            bullet_pictures: Vec::new(),
            ole_previews: Vec::new(),
            equations: Vec::new(),
            text_boxes: Vec::new(),
            basic_rectangle, basic_rectangle_pair, basic_rectangle_triple, basic_rectangle_set,
            rotated_text_boxes: Vec::new(),
            cell_text_boxes: Vec::new(),
            simple_shapes: Vec::new(),
            simple_shape_owners: Vec::new(),
            rules: Vec::new(), paragraph_patterns: Vec::new(),
            drawings: crate::PageDrawings::default(),
        };
        let mut picture_budget = pictures::PAGE_PNG_BYTE_BUDGET;
        collect_preview(&tree.root, &self.core, &mut page, Some(size), include_content, &mut picture_budget);
        trim_tab_leaders(&mut page.text);
        if include_content {
            shape_outlines::draw_remaining(&self.core, &tree.root, &mut page);
            // Cell text boxes may lie under table cells, where the hit clip above stops.
            cell_text_box::collect_cell_text_boxes(&self.core, &tree.root, size, 0, &mut page.cell_text_boxes);
            page_objects::collect(&self.core, &tree.root, &mut page);
        }
        Ok(page)
    }

    pub(super) fn caret_rect(&self, position: TextPosition) -> Result<CaretRect, CaretRectError> {
        let target = position.paragraph;
        let paragraph = body_paragraph(&self.core, target).ok_or(CaretRectError::ParagraphNotFound)?;
        if has_unmapped_beside_field_ends(paragraph) {
            return Err(CaretRectError::UnsupportedContent);
        }
        let simple = notes::supports_body_caret(paragraph)
            || fields::supports_body_caret(paragraph)
            || form_objects::supports_body_caret(paragraph)
            || page_number_field::supports_body_caret(paragraph)
            || table_first_paragraph(paragraph);
        let scalar_offset = paragraph
            .text
            .get(..position.byte)
            .ok_or(CaretRectError::InvalidPosition)?
            .chars()
            .count();
        // The table a paragraph holds is one position before its text.
        let noted = paragraph.controls.iter().any(|control| matches!(control, Control::Footnote(_) | Control::Endnote(_)));
        let logical_offset = if simple && !noted {
            notes::body_caret_offset(paragraph, scalar_offset) + usize::from(table_first_paragraph(paragraph))
        } else {
            body_objects::caret_offset(paragraph, scalar_offset)
        };
        let response = self
            .core
            .get_cursor_rect_native(target.section, target.paragraph, logical_offset)
            .map_err(|_| CaretRectError::GeometryUnavailable)?;
        parse_body_caret_rect(&response)
            .filter(|rect| rect.page_index < self.core.page_count())
            .ok_or(CaretRectError::GeometryUnavailable)
    }

    pub(super) fn hit_test_body(
        &self,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, BodyHitTestError> {
        if page_index >= self.core.page_count() {
            return Err(BodyHitTestError::PageOutOfRange);
        }
        if !x.is_finite() || !y.is_finite() {
            return Err(BodyHitTestError::InvalidPoint);
        }
        if x < 0.0 || y < 0.0 {
            return Ok(None);
        }

        // The layer tree and hit_test_native both use the engine's page-tree cache.
        let layers = self
            .core
            .build_page_layer_tree(page_index)
            .map_err(|_| BodyHitTestError::GeometryUnavailable)?;
        if !layers.page_width.is_finite() || !layers.page_height.is_finite()
            || layers.page_width <= 0.0 || layers.page_height <= 0.0
        {
            return Err(BodyHitTestError::GeometryUnavailable);
        }
        if x >= layers.page_width || y >= layers.page_height
            || exclude_nonbody_hit(&layers.root, x, y, false)
        {
            return Ok(None);
        }
        let response = self
            .core
            .hit_test_native(page_index, x, y)
            .map_err(|_| BodyHitTestError::GeometryUnavailable)?;
        let Some(hit) = parse_body_hit(&response, page_index)? else {
            return Ok(None);
        };
        let paragraph = match editable_paragraph(&self.core, hit.paragraph) {
            Ok(paragraph) if !has_unmapped_annotations(paragraph) => paragraph,
            Err(EditDocumentError::ParagraphNotFound) => {
                return Err(BodyHitTestError::GeometryUnavailable);
            }
            // A click also places the caret in a line holding a 누름틀 or memos, as in Hangul,
            // wherever the caret can be drawn without note offsets.
            _ => match body_paragraph(&self.core, hit.paragraph) {
                Some(paragraph) if clickable_annotated_paragraph(paragraph) => paragraph,
                Some(paragraph) if !has_unmapped_beside_field_ends(paragraph) => {
                    let scalar = body_objects::text_scalar(paragraph, hit.scalar);
                    let byte = paragraph.text.char_indices().nth(scalar).map_or(paragraph.text.len(), |(byte, _)| byte);
                    return Ok(Some(TextPosition { paragraph: hit.paragraph, byte }));
                }
                _ => return Ok(None),
            },
        };
        let byte = paragraph
            .text
            .char_indices()
            .map(|(byte, _)| byte)
            .chain(std::iter::once(paragraph.text.len()))
            .nth(char_overlap::text_scalar(paragraph, hit.scalar).min(paragraph.text.chars().count()))
            .ok_or(BodyHitTestError::GeometryUnavailable)?;
        let position = TextPosition { paragraph: hit.paragraph, byte };
        if !hit.has_page_geometry
            && !self.caret_rect(position).is_ok_and(|caret| caret.page_index == page_index)
        {
            // A blank-page fallback can refer to paragraph zero on an earlier page.
            return Ok(None);
        }
        Ok(Some(position))
    }

    /// The body text at page point (`x`, `y`), wherever the caret may stand or not: a
    /// paragraph holding 상호 참조 takes no click caret, yet Ctrl+클릭 follows its links.
    pub(super) fn body_text_at_point(&self, page_index: u32, x: f64, y: f64) -> Option<TextPosition> {
        if page_index >= self.core.page_count() || !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 {
            return None;
        }
        let layers = self.core.build_page_layer_tree(page_index).ok()?;
        if x >= layers.page_width || y >= layers.page_height || exclude_nonbody_hit(&layers.root, x, y, false) {
            return None;
        }
        let response = self.core.hit_test_native(page_index, x, y).ok()?;
        let hit = parse_body_hit(&response, page_index).ok()??;
        let paragraph = body_paragraph(&self.core, hit.paragraph)?;
        let scalar = char_overlap::text_scalar(paragraph, hit.scalar).min(paragraph.text.chars().count());
        let byte = paragraph.text.char_indices().map(|(byte, _)| byte).chain(std::iter::once(paragraph.text.len())).nth(scalar)?;
        Some(TextPosition { paragraph: hit.paragraph, byte })
    }

    pub(super) fn export_pdf(&self, range: PageRange) -> Result<Vec<u8>, PdfExportError> {
        if range.0.is_empty() || range.0.end > self.core.page_count() {
            return Err(PdfExportError::InvalidPageRange);
        }
        let pages: Vec<u32> = range.0.collect();
        self.render_pdf_pages(&pages)
    }

    pub(super) fn export_print_pdf(&self, range: PageRange, omit: u8) -> Result<Vec<u8>, PdfExportError> {
        if range.0.is_empty() || range.0.end > self.core.page_count() || omit > 15 {
            return Err(PdfExportError::InvalidPageRange);
        }
        let pages: Vec<u32> = range.0.collect();
        let bytes = self.core.render_pages_pdf_native_omitting(&pages, omit).map_err(|_| PdfExportError::RenderFailed)?;
        if pdf_page_tree_count(&bytes) != Some(pages.len()) {
            return Err(PdfExportError::RenderFailed);
        }
        Ok(bytes)
    }

    /// The number printed on each page in order (쪽 번호 매기기 and 새 번호로 시작 applied), for
    /// 인쇄's 쪽 번호 기준으로 인쇄.
    pub(super) fn printed_page_numbers(&self) -> Option<Vec<u32>> {
        (0..self.core.page_count()).map(|page| {
            let info: serde_json::Value = serde_json::from_str(&self.core.get_page_info_native(page).ok()?).ok()?;
            info.get("pageNumber")?.as_u64().and_then(|number| u32::try_from(number).ok())
        }).collect()
    }

    pub(super) fn preview_pdf_pages(&self, pages: &[u32]) -> Result<Vec<u8>, PdfExportError> {
        let count = self.core.page_count();
        if pages.is_empty() || pages.iter().any(|&page| page >= count) {
            return Err(PdfExportError::InvalidPageRange);
        }
        self.render_pdf_pages(pages)
    }

    fn render_pdf_pages(&self, pages: &[u32]) -> Result<Vec<u8>, PdfExportError> {
        let bytes = self.core.render_pages_pdf_native_with_owned_color_slot(pages)
            .map_err(|_| PdfExportError::RenderFailed)?;
        // The pinned exporter skips pages for which both font-subset and outline
        // conversion fail. Do not report a shortened export as successful.
        if pdf_page_tree_count(&bytes) != Some(pages.len()) {
            return Err(PdfExportError::RenderFailed);
        }
        Ok(bytes)
    }

    pub(super) fn encode(&self, format: DocumentFormat) -> Result<Vec<u8>, EncodeDocumentError> {
        if let Some(whole) = self.detached_whole() {
            return whole.encode(format);
        }
        self.check_encode_format(format)?;
        if format == DocumentFormat::Hwpx {
            if let Some(ids) = &self.bound_hwpx_column_ids {
                return ids.encode(&self.core).map_err(|_| EncodeDocumentError::SerializationFailed);
            }
        }
        let document = match format {
            DocumentFormat::Hwp => self.core.export_hwp_with_adapter_snapshot_with_report(),
            DocumentFormat::Hwpx => match self.bound_hwpx_table_cut_ids_for_export() {
                Some(ids) => self.core.export_hwpx_native_with_bound_plain_body_ids(ids),
                None => self.core.export_hwpx_native_with_report(),
            },
        }
        .map_err(|_| EncodeDocumentError::SerializationFailed)?;
        if !document.content_loss().is_empty() {
            return Err(EncodeDocumentError::ContentLoss);
        }
        Ok(document.into_bytes())
    }

    pub(super) fn encode_password_protected_copy(
        &self, format: DocumentFormat, password: &[u8],
    ) -> Result<Vec<u8>, EncodeDocumentError> {
        if let Some(whole) = self.detached_whole() {
            return whole.encode_password_protected_copy(format, password);
        }
        // The engine leaves 문서 이력 outside the cipher.
        match kept_versions::sealed(self.core.document(), format, password) {
            Some(sealed) => self.holding(&sealed).encode_with_password(format, password),
            None => self.encode_with_password(format, password),
        }
    }

    fn encode_with_password(&self, format: DocumentFormat, password: &[u8]) -> Result<Vec<u8>, EncodeDocumentError> {
        self.check_encode_format(format)?;
        if password.is_empty() || (format == DocumentFormat::Hwpx && self.bound_hwpx_column_ids.is_some()) {
            return Err(EncodeDocumentError::SerializationFailed);
        }
        let document = match format {
            DocumentFormat::Hwp => self.core.export_hwp_with_adapter_snapshot_with_password_and_report(password),
            DocumentFormat::Hwpx => self.core.export_hwpx_native_with_password_and_report(password),
        }.map_err(|_| EncodeDocumentError::SerializationFailed)?;
        if !document.content_loss().is_empty() {
            return Err(EncodeDocumentError::ContentLoss);
        }
        let bytes = document.into_bytes();
        verify_password_protected_copy(&bytes, format, password)
            .map_err(|_| EncodeDocumentError::SerializationFailed)?;
        Ok(bytes)
    }

    fn check_encode_format(&self, format: DocumentFormat) -> Result<(), EncodeDocumentError> {
        if format == DocumentFormat::Hwp && self.opened_format == Some(DocumentFormat::Hwpx)
            && self.has_unrepresentable_hwp_field_data()
        {
            return Err(EncodeDocumentError::ContentLoss);
        }
        if format == DocumentFormat::Hwpx && self.opened_format == Some(DocumentFormat::Hwp)
            && self.has_reserved_textbox_alignment()
        {
            return Err(EncodeDocumentError::ContentLoss);
        }

        Ok(())
    }
}

pub(super) fn verify_password_protected_copy(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<(), OpenDocumentError> {
    reopen_password_protected_copy(bytes, format, password).map(|_| ())
}

pub(super) fn is_password_protected(bytes: &[u8]) -> bool {
    matches!(detect_format(bytes), FileFormat::Hwp | FileFormat::Hwpx)
        && matches!(parse_document_with_metadata(bytes), Err(ParseError::EncryptedDocument))
}

pub(super) fn password_protected_page_count(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<u32, OpenDocumentError> {
    reopen_password_protected_copy(bytes, format, password).map(|core| core.page_count())
}

pub(super) fn password_protected_page(
    bytes: &[u8], format: DocumentFormat, password: &[u8], index: u32,
) -> Result<Option<Page>, OpenDocumentError> {
    let document = authenticated_document(bytes, format, password)?;
    if index >= document.core.page_count() {
        return Ok(None);
    }
    document.project_page(index, true).map(Some).map_err(|_| OpenDocumentError::OpenFailed)
}

pub(super) fn authenticated_document(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<EngineDocument, OpenDocumentError> {
    crate::chart_draw::install();
    let mut core = reopen_password_protected_copy(bytes, format, password)?;
    kept_versions::unseal(core.document_mut(), password);
    core.fold_hwpx_charts();
    Ok(EngineDocument {
        core, checkpoints: Vec::new(), field_typing: None, page_hide_identity: Arc::new(()), opened_format: Some(format),
        bound_hwpx_body_ids: None, bound_hwpx_column_ids: None, reference_folder: Default::default(), track: Default::default(),
    })
}

pub(super) fn change_document_password(
    bytes: &[u8], format: DocumentFormat, old_password: &[u8], new_password: &[u8],
) -> Result<Vec<u8>, crate::ChangeDocumentPasswordError> {
    use crate::ChangeDocumentPasswordError::*;
    if new_password.is_empty() || new_password == old_password {
        return Err(InvalidNewPassword);
    }
    let before = authenticated_document(bytes, format, old_password).map_err(|_| AuthenticationFailed)?;
    let encrypted = before.encode_password_protected_copy(format, new_password).map_err(|error| match error {
        EncodeDocumentError::ContentLoss => ContentLoss,
        EncodeDocumentError::SerializationFailed => VerificationFailed,
    })?;
    if !matches!(EngineDocument::open(&encrypted), Err(OpenDocumentError::ProtectedDocument)) {
        return Err(VerificationFailed);
    }
    match verify_password_protected_copy(&encrypted, format, old_password) {
        Ok(()) => return Err(InvalidNewPassword),
        Err(OpenDocumentError::OpenFailed) => {}
        Err(_) => return Err(VerificationFailed),
    }
    let after = authenticated_document(&encrypted, format, new_password).map_err(|_| VerificationFailed)?;
    verify_protected_roundtrip(&before, &after).map_err(|error| match error {
        EncodeDocumentError::ContentLoss => ContentLoss,
        EncodeDocumentError::SerializationFailed => VerificationFailed,
    })?;
    Ok(encrypted)
}

pub(super) fn encode_unprotected_document_copy(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<Vec<u8>, crate::UnprotectedCopyEncodingError> {
    use crate::UnprotectedCopyEncodingError::*;
    let encode_error = |error| match error {
        EncodeDocumentError::ContentLoss => ContentLoss,
        EncodeDocumentError::SerializationFailed => VerificationFailed,
    };
    let before = authenticated_document(bytes, format, password).map_err(|_| AuthenticationFailed)?;
    let plaintext = before.encode(format).map_err(encode_error)?;
    let after = EngineDocument::open(&plaintext).map_err(|_| VerificationFailed)?;
    if after.opened_format != Some(format) {
        return Err(VerificationFailed);
    }
    verify_protected_roundtrip(&before, &after).map_err(encode_error)?;
    Ok(plaintext)
}

fn verify_protected_roundtrip(before: &EngineDocument, after: &EngineDocument) -> Result<(), EncodeDocumentError> {
    let before_model = before.core.document();
    let after_model = after.core.document();
    let before_sections = &before_model.sections;
    let after_sections = &after_model.sections;
    if before_sections.len() != after_sections.len()
        || before_model.doc_info.memo_shape_count != 0 || after_model.doc_info.memo_shape_count != 0
        || before_model.doc_info.memo_properties_xml.is_some() || after_model.doc_info.memo_properties_xml.is_some()
        || before_model.extra_streams != after_model.extra_streams
        || before_model.hwpx_aux_entries != after_model.hwpx_aux_entries
        || !before_sections.iter().zip(after_sections).all(|(a, b)| same_body_and_tables(&a.paragraphs, &b.paragraphs))
        || before.core.page_count() != after.core.page_count()
    {
        return Err(EncodeDocumentError::ContentLoss);
    }
    for index in 0..before.core.page_count() {
        if before.project_page(index, true).map_err(|_| EncodeDocumentError::SerializationFailed)?
            != after.project_page(index, true).map_err(|_| EncodeDocumentError::SerializationFailed)?
        {
            return Err(EncodeDocumentError::ContentLoss);
        }
    }
    Ok(())
}

fn same_body_and_tables(before: &[Paragraph], after: &[Paragraph]) -> bool {
    if before.len() != after.len() {
        return false;
    }
    before.iter().zip(after).all(|(a, b)| {
        a.text == b.text && a.range_tags.is_empty() && b.range_tags.is_empty()
            && a.ctrl_data_records == b.ctrl_data_records
            && a.controls.len() == b.controls.len()
            && a.controls.iter().zip(&b.controls).all(|(a, b)| match (a, b) {
                (Control::Table(a), Control::Table(b)) => {
                    (a.row_count, a.col_count, a.cells.len()) == (b.row_count, b.col_count, b.cells.len())
                        && a.cells.iter().zip(&b.cells).all(|(a, b)| {
                            (a.row, a.col, a.row_span, a.col_span) == (b.row, b.col, b.row_span, b.col_span)
                                && same_body_and_tables(&a.paragraphs, &b.paragraphs)
                        })
                }
                (Control::SectionDef(_), Control::SectionDef(_)) | (Control::ColumnDef(_), Control::ColumnDef(_)) => {
                    matches!((serde_json::to_vec(a), serde_json::to_vec(b)), (Ok(a), Ok(b)) if a == b)
                }
                // Other controls can retain names or non-rendered records. Their
                // preservation is not established by the page projection.
                _ => false,
            })
    })
}

fn reopen_password_protected_copy(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<DocumentCore, OpenDocumentError> {
    if !matches!((format, detect_format(bytes)),
        (DocumentFormat::Hwp, FileFormat::Hwp) | (DocumentFormat::Hwpx, FileFormat::Hwpx)) {
        return Err(OpenDocumentError::UnsupportedFormat);
    }
    if password.is_empty() {
        return Err(OpenDocumentError::ProtectedDocument);
    }
    // The parser distinguishes a protected archive from a plain archive before decryption.
    if !matches!(parse_document_with_metadata(bytes), Err(ParseError::EncryptedDocument)) {
        return Err(OpenDocumentError::InvalidDocument);
    }
    DocumentCore::from_bytes_with_password(bytes, password).map_err(|_| OpenDocumentError::OpenFailed)
}

#[cfg(test)]
#[test]
fn protected_password_change_rejects_bookmarks_in_both_formats() {
    let old = [b'a'; 16];
    let new = [b'b'; 16];
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let mut document = crate::new_document(NewDocument::A4Portrait).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "책갈피 본문",
    }).unwrap();
    document.add_body_bookmark(TextPosition { paragraph, byte: 0 }, "숨은 이름").unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = document.encode_password_protected_copy(format, &old).unwrap();
        let opened = authenticated_document(&source, format, &old).unwrap();
        assert_eq!(opened.body_bookmarks().unwrap().len(), 1);
        assert_eq!(change_document_password(&source, format, &old, &new), Err(crate::ChangeDocumentPasswordError::ContentLoss));
        assert_eq!(encode_unprotected_document_copy(&source, format, &old), Err(crate::UnprotectedCopyEncodingError::ContentLoss));
        verify_password_protected_copy(&source, format, &old).unwrap();
    }
}

#[cfg(test)]
fn protected_copy_table_fixture() -> (crate::Document, TableAddress) {
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let first = "첫째 𐐷";
    let last = "둘째 본문";
    let mut document = crate::new_document(NewDocument::A4Portrait).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: &format!("{first}{last}"),
    }).unwrap();
    document.insert_page_break(TextPosition { paragraph, byte: first.len() }).unwrap();
    let table = document.insert_table_with_width(TextPosition { paragraph, byte: first.len() }, 2, 2, crate::PageLength(16_000))
        .unwrap().table;
    document.replace_cell_text(
        CellTextRange { paragraph: CellParagraph { table, row: 1, column: 1, paragraph: 0 }, bytes: 0..0 },
        "표 본문",
    ).unwrap();
    (document, table)
}

#[cfg(test)]
#[test]
fn unprotected_copy_preserves_two_page_table_and_reopens_without_password() {
    let password = [b'a'; 16];
    let (document, table) = protected_copy_table_fixture();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = document.encode_password_protected_copy(format, &password).unwrap();
        assert_eq!(encode_unprotected_document_copy(&source, format, &[b'b'; 16]),
            Err(crate::UnprotectedCopyEncodingError::AuthenticationFailed));
        let copied = encode_unprotected_document_copy(&source, format, &password).unwrap();
        let before = authenticated_document(&source, format, &password).unwrap();
        let after = EngineDocument::open(&copied).unwrap();
        assert_eq!(after.opened_format, Some(format));
        assert_eq!(before.layout(PageRange(0..2)).unwrap(), after.layout(PageRange(0..2)).unwrap());
        let owner = body_paragraph(&after.core, table.anchor).unwrap();
        let Control::Table(grid) = &owner.controls[table.control] else { panic!("missing table") };
        assert_eq!((grid.row_count, grid.col_count), (2, 2));
        assert!(grid.cells.iter().any(|cell| cell.row == 1 && cell.col == 1 && cell.paragraphs[0].text == "표 본문"));
        assert!(matches!(EngineDocument::open(&source), Err(OpenDocumentError::ProtectedDocument)));
    }
}

#[cfg(test)]
#[test]
fn protected_password_change_preserves_each_page_and_table_in_both_formats() {
    let old = [b'a'; 16];
    let new = [b'b'; 16];
    let (document, table) = protected_copy_table_fixture();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = document.encode_password_protected_copy(format, &old).unwrap();
        let changed = change_document_password(&source, format, &old, &new).unwrap();
        let before = authenticated_document(&source, format, &old).unwrap();
        let after = authenticated_document(&changed, format, &new).unwrap();
        assert_eq!(after.core.page_count(), 2);
        assert_eq!(before.layout(PageRange(0..2)).unwrap(), after.layout(PageRange(0..2)).unwrap());
        let table_host = body_paragraph(&after.core, table.anchor).unwrap();
        let Control::Table(grid) = &table_host.controls[table.control] else { panic!("missing table") };
        assert_eq!((grid.row_count, grid.col_count), (2, 2));
        assert!(grid.cells.iter().any(|cell| cell.row == 1 && cell.col == 1 && cell.paragraphs[0].text == "표 본문"));
        assert!(matches!(EngineDocument::open(&changed), Err(OpenDocumentError::ProtectedDocument)));
        assert!(verify_password_protected_copy(&changed, format, &old).is_err());
    }
}

#[cfg(test)]
#[test]
fn password_protected_copies_reopen_with_their_structure_intact() {
    let password = [b'a'; 16];
    let mut document = crate::new_document(NewDocument::A4Portrait).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let text = "보존 본문 𐐷";
    document.apply(crate::DocumentEdit::ReplaceText {
        range: crate::TextRange { paragraph, bytes: 0..0 },
        replacement: text,
    }).unwrap();
    let table = document.insert_table_with_width(
        TextPosition { paragraph, byte: text.len() }, 2, 3, crate::PageLength(18_000),
    ).unwrap().table;
    let plain = document.encode(DocumentFormat::Hwpx).unwrap();
    assert!(crate::open_document(&plain).is_ok());
    assert!(crate::verify_password_protected_hwpx(&plain, &password).is_err());
    assert!(document.encode_password_protected_hwpx(&[]).is_err());

    let copy = document.encode_password_protected_hwpx(&password).unwrap();
    assert!(matches!(crate::open_document(&copy), Err(OpenDocumentError::ProtectedDocument)));
    assert!(crate::verify_password_protected_hwpx(&copy, &[]).is_err());
    assert!(crate::verify_password_protected_hwpx(&copy, &[b'b'; 16]).is_err());
    crate::verify_password_protected_hwpx(&copy, &password).unwrap();
    let page = crate::password_protected_first_page(&copy, DocumentFormat::Hwpx, &password).unwrap();
    assert_eq!(page.index, 0);
    assert!(page.text.iter().any(|run| run.text.contains("보존 본문")));
    let reopened = reopen_password_protected_copy(&copy, DocumentFormat::Hwpx, &password).unwrap();
    assert_eq!(body_paragraph(&reopened, paragraph).unwrap().text, text);
    let owner = body_paragraph(&reopened, table.anchor).unwrap();
    let Control::Table(grid) = &owner.controls[table.control] else { panic!("missing table") };
    assert_eq!((grid.row_count, grid.col_count, grid.cells.len()), (2, 3, 6));
    assert_eq!(document.paragraph_text(paragraph).unwrap(), text);

    let plain_hwp = document.encode(DocumentFormat::Hwp).unwrap();
    let hwp = crate::open_document(&plain_hwp).unwrap();
    assert!(crate::verify_password_protected_copy(&plain_hwp, DocumentFormat::Hwp, &password).is_err());
    assert!(hwp.encode_password_protected_copy(DocumentFormat::Hwp, &[]).is_err());
    let copy = hwp.encode_password_protected_copy(DocumentFormat::Hwp, &password).unwrap();
    assert!(matches!(crate::open_document(&copy), Err(OpenDocumentError::ProtectedDocument)));
    assert!(crate::verify_password_protected_copy(&copy, DocumentFormat::Hwp, &[]).is_err());
    assert!(crate::verify_password_protected_copy(&copy, DocumentFormat::Hwp, &[b'b'; 16]).is_err());
    assert!(crate::verify_password_protected_hwpx(&copy, &password).is_err());
    crate::verify_password_protected_copy(&copy, DocumentFormat::Hwp, &password).unwrap();
    let page = crate::password_protected_first_page(&copy, DocumentFormat::Hwp, &password).unwrap();
    assert_eq!(page.index, 0);
    assert!(page.text.iter().any(|run| run.text.contains("보존 본문")));
    let reopened = reopen_password_protected_copy(&copy, DocumentFormat::Hwp, &password).unwrap();
    assert_eq!(body_paragraph(&reopened, paragraph).unwrap().text, text);
    let owner = body_paragraph(&reopened, table.anchor).unwrap();
    let Control::Table(grid) = &owner.controls[table.control] else { panic!("missing HWP table") };
    assert_eq!((grid.row_count, grid.col_count, grid.cells.len()), (2, 3, 6));
}

#[cfg(test)]
#[test]
fn authenticated_body_edit_reencodes_same_format_with_password() {
    let password = [b'a'; 16];
    let wrong_password = [b'b'; 16];
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let replacement = "보호 편집 𐐷";
    let original = crate::new_document(NewDocument::A4Portrait).unwrap();

    for (format, other) in [
        (DocumentFormat::Hwp, DocumentFormat::Hwpx),
        (DocumentFormat::Hwpx, DocumentFormat::Hwp),
    ] {
        let source = original.encode_password_protected_copy(format, &password).unwrap();
        assert!(reopen_password_protected_copy(&source, format, &wrong_password).is_err());
        assert!(reopen_password_protected_copy(&source, other, &password).is_err());

        let mut authenticated = EngineDocument {
            core: reopen_password_protected_copy(&source, format, &password).unwrap(),
            checkpoints: Vec::new(), field_typing: None,
            page_hide_identity: Arc::new(()),
            opened_format: Some(format),
            bound_hwpx_body_ids: None, bound_hwpx_column_ids: None, reference_folder: Default::default(), track: Default::default(),
        };
        authenticated.apply(crate::DocumentEdit::ReplaceText {
            range: crate::TextRange { paragraph, bytes: 0..0 },
            replacement,
        }).unwrap();
        let saved = authenticated.encode_password_protected_copy(format, &password).unwrap();
        assert!(matches!(crate::open_document(&saved), Err(OpenDocumentError::ProtectedDocument)));
        assert!(reopen_password_protected_copy(&saved, format, &wrong_password).is_err());
        let reopened = reopen_password_protected_copy(&saved, format, &password).unwrap();
        assert_eq!(body_paragraph(&reopened, paragraph).unwrap().text, replacement);
        let original = reopen_password_protected_copy(&source, format, &password).unwrap();
        assert!(body_paragraph(&original, paragraph).unwrap().text.is_empty());
    }
}

fn parse_body_caret_rect(response: &str) -> Option<CaretRect> {
    // The pinned body query emits exactly four ordered scalar fields. Keep this
    // decoding at the adapter boundary and fail closed on a schema change.
    let mut fields = response
        .trim()
        .strip_prefix('{')?
        .strip_suffix('}')?
        .split(',');
    let page_index = scalar_json_field(fields.next()?, "\"pageIndex\"")?;
    let x: f64 = scalar_json_field(fields.next()?, "\"x\"")?;
    let y: f64 = scalar_json_field(fields.next()?, "\"y\"")?;
    let height: f64 = scalar_json_field(fields.next()?, "\"height\"")?;
    // A caret of vertical text says so after the four.
    let turned = match fields.next() {
        Some(field) => scalar_json_field::<bool>(field, "\"turned\"")?,
        None => false,
    };
    if fields.next().is_some()
        || !x.is_finite()
        || !y.is_finite()
        || !height.is_finite()
        || height <= 0.0
    {
        return None;
    }
    Some(CaretRect { page_index, x, y, height, turned })
}

fn scalar_json_field<T: std::str::FromStr>(field: &str, expected_name: &str) -> Option<T> {
    let (name, value) = field.split_once(':')?;
    if name.trim() != expected_name {
        return None;
    }
    value.trim().parse().ok()
}

struct NativeBodyHit {
    paragraph: BodyParagraph,
    scalar: usize,
    has_page_geometry: bool,
}

fn parse_body_hit(
    response: &str,
    page_index: u32,
) -> Result<Option<NativeBodyHit>, BodyHitTestError> {
    // The pinned native query starts every location result with these scalars.
    // Cell and text-box locations add an owning path, which this API must not edit.
    let invalid = BodyHitTestError::GeometryUnavailable;
    let object = response.trim().strip_prefix('{').and_then(|value| value.strip_suffix('}'))
        .ok_or(invalid)?;
    let mut fields = object.splitn(4, ',');
    let section = fields.next().and_then(|field| scalar_json_field(field, "\"sectionIndex\""))
        .ok_or(invalid)?;
    let paragraph = fields.next().and_then(|field| scalar_json_field(field, "\"paragraphIndex\""))
        .ok_or(invalid)?;
    let scalar = fields.next().and_then(|field| scalar_json_field(field, "\"charOffset\""))
        .ok_or(invalid)?;
    let mut hit = NativeBodyHit {
        paragraph: BodyParagraph { section, paragraph },
        scalar,
        has_page_geometry: false,
    };
    let Some(tail) = fields.next() else {
        return if paragraph == 0 && scalar == 0 { Ok(Some(hit)) } else { Err(invalid) };
    };
    let (key, value) = tail.split_once(':').ok_or(invalid)?;
    match key.trim() {
        "\"parentParaIndex\"" | "\"isField\"" | "\"cellPath\"" | "\"isTextBox\"" => return Ok(None),
        "\"cursorRect\"" => {}
        _ => return Err(invalid),
    }
    let end = value.find('}').ok_or(invalid)? + 1;
    let (geometry, extra) = value.split_at(end);
    if !extra.trim().is_empty() {
        // Some nested shape hits append their cell path after the cursor.
        return Ok(None);
    }
    let caret = parse_body_caret_rect(geometry).ok_or(invalid)?;
    if caret.page_index != page_index {
        return Err(invalid);
    }
    hit.has_page_geometry = true;
    Ok(Some(hit))
}

fn inside_bounds(bounds: BoundingBox, x: f64, y: f64) -> bool {
    x >= bounds.x && x < bounds.x + bounds.width
        && y >= bounds.y && y < bounds.y + bounds.height
}

fn exclude_nonbody_hit(node: &LayerNode, x: f64, y: f64, in_master_page: bool) -> bool {
    match &node.kind {
        LayerNodeKind::Group { children, group_kind, .. } => {
            let blocked = matches!(group_kind,
                GroupKind::Header | GroupKind::Footer | GroupKind::FootnoteArea
                | GroupKind::Table(_) | GroupKind::TableCell(_) | GroupKind::TextBox
            ) || (in_master_page && matches!(group_kind, GroupKind::TextLine(_)));
            if blocked && inside_bounds(node.bounds, x, y) {
                return true;
            }
            let in_master_page = in_master_page || matches!(group_kind, GroupKind::MasterPage);
            children.iter().any(|child| exclude_nonbody_hit(child, x, y, in_master_page))
        }
        LayerNodeKind::ClipRect { clip, child, .. } => {
            inside_bounds(*clip, x, y) && exclude_nonbody_hit(child, x, y, in_master_page)
        }
        LayerNodeKind::Leaf { .. } => false,
    }
}

fn pdf_page_tree_count(bytes: &[u8]) -> Option<usize> {
    // Inspect the pinned writer's own page-tree dictionary, which it writes
    // before page content and font streams. This does not parse imported PDFs.
    let mut lines = bytes.split(|&byte| byte == b'\n').map(<[u8]>::trim_ascii);
    lines.find(|line| *line == b"/Type /Pages")?;
    let count = lines
        .take_while(|line| !line.starts_with(b">>"))
        .find_map(|line| line.strip_prefix(b"/Count "))?;
    std::str::from_utf8(count).ok()?.parse().ok()
}

fn classify_open_failure(bytes: &[u8]) -> OpenDocumentError {
    // The document constructor flattens parser errors to a display string.
    // Consult the typed parser only on failure to recover the caller-facing category.
    match parse_document_with_metadata(bytes) {
        Err(ParseError::EncryptedDocument) => OpenDocumentError::ProtectedDocument,
        Err(ParseError::UnsupportedFormat { .. }) => OpenDocumentError::UnsupportedFormat,
        Err(_) => OpenDocumentError::InvalidDocument,
        Ok(_) => OpenDocumentError::OpenFailed,
    }
}

fn body_paragraph(core: &DocumentCore, target: BodyParagraph) -> Option<&Paragraph> {
    core.document()
        .sections
        .get(target.section)?
        .paragraphs
        .get(target.paragraph)
}

struct ResolvedCellParagraph<'a> {
    cell: &'a Cell,
    paragraph: &'a Paragraph,
    index: usize,
}

impl EngineDocument {
    /// Where each body control code sits and Hangul's name for it, for 보기 > 조판 부호.
    pub(crate) fn control_marks(&self) -> Vec<(TextPosition, &'static str)> {
        use ::rhwp::model::control::FieldType;
        let mut marks = Vec::new();
        for (section, value) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in value.paragraphs.iter().enumerate() {
                let positions = owner.control_text_positions();
                for (control, position) in owner.controls.iter().zip(positions) {
                    let name = match control {
                        Control::SectionDef(_) => "구역 나누기",
                        Control::ColumnDef(_) => "단 정의",
                        Control::Table(_) => "표",
                        Control::Shape(_) => "개체",
                        Control::Picture(_) => "그림",
                        Control::Header(_) => "머리말",
                        Control::Footer(_) => "꼬리말",
                        Control::Footnote(_) => "각주",
                        Control::Endnote(_) => "미주",
                        Control::AutoNumber(_) => "번호",
                        Control::NewNumber(_) => "새 번호",
                        Control::PageNumberPos(_) => "쪽 번호 위치",
                        Control::Bookmark(_) => "책갈피",
                        Control::Hyperlink(_) => "하이퍼링크",
                        Control::PageHide(_) => "감추기",
                        Control::HiddenComment(_) => "숨은 설명",
                        Control::Field(field) if field.field_type == FieldType::ClickHere => "누름틀",
                        Control::Field(field) if field.field_type == FieldType::Memo => "메모",
                        Control::Field(_) => "필드",
                        Control::Equation(_) => "수식",
                        _ => "조판 부호",
                    };
                    let byte = owner.text.char_indices().map(|(byte, _)| byte)
                        .chain(std::iter::once(owner.text.len())).nth(position).unwrap_or(owner.text.len());
                    marks.push((TextPosition { paragraph: BodyParagraph { section, paragraph }, byte }, name));
                }
            }
        }
        marks
    }

    /// Which edges (left, right, top, bottom) of each cell of a body table have a drawn
    /// border line, so the editor can draw borderless edges as Hangul's 투명 선.
    pub(crate) fn table_cell_edges(&self, address: TableAddress) -> Option<Vec<(u16, u16, [bool; 4])>> {
        let table = body_table(&self.core, address)?;
        let fills = &self.core.document().doc_info.border_fills;
        Some(table.cells.iter().map(|cell| {
            let edges = usize::from(cell.border_fill_id).checked_sub(1).and_then(|index| fills.get(index)).map_or(
                [false; 4],
                // `width` is a size index whose 0 is the thinnest drawn line.
                |fill| fill.borders.map(|line| line.line_type != ::rhwp::model::style::BorderLineType::None),
            );
            (cell.row, cell.col, edges)
        }).collect())
    }

    /// Each cell's (row, column, [left, right, top, bottom]) lines of a body table: the line kind as
    /// Hangul numbers it (0 none, 1 실선, 2 파선, 3 점선, … 8 이중선, 9, 10, 11), its width in
    /// hundredths of a millimetre and its colour.
    pub(crate) fn table_cell_lines(&self, address: TableAddress) -> Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>> {
        const WIDTHS: [u16; 16] = [10, 12, 15, 20, 25, 30, 40, 50, 60, 70, 100, 150, 200, 300, 400, 500];
        use ::rhwp::model::style::BorderLineType as Kind;
        let table = body_table(&self.core, address)?;
        let fills = &self.core.document().doc_info.border_fills;
        Some(table.cells.iter().map(|cell| {
            let lines = usize::from(cell.border_fill_id).checked_sub(1).and_then(|index| fills.get(index)).map_or(
                [(0, 0, [0; 3]); 4],
                |fill| fill.borders.map(|line| {
                    let kind = match line.line_type {
                        Kind::None => 0, Kind::Solid => 1, Kind::Dash => 2, Kind::Dot => 3, Kind::DashDot => 4, Kind::DashDotDot => 5,
                        Kind::LongDash => 6, Kind::Circle => 7, Kind::Double => 8, Kind::ThinThickDouble => 9, Kind::ThickThinDouble => 10,
                        Kind::ThinThickThinTriple => 11, _ => 1,
                    };
                    (kind, WIDTHS[usize::from(line.width).min(15)], page_background::rgb(line.color))
                }),
            );
            (cell.row, cell.col, lines)
        }).collect())
    }

    /// The colour of a body table's drawn cell lines when it is not black (a 원고지 is ruled in red or green).
    pub(crate) fn table_line_color(&self, address: TableAddress) -> Option<[u8; 3]> {
        let table = body_table(&self.core, address)?;
        let fills = &self.core.document().doc_info.border_fills;
        let cell = table.cells.first()?;
        let fill = usize::from(cell.border_fill_id).checked_sub(1).and_then(|index| fills.get(index))?;
        let line = fill.borders.iter().find(|line| line.line_type != ::rhwp::model::style::BorderLineType::None)?;
        let color = page_background::rgb(line.color);
        (color != [0, 0, 0]).then_some(color)
    }
}

fn body_table(core: &DocumentCore, address: TableAddress) -> Option<&Table> {
    let anchor = body_paragraph(core, address.anchor)?;
    match anchor.controls.get(address.control)? {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

fn cell_origin(table: &Table, row: u16, column: u16) -> Option<&Cell> {
    if row >= table.row_count || column >= table.col_count {
        return None;
    }
    let cell = table.cells.get(table.cell_index_at(row, column)?)?;
    (cell.row == row && cell.col == column).then_some(cell)
}

fn unmerged_cell(
    table: &Table,
    row: u16,
    column: u16,
) -> Result<(usize, &Cell), EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    // An out-of-bounds column would otherwise alias a cell on the next row.
    if row >= table.row_count || column >= table.col_count {
        return Err(missing);
    }
    let index = table.cell_index_at(row, column).ok_or(missing)?;
    let cell = table.cells.get(index).ok_or(missing)?;
    if cell.row != row || cell.col != column || cell.row_span != 1 || cell.col_span != 1 {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((index, cell))
}

/// The cell the caret types in at `row`, `column`: an unmerged cell, or a merged cell named by
/// its first row and column (Hangul 2024 gives a merged cell the caret as any cell, 12-17). A
/// place a merged cell covers but does not start at is not a cell of its own.
fn caret_cell(table: &Table, row: u16, column: u16) -> Result<(usize, &Cell), EditDocumentError> {
    match unmerged_cell(table, row, column) {
        Err(EditDocumentError::UnsupportedContent) => {
            let index = table.cell_index_at(row, column).ok_or(EditDocumentError::ParagraphNotFound)?;
            let cell = table.cells.get(index).ok_or(EditDocumentError::ParagraphNotFound)?;
            if cell.row != row || cell.col != column {
                return Err(EditDocumentError::UnsupportedContent);
            }
            Ok((index, cell))
        }
        result => result,
    }
}

fn resolve_cell_paragraph(
    core: &DocumentCore,
    target: CellParagraph,
) -> Result<ResolvedCellParagraph<'_>, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let table = body_table(core, target.table).ok_or(missing)?;
    let (index, cell) = unmerged_cell(table, target.row, target.column)?;
    let paragraph = cell.paragraphs.get(target.paragraph).ok_or(missing)?;
    if !paragraph.controls.is_empty() && !only_rubies(paragraph) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(ResolvedCellParagraph { cell, paragraph, index })
}

/// A paragraph whose only controls are 덧말 (Hangul 2024 puts them in cells too, 12-14): its
/// text edits as plain text around them, the core keeping each 덧말 at its place. 글자 겹치기 are
/// taken the same way (Hangul 2024 puts them in cells too, 12-16), and so are 숨은 설명 (12-17).
fn only_rubies(paragraph: &Paragraph) -> bool {
    !paragraph.controls.is_empty()
        && paragraph.controls.iter().all(|control| matches!(control, Control::Ruby(_) | Control::CharOverlap(_) | Control::HiddenComment(_)))
}

/// [`only_rubies`], also taking 각주/미주 marks: Hangul 2024 puts a footnote in a cell or merged
/// cell and types and moves the caret around its mark there as in the body (12-17). The caret,
/// typing and the cell's paragraphs take them; other cell edits keep refusing them.
fn only_inline_marks(paragraph: &Paragraph) -> bool {
    !paragraph.controls.is_empty()
        && paragraph.controls.iter().all(|control| matches!(control,
            Control::Ruby(_) | Control::CharOverlap(_) | Control::Equation(_) | Control::HiddenComment(_) | Control::Footnote(_) | Control::Endnote(_)
                // Objects put in a cell: the core keeps each at its place as text changes beside it.
                | Control::Picture(_) | Control::Shape(_) | Control::Equation(_) | Control::Form(_)) || cell_page_numbers::is_page_number(control))
}

/// A cell paragraph with text around one calculation field, as Hangul's 쉬운 계산식 leaves a cell
/// that already had text. Its text, the field's value included, is read and typed in as Hangul
/// does: text typed at the value's start goes into the field.
fn is_text_with_formula(paragraph: &Paragraph) -> bool {
    use ::rhwp::model::control::FieldType;
    let ([Control::Field(field)], [range]) = (paragraph.controls.as_slice(), paragraph.field_ranges.as_slice()) else {
        return false;
    };
    field.field_type == FieldType::Formula && range.control_idx == 0
        && range.start_char_idx <= range.end_char_idx
        && range.end_char_idx - range.start_char_idx < paragraph.text.chars().count()
        && !has_unmapped_paragraph_metadata(paragraph)
}

/// [`resolve_cell_paragraph`], also taking a paragraph [`is_text_with_formula`] accepts.
fn resolve_typing_cell_paragraph(
    core: &DocumentCore,
    target: CellParagraph,
) -> Result<ResolvedCellParagraph<'_>, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let table = body_table(core, target.table).ok_or(missing)?;
    let (index, cell) = caret_cell(table, target.row, target.column)?;
    let paragraph = cell.paragraphs.get(target.paragraph).ok_or(missing)?;
    // A paragraph whose only controls are fields (a 상호 참조 put in a cell, 12-17) is typed
    // around them too (`cell_fields`).
    if !paragraph.controls.is_empty() && !is_text_with_formula(paragraph) && !only_inline_marks(paragraph)
        && cell_fields::field_spans(paragraph).is_none() && !cell_page_numbers::holds(paragraph)
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(ResolvedCellParagraph { cell, paragraph, index })
}

fn replacement_source<'a>(
    original: &'a str,
    bytes: &Range<usize>,
    replacement: &str,
) -> Result<(&'a str, &'a str), EditDocumentError> {
    let before = original.get(..bytes.start).ok_or(EditDocumentError::InvalidRange)?;
    let selected = original.get(bytes.clone()).ok_or(EditDocumentError::InvalidRange)?;
    // A tab is ordinary text in Hangul; the core stores it as its eight-unit tab character.
    // A line break (Shift+Enter, 강제 줄 나누기) is the core's line-break character inside the paragraph.
    let refused = |ch: char| ch.is_control() && ch != '\t';
    if replacement.chars().any(refused) || selected.chars().any(refused) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((before, selected))
}

fn replace_body_scalars(
    core: &mut DocumentCore,
    target: BodyParagraph,
    scalars: Range<usize>,
    replacement: &str,
) -> Result<(), EditDocumentError> {
    // Text typed over a run that ends where a 덧말 sits stays before it, as in Hangul (12-14:
    // 앞 chosen in 앞漢字뒤 and typed over with Q gives Q漢字뒤).
    let following = if scalars.is_empty() || replacement.is_empty() {
        Vec::new()
    } else {
        body_paragraph(core, target).map(|paragraph| ruby::rubies_at(paragraph, scalars.end)).unwrap_or_default()
    };
    if !scalars.is_empty() {
        core.delete_text_native(target.section, target.paragraph, scalars.start, scalars.len())
            .map_err(|_| EditDocumentError::EditFailed)?;
    }
    if !following.is_empty() {
        core.insert_text_at_caret_native(target.section, target.paragraph, scalars.start, true, replacement)
            .map_err(|_| EditDocumentError::EditFailed)?;
        return ruby::move_rubies(core, target, &following, scalars.start + replacement.chars().count());
    }
    if !replacement.is_empty() {
        // Text typed where a 덧말 sits goes after it: Hangul leaves the caret after the 덧말 it
        // puts in, and the paragraph text has one position for both sides of it.
        let after_ruby = body_paragraph(core, target).is_some_and(|paragraph| {
            paragraph.controls.iter().zip(paragraph.control_text_positions())
                .any(|(control, position)| matches!(control, Control::Ruby(_)) && position == scalars.start)
        });
        core.insert_text_at_caret_native(target.section, target.paragraph, scalars.start, after_ruby, replacement)
            .map_err(|_| EditDocumentError::EditFailed)?;
    }
    Ok(())
}

fn require_body_text(core: &DocumentCore, target: BodyParagraph, expected: &str) -> Result<(), EditDocumentError> {
    if body_paragraph(core, target).is_some_and(|paragraph| paragraph.text == expected) {
        Ok(())
    } else {
        Err(EditDocumentError::EditFailed)
    }
}

struct BodyReplacementPlan {
    target: BodyParagraph,
    scalar_ranges: Vec<Range<usize>>,
    expected: String,
}

impl BodyReplacementPlan {
    fn prepare(
        target: BodyParagraph,
        original: &str,
        ordered: &[&TextRange],
        replacement: &str,
    ) -> Result<Option<Self>, EditDocumentError> {
        let invalid = EditDocumentError::InvalidRange;
        let mut previous_byte = original.len();
        let mut previous_scalar = original.chars().count();
        let mut edits = Vec::new();
        for range in ordered {
            let bytes = &range.bytes;
            if bytes.is_empty() {
                return Err(invalid);
            }
            let selected = original.get(bytes.clone()).ok_or(invalid)?;
            // Descending ranges leave a gap to the previous original range.
            // Slicing the gap rejects overlaps and visits each scalar only once.
            let gap = original.get(bytes.end..previous_byte).ok_or(invalid)?;
            let end = previous_scalar - gap.chars().count();
            let start = end - selected.chars().count();
            previous_byte = bytes.start;
            previous_scalar = start;
            if selected != replacement {
                edits.push((bytes, start..end));
            }
        }
        if edits.is_empty() {
            return Ok(None);
        }

        let mut expected = String::with_capacity(original.len());
        let mut cursor = 0;
        for (bytes, _) in edits.iter().rev() {
            expected.push_str(&original[cursor..bytes.start]);
            expected.push_str(replacement);
            cursor = bytes.end;
        }
        expected.push_str(&original[cursor..]);
        let scalar_ranges = edits.into_iter().map(|(_, range)| range).collect();
        Ok(Some(Self { target, scalar_ranges, expected }))
    }

    fn apply(self, core: &mut DocumentCore, replacement: &str) -> Result<(), EditDocumentError> {
        for scalars in self.scalar_ranges {
            replace_body_scalars(core, self.target, scalars, replacement)?;
        }
        require_body_text(core, self.target, &self.expected)
    }
}

fn editable_paragraph(core: &DocumentCore, target: BodyParagraph) -> Result<&Paragraph, EditDocumentError> {
    let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
    supports_body_text_edit(paragraph).then_some(paragraph).ok_or(EditDocumentError::UnsupportedContent)
}

/// Typing also works in a paragraph holding fields (누름틀, 메모, 교정 부호) when the edit stays
/// clear of every field: the core's own text edits move the field marks with the text. An
/// edit that touches a field's span or its ends is still refused, as are other controls.
fn typable_paragraph<'a>(
    core: &'a DocumentCore, target: BodyParagraph, bytes: &Range<usize>,
) -> Result<&'a Paragraph, EditDocumentError> {
    let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
    if supports_body_text_edit(paragraph) {
        return Ok(paragraph);
    }
    if table_first_paragraph(paragraph) && !has_unmapped_paragraph_metadata(paragraph) {
        return Ok(paragraph);
    }
    // Text before a table in its paragraph (typed in front of it, as Hangul 2024 allows, or in a
    // Hangul document) takes typing too, on either side of the table but not across it.
    if let Some(table_at) = single_table_position(paragraph).filter(|_| !has_unmapped_paragraph_metadata(paragraph)) {
        let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
        let (Some(start), Some(end)) = (scalar(bytes.start), scalar(bytes.end)) else {
            return Err(EditDocumentError::InvalidRange);
        };
        if !(start < table_at && end > table_at) {
            return Ok(paragraph);
        }
    }
    let only_fields = paragraph.controls.iter().all(|control| {
        // A 숨은 설명 takes no room on the line: text is typed beside it as beside a 글자 겹치기.
        matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Field(_) | Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::Equation(_)
            | Control::HiddenComment(_) | Control::AutoNumber(_))
    });
    let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
    let (Some(start), Some(end)) = (scalar(bytes.start), scalar(bytes.end)) else {
        return Err(EditDocumentError::InvalidRange);
    };
    // Keep one character of distance from each field so the core never has to decide
    // whether new text belongs inside or outside it.
    let clear = paragraph.field_ranges.iter().all(|field| end < field.start_char_idx || start > field.end_char_idx
        // The text a memo is over is typed in as any other, inside it.
        || (start > field.start_char_idx && end < field.end_char_idx && paragraph.controls.get(field.control_idx).is_some_and(memos::is_memo_control)));
    (only_fields && clear && form_objects::edit_keeps_forms(paragraph, start, end) && !has_unmapped_beside_field_ends(paragraph)).then_some(paragraph)
        .ok_or(EditDocumentError::UnsupportedContent)
}

fn structurally_editable_paragraph(
    core: &DocumentCore,
    target: BodyParagraph,
) -> Result<&Paragraph, EditDocumentError> {
    let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
    supports_plain_body_edit(paragraph).then_some(paragraph).ok_or(EditDocumentError::UnsupportedContent)
}

/// A paragraph that 글자 모양, 문단 모양 and 스타일 change: plain, or with objects beside its text. The
/// edits compare the whole section with what it should become, so the objects stay as they are.
fn formattable_paragraph(core: &DocumentCore, target: BodyParagraph) -> Result<&Paragraph, EditDocumentError> {
    structurally_editable_paragraph(core, target).or_else(|_| body_objects::with_objects(core, target))
}

/// A paragraph that is plain apart from inline 누름틀, links, memos or form objects. Formatting
/// and joining work on it; the core keeps each of those marks with its text.
fn marked_paragraph(core: &DocumentCore, target: BodyParagraph) -> Result<&Paragraph, EditDocumentError> {
    match structurally_editable_paragraph(core, target) {
        Err(EditDocumentError::UnsupportedContent) => {
            let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
            let marked = paragraph.controls.iter().all(|control| {
                matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Field(_) | Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::AutoNumber(_) | Control::Equation(_))
            }) && !has_unmapped_beside_field_ends(paragraph) && !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t');
            marked.then_some(paragraph).ok_or(EditDocumentError::UnsupportedContent)
        }
        other => other,
    }
}

fn inline_mark_count(paragraph: &Paragraph) -> (usize, usize) {
    (paragraph.controls.iter().filter(|control| matches!(control, Control::Field(_) | Control::Form(_) | Control::NewNumber(_) | Control::Ruby(_) | Control::CharOverlap(_) | Control::AutoNumber(_) | Control::Equation(_))).count(), paragraph.field_ranges.len())
}

impl EngineDocument {
    /// Whether body paragraph `target` begins with a table (nothing but section settings before
    /// it), where Hangul 2024 has a caret place on each side of the table.
    pub(crate) fn paragraph_starts_with_table(&self, target: BodyParagraph) -> bool {
        body_paragraph(&self.core, target).is_some_and(table_first_paragraph)
    }

    /// Text typed with the caret in front of the table that begins paragraph `target`: it goes
    /// before the table in the same paragraph, as in Hangul 2024 (12-22: X typed at the start
    /// of a document that begins with a table reads X, then the table). Typing after the table
    /// stays a plain replacement at the paragraph's start.
    pub(crate) fn type_before_table(&mut self, target: BodyParagraph, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if text.is_empty() || text.chars().any(|ch| ch.is_control() && ch != '\t') {
            return Err(InvalidRange);
        }
        let paragraph = body_paragraph(&self.core, target).ok_or(InvalidRange)?;
        if !table_first_paragraph(paragraph) {
            return Err(UnsupportedContent);
        }
        let expected = format!("{text}{}", paragraph.text);
        let scalars = text.chars().count();
        self.atomic_edit(|core| {
            core.insert_text_at_caret_native(target.section, target.paragraph, 0, false, text).map_err(|_| EditFailed)?;
            let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
            let table_after_text = paragraph.controls.iter().zip(paragraph.control_text_positions())
                .any(|(control, position)| matches!(control, Control::Table(_)) && position == scalars);
            (paragraph.text == expected && table_after_text).then_some(()).ok_or(EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: Some(TextPosition { paragraph: target, byte: text.len() }) })
    }
}

/// The paragraph a table sits in: one table before all of its text and no other content
/// control. As in Hangul, the caret and typing go after the table there.
fn table_first_paragraph(paragraph: &Paragraph) -> bool {
    paragraph.field_ranges.is_empty()
        && paragraph.controls.iter().filter(|control| matches!(control, Control::Table(_))).count() == 1
        && paragraph.controls.iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Table(_)))
        && paragraph.controls.iter().zip(paragraph.control_text_positions())
            .all(|(control, position)| !matches!(control, Control::Table(_)) || position == 0)
}

/// Where the one table of a paragraph with no other content control and no fields stands, as a
/// text position.
fn single_table_position(paragraph: &Paragraph) -> Option<usize> {
    if !paragraph.field_ranges.is_empty()
        || !paragraph.controls.iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Table(_)))
    {
        return None;
    }
    let mut tables = paragraph.controls.iter().zip(paragraph.control_text_positions())
        .filter(|(control, _)| matches!(control, Control::Table(_)));
    let (_, position) = tables.next()?;
    tables.next().is_none().then_some(position)
}

fn supports_body_text_edit(paragraph: &Paragraph) -> bool {
    paragraph.field_ranges.is_empty()
        && paragraph.controls.iter().all(|control| {
            matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))
        })
}

fn supports_plain_body_edit(paragraph: &Paragraph) -> bool {
    supports_body_text_edit(paragraph)
        && !has_unmapped_annotations(paragraph)
        && !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n')
}

fn character_shapes_match(
    core: &DocumentCore,
    paragraph: &Paragraph,
    range: Range<usize>,
    matches: &impl Fn(&CharShape) -> Result<bool, EditDocumentError>,
) -> Result<bool, EditDocumentError> {
    character_shape_ids_match(core, paragraph, range, |_, shape| matches(shape))
}

fn character_shape_ids_match(
    core: &DocumentCore,
    paragraph: &Paragraph,
    range: Range<usize>,
    mut matches: impl FnMut(u32, &CharShape) -> Result<bool, EditDocumentError>,
) -> Result<bool, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let offsets = &paragraph.char_offsets;
    let start = *offsets.get(range.start).ok_or(unsupported)?;
    // The range ends where its last character ends, not where the next one starts: a field's
    // end mark (a link, a 누름틀) between them would otherwise count as part of the range.
    let last_index = range.end.checked_sub(1).ok_or(unsupported)?;
    let last = paragraph.text.chars().nth(last_index).ok_or(unsupported)?;
    let end = offsets.get(last_index).ok_or(unsupported)?.checked_add(last.len_utf16() as u32).ok_or(unsupported)?;
    if start >= end || !paragraph.char_shapes.is_sorted_by_key(|shape| shape.start_pos) {
        return Err(unsupported);
    }

    // The first shape applies before its recorded position as well. Read the
    // shape at the selection start, then check only transitions within it.
    let initial = paragraph.char_shape_id_at(range.start).unwrap_or(0);
    let shapes = &paragraph.char_shapes;
    let transitions = shapes.iter().enumerate()
        .filter(|(index, shape)| {
            shape.start_pos > start && shape.start_pos < end
                && shapes.get(index + 1).is_none_or(|next| next.start_pos > shape.start_pos)
        })
        .map(|(_, shape)| shape.char_shape_id);
    std::iter::once(initial).chain(transitions).try_fold(true, |all_match, id| {
        let shape = character_shape(core, id).ok_or(unsupported)?;
        Ok(matches(id, shape)? && all_match)
    })
}

fn character_shape(core: &DocumentCore, shape_id: u32) -> Option<&CharShape> {
    core.document().doc_info.char_shapes.get(shape_id as usize)
}

fn body_script(shape: &CharShape) -> Option<crate::BodyScript> {
    match (shape.superscript, shape.subscript) {
        (false, false) => Some(crate::BodyScript::Normal),
        (true, false) => Some(crate::BodyScript::Superscript),
        (false, true) => Some(crate::BodyScript::Subscript),
        (true, true) => None,
    }
}

fn simple_strike(shape: &CharShape) -> Option<bool> {
    let hwp_style = (shape.attr >> 18) & 0b111;
    // Preserve noncanonical or complex line declarations instead of normalizing them.
    if shape.strike_shape != 0 || shape.strike_color != 0
        || (shape.raw_data.is_some() && hwp_style != if shape.strikethrough { 2 } else { 0 })
    {
        return None;
    }
    Some(shape.strikethrough)
}

fn shape_underline(shape: &CharShape) -> BodyUnderline {
    // HWP type 2 is reserved. rhwp normalizes it to None but keeps the raw record.
    if shape.raw_data.is_some() && (shape.attr >> 2) & 0b11 == 2 {
        return BodyUnderline::Other;
    }
    rendered_underline(shape.underline_type, shape.underline_shape, shape.underline_color)
}

fn rendered_underline(kind: UnderlineType, line: u8, color: u32) -> BodyUnderline {
    match (kind, line, color) {
        (UnderlineType::None, ..) => BodyUnderline::Off,
        (UnderlineType::Bottom, 0, 0) => BodyUnderline::Single,
        _ => BodyUnderline::Other,
    }
}

fn character_format_from_flags(bold: bool, italic: bool) -> BodyCharacterFormat {
    BodyCharacterFormat {
        weight: if bold { FontWeight::Bold } else { FontWeight::Regular },
        slant: if italic { FontSlant::Italic } else { FontSlant::Upright },
    }
}

/// A paragraph whose only extra content is one 누름틀 or point memos: its hit offsets are the
/// caret offsets, since neither counts as a logical character the way a note does.
fn clickable_annotated_paragraph(paragraph: &Paragraph) -> bool {
    let no_notes = !paragraph.controls.iter().any(|control| matches!(control, Control::Footnote(_) | Control::Endnote(_)));
    !has_unmapped_beside_field_ends(paragraph)
        && (fields::supports_body_caret(paragraph) || form_objects::supports_body_caret(paragraph) || (no_notes && page_number_field::supports_body_caret(paragraph)) || (no_notes && notes::supports_body_caret(paragraph)))
}

fn has_unmapped_annotations(paragraph: &Paragraph) -> bool {
    !paragraph.field_ranges.is_empty() || has_unmapped_paragraph_metadata(paragraph)
}

fn has_unmapped_paragraph_metadata(paragraph: &Paragraph) -> bool {
    !paragraph.orphan_field_ends.is_empty() || has_unmapped_beside_field_ends(paragraph)
}

/// [`has_unmapped_paragraph_metadata`] apart from the ends of fields begun in paragraphs before
/// (a memo over several paragraphs), which the core moves with the text.
fn has_unmapped_beside_field_ends(paragraph: &Paragraph) -> bool {
    // The ten standard header bytes contain counters and the paragraph instance ID.
    // Nonzero trailing bytes can describe revision metadata that a join would discard.
    let extended_revision = paragraph
        .raw_header_extra
        .get(10..)
        .is_some_and(|extension| extension.iter().any(|&byte| byte != 0));
    !paragraph.range_tags.is_empty()
        || (paragraph.title_marks.iter().any(|mark| mark.char_idx != 0) && !title_marks_follow_text(paragraph))
        || !paragraph.markpen_marks.is_empty()
        || extended_revision
}

/// 차례 표식 in the middle of a paragraph, as joining a marked paragraph onto the one before
/// leaves them (Hangul keeps them there too). The core moves them with the text in a paragraph
/// of plain text, where each mark's hidden slot is the only gap before its character; with
/// fields or objects beside them their place is not mapped.
fn title_marks_follow_text(paragraph: &Paragraph) -> bool {
    paragraph.field_ranges.is_empty()
        && paragraph.orphan_field_ends.is_empty()
        && paragraph.controls.iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
        && paragraph.char_offsets.len() == paragraph.text.chars().count()
        && paragraph.title_marks.iter().filter(|mark| mark.char_idx != 0).all(|mark| {
            mark.char_idx >= paragraph.char_offsets.len() || paragraph.title_marks_alone_before(mark.char_idx) > 0
        })
}

fn page_rect(bounds: BoundingBox) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
    }
}

fn intersect_rects(a: Rect, b: Rect) -> Option<Rect> {
    let (a_right, a_bottom) = (a.x + a.width, a.y + a.height);
    let (b_right, b_bottom) = (b.x + b.width, b.y + b.height);
    if ![a.x, a.y, a_right, a_bottom, b.x, b.y, b_right, b_bottom]
        .into_iter()
        .all(f64::is_finite)
    {
        return None;
    }
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let width = a_right.min(b_right) - x;
    let height = a_bottom.min(b_bottom) - y;
    (width > 0.0 && height > 0.0).then_some(Rect { x, y, width, height })
}

fn collect_table_cells(
    core: &DocumentCore,
    node: &RenderNode,
    table_node: &TableNode,
    page: &mut Page,
    clip: Rect,
) {
    let (Some(section), Some(paragraph), Some(control), None) = (
        table_node.section_index,
        table_node.para_index,
        table_node.control_index,
        &table_node.cell_context,
    ) else {
        return;
    };
    let table = TableAddress {
        anchor: BodyParagraph { section, paragraph },
        control,
    };
    let Some(model) = body_table(core, table) else {
        return;
    };
    // 표 자체의 무늬 (표/셀 속성의 배경 탭, Hangul 2024 keeps it on the table's own border fill):
    // the engine puts one box behind the cells. Its face colour and lines show wherever a cell has
    // no colour of its own.
    let own_pattern = node.children.iter().find_map(|child| match &child.node_type {
        RenderNodeType::Rectangle(rectangle) if child.visible
            && (child.bbox.width - node.bbox.width).abs() <= 1.0 && (child.bbox.height - node.bbox.height).abs() <= 1.0 =>
        {
            rectangle.style.pattern.filter(|pattern| (1..=6).contains(&pattern.pattern_type) && pattern.pattern_color >> 24 == 0)
        }
        _ => None,
    });
    if let Some(pattern) = own_pattern {
        let ink = page_background::rgb(pattern.pattern_color);
        let face = (pattern.background_color >> 24 == 0).then(|| page_background::rgb(pattern.background_color));
        let coloured = |row: u16, col: u16| model.cell_index_at(row, col).and_then(|index| model.cells.get(index))
            .is_some_and(|cell| cell_fill::visible_solid_color(core, cell.border_fill_id).is_some());
        if model.cells.iter().any(|cell| coloured(cell.row, cell.col)) {
            for child in &node.children {
                let RenderNodeType::TableCell(cell) = &child.node_type else { continue };
                if !child.visible || child.editor_only || coloured(cell.row, cell.col) {
                    continue;
                }
                if let Some(bounds) = intersect_rects(page_rect(child.bbox), clip) {
                    if let Some(face) = face {
                        page.cell_backgrounds.push((bounds, face));
                    }
                    page.paragraph_patterns.push((bounds, pattern.pattern_type as u8, ink));
                }
            }
        } else if let Some(bounds) = intersect_rects(page_rect(node.bbox), clip) {
            if let Some(face) = face {
                page.cell_backgrounds.push((bounds, face));
            }
            page.paragraph_patterns.push((bounds, pattern.pattern_type as u8, ink));
        }
    }
    for child in &node.children {
        let RenderNodeType::TableCell(cell) = &child.node_type else {
            continue;
        };
        let merged = cell.row_span != 1 || cell.col_span != 1;
        // The part of a merged cell a page cuts off is drawn on each page it reaches, and Hangul
        // 2024 puts the caret in the part on the later page too (12-17: a cell merged over rows
        // 31-51 of a 60-row table with 40 paragraphs shows 줄0-줄15 on page 1 and 줄16-줄39 on
        // page 2, and the caret moves on into them): each part is a region of that page, the
        // caret query naming the page its text is on.
        if !child.visible || child.editor_only || (cell.page_fragment && !merged) {
            continue;
        }
        if merged {
            let Some(index) = model.cell_index_at(cell.row, cell.col) else { continue };
            let Some(source) = model.cells.get(index) else { continue };
            if source.cell_protect() || (source.row, source.col) != (cell.row, cell.col)
                || (source.row_span, source.col_span) != (cell.row_span, cell.col_span)
                || cell.model_cell_index.is_some_and(|candidate| candidate as usize != index)
                || !cell_geometry::is_direct_cell_owner_on_page(core, table, model, index, page.index)
            {
                continue;
            }
            if let Some(bounds) = intersect_rects(page_rect(child.bbox), clip) {
                page.merged_cells.push(TableCellRegion { table, row: cell.row, column: cell.col, bounds });
            }
            continue;
        }
        let Ok((model_index, _)) = unmerged_cell(model, cell.row, cell.col) else {
            continue;
        };
        if cell.model_cell_index.is_some_and(|index| index as usize != model_index)
            || !cell_geometry::is_direct_cell_owner_on_page(core, table, model, model_index, page.index)
        {
            continue;
        }
        if let Some(bounds) = intersect_rects(page_rect(child.bbox), clip) {
            if model.zones.is_empty() {
                let id = model.cells[model_index].border_fill_id;
                if let Some(color) = cell_fill::visible_solid_color(core, id) {
                    page.cell_backgrounds.push((bounds, color));
                }
            }
            page.table_cells.push(TableCellRegion {
                table,
                row: cell.row,
                column: cell.col,
                bounds,
            });
        }
    }
}

fn collect_preview(
    node: &RenderNode, core: &DocumentCore, page: &mut Page, mut hit_clip: Option<Rect>,
    include_content: bool, picture_budget: &mut usize,
) {
    if !node.visible || node.editor_only {
        return;
    }
    let mut story = None;
    let mut rotated_story = None;
    match &node.node_type {
        // Vertical text comes one character per run, each in its place in the column.
        RenderNodeType::TextRun(run) if include_content && (run.rotation == 0.0 || run.is_vertical) => {
            // The engine marks the places of objects with U+FFFC, of no width: they are no letters.
            let shown = run.display_or_text();
            let letters = shown.contains('\u{FFFC}').then(|| shown.replace('\u{FFFC}', ""));
            let text = letters.as_deref().unwrap_or(shown);
            if let Some(overlap) = run.char_overlap.as_ref().filter(|_| !run.text.is_empty() && page.simple_shapes.len() < 4096) {
                // 글자 겹치기: its shape under the letters, each letter where Hangul draws it.
                char_overlap::collect_page_items(node, run, overlap, page);
            } else if !text.is_empty() {
                let format = character_format_from_flags(run.style.bold, run.style.italic);
                let base = PageTextRun {
                    text: text.to_owned(),
                    bounds: page_rect(node.bbox),
                    baseline_y: node.bbox.y + run.baseline,
                    font_family: run.style.font_family.clone(),
                    font_size: run.style.font_size,
                    font_weight: format.weight,
                    font_slant: format.slant,
                    underline: match rendered_underline(run.style.underline, run.style.underline_shape, run.style.underline_color) {
                        // A solid line in the text's own colour (a link) is drawn with the text.
                        BodyUnderline::Other if run.style.underline == UnderlineType::Bottom && run.style.underline_shape == 0
                            && run.style.underline_color == run.style.color => BodyUnderline::Single,
                        other => other,
                    },
                    color: page_background::rgb(run.style.color),
                    // 형광펜: white or an unset shade is no highlight.
                    highlight: (run.style.shade_color >> 24 == 0 && run.style.shade_color & 0x00FF_FFFF != 0x00FF_FFFF).then(|| page_background::rgb(run.style.shade_color)),
                    letter_spacing: run.style.letter_spacing,
                    width_ratio: if run.style.ratio > 0.0 { run.style.ratio } else { 1.0 },
                    effects: run_effects::of_run(node, run, text),
                };
                // 글자 격자: each character stands where the engine puts it (its pitches).
                if run.style.char_grid.is_some() && !text.contains('\t') {
                    page.text.extend(run_effects::keep_whole(split_on_char_grid(base.clone(), &run.style), &base));
                } else {
                    page.text.extend(run_effects::keep_whole(split_at_tabs(base.clone(), &run.style.tab_leaders), &base));
                }
            }
        }
        RenderNodeType::FootnoteMarker(marker) if include_content && !marker.text.is_empty() => {
            page.note_marks.push(run_effects::note_mark(node, marker));
        }
        RenderNodeType::Table(table) => {
            if include_content {
                page.tables.push(page_rect(node.bbox));
            }
            if let Some(clip) = hit_clip.take() {
                collect_table_cells(core, node, table, page, clip);
            }
        }
        RenderNodeType::RawSvg(raw) if include_content => {
            if let Some(preview) = (page.ole_previews.len() < 32).then(|| ole_object::page_ole_preview(core, node, raw)).flatten() {
                page.ole_previews.push(preview);
            }
        }
        RenderNodeType::Image(image) if include_content => {
            if image.bullet {
                // A paragraph head, so it is painted wherever its line is, cells included.
                if let Some(picture) = pictures::preview_bullet_picture(core, node, image, hit_clip.unwrap_or(page.size), picture_budget) {
                    page.bullet_pictures.push(picture);
                }
            } else if let Some(picture) = hit_clip.filter(|_| page.pictures.len() < 32).and_then(|clip| {
                pictures::preview_picture(core, node, image, clip, picture_budget)
            }) {
                page.pictures.push(picture);
            }
        }
        RenderNodeType::Rectangle(rectangle) if include_content => {
            if let Some(text_box) = hit_clip.and_then(|clip| objects::preview_text_box(core, node, rectangle, clip)) {
                if text_box.restorable_selection {
                    story = Some((page.text_boxes.len(), page.text.len()));
                }
                page.text_boxes.push(text_box);
            } else if let Some(rotated) = hit_clip.and_then(|clip| objects::preview_rotated_text_box(core, node, rectangle, clip)) {
                // A one-paragraph rotated box proves its runs like an unrotated box, inside its
                // unrotated frame, so a restored caret can be placed on them.
                if rotated.story_paragraphs == Some(1) {
                    rotated_story = Some((page.rotated_text_boxes.len(), page.text.len()));
                }
                page.rotated_text_boxes.push(rotated);
            }
        }
        RenderNodeType::Ellipse(ellipse) if include_content => {
            let plain = ellipse.section_index.is_some() && !ellipse.transform.has_transform() && ellipse.cell_index.is_none()
                && ellipse.gradient.is_none() && ellipse.style.pattern.is_none() && ellipse.style.opacity == 1.0;
            if let Some(clip) = hit_clip.filter(|_| plain && page.simple_shape_owners.iter().flatten().count() < 64) {
                let bounds = page_rect(node.bbox);
                let inside = bounds.x >= clip.x && bounds.y >= clip.y
                    && bounds.x + bounds.width <= clip.x + clip.width && bounds.y + bounds.height <= clip.y + clip.height;
                if inside {
                    page.simple_shape_owners.push(shape_owner(ellipse.section_index, ellipse.para_index, ellipse.control_index));
                    let solid = |color: u32| (color >> 24 == 0).then(|| page_background::rgb(color));
                    page.simple_shapes.push(crate::PageSimpleShape::Ellipse {
                        bounds,
                        fill: ellipse.style.fill_color.and_then(solid),
                        stroke: ellipse.style.stroke_color.and_then(solid).filter(|_| ellipse.style.stroke_width > 0.0)
                            .map(|color| (color, ellipse.style.stroke_width)),
                    });
                }
            }
        }
        RenderNodeType::Line(line) if include_content => {
            let plain = line.section_index.is_some() && !line.transform.has_transform() && line.cell_index.is_none()
                && line.style.color >> 24 == 0 && line.style.width > 0.0;
            if let Some(clip) = hit_clip.filter(|_| plain && page.simple_shape_owners.iter().flatten().count() < 64) {
                let inside = |x: f64, y: f64| x >= clip.x && y >= clip.y && x <= clip.x + clip.width && y <= clip.y + clip.height;
                if inside(line.x1, line.y1) && inside(line.x2, line.y2) {
                    page.simple_shape_owners.push(shape_owner(line.section_index, line.para_index, line.control_index));
                    page.simple_shapes.push(crate::PageSimpleShape::Line {
                        from: (line.x1, line.y1), to: (line.x2, line.y2),
                        color: page_background::rgb(line.style.color), width: line.style.width,
                    });
                }
            }
        }
        RenderNodeType::Path(path) if include_content => {
            let plain = path.section_index.is_some() && !path.transform.has_transform() && path.cell_index.is_none()
                && path.gradient.is_none() && path.style.pattern.is_none() && path.style.opacity == 1.0
                && path.connector_endpoints.is_none();
            if let Some(clip) = hit_clip.filter(|_| plain && page.simple_shape_owners.iter().flatten().count() < 64) {
                let (points, closed) = flatten_path(&path.commands);
                let inside = points.iter().all(|&(x, y)| {
                    x >= clip.x && y >= clip.y && x <= clip.x + clip.width && y <= clip.y + clip.height
                });
                if inside && points.len() >= 2 && points.len() <= 4096 {
                    page.simple_shape_owners.push(shape_owner(path.section_index, path.para_index, path.control_index));
                    let solid = |color: u32| (color >> 24 == 0).then(|| page_background::rgb(color));
                    page.simple_shapes.push(crate::PageSimpleShape::Path {
                        points, closed,
                        fill: path.style.fill_color.and_then(solid).filter(|_| closed),
                        stroke: path.style.stroke_color.and_then(solid).filter(|_| path.style.stroke_width > 0.0)
                            .map(|color| (color, path.style.stroke_width)),
                    });
                }
            }
        }
        RenderNodeType::Equation(equation) if include_content => {
            if let Some(equation) = hit_clip.and_then(|clip| objects::preview_equation(core, node, equation, clip)) {
                page.equations.push(equation);
            }
        }
        // 글자 테두리/배경 and 형광펜: the engine puts a run's background box and its border sides
        // in the text line, around the run.
        RenderNodeType::TextLine(_) if include_content => {
            run_effects::enter_line(node);
            // Table cells, boxes, notes and headers have no hit area, but their boxes show too.
            {
                let clip = hit_clip.unwrap_or(page.size);
                for child in &node.children {
                    if !child.visible || child.editor_only {
                        continue;
                    }
                    match &child.node_type {
                        RenderNodeType::Rectangle(rectangle) if rectangle.section_index.is_none()
                            && rectangle.gradient.is_none() && rectangle.style.stroke_color.is_none() =>
                        {
                            if let (Some(color), Some(bounds)) = (rectangle.style.fill_color, intersect_rects(clip, page_rect(child.bbox))) {
                                if color >> 24 == 0 {
                                    page.paragraph_backgrounds.push((bounds, page_background::rgb(color)));
                                }
                            }
                            if let (Some(pattern), Some(bounds)) = (rectangle.style.pattern, intersect_rects(clip, page_rect(child.bbox))) {
                                if (1..=6).contains(&pattern.pattern_type) && pattern.pattern_color >> 24 == 0 {
                                    page.paragraph_patterns.push((bounds, pattern.pattern_type as u8, page_background::rgb(pattern.pattern_color)));
                                }
                            }
                        }
                        RenderNodeType::Line(_) => {
                            if let Some(rule) = page_rule(child) {
                                if page.rules.len() < 1024 {
                                    page.rules.push(rule);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        RenderNodeType::Body { clip_rect: Some(clip) } => {
            hit_clip = hit_clip.and_then(|bounds| intersect_rects(bounds, page_rect(*clip)));
            // 단 구분선: the engine puts them straight in the body as vertical lines owned by no
            // shape control.
            if include_content {
                for child in &node.children {
                    if let Some(rule) = page_rule(child).filter(|rule| rule.from.0 == rule.to.0) {
                        if page.rules.len() < 256 {
                            page.rules.push(rule);
                        }
                    }
                }
            }
        }
        RenderNodeType::Column(_) if include_content => {
            if let Some(clip) = hit_clip {
                // The sides of a paragraph border that is not one plain rectangle: dashed,
                // double or with sides of their own.
                for child in &node.children {
                    let inside = |x: f64, y: f64| x >= clip.x - 1.0 && y >= clip.y - 1.0
                        && x <= clip.x + clip.width + 1.0 && y <= clip.y + clip.height + 1.0;
                    if let Some(rule) = page_rule(child).filter(|rule| inside(rule.from.0, rule.from.1) && inside(rule.to.0, rule.to.1)) {
                        if page.rules.len() < 256 {
                            page.rules.push(rule);
                        }
                    }
                }
                for child in &node.children {
                    let RenderNodeType::Rectangle(rectangle) = &child.node_type else { continue };
                    if !child.visible || child.editor_only || rectangle.section_index.is_some()
                        || child.layer.is_some() || rectangle.gradient.is_some()
                        || rectangle.corner_radius != 0.0
                    {
                        continue;
                    }
                    if let (Some(color), Some(bounds)) = (rectangle.style.fill_color, intersect_rects(clip, page_rect(child.bbox))) {
                        page.paragraph_backgrounds.push((bounds, page_background::rgb(color)));
                    }
                    if let (Some(pattern), Some(bounds)) = (rectangle.style.pattern, intersect_rects(clip, page_rect(child.bbox))) {
                        if (1..=6).contains(&pattern.pattern_type) && pattern.pattern_color >> 24 == 0 {
                            page.paragraph_patterns.push((bounds, pattern.pattern_type as u8, page_background::rgb(pattern.pattern_color)));
                        }
                    }
                    let bounds = page_rect(child.bbox);
                    if let Some(color) = rectangle.style.stroke_color.filter(|_| {
                        // Inside the clip, which the engine widens to the box itself when the box
                        // reaches past the body (MS 워드 테두리 간격): its edges may then differ
                        // from the box's in the last bits.
                        rectangle.style.stroke_width > 0.0
                            && intersect_rects(clip, bounds).is_some_and(|inside| {
                                (inside.x - bounds.x).abs() < 0.01 && (inside.y - bounds.y).abs() < 0.01
                                    && (inside.width - bounds.width).abs() < 0.01 && (inside.height - bounds.height).abs() < 0.01
                            })
                    }) {
                        page.paragraph_borders.push((bounds, page_background::rgb(color), rectangle.style.stroke_width));
                    }
                }
            }
        }
        RenderNodeType::TableCell(_) => {
            // The boxes of bordered paragraphs in a cell (the engine puts them straight in the
            // cell), cut at the cell's edges as Hangul 2024 cuts them (12-18, MS 워드 호환).
            // Their fills too, in the same box (12-18 page images of a 한글 문서 and an MS 워드
            // 호환 문서: the fill runs between the box's lines and stops at the cell's edges);
            // the cell's own background is the rectangle as large as the cell.
            if include_content {
                let cell = page_rect(node.bbox);
                for child in &node.children {
                    let RenderNodeType::Rectangle(rectangle) = &child.node_type else { continue };
                    if !child.visible || child.editor_only || child.layer.is_some()
                        || rectangle.corner_radius != 0.0 || rectangle.section_index.is_some()
                    {
                        continue;
                    }
                    let Some(bounds) = intersect_rects(cell, page_rect(child.bbox)) else { continue };
                    let cell_background = [child.bbox.x - node.bbox.x, child.bbox.y - node.bbox.y,
                        child.bbox.width - node.bbox.width, child.bbox.height - node.bbox.height]
                        .iter().all(|difference| difference.abs() < 0.01);
                    if !cell_background && rectangle.gradient.is_none() {
                        if let Some(color) = rectangle.style.fill_color.filter(|color| color >> 24 == 0) {
                            page.paragraph_backgrounds.push((bounds, page_background::rgb(color)));
                        }
                        if let Some(pattern) = rectangle.style.pattern {
                            if (1..=6).contains(&pattern.pattern_type) && pattern.pattern_color >> 24 == 0 {
                                page.paragraph_patterns.push((bounds, pattern.pattern_type as u8, page_background::rgb(pattern.pattern_color)));
                            }
                        }
                    }
                    if let Some(color) = rectangle.style.stroke_color.filter(|_| rectangle.style.stroke_width > 0.0) {
                        page.paragraph_borders.push((bounds, page_background::rgb(color), rectangle.style.stroke_width));
                    }
                }
            }
            hit_clip = None;
        }
        RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::FootnoteArea => {
            // The boxes of bordered paragraphs in a header, a footer or a note (the engine puts
            // them straight in the story's area, 12-19 '머리말·주석의 상자'): fills and boxes
            // anywhere on the page, as Hangul 2024 draws a box past the story's area; the sides
            // of other boxes (dashed or partial) and a note area's separator too.
            if include_content {
                story_paragraph_boxes(node, page);
            }
            hit_clip = None;
        }
        RenderNodeType::MasterPage
        | RenderNodeType::TextBox
        | RenderNodeType::Group(_) => hit_clip = None,
        _ => {}
    }
    // A line holding an inline OLE object is moved down to the object's foot, but the engine
    // leaves its runs at the top of the line; the text stands on the line, as in Hangul.
    let line_drop = match &node.node_type {
        RenderNodeType::TextLine(_) => node.children.iter()
            .filter(|child| matches!(child.node_type, RenderNodeType::TextRun(_)))
            .map(|child| node.bbox.y - child.bbox.y)
            .reduce(f64::min)
            .filter(|drop| *drop >= node.bbox.height.max(1.0)),
        _ => None,
    };
    let (first_run, first_mark) = (page.text.len(), page.note_marks.len());
    let first_table = page.tables.len();
    for child in &node.children {
        collect_preview(child, core, page, hit_clip, include_content, picture_budget);
    }
    // The tables of a 바탕쪽, a header or a footer (a 원고지's squares are one) are not edited in the
    // body, so they come as their lines and cell colours instead of a frame to draw cells in.
    if include_content && matches!(node.node_type, RenderNodeType::MasterPage | RenderNodeType::Header | RenderNodeType::Footer) {
        page.tables.truncate(first_table);
        story_tables(node, page);
    }
    if include_content && page.text.len() > first_run && page_objects::paints_text(node) {
        page.drawings.own_text.push((first_run, page.text.len()));
    }
    if let Some(drop) = line_drop {
        for run in page.text[first_run..].iter_mut().chain(&mut page.note_marks[first_mark..]) {
            run.baseline_y += drop;
            run.bounds.y += drop;
        }
    }
    if let Some((item, first)) = story {
        let textbox = page.text_boxes[item];
        // An empty story has no runs; its proof is an empty range and the caret Hangul shows.
        let empty_caret = (first == page.text.len()).then(|| {
            cell_search_geometry::empty_direct_story_caret(core, node, textbox.owner, textbox.bounds)
        }).flatten();
        page.text_boxes[item].empty_caret = empty_caret;
        page.text_boxes[item].story_runs = match empty_caret {
            Some(_) => Some(crate::TextBoxStoryRuns { first, count: 0, utf16_len: 0 }),
            None => cell_search_geometry::owned_direct_story_runs(
                core, node, page.index, textbox.owner, textbox.bounds, first, &page.text[first..],
            ),
        };
    }
    if let Some((item, first)) = rotated_story {
        let rotated = page.rotated_text_boxes[item];
        page.rotated_text_boxes[item].story_runs = cell_search_geometry::owned_direct_story_runs(
            core, node, page.index, rotated.owner, rotated.frame, first, &page.text[first..],
        );
    }
}

#[cfg(test)]
#[path = "terminal_page_owner_tests.rs"]
mod terminal_page_owner_tests;

#[cfg(test)]
mod paragraph_direction_tests;

#[cfg(test)]
mod supplementary_text_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn insert(text: &str) -> DocumentEdit<'_> {
        DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: text,
        }
    }

    fn first_visible_font_size(document: &EngineDocument) -> f64 {
        document.layout(PageRange(0..1)).unwrap().pages[0].text[0].font_size
    }

    #[test]
    fn foreign_underline_styles_survive_adjacent_edits_and_both_file_formats() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.apply(insert("가나다라")).unwrap();
        let foreign = [
            (r#"{"underlineType":"Top"}"#, UnderlineType::Top, 0, 0),
            (r#"{"underlineType":"Bottom","underlineShape":2}"#, UnderlineType::Bottom, 2, 0),
            (r##"{"underlineType":"Bottom","underlineColor":"#3366AA"}"##, UnderlineType::Bottom, 0, 0xAA6633),
        ];
        for (index, (properties, ..)) in foreign.iter().enumerate() {
            document.core.apply_char_format_native(0, 0, index + 1, index + 2, properties).unwrap();
        }
        let entire = TextRange { paragraph: FIRST, bytes: 0.."가나다라".len() };
        let first = TextRange { paragraph: FIRST, bytes: 0.."가".len() };
        assert!(document.set_body_underline(first.clone(), true).unwrap().changed);
        assert!(document.set_body_underline(first, false).unwrap().changed);
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let bytes = formats.map(|format| document.encode(format).unwrap());
        assert_eq!(document.set_body_underline(entire.clone(), true), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.set_body_underline(entire, false), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), bytes);

        for file in bytes {
            let reopened = EngineDocument::open(&file).unwrap();
            let rendered = reopened.layout(PageRange(0..1)).unwrap();
            let flags: Vec<_> = rendered.pages[0].text.iter().flat_map(|run| {
                run.text.chars().map(|_| run.underline)
            }).collect();
            assert_eq!(flags, [BodyUnderline::Off, BodyUnderline::Other, BodyUnderline::Other, BodyUnderline::Other]);
            for ((byte, _), (_, kind, line, color)) in "가나다라".char_indices().skip(1).zip(foreign) {
                let position = TextPosition { paragraph: FIRST, byte };
                assert_eq!(reopened.body_underline_at(position), Ok(BodyUnderline::Other));
                let shape = reopened.body_character_shape_at(position).unwrap();
                assert_eq!((shape.underline_type, shape.underline_shape, shape.underline_color), (kind, line, color));
            }
        }
        let reserved = CharShape { raw_data: Some(Vec::new()), attr: 2 << 2, ..CharShape::default() };
        assert_eq!(shape_underline(&reserved), BodyUnderline::Other);
    }

    #[test]
    fn body_replacements_restore_prior_changes_after_a_later_native_failure() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.apply(insert("앞🙂뒤")).unwrap();
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let original = formats.map(|format| document.encode(format).unwrap());
        let range = TextRange { paragraph: FIRST, bytes: "앞".len().."앞🙂".len() };
        let first = BodyReplacementPlan::prepare(FIRST, "앞🙂뒤", &[&range], "한글").unwrap().unwrap();
        let missing = BodyParagraph { paragraph: 100, ..FIRST };
        let range = TextRange { paragraph: missing, bytes: "앞".len().."앞🙂".len() };
        // Bypass preflight only for the test, then let native mutation fail on
        // a deliberately missing target inside the transaction.
        let later = BodyReplacementPlan::prepare(missing, "앞🙂뒤", &[&range], "한글").unwrap().unwrap();
        let result = document.atomic_edit(|core| {
            first.apply(core, "한글")?;
            assert_eq!(body_paragraph(core, FIRST).unwrap().text, "앞한글뒤");
            later.apply(core, "한글")
        });
        assert_eq!(result, Err(EditDocumentError::EditFailed));
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "앞🙂뒤");
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), original);
    }

    #[test]
    fn editable_body_addresses_follow_section_order_after_reopening() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.apply(insert("앞🙂다음")).unwrap();
        document.core.insert_section_break_native(0, 0, "앞🙂".chars().count()).unwrap();
        let expected = [
            EditableBodyParagraph { paragraph: FIRST, text: "앞🙂" },
            EditableBodyParagraph { paragraph: BodyParagraph { section: 1, paragraph: 0 }, text: "다음" },
        ];
        assert!(document.editable_body_paragraphs().eq(expected));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.editable_body_paragraphs().eq(expected), "{format:?}");
        }
    }

    #[test]
    fn format_query_reads_the_inherited_shape_of_an_empty_paragraph() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let position = TextPosition { paragraph: FIRST, byte: 0 };
        assert_eq!(document.body_character_format_at(position), Ok(BodyCharacterFormat {
            weight: FontWeight::Regular,
            slant: FontSlant::Upright,
        }));
        document.core.apply_char_format_native(0, 0, 0, 0, r#"{"bold":true,"italic":true}"#).unwrap();
        let expected = BodyCharacterFormat { weight: FontWeight::Bold, slant: FontSlant::Italic };
        assert_eq!(document.body_character_format_at(position), Ok(expected));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.paragraph_text(FIRST).unwrap().is_empty());
            assert_eq!(reopened.body_character_format_at(position), Ok(expected), "{format:?}");
        }
    }

    #[test]
    fn header_text_does_not_capture_regular_body_hits() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.apply(insert("본문")).unwrap();
        let split = document.apply(DocumentEdit::SplitParagraph {
            at: TextPosition { paragraph: FIRST, byte: "본문".len() },
        }).unwrap();
        let position = split.insertion_end.unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: position.paragraph, bytes: 0..0 },
            replacement: "둘째 문단",
        }).unwrap();
        document.core.create_header_footer_native(0, true, 0).unwrap();
        document.core.insert_text_in_header_footer_native(0, true, 0, 0, 0, "머리말").unwrap();

        let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
        let header = page.text.iter().find(|run| run.text == "머리말").unwrap();
        let header_x = header.bounds.x + header.bounds.width / 2.0;
        assert_eq!(document.hit_test_body(0, header_x, header.baseline_y - 1.0).unwrap(), None);

        let caret = document.caret_rect(position).unwrap();
        assert_eq!(
            document.hit_test_body(0, caret.x, caret.y + caret.height / 2.0).unwrap(),
            Some(position)
        );
    }

    #[test]
    fn checkpoints_restore_character_formatted_layout() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.apply(insert("본문")).unwrap();
        let plain = document.checkpoint().unwrap();
        let plain_size = first_visible_font_size(&document);
        document.core.apply_char_format_native(0, 0, 0, 2, r#"{"fontSize":2000}"#).unwrap();
        let styled = document.checkpoint().unwrap();
        let styled_size = first_visible_font_size(&document);
        assert!(styled_size > plain_size);

        document.restore_checkpoint(&plain).unwrap();
        assert_eq!(first_visible_font_size(&document), plain_size);
        document.restore_checkpoint(&styled).unwrap();
        assert_eq!(first_visible_font_size(&document), styled_size);
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "본문");
    }

    #[test]
    fn capacity_preserves_checkpoints_during_an_edit_and_recovers_dropped_slots() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let mut checkpoints = (1..DocumentCore::MAX_SNAPSHOTS)
            .map(|_| document.checkpoint().unwrap())
            .collect::<Vec<_>>();
        assert!(matches!(document.checkpoint(), Err(CheckpointError::CapacityReached)));
        document.apply(insert("new text")).unwrap();
        document.restore_checkpoint(&checkpoints[0]).unwrap();
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "");

        drop(checkpoints.pop());
        let newest = document.checkpoint().unwrap();
        document.restore_checkpoint(&newest).unwrap();
        assert!(matches!(document.checkpoint(), Err(CheckpointError::CapacityReached)));
    }

    fn sample_cell(document: &mut EngineDocument) -> CellParagraph {
        document.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: FIRST, byte: 0 },
            rows: 2,
            columns: 2,
        }).unwrap();
        let table = document.tables_in_paragraph(FIRST).unwrap()[0];
        CellParagraph { table, row: 0, column: 0, paragraph: 0 }
    }

    #[test]
    fn cell_edit_preserves_existing_character_format_after_reopening() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let target = sample_cell(&mut document);
        document.replace_cell_text(CellTextRange { paragraph: target, bytes: 0..0 }, "셀가나").unwrap();
        let control = target.table.control;
        let original_size = first_visible_font_size(&document);
        document.core.apply_char_format_in_cell_native(0, 0, control, 0, 0, 0, 3, r#"{"fontSize":1800}"#).unwrap();
        let formatted_size = first_visible_font_size(&document);
        assert!(formatted_size > original_size);

        document.replace_cell_text(CellTextRange {
            paragraph: target,
            bytes: "셀".len().."셀가".len(),
        }, "편집").unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&bytes).unwrap();
            let reopened_target = CellParagraph {
                table: reopened.tables_in_paragraph(FIRST).unwrap()[0],
                ..target
            };
            assert_eq!(reopened.cell_paragraph_text(reopened_target).unwrap(), "셀편집나");
            let page = &reopened.layout(PageRange(0..1)).unwrap().pages[0];
            assert!(page.text.iter().any(|run| run.text.contains("편집")));
            assert!(page.text.iter().filter(|run| run.text.chars().any(|ch| "셀편집나".contains(ch)))
                .all(|run| run.font_size == formatted_size));
        }
    }

    #[test]
    fn covered_and_protected_cells_refuse_changes_to_both_formats() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let target = sample_cell(&mut document);
        let control = target.table.control;
        document.core.merge_table_cells_native(0, 0, control, 0, 0, 0, 1).unwrap();
        let covered = CellParagraph { column: 1, ..target };
        let protected = CellParagraph { row: 1, ..target };
        let protected_index = resolve_cell_paragraph(&document.core, protected).unwrap().index;
        document.core.set_cell_properties_native(0, 0, control, protected_index, r#"{"cellProtect":true}"#).unwrap();
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let original = formats.map(|format| document.encode(format).unwrap());
        assert_eq!(document.cell_paragraph_text(covered), Err(ReadDocumentError::ParagraphNotFound));
        assert_eq!(document.cell_paragraph_text(protected).unwrap(), "");
        // The merged cell itself takes typing since 12-17, as in Hangul 2024, named by its first
        // row and column; the place it covers and the protected cell do not.
        for paragraph in [covered, protected] {
            assert_eq!(
                document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, "X"),
                Err(EditDocumentError::UnsupportedContent)
            );
        }
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), original);
        let mut typed = EngineDocument::open(&original[1]).unwrap();
        let merged = CellParagraph { table: typed.tables_in_paragraph(FIRST).unwrap()[0], ..target };
        assert!(typed.replace_cell_text(CellTextRange { paragraph: merged, bytes: 0..0 }, "X").is_ok());
        assert!(typed.cell_paragraph_text(merged).unwrap().starts_with('X'));
        for bytes in original {
            let reopened = EngineDocument::open(&bytes).unwrap();
            let page = &reopened.layout(PageRange(0..1)).unwrap().pages[0];
            let table = reopened.tables_in_paragraph(FIRST).unwrap()[0];
            assert_eq!(page.table_cells.len(), 2);
            assert!(page.table_cells.iter().all(|cell| cell.table == table && cell.row == 1));
            assert!(page.table_cells.iter().any(|cell| cell.column == 0));
            assert!(page.table_cells.iter().any(|cell| cell.column == 1));
        }
    }
}

#[cfg(test)]
mod page_delete_probe;

pub(crate) mod table_fragment;

#[cfg(test)]
#[test]
fn protected_selected_page_projects_only_requested_body_in_both_formats() {
    let password = [b'a'; 16];
    let mut document = crate::new_document(NewDocument::A4Portrait).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let first = "첫째본문";
    let last = "둘째본문";
    let text = format!("{first}{last}");
    document.apply(crate::DocumentEdit::ReplaceText {
        range: crate::TextRange { paragraph, bytes: 0..0 }, replacement: &text,
    }).unwrap();
    document.insert_page_break(TextPosition { paragraph, byte: first.len() }).unwrap();
    document.set_body_character_format(crate::TextRange {
        paragraph: BodyParagraph { paragraph: 1, ..paragraph }, bytes: 0..last.len(),
    }, crate::CharacterFormat { weight: Some(crate::FontWeight::Bold), slant: Some(crate::FontSlant::Italic) }).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let plain = document.encode(format).unwrap();
        let source = crate::open_document(&plain).unwrap();
        let protected = source.encode_password_protected_copy(format, &password).unwrap();
        for (index, expected, excluded, weight, slant) in [
            (0, first, last, crate::FontWeight::Regular, crate::FontSlant::Upright),
            (1, last, first, crate::FontWeight::Bold, crate::FontSlant::Italic),
        ] {
            let page = password_protected_page(&protected, format, &password, index).unwrap().unwrap();
            assert_eq!(page.index, index);
            assert!(page.text.iter().any(|run| run.text.contains(expected) && run.font_weight == weight && run.font_slant == slant));
            assert!(!page.text.iter().any(|run| run.text.contains(excluded)));
        }
        assert!(password_protected_page(&protected, format, &password, 2).unwrap().is_none());
        assert!(password_protected_page(&protected, format, &password, u32::MAX).unwrap().is_none());
        assert!(password_protected_page(&protected, format, &[b'b'; 16], 2).is_err());
    }
}

/// 글자 격자 (편집 용지): a run whose characters stand on the section's character grid, one run
/// per character at the engine's place for it (in a 한글 문서 the middle of its pitches, in an MS
/// 워드 호환 문서 its own width and the grid's extra after it), as the window draws a run with
/// the glyphs' own advances. Blanks without a line or shade under them are left out.
fn split_on_char_grid(run: PageTextRun, style: &::rhwp::renderer::TextStyle) -> Vec<PageTextRun> {
    use ::rhwp::renderer::layout::{EmbeddedTextMeasurer, TextMeasurer};
    let chars: Vec<char> = run.text.chars().collect();
    let positions = EmbeddedTextMeasurer.compute_char_positions(&run.text, style);
    if chars.len() < 2 || positions.len() != chars.len() + 1 {
        return vec![run];
    }
    let plain = run.underline == BodyUnderline::Off && run.highlight.is_none();
    chars.iter().enumerate()
        .filter(|(_, ch)| !(plain && ch.is_whitespace()))
        .map(|(index, ch)| PageTextRun {
            text: ch.to_string(),
            bounds: Rect { x: run.bounds.x + positions[index], width: (positions[index + 1] - positions[index]).max(0.0), ..run.bounds },
            letter_spacing: 0.0,
            effects: crate::RunEffects { justified: (0.0, 0.0), ..run.effects.clone() },
            ..run.clone()
        })
        .collect()
}

/// A run with tabs, drawn as the layout placed it: the text after each tab starts where that
/// tab's leader ends, and a dotted, dashed or solid leader is drawn as a run of its own marks.
/// The marks are the Unicode leader characters U+2024, U+2012 and U+2015, which typed text rarely uses.
/// Without leader positions for every tab the run stays whole.
fn split_at_tabs(run: PageTextRun, leaders: &[::rhwp::renderer::TabLeaderInfo]) -> Vec<PageTextRun> {
    let pieces: Vec<&str> = run.text.split('\t').collect();
    if pieces.len() < 2 || leaders.len() != pieces.len() - 1 {
        return vec![run];
    }
    let origin = run.bounds.x;
    let right = run.bounds.x + run.bounds.width;
    let piece = |text: String, from: f64, to: f64| PageTextRun {
        text,
        bounds: Rect { x: from, width: (to - from).max(0.0), ..run.bounds },
        ..run.clone()
    };
    let mut out = Vec::new();
    let mut start = origin;
    for (index, text) in pieces.iter().enumerate() {
        let end = leaders.get(index).map_or(right, |leader| origin + leader.start_x);
        if !text.is_empty() {
            out.push(piece((*text).to_owned(), start, end));
        }
        if let Some(leader) = leaders.get(index) {
            let (from, to) = (origin + leader.start_x, origin + leader.end_x);
            // About one mark per third of an em, as Hangul's leaders look.
            let mark = match leader.fill_type { 1 => '―', 2 => '‒', 3 => '․', _ => ' ' };
            let count = ((to - from) / (run.font_size * 0.3).max(1.0)).floor() as usize;
            if mark != ' ' && count > 1 {
                out.push(PageTextRun { underline: BodyUnderline::Off, highlight: None, ..piece(mark.to_string().repeat(count - 1), from, to) });
            }
            start = to;
        }
    }
    out
}

/// A leader stops where the next text on its line starts: a right or centred tab puts that
/// text before the tab stop the leader was laid out to.
fn trim_tab_leaders(runs: &mut [PageTextRun]) {
    let is_leader = |run: &PageTextRun| {
        run.text.chars().count() > 1 && run.text.chars().all(|ch| matches!(ch, '―' | '‒' | '․'))
    };
    for index in 0..runs.len() {
        if !is_leader(&runs[index]) {
            continue;
        }
        let leader = runs[index].bounds;
        let next = runs.iter().enumerate()
            .filter(|(other, run)| *other != index && !is_leader(run)
                && (run.baseline_y - runs[index].baseline_y).abs() < 1.0 && run.bounds.x > leader.x)
            .map(|(_, run)| run.bounds.x)
            .fold(f64::INFINITY, f64::min);
        if next < leader.x + leader.width {
            let width = (next - leader.x - runs[index].font_size * 0.15).max(0.0);
            let mark = runs[index].text.chars().next().unwrap_or('․');
            let count = (width / (runs[index].font_size * 0.3).max(1.0)).floor() as usize;
            runs[index].bounds.width = width;
            runs[index].text = mark.to_string().repeat(count.max(1));
        }
    }
}

/// The cell colours and lines of the tables under `node`, as the engine draws them.
fn story_tables(node: &RenderNode, page: &mut crate::Page) {
    if !node.visible || node.editor_only {
        return;
    }
    match &node.node_type {
        RenderNodeType::Table(_) => {
            for rule in node.children.iter().filter_map(page_rule) {
                if page.rules.len() < 8192 {
                    page.rules.push(rule);
                }
            }
        }
        RenderNodeType::TableCell(_) => {
            for child in &node.children {
                let RenderNodeType::Rectangle(rectangle) = &child.node_type else { continue };
                let whole = [child.bbox.x - node.bbox.x, child.bbox.y - node.bbox.y,
                    child.bbox.width - node.bbox.width, child.bbox.height - node.bbox.height]
                    .iter().all(|difference| difference.abs() < 0.01);
                if let Some(color) = rectangle.style.fill_color.filter(|color| whole && child.visible && color >> 24 == 0) {
                    page.cell_backgrounds.push((page_rect(child.bbox), page_background::rgb(color)));
                }
            }
        }
        _ => {}
    }
    for child in &node.children {
        story_tables(child, page);
    }
}

/// The fills, boxes and border sides the engine put straight in a header, footer or note area
/// `node` for its bordered paragraphs, cut at the page, and a note area's separator.
fn story_paragraph_boxes(node: &RenderNode, page: &mut crate::Page) {
    let clip = page.size;
    for child in &node.children {
        if !child.visible || child.editor_only || child.layer.is_some() {
            continue;
        }
        if let Some(rule) = page_rule(child).filter(|rule| rule.from.1 == rule.to.1 || rule.from.0 == rule.to.0) {
            if page.rules.len() < 1024 {
                page.rules.push(rule);
            }
        }
        let RenderNodeType::Rectangle(rectangle) = &child.node_type else { continue };
        if rectangle.section_index.is_some() || rectangle.gradient.is_some() || rectangle.corner_radius != 0.0 {
            continue;
        }
        let Some(bounds) = intersect_rects(clip, page_rect(child.bbox)) else { continue };
        if let Some(color) = rectangle.style.fill_color.filter(|color| color >> 24 == 0) {
            page.paragraph_backgrounds.push((bounds, page_background::rgb(color)));
        }
        if let Some(pattern) = rectangle.style.pattern {
            if (1..=6).contains(&pattern.pattern_type) && pattern.pattern_color >> 24 == 0 {
                page.paragraph_patterns.push((bounds, pattern.pattern_type as u8, page_background::rgb(pattern.pattern_color)));
            }
        }
        if let Some(color) = rectangle.style.stroke_color.filter(|_| rectangle.style.stroke_width > 0.0) {
            page.paragraph_borders.push((bounds, page_background::rgb(color), rectangle.style.stroke_width));
        }
    }
}

/// A path's commands as points: curves and arcs are sampled, so a painter only joins lines.
/// A visible straight line the engine drew for the page itself rather than for a shape
/// control: 단 구분선 and the sides of paragraph borders.
fn page_rule(node: &RenderNode) -> Option<crate::PageRule> {
    use ::rhwp::renderer::StrokeDash;
    let RenderNodeType::Line(line) = &node.node_type else { return None };
    let plain = node.visible && !node.editor_only && node.layer.is_none() && line.section_index.is_none()
        && line.cell_index.is_none() && !line.transform.has_transform()
        && line.style.color >> 24 == 0 && line.style.width > 0.0
        && (line.x1 == line.x2 || line.y1 == line.y2) && (line.x1, line.y1) != (line.x2, line.y2);
    plain.then(|| crate::PageRule {
        from: (line.x1.min(line.x2), line.y1.min(line.y2)),
        to: (line.x1.max(line.x2), line.y1.max(line.y2)),
        color: page_background::rgb(line.style.color),
        width: line.style.width,
        dash: match line.style.dash {
            StrokeDash::Solid => 0,
            StrokeDash::Dash => 1,
            StrokeDash::Dot => 2,
            StrokeDash::DashDot => 3,
            StrokeDash::DashDotDot => 4,
        },
    })
}

/// A drawn shape's body control, from its render node's indices.
fn shape_owner(section: Option<usize>, paragraph: Option<usize>, control: Option<usize>) -> Option<crate::BodyObjectAddress> {
    Some(crate::BodyObjectAddress { anchor: BodyParagraph { section: section?, paragraph: paragraph? }, control: control? })
}

fn flatten_path(commands: &[::rhwp::renderer::PathCommand]) -> (Vec<(f64, f64)>, bool) {
    use ::rhwp::renderer::PathCommand;
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut closed = false;
    let mut current = (0.0, 0.0);
    let mut curve = |points: &mut Vec<(f64, f64)>, from: (f64, f64), c1: (f64, f64), c2: (f64, f64), to: (f64, f64)| {
        for step in 1..=16 {
            let t = f64::from(step) / 16.0;
            let u = 1.0 - t;
            let x = u * u * u * from.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * to.0;
            let y = u * u * u * from.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * to.1;
            points.push((x, y));
        }
    };
    for command in commands {
        match *command {
            PathCommand::MoveTo(x, y) => {
                // One figure only; a second one is not drawn here.
                if !points.is_empty() {
                    break;
                }
                current = (x, y);
                points.push(current);
            }
            PathCommand::LineTo(x, y) => {
                current = (x, y);
                points.push(current);
            }
            PathCommand::CurveTo(x1, y1, x2, y2, x, y) => {
                curve(&mut points, current, (x1, y1), (x2, y2), (x, y));
                current = (x, y);
            }
            PathCommand::ArcTo(rx, ry, rotation, large, sweep, x, y) => {
                let mut from = current;
                for part in ::rhwp::renderer::svg_arc_to_beziers(current.0, current.1, rx, ry, rotation, large, sweep, x, y) {
                    match part {
                        PathCommand::CurveTo(x1, y1, x2, y2, x, y) => {
                            curve(&mut points, from, (x1, y1), (x2, y2), (x, y));
                            from = (x, y);
                        }
                        PathCommand::LineTo(x, y) => {
                            points.push((x, y));
                            from = (x, y);
                        }
                        _ => {}
                    }
                }
                current = (x, y);
                points.push(current);
            }
            PathCommand::ClosePath => closed = true,
        }
    }
    (points, closed)
}

impl EngineDocument {
    pub(super) fn body_object_description(&self, address: crate::BodyObjectAddress) -> Option<String> {
        let paragraph = body_paragraph(&self.core, address.anchor)?;
        let description = match paragraph.controls.get(address.control)? {
            Control::Picture(picture) => &picture.common.description,
            Control::Shape(shape) => &shape.common().description,
            Control::Table(table) => &table.common.description,
            _ => return None,
        };
        let description = description.trim();
        (!description.is_empty()).then(|| description.to_owned())
    }
}

impl EngineDocument {
    /// 인터넷 문서: every page as positioned HTML in one page, titled `title`.
    pub(super) fn export_html(&self, title: &str) -> Option<String> {
        let escaped: String = title.chars().map(|ch| match ch {
            '<' => "&lt;".to_owned(), '>' => "&gt;".to_owned(), '&' => "&amp;".to_owned(), '"' => "&quot;".to_owned(),
            ch => ch.to_string(),
        }).collect();
        let mut html = format!(
            "<!DOCTYPE html>\n<html lang=\"ko\">\n<head>\n<meta charset=\"utf-8\">\n<title>{escaped}</title>\n\
             <style>body{{background:#e8e8e8;margin:0;padding:16px}}.hwp-page{{background:#fff;margin:0 auto 16px auto;box-shadow:0 0 4px #999}}</style>\n\
             </head>\n<body>\n"
        );
        for page in 0..self.core.page_count() {
            html.push_str(&self.core.render_page_html_native(page).ok()?);
        }
        html.push_str("</body>\n</html>\n");
        Some(html)
    }
}

impl EngineDocument {
    /// 미리 보기 이미지 저장: `png` becomes the file's preview picture, written by the next save of
    /// either format (HWP's PrvImage stream, HWPX's Preview/PrvImage.png). The preview text stays.
    pub(super) fn set_preview_png(&mut self, png: Vec<u8>) {
        use ::rhwp::model::document::{Preview, PreviewImage, PreviewImageFormat};
        const HWPX_PREVIEW: &str = "Preview/PrvImage.png";
        let model = self.core.document_mut();
        let text = model.preview.as_ref().and_then(|preview| preview.text.clone());
        model.preview = Some(Preview { image: Some(PreviewImage { format: PreviewImageFormat::Png, data: png.clone() }), text });
        match model.hwpx_aux_entries.iter_mut().find(|(path, _)| path == HWPX_PREVIEW) {
            Some(entry) => entry.1 = png,
            None => model.hwpx_aux_entries.push((HWPX_PREVIEW.to_owned(), png)),
        }
    }

    pub(super) fn preview_png(&self) -> Option<Vec<u8>> {
        use ::rhwp::model::document::PreviewImageFormat;
        let model = self.core.document();
        model.preview.as_ref().and_then(|preview| preview.image.as_ref())
            .filter(|image| image.format == PreviewImageFormat::Png).map(|image| image.data.clone())
            .or_else(|| model.hwpx_aux_entry("Preview/PrvImage.png").map(<[u8]>::to_vec))
    }
}

#[cfg(test)]
mod table_paragraph_caret_tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn the_caret_and_typing_go_after_a_table_in_its_paragraph() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        doc.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: first, byte: 0 }, rows: 1, columns: 2 }).unwrap();
        let table = doc.tables_in_paragraph(first).ok().and_then(|tables| tables.first().copied())
            .or_else(|| doc.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).ok().and_then(|tables| tables.first().copied()))
            .expect("the table");
        let holder = table.anchor;
        let at = TextPosition { paragraph: holder, byte: doc.paragraph_text(holder).unwrap().len() };
        assert!(doc.caret_rect(at).is_ok(), "a caret after the table");
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: holder, bytes: at.byte..at.byte }, replacement: "뒤" }).unwrap();
        // More typing after it, a deletion, and typing at the start again all keep the table first.
        let end = doc.paragraph_text(holder).unwrap().len();
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: holder, bytes: end..end }, replacement: "끝" }).unwrap();
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: holder, bytes: 0.."뒤".len() }, replacement: "" }).unwrap();
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: holder, bytes: 0..0 }, replacement: "뒤" }).unwrap();
        assert_eq!(doc.paragraph_text(holder).unwrap(), "뒤끝");
        assert!(doc.caret_rect(TextPosition { paragraph: holder, byte: "뒤".len() }).is_ok());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(holder).unwrap(), "뒤끝", "{format:?}");
            let paragraph = super::body_paragraph(&reopened.inner.core, holder).unwrap();
            assert!(super::table_first_paragraph(paragraph), "{format:?}: the table stays before the text");
        }
    }
}
