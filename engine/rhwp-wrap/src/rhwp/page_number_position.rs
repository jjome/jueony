use ::rhwp::model::{
    control::{Control, PageNumberPos}, document::{Document as EngineDocument, HWP3_ORIGIN_HWPX_MARKER_PATH,
        HWP5_ORIGIN_HWPX_MARKER_PATH, Section},
    raw_provenance::section_model_digest,
};
use ::rhwp::parser::hwpx::saved_body_caret;

use super::has_unmapped_annotations;
use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild};
use crate::{BodyParagraph, Document, DocumentFormat, EditDocumentError, NewDocument, Page, PageRange,
    new_document, open_document};

const UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;

/// Decimal page numbers with the standard dash decoration, at the left, centre, right, outer or inner edge of
/// the top or bottom of every page. The values are the stored HWP position codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageNumberLocation {
    TopLeft = 1,
    TopCenter = 2,
    TopRight = 3,
    BottomLeft = 4,
    BottomCenter = 5,
    BottomRight = 6,
    /// Top, at the outer edge: right on odd pages and left on even ones.
    OutsideTop = 7,
    OutsideBottom = 8,
    /// Top, at the inner edge: left on odd pages and right on even ones.
    InsideTop = 9,
    InsideBottom = 10,
}

impl PageNumberLocation {
    pub(crate) const ALL: [Self; 10] = [
        Self::TopLeft, Self::TopCenter, Self::TopRight, Self::BottomLeft, Self::BottomCenter, Self::BottomRight,
        Self::OutsideTop, Self::OutsideBottom, Self::InsideTop, Self::InsideBottom,
    ];

    fn from_code(code: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|location| *location as u64 == code)
    }

    fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight | Self::OutsideTop | Self::InsideTop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageNumberPlacement {
    pub owner: BodyParagraph,
    pub location: PageNumberLocation,
}

impl PageNumberLocation {
    fn props(self, format: u8) -> String {
        serde_json::json!({"format": format, "position": self as u8, "sideChar": "-"}).to_string()
    }
}

/// The number shapes this module lays out: 1, ①, I, i, A, a.
const SHAPES: u8 = 6;

/// Page `number` (1 or 2) in shape `format`, with the dash decoration when `dashes`.
fn number_text(number: usize, (format, dashes): (u8, bool)) -> Option<String> {
    let text = match (format, number) {
        (0, _) => number.to_string(),
        (1, 1) => "①".to_owned(), (1, 2) => "②".to_owned(),
        (2, 1) => "I".to_owned(), (2, 2) => "II".to_owned(),
        (3, 1) => "i".to_owned(), (3, 2) => "ii".to_owned(),
        (4, 1) => "A".to_owned(), (4, 2) => "B".to_owned(),
        (5, 1) => "a".to_owned(), (5, 2) => "b".to_owned(),
        _ => return None,
    };
    Some(if dashes { format!("- {text} -") } else { text })
}

/// The shape and dash decoration of the section's page number, when it is one of `SHAPES`.
fn number_style(source: &Section) -> Option<(u8, bool)> {
    source.paragraphs.iter().flat_map(|paragraph| paragraph.controls.iter()).find_map(|control| match control {
        Control::PageNumberPos(value) if value.format < SHAPES && matches!(value.dash_char, '-' | '\0')
            && value.prefix_char == '\0' && value.suffix_char == '\0' && value.user_symbol == '\0' => {
            Some((value.format, value.dash_char == '-'))
        }
        _ => None,
    })
}

fn section(document: &Document) -> Result<&Section, EditDocumentError> {
    let core = &document.inner.core;
    let [section] = core.document().sections.as_slice() else { return Err(UNSUPPORTED) };
    let supported_page_count = match document.inner.opened_format {
        Some(DocumentFormat::Hwp) => matches!(core.page_count(), 1 | 2),
        Some(DocumentFormat::Hwpx) => core.page_count() == 1,
        None => false,
    };
    if !supported_page_count
        || core.document().doc_properties.page_start_num != 1 || section.section_def.page_num > 1
        || section.section_def.text_direction != 0 || !section.section_def.master_pages.is_empty()
        || !section.section_def.extra_child_records.is_empty()
        || section.paragraphs.iter().any(|paragraph| {
            has_unmapped_annotations(paragraph) || paragraph.text.chars().any(char::is_control)
                || paragraph.ctrl_data_records.iter().any(Option::is_some)
                || paragraph.controls.iter().any(|control| match control {
                    Control::SectionDef(_) | Control::PageNumberPos(_) => false,
                    Control::ColumnDef(columns) => columns.column_count != 1,
                    _ => true,
                })
        })
    {
        return Err(UNSUPPORTED);
    }
    Ok(section)
}

// The native HWPX serializer writes the two structural controls first and
// appends pageNum without a binary CTRL_DATA slot.
const BLANK_ROOT_CARET: u32 = 16;

fn blank_native_hwpx_root(document: &EngineDocument, source: &Section, numbered: bool) -> bool {
    let [host] = source.paragraphs.as_slice() else { return false };
    let structural_controls = match (numbered, host.controls.as_slice()) {
        (false, [Control::SectionDef(_), Control::ColumnDef(columns)])
        | (true, [Control::SectionDef(_), Control::ColumnDef(columns), Control::PageNumberPos(_)]) => {
            columns.column_count == 1
        }
        _ => false,
    };
    let expected_char_count = BLANK_ROOT_CARET + 1 + if numbered { 8 } else { 0 };
    structural_controls && host.text.is_empty() && host.char_offsets.is_empty()
        && host.ctrl_data_records.is_empty() && host.char_count == expected_char_count
        && !document.provenance.hwp3_lineage
        && document.hwpx_aux_entry(HWP3_ORIGIN_HWPX_MARKER_PATH).is_none()
        && document.hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_none()
}

fn body_pages(document: &Document, current: Option<PageNumberPlacement>) -> Result<Vec<Page>, EditDocumentError> {
    let page_count = u32::try_from(document.inner.core.page_count()).map_err(|_| UNSUPPORTED)?;
    let layout = document.layout(PageRange(0..page_count)).map_err(|_| UNSUPPORTED)?;
    if layout.total_pages != page_count || layout.pages.len() != page_count as usize {
        return Err(UNSUPPORTED);
    }
    let style = document.inner.core.document().sections.first().and_then(number_style);
    let mut pages = layout.pages;
    for (index, page) in pages.iter_mut().enumerate() {
        if page.index as usize != index { return Err(UNSUPPORTED); }
        if let Some(placement) = current {
            let expected_number = style.and_then(|style| number_text(index + 1, style)).ok_or(UNSUPPORTED)?;
            let matches = |run: &crate::PageTextRun| {
                let halfway = page.size.x + page.size.width / 2.0;
                let offset = run.bounds.x + run.bounds.width / 2.0 - halfway;
                let centered = match placement.location {
                    PageNumberLocation::TopCenter | PageNumberLocation::BottomCenter => offset.abs() < 1.0,
                    PageNumberLocation::TopLeft | PageNumberLocation::BottomLeft => offset < -1.0,
                    PageNumberLocation::TopRight | PageNumberLocation::BottomRight => offset > 1.0,
                    // The first page is numbered 1, so an even index is an odd page.
                    PageNumberLocation::OutsideTop | PageNumberLocation::OutsideBottom => if index % 2 == 0 { offset > 1.0 } else { offset < -1.0 },
                    PageNumberLocation::InsideTop | PageNumberLocation::InsideBottom => if index % 2 == 0 { offset < -1.0 } else { offset > 1.0 },
                };
                let y = run.bounds.y - page.size.y;
                let in_band = if placement.location.is_top() {
                    y >= 0.0 && y < page.size.height / 4.0
                } else {
                    y > page.size.height * 0.75 && y < page.size.height
                };
                run.text == expected_number && centered && in_band
            };
            let mut runs = page.text.iter().enumerate().filter(|(_, run)| matches(run));
            let (index, _) = runs.next().ok_or(UNSUPPORTED)?;
            if runs.next().is_some() { return Err(UNSUPPORTED); }
            page.text.remove(index);
        }
    }
    Ok(pages)
}

#[cfg(test)]
fn body_page(document: &Document, current: Option<PageNumberPlacement>) -> Result<Page, EditDocumentError> {
    let [page] = body_pages(document, current)?.try_into().map_err(|_| UNSUPPORTED)?;
    Ok(page)
}

impl Document {
    /// Reads the existing supported position in a single ordinary section.
    pub fn page_number_placement(&self) -> Result<Option<PageNumberPlacement>, EditDocumentError> {
        let section = section(self)?;
        let raw = self.inner.core.get_page_number_position_native(0).map_err(|_| UNSUPPORTED)?;
        let state: serde_json::Value = serde_json::from_str(&raw).map_err(|_| UNSUPPORTED)?;
        if state["exists"].as_bool() == Some(false) { return Ok(None); }
        let paragraph = state["paragraphIdx"].as_u64().and_then(|id| usize::try_from(id).ok()).ok_or(UNSUPPORTED)?;
        let host = section.paragraphs.get(paragraph).ok_or(UNSUPPORTED)?;
        let location = state["position"].as_u64().and_then(PageNumberLocation::from_code).ok_or(UNSUPPORTED)?;
        let supported = host.controls.iter().any(|control| {
            matches!(control, Control::PageNumberPos(value)
                if value.position == location as u8)
        });
        if !supported || number_style(section).is_none() {
            return Err(UNSUPPORTED);
        }
        Ok(Some(PageNumberPlacement { owner: BodyParagraph { section: 0, paragraph }, location }))
    }

    /// Whether first insertion in an unnumbered HWPX has an exact persisted body caret.
    pub fn check_first_hwpx_page_number(&self, anchor: BodyParagraph) -> Result<(), EditDocumentError> {
        if self.inner.opened_format != Some(DocumentFormat::Hwpx) || self.page_number_placement()?.is_some() {
            return Err(UNSUPPORTED);
        }
        self.first_hwpx_page_number_caret(section(self)?, anchor).map(|_| ())
    }

    fn first_hwpx_page_number_caret(&self, source: &Section, anchor: BodyParagraph) -> Result<(usize, u32), EditDocumentError> {
        let document = self.inner.core.document();
        if anchor.section != 0 {
            return Err(UNSUPPORTED);
        }
        if anchor.paragraph == 0 {
            if !blank_native_hwpx_root(document, source, false) {
                return Err(UNSUPPORTED);
            }
            return self.checked_page_number_caret(anchor).and_then(|caret| {
                (caret == (0, BLANK_ROOT_CARET)).then_some(caret).ok_or(UNSUPPORTED)
            });
        }
        if source.paragraphs.get(anchor.paragraph).is_none_or(|para| para.text.is_empty() || !para.ctrl_data_records.is_empty())
            || document.hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_none()
        {
            return Err(UNSUPPORTED);
        }
        self.checked_page_number_caret(anchor)
    }

    fn checked_page_number_caret(&self, anchor: BodyParagraph) -> Result<(usize, u32), EditDocumentError> {
        let document = self.inner.core.document();
        let (paragraph, position) = saved_body_caret(document).ok_or(UNSUPPORTED)?;
        let properties = &document.doc_properties;
        if paragraph != anchor.paragraph || position == 0 || properties.caret_list_id != 0
            || properties.caret_para_id as usize != paragraph || properties.caret_char_pos != position
        {
            return Err(UNSUPPORTED);
        }
        Ok((paragraph, position))
    }

    /// Stages a new position or updates the reviewed control in place. A
    /// successful change preserves the body after a same-format round trip.
    pub fn set_page_number_placement(&mut self, anchor: BodyParagraph, expected: Option<PageNumberPlacement>,
        location: PageNumberLocation,
    ) -> Result<bool, EditDocumentError> {
        let current = self.page_number_placement()?;
        let original = self.inner.core.document();
        let source = section(self)?;
        if current != expected || anchor.section != 0 || anchor.paragraph >= source.paragraphs.len() {
            return Err(EditDocumentError::InvalidRange);
        }
        if current.is_some_and(|placement| placement.location == location) { return Ok(false); }
        let format = self.inner.opened_format.ok_or(UNSUPPORTED)?;
        let native_blank = format == DocumentFormat::Hwpx && anchor.paragraph == 0
            && blank_native_hwpx_root(original, source, current.is_some());
        let saved_caret = if format == DocumentFormat::Hwpx && current.is_none() {
            Some(self.first_hwpx_page_number_caret(source, anchor)?)
        } else if native_blank {
            let caret = self.checked_page_number_caret(anchor)?;
            if caret != (0, BLANK_ROOT_CARET) { return Err(UNSUPPORTED); }
            Some(caret)
        } else {
            None
        };
        let report_failure = |_stage: &str, error| {
            #[cfg(debug_assertions)]
            if saved_caret.is_some() { eprintln!("First HWPX page number failed at {_stage}: {error:?}."); }
            error
        };
        let mut predicted = copy_section_model(source);
        if !raw_section_can_rebuild(source, &predicted) { return Err(report_failure("source rebuild check", UNSUPPORTED)); }
        let before_layout = body_pages(self, current).map_err(|error| report_failure("source layout", error))?;
        let mut staged = if native_blank {
            // Reopen a detached native HWPX; an empty HWP-origin core would
            // manufacture a lineage marker when exporting this model.
            let bytes = self.encode(format).map_err(|_| report_failure("staged source serialization", UNSUPPORTED))?;
            let staged = open_document(&bytes).map_err(|_| report_failure("staged source open", UNSUPPORTED))?;
            let staged_section = section(&staged).map_err(|error| report_failure("staged source shape", error))?;
            let staged_model = staged.inner.core.document();
            if staged.page_number_placement()? != current
                || section_model_digest(source) != section_model_digest(staged_section)
                || document_resource_state(original) != document_resource_state(staged_model)
                || saved_body_caret(staged_model) != saved_caret
                || body_pages(&staged, current)? != before_layout
            {
                return Err(report_failure("staged source equivalence", UNSUPPORTED));
            }
            staged
        } else {
            let mut staged = new_document(NewDocument::default())
                .map_err(|_| report_failure("staged document creation", UNSUPPORTED))?;
            staged.inner.core.set_document(original.clone());
            staged
        };
        let owner = if let Some(current) = current {
            let host = &mut predicted.paragraphs[current.owner.paragraph];
            let value = host.controls.iter_mut().find_map(|control| {
                if let Control::PageNumberPos(value) = control { Some(value) } else { None }
            }).ok_or(UNSUPPORTED)?;
            value.position = location as u8;
            let (shape, dashes) = number_style(source).ok_or(UNSUPPORTED)?;
            if dashes {
                staged.inner.core.update_page_number_position_native(
                    0, current.owner.paragraph, &current.location.props(shape), &location.props(shape),
                ).map_err(|_| UNSUPPORTED)?;
            } else {
                // The engine's command cannot name a number without dashes; the control is moved here.
                move_number(&mut staged, location as u8, None)?;
            }
            current.owner
        } else {
            let host = &mut predicted.paragraphs[anchor.paragraph];
            let number = Control::PageNumberPos(PageNumberPos {
                format: 0, position: location as u8, dash_char: '-',
                user_symbol: '\0', prefix_char: '\0', suffix_char: '\0',
            });
            if native_blank {
                host.controls.push(number);
                // The native HWPX import synthesizes the page-number mask.
                host.control_mask |= 1 << 21;
            } else {
                host.controls.insert(0, number);
                // HWPX pageNum has no HWP CTRL_DATA slot. HWP5-origin HWPX
                // also skips XML import synthesis of the HWP control mask.
                if saved_caret.is_none() {
                    host.ctrl_data_records.insert(0, None);
                    host.control_mask |= 1 << 21;
                }
            }
            host.char_count = host.char_count.checked_add(8).ok_or_else(|| report_failure("staged character count", UNSUPPORTED))?;
            host.has_para_text = true;
            staged.inner.core.insert_page_number_position_native(0, anchor.paragraph, &location.props(0))
                .map_err(|_| report_failure("staged page-number insertion", UNSUPPORTED))?;
            anchor
        };
        let bytes = staged.encode(format).map_err(|_| report_failure("staged serialization", UNSUPPORTED))?;
        let reopened = open_document(&bytes).map_err(|_| report_failure("staged reopen", UNSUPPORTED))?;
        let actual = section(&reopened).map_err(|error| report_failure("reopened section shape", error))?;
        let requested = Some(PageNumberPlacement { owner, location });
        let after = reopened.inner.core.document();
        let placement = reopened.page_number_placement().map_err(|error| report_failure("reopened page-number read", error))?;
        let mismatch = if placement != requested {
            Some("page-number owner")
        } else if section_model_digest(&predicted) != section_model_digest(actual) {
            Some("section model")
        } else if document_resource_state(original) != document_resource_state(after) {
            Some("document resources")
        } else if saved_caret.is_some_and(|caret| saved_body_caret(after) != Some(caret)) {
            Some("persisted caret")
        } else if body_pages(&reopened, requested).ok().as_ref() != Some(&before_layout) {
            Some("body layout")
        } else {
            None
        };
        if let Some(mismatch) = mismatch {
            #[cfg(debug_assertions)]
            if let Some(caret) = saved_caret {
                trace_reopened_first_number(original, &predicted, actual, &reopened, requested, caret, &before_layout);
            }
            return Err(report_failure(mismatch, UNSUPPORTED));
        }
        self.inner.atomic_edit(|core| {
            core.set_document(reopened.inner.core.document().clone());
            Ok(true)
        }).map_err(|error| report_failure("checkpoint publication", error))
    }
}

/// Rewrites the section's page number control and lays the pages out again.
fn move_number(document: &mut Document, position: u8, style: Option<(u8, bool)>) -> Result<(), EditDocumentError> {
    let core = &mut document.inner.core;
    let section = core.document_mut().sections.first_mut().ok_or(UNSUPPORTED)?;
    let value = section.paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut()).find_map(|control| {
        if let Control::PageNumberPos(value) = control { Some(value) } else { None }
    }).ok_or(UNSUPPORTED)?;
    value.position = position;
    if let Some((format, dashes)) = style {
        value.format = format;
        value.dash_char = if dashes { '-' } else { '\0' };
    }
    section.raw_stream = None;
    core.set_section_def_all_native("{}").map_err(|_| UNSUPPORTED)?;
    Ok(())
}

impl Document {
    /// 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) and 줄표 넣기 of the page number, when there is one.
    pub fn page_number_style(&self) -> Result<Option<(u8, bool)>, EditDocumentError> {
        if self.page_number_placement()?.is_none() {
            return Ok(None);
        }
        Ok(number_style(section(self)?))
    }

    /// Gives the existing page number a new shape and dash decoration. The change is kept
    /// only when the saved document reads back the same and its body is laid out as before.
    pub fn set_page_number_style(&mut self, format: u8, dashes: bool) -> Result<bool, EditDocumentError> {
        if format >= SHAPES {
            return Err(EditDocumentError::InvalidRange);
        }
        let placement = self.page_number_placement()?.ok_or(UNSUPPORTED)?;
        let source = section(self)?;
        if number_style(source) == Some((format, dashes)) {
            return Ok(false);
        }
        if !raw_section_can_rebuild(source, &copy_section_model(source)) {
            return Err(UNSUPPORTED);
        }
        let opened = self.inner.opened_format.ok_or(UNSUPPORTED)?;
        let original = self.inner.core.document();
        let resources = document_resource_state(original);
        let before_layout = body_pages(self, Some(placement))?;
        let mut staged = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
        staged.inner.core.set_document(original.clone());
        move_number(&mut staged, placement.location as u8, Some((format, dashes)))?;
        let reopened = open_document(&staged.encode(opened).map_err(|_| UNSUPPORTED)?).map_err(|_| UNSUPPORTED)?;
        if reopened.page_number_placement() != Ok(Some(placement))
            || number_style(section(&reopened)?) != Some((format, dashes))
            || document_resource_state(reopened.inner.core.document()) != resources
            || body_pages(&reopened, Some(placement)).ok().as_ref() != Some(&before_layout)
        {
            return Err(UNSUPPORTED);
        }
        self.inner.atomic_edit(|core| {
            core.set_document(reopened.inner.core.document().clone());
            Ok(true)
        })
    }
}

#[cfg(debug_assertions)]
fn trace_reopened_first_number(
    original: &::rhwp::model::document::Document, predicted: &Section, actual: &Section,
    reopened: &Document, requested: Option<PageNumberPlacement>, caret: (usize, u32), before: &[Page],
) {
    let changed_fields = |expected: serde_json::Value, actual: serde_json::Value| {
        expected.as_object().into_iter().flat_map(|fields| fields.iter())
            .filter(|(name, value)| actual.get(*name) != Some(*value))
            .map(|(name, _)| name.to_owned()).collect::<Vec<_>>()
    };
    for (index, (old, new)) in predicted.paragraphs.iter().zip(&actual.paragraphs).enumerate() {
        if let (Ok(old), Ok(new)) = (serde_json::to_value(old), serde_json::to_value(new)) {
            let fields = changed_fields(old, new);
            if !fields.is_empty() { eprintln!("Reopened paragraph {index} differs in fields {fields:?}."); }
        }
    }
    let after = reopened.inner.core.document();
    if let (Ok(old), Ok(new)) = (serde_json::to_value(&original.doc_properties), serde_json::to_value(&after.doc_properties)) {
        let fields = changed_fields(old, new);
        if !fields.is_empty() { eprintln!("Reopened document properties differ in fields {fields:?}."); }
    }
    let rendered = body_pages(reopened, requested);
    eprintln!("First HWPX page number reopened guards: section={}, resources={}, settings={}, saved caret={}, rendered number={}, body layout={}.",
        section_model_digest(predicted) == section_model_digest(actual),
        document_resource_state(original) == document_resource_state(after),
        original.hwpx_aux_entry("settings.xml") == after.hwpx_aux_entry("settings.xml"),
        saved_body_caret(after) == Some(caret), rendered.is_ok(), rendered.as_ref().is_ok_and(|pages| pages.as_slice() == before));
}

#[cfg(test)]
#[path = "page_number_position_probe.rs"]
mod tests;

#[path = "page_number_general.rs"]
mod general;
