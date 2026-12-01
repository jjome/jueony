//! G038: moving a paragraph style in a document whose style references reach beyond
//! the owners `paragraph_alignment` proves one by one.
//!
//! The legacy WebView move visited every table cell and caption, text boxes and groups,
//! hidden comments, memo fields, master pages and ruby references. This walk covers the
//! same paragraph lists of the native model, remaps every reference with one mapping and
//! accepts the edit only when a same-format save and reopen of the plan equals a reopened
//! copy of the unchanged document with that same mapping applied. Anything the walk
//! cannot see, or the writer does not emit from the model, fails that comparison.

use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section, SectionDef},
    paragraph::Paragraph,
    raw_provenance::{doc_info_model_digest, section_model_digest},
    shape::{Caption, ShapeObject},
};
use ::rhwp::serializer::doc_info::serialize_style;

use super::EngineDocument;
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use crate::EditDocumentError;

/// One stored style reference in document order, after the walk has seen it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum StyleReference {
    Paragraph { style: u8, text: String },
    Ruby { style: u16 },
}

/// A style reference the walk hands to its visitor. The flag is set inside a locked
/// object or table and inside a protected cell, whose stored content the user has
/// protected from edits; a move may not change a reference there.
enum Slot<'a> {
    Paragraph(&'a mut u8, &'a str, bool),
    Ruby(&'a mut u16, bool),
}

type Visit<'v> = dyn FnMut(Slot<'_>) -> Result<(), EditDocumentError> + 'v;

fn walk_section(section: &mut Section, visit: &mut Visit<'_>) -> Result<(), EditDocumentError> {
    for page in &mut section.section_def.master_pages {
        walk_paragraphs(&mut page.paragraphs, false, &mut *visit)?;
    }
    walk_paragraphs(&mut section.paragraphs, false, visit)
}

fn walk_paragraphs(paragraphs: &mut [Paragraph], protected: bool, visit: &mut Visit<'_>) -> Result<(), EditDocumentError> {
    for paragraph in paragraphs {
        visit(Slot::Paragraph(&mut paragraph.style_id, paragraph.text.as_str(), protected))?;
        for control in &mut paragraph.controls {
            walk_control(control, protected, &mut *visit)?;
        }
    }
    Ok(())
}

fn walk_caption(caption: Option<&mut Caption>, protected: bool, visit: &mut Visit<'_>) -> Result<(), EditDocumentError> {
    match caption {
        Some(caption) => walk_paragraphs(&mut caption.paragraphs, protected, visit),
        None => Ok(()),
    }
}

fn walk_control(control: &mut Control, protected: bool, visit: &mut Visit<'_>) -> Result<(), EditDocumentError> {
    match control {
        Control::Table(table) => {
            let locked = protected || table.common.locked;
            for cell in &mut table.cells {
                let cell_protected = locked || cell.cell_protect();
                walk_paragraphs(&mut cell.paragraphs, cell_protected, &mut *visit)?;
            }
            walk_caption(table.caption.as_mut(), locked, visit)
        }
        Control::Shape(shape) => walk_shape(shape, protected, visit),
        Control::Picture(picture) => {
            let locked = protected || picture.common.locked;
            walk_caption(picture.caption.as_mut(), locked, visit)
        }
        Control::Header(header) => walk_paragraphs(&mut header.paragraphs, protected, visit),
        Control::Footer(footer) => walk_paragraphs(&mut footer.paragraphs, protected, visit),
        Control::Footnote(note) => walk_paragraphs(&mut note.paragraphs, protected, visit),
        Control::Endnote(note) => walk_paragraphs(&mut note.paragraphs, protected, visit),
        Control::HiddenComment(comment) => walk_paragraphs(&mut comment.paragraphs, protected, visit),
        Control::Field(field) => walk_paragraphs(&mut field.memo_paragraphs, protected, visit),
        Control::Ruby(ruby) => visit(Slot::Ruby(&mut ruby.style_id_ref, protected)),
        Control::SectionDef(definition) => {
            for page in &mut definition.master_pages {
                walk_paragraphs(&mut page.paragraphs, protected, &mut *visit)?;
            }
            Ok(())
        }
        // An unparsed control may hold paragraph lists this walk cannot see.
        Control::Unknown(_) => Err(EditDocumentError::UnsupportedContent),
        _ => Ok(()),
    }
}

fn walk_shape(shape: &mut ShapeObject, protected: bool, visit: &mut Visit<'_>) -> Result<(), EditDocumentError> {
    let protected = protected || shape.common().locked;
    match shape {
        ShapeObject::Group(group) => {
            for child in &mut group.children {
                walk_shape(child, protected, &mut *visit)?;
            }
            return walk_caption(group.caption.as_mut(), protected, visit);
        }
        ShapeObject::Picture(picture) => return walk_caption(picture.caption.as_mut(), protected, visit),
        ShapeObject::Chart(chart) => walk_caption(chart.caption.as_mut(), protected, &mut *visit)?,
        ShapeObject::Ole(ole) => walk_caption(ole.caption.as_mut(), protected, &mut *visit)?,
        _ => {}
    }
    if let Some(drawing) = shape.drawing_mut() {
        if let Some(text_box) = drawing.text_box.as_mut() {
            walk_paragraphs(&mut text_box.paragraphs, protected, &mut *visit)?;
        }
        walk_caption(drawing.caption.as_mut(), protected, visit)?;
    }
    Ok(())
}

/// The new ID of every style after moving `from` to `to`.
fn moved_style_ids(count: usize, from: usize, to: usize) -> [u8; 256] {
    let mut order: Vec<usize> = (0..count).collect();
    let moved = order.remove(from);
    order.insert(to, moved);
    let mut new_ids = [0; 256];
    for (new, &old) in order.iter().enumerate() {
        new_ids[old] = new as u8;
    }
    new_ids
}

fn reorder_styles(model: &mut EngineModel, from: usize, to: usize, new_ids: &[u8; 256], hwp: bool) {
    let styles = &mut model.doc_info.styles;
    let moved = styles.remove(from);
    styles.insert(to, moved);
    for style in styles.iter_mut() {
        let next = new_ids[usize::from(style.next_style_id)];
        if style.next_style_id != next {
            style.next_style_id = next;
            style.raw_data = if hwp { Some(serialize_style(style)) } else { None };
        }
    }
    model.doc_info.raw_stream_dirty = true;
}

/// Remaps every style reference of every section. With `rebuild_raw`, a section whose
/// references change must be rebuildable from its model, and its raw stream is dropped.
fn remap_sections(
    model: &mut EngineModel, new_ids: &[u8; 256], count: usize, rebuild_raw: bool,
) -> Result<Vec<StyleReference>, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let mut references = Vec::new();
    for section in &mut model.sections {
        let rebuildable = !rebuild_raw || raw_section_can_rebuild(section, &copy_section_model(section));
        let mut changed = false;
        walk_section(section, &mut |slot: Slot<'_>| -> Result<(), EditDocumentError> {
            match slot {
                Slot::Paragraph(style, text, protected) => {
                    let old = usize::from(*style);
                    if old >= count || protected && usize::from(new_ids[old]) != old {
                        return Err(unsupported);
                    }
                    *style = new_ids[old];
                    changed |= usize::from(*style) != old;
                    references.push(StyleReference::Paragraph { style: *style, text: text.to_owned() });
                }
                Slot::Ruby(style, protected) => {
                    let old = usize::from(*style);
                    if old >= count || protected && usize::from(new_ids[old]) != old {
                        return Err(unsupported);
                    }
                    *style = u16::from(new_ids[old]);
                    changed |= usize::from(*style) != old;
                    references.push(StyleReference::Ruby { style: *style });
                }
            }
            Ok(())
        })?;
        if changed && rebuild_raw {
            if !rebuildable {
                return Err(unsupported);
            }
            section.raw_stream = None;
            section.raw_provenance = None;
        }
    }
    Ok(references)
}

fn style_references(model: &EngineModel) -> Result<Vec<StyleReference>, EditDocumentError> {
    let mut sections = model.sections.clone();
    let mut references = Vec::new();
    for section in &mut sections {
        walk_section(section, &mut |slot: Slot<'_>| -> Result<(), EditDocumentError> {
            references.push(match slot {
                Slot::Paragraph(style, text, _) => StyleReference::Paragraph { style: *style, text: text.to_owned() },
                Slot::Ruby(style, _) => StyleReference::Ruby { style: *style },
            });
            Ok(())
        })?;
    }
    Ok(references)
}

/// Every saved field of the styles except their raw record caches.
fn style_signatures(model: &EngineModel) -> Vec<(String, String, u8, u8, i16, u16, u16, bool)> {
    model.doc_info.styles.iter().map(|style| (
        style.local_name.clone(), style.english_name.clone(), style.style_type, style.next_style_id,
        style.lang_id, style.para_shape_id, style.char_shape_id, style.lock_form,
    )).collect()
}

/// The rest of DocInfo, which a style move must leave as it was.
fn doc_info_without_styles(model: &EngineModel) -> [u8; 32] {
    let mut info = model.doc_info.clone();
    info.styles.clear();
    doc_info_model_digest(&info, &model.doc_properties)
}

/// Every section definition of a section: its own and the copies its paragraphs carry.
fn section_definitions_mut(section: &mut Section) -> Vec<&mut SectionDef> {
    let mut definitions = vec![&mut section.section_def];
    for paragraph in &mut section.paragraphs {
        for control in &mut paragraph.controls {
            if let Control::SectionDef(definition) = control {
                definitions.push(&mut **definition);
            }
        }
    }
    definitions
}

/// A section's model digest without the raw lists of sealed HWP master pages. The
/// engine writes a changed sealed master page from its model, so the raw list of the
/// saved plan is a new rendering of the remapped model; the master page models stay
/// in the digest and must match.
fn comparable_section_digest(section: &Section) -> [u8; 32] {
    let mut section = section.clone();
    for definition in section_definitions_mut(&mut section) {
        if definition.raw_master_pages_seal.is_some() {
            if let Some(start) = definition.raw_master_pages_start() {
                definition.extra_child_records.truncate(start);
            }
        }
    }
    section_model_digest(&section)
}

/// Whether the move renumbers a style reference on any master page.
fn master_page_references_change(model: &EngineModel, new_ids: &[u8; 256]) -> bool {
    let mut changes = false;
    {
        let mut visit = |slot: Slot<'_>| -> Result<(), EditDocumentError> {
            let old = match slot {
                Slot::Paragraph(style, _, _) => usize::from(*style),
                Slot::Ruby(style, _) => usize::from(*style),
            };
            changes |= new_ids.get(old).is_some_and(|new| usize::from(*new) != old);
            Ok(())
        };
        for section in &model.sections {
            let mut section = section.clone();
            for definition in section_definitions_mut(&mut section) {
                for page in &mut definition.master_pages {
                    let _ = walk_paragraphs(&mut page.paragraphs, false, &mut visit);
                }
            }
        }
    }
    changes
}

/// Makes every sealed master page of the model read as changed, so the next save
/// writes it from the model, and drops the raw streams of those sections.
fn force_master_page_rewrite(model: &mut EngineModel) {
    for section in &mut model.sections {
        let mut forced = false;
        for definition in section_definitions_mut(section) {
            if let Some(seal) = definition.raw_master_pages_seal.as_mut() {
                seal[0] ^= 0xff;
                forced = true;
            }
        }
        if forced {
            section.raw_stream = None;
            section.raw_provenance = None;
        }
    }
}

/// The raw master page lists of every section definition, as stored records.
fn raw_master_lists(model: &EngineModel) -> Vec<Vec<(u16, u16, Vec<u8>)>> {
    let mut lists = Vec::new();
    for section in &model.sections {
        let mut section = section.clone();
        for definition in section_definitions_mut(&mut section) {
            let start = definition.raw_master_pages_start().unwrap_or(definition.extra_child_records.len());
            lists.push(definition.extra_child_records[start..].iter()
                .map(|raw| (raw.tag_id, raw.level, raw.data.clone())).collect());
        }
    }
    lists
}

impl EngineDocument {
    /// Moves a paragraph style and remaps every style reference the native model holds.
    /// `move_paragraph_style` uses this only after its narrower owner checks decline.
    pub(super) fn move_paragraph_style_everywhere(&mut self, from: u8, to: u8) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        // Every check below runs on staged copies before anything is edited.
        // A plan that cannot be proven is refused like the narrower owner
        // checks refuse (G038), so callers can tell it from a failed edit.
        let failed = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.ok_or(unsupported)?;
        self.check_style_reference_resources()?;
        let document = self.core.document();
        let count = document.doc_info.styles.len();
        let (from, to) = (usize::from(from), usize::from(to));
        if from == 0 || to == 0 || from >= count || to >= count
            || document.doc_info.styles[from].style_type != 0 || document.doc_info.styles[to].style_type != 0
        {
            return Err(EditDocumentError::InvalidRange);
        }
        if from == to {
            return Ok(false);
        }
        if document.header.encrypted || document.header.distribution
            || document.layout_profile().hwp3_native_layout()
        {
            return Err(unsupported);
        }
        let hwp = format == crate::DocumentFormat::Hwp;
        let new_ids = moved_style_ids(count, from, to);
        let mut planned = document.clone();
        reorder_styles(&mut planned, from, to, &new_ids, hwp);
        remap_sections(&mut planned, &new_ids, count, true)?;

        // The plan must lay out exactly like the current document.
        let pages = 0..self.core.page_count();
        let before = self.layout(crate::PageRange(pages.clone())).map_err(|_| failed)?;
        let stage = |model: &EngineModel| -> Result<crate::Document, EditDocumentError> {
            let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| failed)?;
            staged.inner.core.set_document(model.clone());
            Ok(staged)
        };
        let reopen = |staged: &crate::Document| -> Result<crate::Document, EditDocumentError> {
            crate::open_document(&staged.encode(format).map_err(|_| failed)?).map_err(|_| failed)
        };
        let staged = stage(&planned)?;
        if staged.inner.layout(crate::PageRange(pages)).map_err(|_| failed)? != before {
            return Err(failed);
        }
        // The replacement must keep the planned model as it is, or the edit below
        // would fail after the fact. Refuse it before editing, as the plain path does.
        let planned_sections: Vec<_> = planned.sections.iter().map(section_model_digest).collect();
        let planned_styles = style_signatures(&planned);
        let replaced = staged.inner.core.document();
        if replaced.sections.iter().map(section_model_digest).collect::<Vec<_>>() != planned_sections
            || style_signatures(replaced) != planned_styles
        {
            return Err(failed);
        }

        // Saving the plan must equal saving the unchanged document with the same remap.
        let saved = reopen(&staged)?;
        let baseline = reopen(&stage(document)?)?;
        // An HWP master page whose references change is written from its model, not
        // from its raw list (engine patch `g038-hwp-master`). Rewriting the unchanged
        // saved models must give back the saved raw lists byte for byte, so the model
        // carries everything those lists hold.
        if hwp && master_page_references_change(baseline.inner.core.document(), &new_ids) {
            let mut forced = baseline.inner.core.document().clone();
            force_master_page_rewrite(&mut forced);
            let rewritten = reopen(&stage(&forced)?)?;
            if raw_master_lists(rewritten.inner.core.document()) != raw_master_lists(baseline.inner.core.document()) {
                return Err(failed);
            }
        }
        let mut expected = baseline.inner.core.document().clone();
        if expected.doc_info.styles.len() != count {
            return Err(failed);
        }
        reorder_styles(&mut expected, from, to, &new_ids, hwp);
        let expected_references = remap_sections(&mut expected, &new_ids, count, false).map_err(|_| failed)?;
        let actual = saved.inner.core.document();
        if style_references(actual).map_err(|_| failed)? != expected_references
            || actual.sections.len() != expected.sections.len()
            || actual.sections.iter().zip(&expected.sections)
                .any(|(saved, expected)| comparable_section_digest(saved) != comparable_section_digest(expected))
            || style_signatures(actual) != style_signatures(&expected)
            || doc_info_without_styles(actual) != doc_info_without_styles(&expected)
        {
            return Err(failed);
        }
        let saved_pages = saved.inner.core.page_count();
        if saved_pages != baseline.inner.core.page_count()
            || saved.inner.layout(crate::PageRange(0..saved_pages)).map_err(|_| failed)?
                != baseline.inner.layout(crate::PageRange(0..saved_pages)).map_err(|_| failed)?
        {
            return Err(failed);
        }

        self.atomic_edit(move |core| {
            core.set_document(planned);
            let actual = core.document();
            if actual.sections.iter().map(section_model_digest).collect::<Vec<_>>() != planned_sections
                || style_signatures(actual) != planned_styles
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DocumentFormat;
    use ::rhwp::model::{
        control::{Field, HiddenComment, Ruby},
        header_footer::MasterPage,
    };

    /// Saved documents whose stories reach beyond the owners proved one by one.
    const OWNER_FIXTURES: [(&str, &[u8]); 5] = [
        // Body table with a caption and a rectangle text box.
        ("object-stories", include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx")),
        // A group holding a text box.
        ("grouped-textbox", include_bytes!("../../../../apps/editor-native/tests/fixtures/grouped-textbox.hwpx")),
        // A picture caption.
        ("picture-caption", include_bytes!("../../../../apps/editor-native/tests/fixtures/picture-caption.hwpx")),
        // A table caption over a table with a nested table.
        ("nested-parent-caption", include_bytes!("../../../../apps/editor-native/tests/fixtures/g132-nested-span-parent-caption.hwpx")),
        // A header, a footer and notes.
        ("story", include_bytes!("../../../../apps/editor-native/tests/fixtures/story.hwpx")),
    ];

    const FIRST_NAME: &str = "G038 소유 앞";
    const SECOND_NAME: &str = "G038 소유 뒤";

    /// Adds two adjacent paragraph styles, makes every paragraph list of the fixture
    /// reference them in turn, and reopens the result in `format`.
    fn owner_fixture(source: &[u8], format: DocumentFormat) -> (EngineDocument, u8, u8) {
        let mut seed = EngineDocument::open(source).unwrap();
        let model = seed.core.document_mut();
        let styles = &mut model.doc_info.styles;
        let first = u8::try_from(styles.len()).unwrap();
        let second = first + 1;
        for (name, next) in [(FIRST_NAME, second), (SECOND_NAME, first)] {
            let mut style = styles[0].clone();
            style.local_name = name.into();
            style.english_name = String::new();
            style.next_style_id = next;
            style.raw_data = None;
            styles.push(style);
        }
        model.doc_info.raw_stream_dirty = true;
        for section in &mut model.sections {
            let mut index = 0usize;
            walk_section(section, &mut |slot: Slot<'_>| -> Result<(), EditDocumentError> {
                // Protected owners keep their references; a move refuses to renumber them.
                if let Slot::Paragraph(style, _, false) = slot {
                    *style = if index % 2 == 0 { first } else { second };
                    index += 1;
                }
                Ok(())
            }).unwrap();
            section.raw_stream = None;
            section.raw_provenance = None;
        }
        let canonical = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
        (canonical, first, second)
    }

    fn swapped(references: &[StyleReference], first: u8, second: u8) -> Vec<StyleReference> {
        let swap = |style: u8| if style == first { second } else if style == second { first } else { style };
        references.iter().map(|reference| match reference {
            StyleReference::Paragraph { style, text } => StyleReference::Paragraph { style: swap(*style), text: text.clone() },
            StyleReference::Ruby { style } => StyleReference::Ruby {
                style: u8::try_from(*style).map_or(*style, |style| u16::from(swap(style))),
            },
        }).collect()
    }

    fn assert_owner_order(name: &str, source: &[u8], format: DocumentFormat) {
        let (mut document, first, second) = owner_fixture(source, format);
        let before = style_references(document.core.document()).unwrap();
        let body: usize = document.core.document().sections.iter().map(|section| section.paragraphs.len()).sum();
        let referenced = before.iter().filter(|reference| matches!(reference,
            StyleReference::Paragraph { style, .. } if *style == first || *style == second)).count();
        assert!(referenced > body, "{name} {format:?}: {referenced} references, {body} body paragraphs");
        let unchanged = document.encode(format).unwrap();

        assert_eq!(document.move_paragraph_style(first, second), Ok(true), "{name} {format:?}");
        let expected = swapped(&before, first, second);
        assert_eq!(style_references(document.core.document()).unwrap(), expected, "{name} {format:?}");
        let declarations = document.paragraph_style_declarations();
        assert!(declarations.contains(&(second, FIRST_NAME.into())), "{name} {format:?}: {declarations:?}");
        assert!(declarations.contains(&(first, SECOND_NAME.into())), "{name} {format:?}: {declarations:?}");
        let styles = &document.core.document().doc_info.styles;
        assert_eq!((styles[usize::from(second)].next_style_id, styles[usize::from(first)].next_style_id), (first, second));

        let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
        assert_eq!(style_references(reopened.core.document()).unwrap(), expected, "{name} {format:?} reopened");
        // Moving back restores every reference and the saved bytes of the definitions.
        assert_eq!(document.move_paragraph_style(second, first), Ok(true), "{name} {format:?} back");
        assert_eq!(style_references(document.core.document()).unwrap(), before, "{name} {format:?} back");
        let restored = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
        let original = EngineDocument::open(&unchanged).unwrap();
        assert_eq!(style_references(restored.core.document()).unwrap(),
            style_references(original.core.document()).unwrap(), "{name} {format:?} restored");
        assert_eq!(style_signatures(restored.core.document()), style_signatures(original.core.document()));
    }

    #[test]
    fn g038_all_owner_style_order_hwpx() {
        for (name, source) in OWNER_FIXTURES {
            assert_owner_order(name, source, DocumentFormat::Hwpx);
        }
    }

    #[test]
    fn g038_all_owner_style_order_hwp() {
        for (name, source) in OWNER_FIXTURES {
            assert_owner_order(name, source, DocumentFormat::Hwp);
        }
    }

    #[test]
    fn g038_all_owner_walk_covers_comments_memos_master_pages_and_ruby() {
        let paragraph = |style: u8| {
            let mut paragraph = Paragraph::default();
            paragraph.style_id = style;
            paragraph
        };
        let ruby = |style: u16| {
            let mut ruby = Ruby::default();
            ruby.style_id_ref = style;
            Control::Ruby(ruby)
        };
        let mut host = paragraph(1);
        host.controls.push(ruby(2));
        let mut comment = HiddenComment::default();
        comment.paragraphs.push(paragraph(2));
        host.controls.push(Control::HiddenComment(Box::new(comment)));
        let mut memo = Field::default();
        memo.memo_paragraphs = vec![paragraph(1), paragraph(3)];
        host.controls.push(Control::Field(memo));
        let mut master = MasterPage::default();
        master.paragraphs.push(paragraph(2));
        let mut section = Section::default();
        section.section_def.master_pages.push(master);
        section.paragraphs = vec![host, paragraph(0)];
        let mut model = EngineModel::default();
        model.sections.push(section);
        // Moving style 1 to position 2 exchanges 1 and 2; 0 and 3 keep their IDs.
        let new_ids = moved_style_ids(4, 1, 2);
        assert_eq!(&new_ids[..4], &[0, 2, 1, 3]);
        let references = remap_sections(&mut model, &new_ids, 4, true).unwrap();
        let paragraph_styles: Vec<_> = references.iter().map(|reference| match reference {
            StyleReference::Paragraph { style, .. } => (0, u16::from(*style)),
            StyleReference::Ruby { style } => (1, *style),
        }).collect();
        // Master page first, then the host, its ruby, comment, memo paragraphs, and the next paragraph.
        assert_eq!(paragraph_styles, vec![(0, 1), (0, 2), (1, 1), (0, 1), (0, 2), (0, 3), (0, 0)]);
        assert_eq!(style_references(&model).unwrap(), references);

        // A reference past the style table stops the plan before anything is accepted.
        let mut broken = model.clone();
        broken.sections[0].paragraphs[1].controls.push(ruby(9));
        assert_eq!(remap_sections(&mut broken, &new_ids, 4, true), Err(EditDocumentError::UnsupportedContent));
    }

    #[test]
    fn g038_all_owner_walk_keeps_locked_objects_and_protected_cells() {
        use ::rhwp::model::{
            shape::{RectangleShape, ShapeObject, TextBox},
            table::{Cell, Table},
        };
        let paragraph = |style: u8| {
            let mut paragraph = Paragraph::default();
            paragraph.style_id = style;
            paragraph
        };
        let new_ids = moved_style_ids(4, 1, 2);
        let model_with = |control: Control| {
            let mut host = paragraph(0);
            host.controls.push(control);
            let mut section = Section::default();
            section.paragraphs.push(host);
            let mut model = EngineModel::default();
            model.sections.push(section);
            model
        };
        let protected_cell = |style: u8| {
            let mut cell = Cell::default();
            cell.set_cell_protect(true);
            cell.paragraphs.push(paragraph(style));
            let mut table = Table::default();
            table.cells.push(cell);
            Control::Table(Box::new(table))
        };
        let locked_table = |style: u8| {
            let mut cell = Cell::default();
            cell.paragraphs.push(paragraph(style));
            let mut table = Table::default();
            table.common.locked = true;
            table.cells.push(cell);
            Control::Table(Box::new(table))
        };
        let locked_rectangle = |style: u8| {
            let mut rectangle = RectangleShape::default();
            rectangle.common.locked = true;
            let mut text_box = TextBox::default();
            text_box.paragraphs.push(paragraph(style));
            rectangle.drawing.text_box = Some(text_box);
            Control::Shape(Box::new(ShapeObject::Rectangle(rectangle)))
        };
        let guards: [(&str, &dyn Fn(u8) -> Control); 3] = [
            ("protected cell", &protected_cell), ("locked table", &locked_table), ("locked rectangle", &locked_rectangle),
        ];
        for (name, guarded) in guards {
            // A protected owner may hold a reference the move leaves alone.
            let mut untouched = model_with(guarded(3));
            assert!(remap_sections(&mut untouched, &new_ids, 4, true).is_ok(), "{name}");
            // It may not hold one the move would renumber; nothing is accepted.
            let mut renumbered = model_with(guarded(1));
            assert_eq!(remap_sections(&mut renumbered, &new_ids, 4, true),
                Err(EditDocumentError::UnsupportedContent), "{name}");
        }
    }

    /// N013: the engine's blank template carries a track-change record whose payload
    /// is not zeroed. A never-saved document and one saved straight to HWP carry the
    /// same bytes, and the style ports accept them; any other payload stays opaque.
    #[test]
    fn n013_new_documents_keep_a_known_track_change_record() {
        use crate::{new_document, open_document, NewDocument};
        use ::rhwp::parser::tags::HWPTAG_TRACKCHANGE;
        let template_record = |document: &crate::Document| document.inner.core.document().doc_info.extra_records.iter()
            .any(|record| record.tag_id == HWPTAG_TRACKCHANGE && record.data.iter().skip(4).any(|&byte| byte != 0));
        let mut created = new_document(NewDocument::default()).unwrap();
        assert!(template_record(&created), "the blank template payload is not zeroed");
        assert_eq!(created.inner.check_style_reference_resources(), Ok(()), "a never-saved document");
        created.create_paragraph_style(0, "N013 새 문서").unwrap();
        let mut saved = open_document(&created.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert!(template_record(&saved), "the HWP writer keeps the record");
        assert_eq!(saved.inner.check_style_reference_resources(), Ok(()), "saved straight to HWP");

        let records = &mut saved.inner.core.document_mut().doc_info.extra_records;
        let track = records.iter_mut().find(|record| record.tag_id == HWPTAG_TRACKCHANGE).unwrap();
        track.data[8] ^= 0xff;
        assert_eq!(saved.inner.check_style_reference_resources(), Err(EditDocumentError::UnsupportedContent));
    }

    /// The master page seal of the engine patch `g038-hwp-master` is absent from a
    /// document without master pages, such as a new document with a table saved as
    /// HWPX and converted to HWP (the input of `native_cell_subdivision`). For such
    /// a document the HWP writer takes exactly its earlier path.
    #[test]
    fn g038_master_page_seal_is_absent_without_master_pages() {
        use crate::{new_document, open_document, BodyParagraph, DocumentEdit, NewDocument, TextPosition};
        let mut source = new_document(NewDocument::default()).unwrap();
        source.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 }, rows: 2, columns: 2,
        }).unwrap();
        let hwpx = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let hwp = open_document(&hwpx.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        for (format, document) in [(DocumentFormat::Hwpx, &hwpx), (DocumentFormat::Hwp, &hwp)] {
            let mut section = document.inner.core.document().sections[0].clone();
            for definition in section_definitions_mut(&mut section) {
                assert!(definition.master_pages.is_empty(), "{format:?}");
                assert_eq!(definition.raw_master_pages_start(), None, "{format:?}");
                assert_eq!(definition.raw_master_pages_seal, None, "{format:?}");
                assert_eq!(definition.stale_raw_master_pages_start(), None, "{format:?}");
            }
        }
    }

    /// A master page read from an HWP file is a raw list in its section definition.
    /// With the engine patch `g038-hwp-master` the renumbered reference reaches the
    /// file, a second move works on the rewritten list, and moving back gives the
    /// original raw list byte for byte. HWPX writes master pages from the model.
    #[test]
    fn g038_hwp_master_page_references_reach_the_file() {
        use crate::{new_document, open_document, BodyParagraph, DocumentEdit, NewDocument, TextRange};
        const FRONT: &str = "G038 바탕쪽 앞";
        const BACK: &str = "G038 바탕쪽 뒤";
        const MASTER: &str = r##"{"text":"바탕쪽 글","x":0,"y":0,"fontSize":1000,"color":"#000000","bold":false}"##;
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let mut source = new_document(NewDocument::default()).unwrap();
        source.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "본문" })
            .unwrap();
        let front = source.create_paragraph_style(0, FRONT).unwrap();
        let back = source.create_paragraph_style(0, BACK).unwrap();
        assert_eq!(back, front + 1);
        let mut seed = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        seed.inner.core.set_master_page_text_native(0, "both", MASTER).unwrap();
        let section = &mut seed.inner.core.document_mut().sections[0];
        for definition in section_definitions_mut(section) {
            for page in &mut definition.master_pages {
                for paragraph in &mut page.paragraphs {
                    paragraph.style_id = back;
                }
            }
        }
        section.raw_stream = None;
        let master_styles = |document: &crate::Document| -> Vec<u8> {
            let mut section = document.inner.core.document().sections[0].clone();
            let styles: Vec<u8> = section_definitions_mut(&mut section).into_iter().flat_map(|definition| {
                definition.master_pages.iter()
                    .flat_map(|page| page.paragraphs.iter().map(|paragraph| paragraph.style_id))
                    .collect::<Vec<_>>()
            }).collect();
            styles
        };
        let only = |styles: Vec<u8>, style: u8| !styles.is_empty() && styles.iter().all(|found| *found == style);

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            assert!(only(master_styles(&document), back), "{format:?}: {:?}", master_styles(&document));
            let sealed = document.inner.core.document().sections[0].section_def.raw_master_pages_seal.is_some();
            assert_eq!(sealed, format == DocumentFormat::Hwp, "{format:?}: only HWP keeps a raw master list");
            let raw_before = raw_master_lists(document.inner.core.document());
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();

            assert_eq!(document.move_paragraph_style(back, front), Ok(true), "{format:?}");
            assert!(only(master_styles(&document), front), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(only(master_styles(&reopened), front), "{format:?}: the renumbered reference reaches the file");
            assert!(reopened.paragraph_style_declarations().contains(&(front, BACK.into())), "{format:?}");
            assert!(reopened.paragraph_style_declarations().contains(&(back, FRONT.into())), "{format:?}");

            // The live master page is now written from its model; a second move works too.
            assert_eq!(document.move_paragraph_style(front, back), Ok(true), "{format:?} back");
            let restored = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(only(master_styles(&restored), back), "{format:?} back");
            assert_eq!(raw_master_lists(restored.inner.core.document()), raw_before, "{format:?}: the same raw list");

            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == before, "{format:?}: one undo step");
        }
    }

    /// `g038_refuses_opaque_style_records_and_special_stories` inserts a 1×1
    /// table and moves a style at once, and that move is refused: the plan is
    /// proved against a fresh layout of the planned model, and the live layout
    /// right after an insertion is not shown to match it. A move must not
    /// reflow the screen, so that refusal stays. Saved and reopened, the same
    /// document moves, in both formats, as one undo step.
    #[test]
    fn g038_inserted_table_document_moves_after_save_and_reopen() {
        use crate::{new_document, open_document, BodyParagraph, DocumentEdit, NewDocument, PageRange, TextPosition};
        const NAME: &str = "사용자 G038";
        let mut seed = new_document(NewDocument::default()).unwrap();
        let user = seed.create_paragraph_style(0, NAME).unwrap();
        let mut inserted = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        inserted.apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 }, rows: 1, columns: 1,
        }).unwrap();
        let saved = inserted.encode(DocumentFormat::Hwpx).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&open_document(&saved).unwrap().encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let layout = document.layout(PageRange(0..1)).unwrap();
            assert_eq!(layout.pages[0].table_cells.len(), 1, "{format:?}");
            let checkpoint = document.checkpoint().unwrap();
            assert_eq!(document.move_paragraph_style(user, 1), Ok(true), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.paragraph_style_declarations().contains(&(1, NAME.into())), "{format:?}");
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), layout, "{format:?}");
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
        }
    }

    /// Numbering heads and bullets name a character shape, not a style. A
    /// paragraph style whose character shape they also draw with
    /// (`ReferencedByResources` for a character style) still moves, and the
    /// heads keep their shape and the paragraph its number.
    #[test]
    fn g038_style_order_keeps_numbering_and_bullet_heads_on_the_style_shape() {
        use crate::{
            new_document, open_document, BasicNumbering, BasicNumberingPattern, BodyParagraph, DocumentEdit,
            NewDocument, TextRange,
        };
        const TEXT: &str = "번호 문단🙂";
        const NAME: &str = "G038 번호 스타일";
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let mut source = new_document(NewDocument::default()).unwrap();
        source.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body, bytes: 0..0 }, replacement: TEXT })
            .unwrap();
        let builtin = source.paragraph_style_declarations().into_iter().find(|(id, _)| *id != 0).unwrap().0;
        let user = source.create_paragraph_style(builtin, NAME).unwrap();
        source.set_body_paragraph_style(body, user).unwrap();
        let numbering = source.create_basic_numbering(body, BasicNumbering {
            pattern: BasicNumberingPattern::Decimal, level: 0, start: 1,
        }).unwrap();
        let model = source.inner.core.document_mut();
        let shape = u32::from(model.doc_info.styles[usize::from(user)].char_shape_id);
        for head in &mut model.doc_info.numberings[usize::from(numbering - 1)].heads {
            head.char_shape_id = shape;
        }
        model.doc_info.bullets.push(::rhwp::model::style::Bullet { bullet_char: '●', char_shape_id: shape, ..Default::default() });
        model.doc_info.bullet_count = model.doc_info.bullets.len() as u32;
        model.doc_info.raw_stream_dirty = true;
        let source = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let heads = |document: &crate::Document| {
            let info = &document.inner.core.document().doc_info;
            let numbering: Vec<Vec<u32>> = info.numberings.iter()
                .map(|numbering| numbering.heads.iter().map(|head| head.char_shape_id).collect()).collect();
            let bullets: Vec<u32> = info.bullets.iter().map(|bullet| bullet.char_shape_id).collect();
            (numbering, bullets)
        };
        let expected = heads(&source);
        assert!(expected.1.contains(&shape) && expected.0[usize::from(numbering - 1)].contains(&shape), "{expected:?}");

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            assert_eq!(heads(&document), expected, "{format:?}");
            let numbered = document.body_paragraph_numbering(body).unwrap();
            assert!(numbered.is_some(), "{format:?}");
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            assert_eq!(document.move_paragraph_style(user, builtin), Ok(true), "{format:?}");

            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_paragraph_style(body), Ok(builtin), "{format:?}");
            assert!(reopened.paragraph_style_declarations().contains(&(builtin, NAME.into())), "{format:?}");
            assert_eq!(reopened.body_paragraph_numbering(body), Ok(numbered), "{format:?}");
            assert_eq!(heads(&reopened), expected, "{format:?}: the heads keep the character shape");
            assert_eq!(reopened.paragraph_text(body), Ok(TEXT));
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
        }
    }
}
