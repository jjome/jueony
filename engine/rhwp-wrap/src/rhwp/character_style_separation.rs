//! N012: separating a named character style from a record it shares.
//!
//! A run stores only a character-shape ID, so a record that another style
//! declares holds the text of both styles and the file cannot say which run
//! came from which. The user decides instead: the style gets a copy of the
//! record and only the ranges the user picked move to the copy, as one edit.
//! The copy has the same content, so no text changes its look.
//!
//! A record that only numbering heads or bullets share with the style holds
//! the style's text alone (direct formatting never resolves to a declared
//! record). Every stored reference in the sections then moves to the copy and
//! the numbering and bullet definitions keep the previous record.

use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, section_model_digest, DocInfoSeal, SectionSeal},
    shape::{Caption, DrawingObjAttr, ShapeObject},
    style::CharShape,
};

use super::super::{
    preservation::{
        copy_section_model, doc_info_can_rebuild, document_resource_state, raw_section_can_rebuild, ResourceState,
    },
    EngineDocument,
};
use super::{char_raw_can_rebuild, char_shape_semantics, linked_ranges, normalized_section, stored_reference_total};
use crate::{CharacterStyleLinkedRange, CharacterStyleOwnership, CharacterStyleStory, EditDocumentError};

/// The ranges `linked_ranges` lists, in its order, and whether each moves.
struct Picks<'a> {
    chosen: &'a [bool],
    next: usize,
    /// A picked range on a master page. The section definition and its
    /// control both carry master page copies, so one move cannot be proved.
    master_page: bool,
}

impl Picks<'_> {
    fn take(&mut self, in_master_page: bool) -> Result<bool, EditDocumentError> {
        let picked = *self.chosen.get(self.next).ok_or(EditDocumentError::UnsupportedContent)?;
        self.next += 1;
        if picked && in_master_page {
            self.master_page = true;
        }
        Ok(picked)
    }
}

impl EngineDocument {
    /// Gives a style that shares its record with other styles a copy of the
    /// record and moves the picked linked ranges to it, as one edit. `listed`
    /// is the number of linked ranges the caller read with `definition`, and
    /// `picked` holds indexes into that list. Ranges on master pages cannot be
    /// picked. With nothing picked this is `dedicate_character_style_shape`.
    pub(crate) fn separate_character_style_ranges(
        &mut self, style: u8, definition: [u8; 32], listed: usize, picked: &[usize],
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let link = self.character_style_link(style)?;
        if link.definition != definition || link.linked.len() != listed {
            return Err(EditDocumentError::InvalidRange);
        }
        if !matches!(link.ownership, CharacterStyleOwnership::SharedWithStyles(_)) {
            return Err(unsupported);
        }
        let mut chosen = vec![false; listed];
        for &index in picked {
            if index >= listed || std::mem::replace(&mut chosen[index], true) {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        if link.linked.iter().zip(&chosen).any(|(range, picked)| *picked && range.story == CharacterStyleStory::MasterPage) {
            return Err(unsupported);
        }
        if picked.is_empty() {
            return self.dedicate_character_style_shape(style, definition);
        }

        let document = self.core.document();
        let current = &document.doc_info.char_shapes[usize::from(link.shape)];
        if !doc_info_can_rebuild(document) || !char_raw_can_rebuild(current) {
            return Err(unsupported);
        }
        let old = u32::from(link.shape);
        let new_id = u16::try_from(document.doc_info.char_shapes.len()).map_err(|_| unsupported)?;
        let new_shape = u32::from(new_id);
        let mut copy = current.clone();
        copy.raw_data = None;

        let mut planned = document.clone();
        planned.doc_info.char_shapes.push(copy.clone());
        let declaration = &mut planned.doc_info.styles[usize::from(style)];
        declaration.char_shape_id = new_id;
        declaration.raw_data = None;
        planned.doc_info.raw_stream_dirty = true;
        let mut picks = Picks { chosen: &chosen, next: 0, master_page: false };
        let mut edited = Vec::new();
        for (index, section) in planned.sections.iter_mut().enumerate() {
            if move_picked_section(section, old, new_shape, &mut picks)? == 0 {
                continue;
            }
            let original = &document.sections[index];
            if !raw_section_can_rebuild(original, &copy_section_model(original)) {
                return Err(unsupported);
            }
            section.raw_stream = None;
            edited.push(index);
        }
        if picks.next != listed || picks.master_page {
            return Err(unsupported);
        }
        let split = |wanted: bool| -> Vec<CharacterStyleLinkedRange> {
            link.linked.iter().zip(&chosen).filter(|(_, picked)| **picked == wanted).map(|(range, _)| range.clone()).collect()
        };
        let (moving, staying) = (split(true), split(false));
        // The planned model must list exactly the picked ranges on the copy
        // and the others on the shared record.
        if linked_ranges(&planned, new_shape).0 != moving || linked_ranges(&planned, old).0 != staying {
            return Err(unsupported);
        }
        let plan = PlannedMove {
            style, new_id, old, copy, moving, staying,
            references: (stored_reference_total(&planned, old)?, stored_reference_total(&planned, new_shape)?),
            resources: document_resource_state(&planned),
            sections: edited.iter().map(|&index| normalized_section(&planned.sections[index]))
                .collect::<Result<Vec<_>, _>>()?,
            untouched: document.sections.iter().enumerate()
                .filter(|(index, _)| !edited.contains(index))
                .map(|(index, section)| (
                    index, section_model_digest(section),
                    section.raw_stream.as_deref().map(bytes_digest), section.raw_provenance.clone(),
                )).collect(),
            edited,
            raw: document.doc_info.raw_stream.as_deref().map(bytes_digest),
            seal: document.doc_info.raw_provenance.clone(),
        };
        let format = self.opened_format;
        self.atomic_edit(move |core| {
            core.set_document(planned);
            plan.check(core.document()).then_some(()).ok_or(failed)?;
            if let Some(format) = format {
                let saved = match format {
                    crate::DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                    crate::DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
                }.map_err(|_| unsupported)?;
                if !saved.content_loss().is_empty() {
                    return Err(unsupported);
                }
                let reopened = Self::open(&saved.into_bytes()).map_err(|_| unsupported)?;
                plan.check_saved(reopened.core.document()).then_some(()).ok_or(failed)?;
            }
            Ok(plan.new_id)
        })
    }

    /// Gives a style whose record numbering heads or bullets also draw with a
    /// copy of the record, and moves every stored reference in the sections to
    /// it, as one edit. The numbering and bullet definitions are not changed.
    pub(crate) fn separate_character_style_from_resources(
        &mut self, style: u8, definition: [u8; 32],
    ) -> Result<u16, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let link = self.character_style_link(style)?;
        if link.definition != definition {
            return Err(EditDocumentError::InvalidRange);
        }
        if link.ownership != CharacterStyleOwnership::ReferencedByResources {
            return Err(unsupported);
        }
        let document = self.core.document();
        let current = &document.doc_info.char_shapes[usize::from(link.shape)];
        if !char_raw_can_rebuild(current) {
            return Err(unsupported);
        }
        let heads = resource_references(document, u32::from(link.shape));
        let mut copy = current.clone();
        copy.raw_data = None;
        let new_id = self.install_definition_shape(style, copy, Some(u32::from(link.shape)))?;
        // `install_definition_shape` moved only section references.
        if resource_references(self.core.document(), u32::from(link.shape)) != heads {
            return Err(EditDocumentError::EditFailed);
        }
        Ok(new_id)
    }
}

/// Numbering heads and bullets that draw with `shape`, by position.
fn resource_references(document: &EngineModel, shape: u32) -> Vec<(usize, usize)> {
    let info = &document.doc_info;
    let numbering = info.numberings.iter().enumerate().flat_map(|(index, numbering)| {
        numbering.heads.iter().enumerate()
            .filter(move |(_, head)| head.char_shape_id == shape)
            .map(move |(level, _)| (index, level))
    });
    let bullets = info.bullets.iter().enumerate()
        .filter(|(_, bullet)| bullet.char_shape_id == shape)
        .map(|(index, _)| (usize::MAX, index));
    numbering.chain(bullets).collect()
}

/// What a picked move must leave in the live and in the saved document.
struct PlannedMove {
    style: u8,
    new_id: u16,
    old: u32,
    copy: CharShape,
    moving: Vec<CharacterStyleLinkedRange>,
    staying: Vec<CharacterStyleLinkedRange>,
    /// Stored references of the shared record and of the copy.
    references: (usize, usize),
    resources: ResourceState,
    edited: Vec<usize>,
    sections: Vec<serde_json::Value>,
    untouched: Vec<(usize, [u8; 32], Option<[u8; 32]>, Option<SectionSeal>)>,
    raw: Option<[u8; 32]>,
    seal: Option<DocInfoSeal>,
}

impl PlannedMove {
    fn check(&self, document: &EngineModel) -> bool {
        let new_shape = u32::from(self.new_id);
        document_resource_state(document) == self.resources
            && document.doc_info.raw_stream.as_deref().map(bytes_digest) == self.raw
            && document.doc_info.raw_provenance == self.seal
            && self.untouched.iter().all(|(index, digest, raw, provenance)| {
                document.sections.get(*index).is_some_and(|section| {
                    section_model_digest(section) == *digest
                        && section.raw_stream.as_deref().map(bytes_digest) == *raw
                        && section.raw_provenance == *provenance
                })
            })
            // Recomposition may rewrite line layout. Everything else stays.
            && self.edited.iter().zip(&self.sections).all(|(index, expected)| {
                document.sections.get(*index).is_some_and(|section| normalized_section(section).ok().as_ref() == Some(expected))
            })
            && stored_reference_total(document, self.old).ok() == Some(self.references.0)
            && stored_reference_total(document, new_shape).ok() == Some(self.references.1)
            && self.check_saved(document)
    }

    /// The parts both writers keep: the linked ranges on each record, the
    /// copy's content and the declaration.
    fn check_saved(&self, document: &EngineModel) -> bool {
        let new_shape = u32::from(self.new_id);
        linked_ranges(document, new_shape).0 == self.moving
            && linked_ranges(document, self.old).0 == self.staying
            && document.doc_info.char_shapes.get(usize::from(self.new_id))
                .is_some_and(|saved| char_shape_semantics(saved) == char_shape_semantics(&self.copy))
            && document.doc_info.styles.get(usize::from(self.style)).map(|entry| entry.char_shape_id) == Some(self.new_id)
    }
}

/// Moves the picked ranges of one section, walking paragraphs in the order
/// `linked_ranges` lists them: body paragraphs with their stories, then the
/// master pages of the section definition.
fn move_picked_section(
    section: &mut Section, old: u32, new: u32, picks: &mut Picks<'_>,
) -> Result<usize, EditDocumentError> {
    let mut moved = move_picked_list(&mut section.paragraphs, old, new, picks, false)?;
    for master in &mut section.section_def.master_pages {
        moved += move_picked_list(&mut master.paragraphs, old, new, picks, true)?;
    }
    Ok(moved)
}

fn move_picked_list(
    items: &mut [Paragraph], old: u32, new: u32, picks: &mut Picks<'_>, master: bool,
) -> Result<usize, EditDocumentError> {
    let mut moved = 0;
    for paragraph in items {
        moved += move_picked_tree(paragraph, old, new, picks, master)?;
    }
    Ok(moved)
}

/// The paragraph first, then its controls, like `walk`.
fn move_picked_tree(
    paragraph: &mut Paragraph, old: u32, new: u32, picks: &mut Picks<'_>, master: bool,
) -> Result<usize, EditDocumentError> {
    let mut moved = move_picked_runs(paragraph, old, new, picks, master)?;
    for control in &mut paragraph.controls {
        moved += match control {
            Control::Table(table) => {
                let mut count = 0;
                for cell in &mut table.cells {
                    count += move_picked_list(&mut cell.paragraphs, old, new, picks, master)?;
                }
                count + move_picked_caption(&mut table.caption, old, new, picks, master)?
            }
            Control::Picture(picture) => move_picked_caption(&mut picture.caption, old, new, picks, master)?,
            Control::Shape(object) => move_picked_shape(object, old, new, picks, master)?,
            Control::Header(header) => move_picked_list(&mut header.paragraphs, old, new, picks, master)?,
            Control::Footer(footer) => move_picked_list(&mut footer.paragraphs, old, new, picks, master)?,
            Control::Footnote(note) => move_picked_list(&mut note.paragraphs, old, new, picks, master)?,
            Control::Endnote(note) => move_picked_list(&mut note.paragraphs, old, new, picks, master)?,
            Control::HiddenComment(memo) => move_picked_list(&mut memo.paragraphs, old, new, picks, master)?,
            Control::Field(field) => move_picked_list(&mut field.memo_paragraphs, old, new, picks, master)?,
            // Master pages are listed once, from the section definition.
            _ => 0,
        };
    }
    Ok(moved)
}

fn move_picked_caption(
    caption: &mut Option<Caption>, old: u32, new: u32, picks: &mut Picks<'_>, master: bool,
) -> Result<usize, EditDocumentError> {
    match caption {
        Some(caption) => move_picked_list(&mut caption.paragraphs, old, new, picks, master),
        None => Ok(0),
    }
}

fn move_picked_drawing(
    drawing: &mut DrawingObjAttr, old: u32, new: u32, picks: &mut Picks<'_>, master: bool,
) -> Result<usize, EditDocumentError> {
    let text = match &mut drawing.text_box {
        Some(text) => move_picked_list(&mut text.paragraphs, old, new, picks, master)?,
        None => 0,
    };
    Ok(text + move_picked_caption(&mut drawing.caption, old, new, picks, master)?)
}

fn move_picked_shape(
    object: &mut ShapeObject, old: u32, new: u32, picks: &mut Picks<'_>, master: bool,
) -> Result<usize, EditDocumentError> {
    Ok(match object {
        ShapeObject::Picture(picture) => move_picked_caption(&mut picture.caption, old, new, picks, master)?,
        ShapeObject::Group(group) => {
            let mut count = 0;
            for child in &mut group.children {
                count += move_picked_shape(child, old, new, picks, master)?;
            }
            count + move_picked_caption(&mut group.caption, old, new, picks, master)?
        }
        ShapeObject::Chart(chart) => {
            move_picked_drawing(&mut chart.drawing, old, new, picks, master)?
                + move_picked_caption(&mut chart.caption, old, new, picks, master)?
        }
        ShapeObject::Ole(ole) => {
            move_picked_drawing(&mut ole.drawing, old, new, picks, master)?
                + move_picked_caption(&mut ole.caption, old, new, picks, master)?
        }
        _ => match object.drawing_mut() {
            Some(drawing) => move_picked_drawing(drawing, old, new, picks, master)?,
            None => 0,
        },
    })
}

/// Moves the run records of the picked ranges in one paragraph. A range is a
/// stretch of characters whose effective record is `old`, as
/// `paragraph_runs` lists it; a record that covers no character stays.
fn move_picked_runs(
    paragraph: &mut Paragraph, old: u32, new: u32, picks: &mut Picks<'_>, master: bool,
) -> Result<usize, EditDocumentError> {
    let entries = &paragraph.char_shapes;
    if !entries.iter().any(|entry| entry.char_shape_id == old)
        || paragraph.char_offsets.len() != paragraph.text.chars().count()
        || !entries.is_sorted_by_key(|entry| entry.start_pos)
    {
        return Ok(0);
    }
    let mut moving = vec![false; entries.len()];
    let mut current = 0usize;
    let mut inside = None;
    for &offset in &paragraph.char_offsets {
        while current + 1 < entries.len() && entries[current + 1].start_pos <= offset {
            current += 1;
        }
        if entries[current].char_shape_id != old {
            inside = None;
            continue;
        }
        let picked = match inside {
            Some(picked) => picked,
            None => {
                let picked = picks.take(master)?;
                inside = Some(picked);
                picked
            }
        };
        if picked {
            moving[current] = true;
        }
    }
    let mut count = 0;
    for (entry, moves) in paragraph.char_shapes.iter_mut().zip(&moving) {
        if *moves {
            entry.char_shape_id = new;
            count += 1;
        }
    }
    if count > 0 {
        // The stored line partition no longer matches its character input.
        paragraph.invalidate_layout_inputs();
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        new_document, open_document, BodyParagraph, CharacterStyleDefinitionChange, CharacterStyleRange,
        DocumentEdit, DocumentFormat, FontSlant, FontWeight, NewDocument, TextPosition, TextRange,
    };

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
    const TEXT: &str = "가나🙂다라\n마바사";

    fn seeded() -> crate::Document {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let (first, second) = TEXT.split_once('\n').unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: first,
        }).unwrap();
        seed.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: FIRST, byte: first.len() } }).unwrap();
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: SECOND, bytes: 0..0 }, replacement: second,
        }).unwrap();
        open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap()
    }

    fn ids(document: &crate::Document, paragraph: BodyParagraph) -> Vec<u32> {
        super::super::super::body_fonts::effective_shape_ids(
            &document.inner.core.document().sections[paragraph.section].paragraphs[paragraph.paragraph],
        ).collect()
    }

    fn declared(document: &crate::Document, style: u8) -> u32 {
        u32::from(document.inner.core.document().doc_info.styles[usize::from(style)].char_shape_id)
    }

    fn italic() -> CharacterStyleDefinitionChange {
        CharacterStyleDefinitionChange { slant: Some(FontSlant::Italic), ..Default::default() }
    }

    #[test]
    fn n012_shared_style_separation_moves_only_the_picked_ranges_in_both_formats() {
        let seed = seeded();
        let first = TEXT.split_once('\n').unwrap().0;
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let plain = ids(&document, FIRST)[0];
            // A plain creation reuses the record the default paragraph style declares.
            let style = document.create_body_character_style(
                TextRange { paragraph: FIRST, bytes: 0.."가나".len() }, "N012 분리",
            ).unwrap();
            let link = document.character_style_link(style).unwrap();
            assert!(matches!(link.ownership, CharacterStyleOwnership::SharedWithStyles(_)), "{format:?}");
            assert_eq!(u32::from(link.shape), plain);
            let texts: Vec<&str> = link.linked.iter().map(|range| range.text.as_str()).collect();
            let picked = texts.iter().position(|text| *text == first)
                .unwrap_or_else(|| panic!("{format:?}: {texts:?}"));
            let listed = link.linked.len();
            assert!(listed >= 2, "{format:?}: {texts:?}");

            // A stale list and a repeated or unknown index are refused unchanged.
            let before = document.encode(format).unwrap();
            for (count, picks) in [(listed + 1, vec![picked]), (listed, vec![picked, picked]), (listed, vec![listed])] {
                assert_eq!(
                    document.separate_character_style_ranges(style, link.definition, count, &picks),
                    Err(EditDocumentError::InvalidRange), "{format:?}",
                );
            }
            assert!(document.encode(format).unwrap() == before);

            let checkpoint = document.checkpoint().unwrap();
            let copy = document.separate_character_style_ranges(style, link.definition, listed, &[picked])
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let copy = u32::from(copy);
            assert_ne!(copy, plain);
            assert_eq!(declared(&document, style), copy);
            let first_ids = ids(&document, FIRST);
            assert!(first_ids.iter().all(|id| *id == copy), "{format:?}: {first_ids:?}");
            assert!(ids(&document, SECOND).iter().all(|id| *id == plain), "{format:?}");

            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let owned = reopened.character_style_link(style).unwrap();
            assert_eq!(owned.ownership, CharacterStyleOwnership::Owned, "{format:?}");
            assert_eq!(owned.linked, [link.linked[picked].clone()], "{format:?}");
            assert_eq!(reopened.paragraph_text(FIRST), Ok(first));
            // The picked text now follows the definition. The rest keeps the shared record.
            let edit = reopened.set_character_style_definition(style, owned.definition, italic()).unwrap();
            assert_eq!(edit.ranges, 1);
            let last = open_document(&reopened.encode(format).unwrap()).unwrap();
            let slant = |paragraph, byte| last.body_character_format_at(TextPosition { paragraph, byte }).unwrap().slant;
            assert_eq!(slant(FIRST, 0), FontSlant::Italic, "{format:?}");
            assert_eq!(slant(SECOND, 0), FontSlant::Upright, "{format:?}");
            assert!(ids(&last, SECOND).iter().all(|id| *id == plain), "{format:?}");

            // One undo step restores the shared record and the original bytes.
            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == before, "{format:?}");
            assert_eq!(declared(&document, style), plain);

            // Nothing picked is the plain dedication: existing text stays on the shared record.
            let link = document.character_style_link(style).unwrap();
            let copy = document.separate_character_style_ranges(style, link.definition, link.linked.len(), &[]).unwrap();
            assert_eq!(declared(&document, style), u32::from(copy));
            assert!(ids(&document, FIRST).iter().all(|id| *id == plain), "{format:?}");
            assert_eq!(
                document.separate_character_style_ranges(style, link.definition, link.linked.len(), &[]),
                Err(EditDocumentError::InvalidRange), "{format:?}: stale identity",
            );
        }
    }

    #[test]
    fn n012_style_separates_from_numbering_and_bullet_heads_in_both_formats() {
        let seed = seeded();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let style = document.create_owned_body_character_style(
                TextRange { paragraph: FIRST, bytes: 0.."가나".len() }, "N012 머리 공유", true,
            ).unwrap();
            let owned = declared(&document, style);
            assert_eq!(
                document.apply_character_style(CharacterStyleRange::Body(TextRange { paragraph: SECOND, bytes: 0..3 }), style),
                Ok(true),
            );
            // A bullet that draws with the style's record. It stays in memory,
            // like the refusal case in `character_style_link`: the check does
            // not depend on how each writer stores a bullet's shape.
            let info = &mut document.inner.core.document_mut().doc_info;
            info.bullets.push(::rhwp::model::style::Bullet { bullet_char: '●', char_shape_id: owned, ..Default::default() });
            info.bullet_count = info.bullets.len() as u32;
            info.raw_stream_dirty = true;
            let link = document.character_style_link(style).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::ReferencedByResources, "{format:?}");
            assert_eq!(link.linked.len(), 2, "{format:?}");
            let bullets = |document: &crate::Document| document.inner.core.document().doc_info.bullets.iter()
                .map(|bullet| bullet.char_shape_id).collect::<Vec<_>>();
            let heads = bullets(&document);
            assert!(heads.contains(&owned), "{format:?}");

            // The picked move is only for styles shared with other styles.
            assert_eq!(
                document.separate_character_style_ranges(style, link.definition, link.linked.len(), &[0]),
                Err(EditDocumentError::UnsupportedContent),
            );
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let copy = document.separate_character_style_from_resources(style, link.definition)
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(bullets(&document), heads, "{format:?}: the bullet keeps its record");

            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(declared(&reopened, style), u32::from(copy));
            let separated = reopened.character_style_link(style).unwrap();
            assert_eq!(separated.ownership, CharacterStyleOwnership::Owned, "{format:?}");
            assert_eq!(separated.linked, link.linked, "{format:?}: all of the style's text moved");
            assert_eq!(separated.other_references, link.other_references);
            let edit = reopened.set_character_style_definition(style, separated.definition, CharacterStyleDefinitionChange {
                weight: Some(FontWeight::Bold), ..Default::default()
            }).unwrap();
            assert_eq!(edit.ranges, 2);
            let last = open_document(&reopened.encode(format).unwrap()).unwrap();
            let bold = last.inner.core.document().doc_info.char_shapes[usize::from(edit.shape)].bold;
            let head = last.inner.core.document().doc_info.char_shapes[owned as usize].bold;
            assert!(bold && !head, "{format:?}: the definition changed and the bullet record did not");

            assert_eq!(
                document.separate_character_style_from_resources(style, link.definition),
                Err(EditDocumentError::InvalidRange), "{format:?}: stale identity",
            );
            document.restore_checkpoint(&checkpoint).unwrap();
            assert!(document.encode(format).unwrap() == before, "{format:?}");
        }
    }
}
