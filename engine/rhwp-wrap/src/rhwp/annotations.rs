//! Memos, 각주/미주 and 양식 개체 wherever they are: listing them and where they are drawn. The
//! changes Hangul 2024's 메모, 주석 and 양식 tabs make to them are in `annotation_edits.rs`.

use ::rhwp::document_core::queries::field_query::{memo_ops, FieldLocation, NestedEntry};
use ::rhwp::model::control::{AutoNumberType, Control, FormObject, FormType};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;

use super::{page_rect, EngineDocument};
use crate::{
    BodyNoteKind, BodyObjectAddress, BodyParagraph, CellParagraph, CellPathStep, CommentParagraph, ControlPlace, FormData, FormView,
    MemoShape, MemoView, NestedCellAddress, NoteView, PlacedControl, StoryParagraph, TableAddress,
};

/// HWPTAG_MEMO_SHAPE.
pub(super) const MEMO_SHAPE: u16 = 0x10 + 76;
/// MEMO_SHAPE line numbers by the names HWPX gives them.
pub(super) const MEMO_LINES: [(&str, u8); 14] = [
    ("NONE", 0), ("SOLID", 1), ("DASH_DOT", 2), ("DASH", 3), ("DASH_DOT_DOT", 4), ("LONG_DASH", 5), ("CIRCLE", 6), ("DOUBLE_SLIM", 7),
    ("SLIM_THICK", 8), ("THICK_SLIM", 9), ("SLIM_THICK_SLIM", 10), ("WAVE", 11), ("DOUBLE_WAVE", 12), ("DOT", 13),
];

fn byte_of(text: &str, scalar: usize) -> usize {
    text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
}

/// Where `paragraph` is for the engine.
pub(super) fn location_of(core: &DocumentCore, paragraph: &CommentParagraph) -> Option<FieldLocation> {
    let cells = |anchor: BodyParagraph, steps: &[CellPathStep]| {
        let mut location = FieldLocation { section_index: anchor.section, para_index: anchor.paragraph, nested_path: Vec::new() };
        for step in steps {
            let Some(Control::Table(table)) = core.paragraph_at(&location)?.controls.get(step.control) else { return None };
            let cell_index = table.cells.iter().position(|cell| cell.row == step.row && cell.col == step.column)?;
            location.nested_path.push(NestedEntry::TableCell { control_index: step.control, cell_index, para_index: step.paragraph });
        }
        Some(location)
    };
    let location = match paragraph {
        CommentParagraph::Body(anchor) => cells(*anchor, &[]),
        CommentParagraph::NestedCell(address) => cells(address.anchor, &address.path),
        CommentParagraph::Story(StoryParagraph::Cell(cell)) => cells(cell.table.anchor, &[CellPathStep {
            control: cell.table.control, row: cell.row, column: cell.column, paragraph: cell.paragraph,
        }]),
        CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph }) => Some(FieldLocation {
            section_index: owner.anchor.section, para_index: owner.anchor.paragraph,
            nested_path: vec![NestedEntry::TextBox { control_index: owner.control, para_index: *paragraph }],
        }),
        CommentParagraph::InnerBox { holder, control, paragraph } => {
            let mut location = location_of(core, holder)?;
            location.nested_path.push(NestedEntry::TextBox { control_index: *control, para_index: *paragraph });
            Some(location)
        }
        CommentParagraph::Story(_) | CommentParagraph::Whole(_) | CommentParagraph::Note(_) => None,
    }?;
    core.paragraph_at(&location)?;
    Some(location)
}

/// The paragraph the engine's `location` is; none for a table inside a text box, which has no
/// address here.
pub(super) fn paragraph_of(core: &DocumentCore, location: &FieldLocation) -> Option<CommentParagraph> {
    let anchor = BodyParagraph { section: location.section_index, paragraph: location.para_index };
    if let ([outer @ .., NestedEntry::TextBox { control_index, para_index }], true) = (&location.nested_path[..], location.nested_path.len() > 1) {
        let holder = paragraph_of(core, &FieldLocation { nested_path: outer.to_vec(), ..location.clone() })?;
        return Some(CommentParagraph::InnerBox { holder: Box::new(holder), control: *control_index, paragraph: *para_index });
    }
    if let [NestedEntry::TextBox { control_index, para_index }] = location.nested_path[..] {
        return Some(CommentParagraph::Story(StoryParagraph::TextBox {
            owner: BodyObjectAddress { anchor, control: control_index }, paragraph: para_index,
        }));
    }
    let mut host = FieldLocation { nested_path: Vec::new(), ..location.clone() };
    let mut path = Vec::with_capacity(location.nested_path.len());
    for entry in &location.nested_path {
        let NestedEntry::TableCell { control_index, cell_index, para_index } = entry else { return None };
        let Some(Control::Table(table)) = core.paragraph_at(&host)?.controls.get(*control_index) else { return None };
        let cell = table.cells.get(*cell_index)?;
        path.push(CellPathStep { control: *control_index, row: cell.row, column: cell.col, paragraph: *para_index });
        host.nested_path.push(entry.clone());
    }
    let first = path.first().copied();
    Some(match (first, path.len()) {
        (None, _) => CommentParagraph::Body(anchor),
        (Some(step), 1) => CommentParagraph::Story(StoryParagraph::Cell(CellParagraph {
            table: TableAddress { anchor, control: step.control }, row: step.row, column: step.column, paragraph: step.paragraph,
        })),
        _ => CommentParagraph::NestedCell(NestedCellAddress { anchor, path }),
    })
}

pub(super) fn memo_shapes(core: &DocumentCore) -> Vec<MemoShape> {
    core.document().doc_info.extra_records.iter().filter(|record| record.tag_id == MEMO_SHAPE && record.data.len() >= 18).map(|record| {
        let word = |at: usize| u32::from_le_bytes([record.data[at], record.data[at + 1], record.data[at + 2], record.data[at + 3]]);
        MemoShape {
            width: word(0),
            line: MEMO_LINES.iter().find(|(_, code)| *code == record.data[4]).map_or("SOLID", |(name, _)| name).to_owned(),
            weight: record.data[5], edge: word(6), fill: word(10), active: word(14),
        }
    }).collect()
}

/// The text of a note's paragraphs, a line each, and whether it starts with its number.
pub(super) fn note_text(paragraphs: &[Paragraph], kind: AutoNumberType) -> (String, bool) {
    let mut numbered = false;
    let text = paragraphs.iter().enumerate().map(|(index, paragraph)| {
        // The number stands at a blank of its own, with a blank after it.
        let own = index == 0 && paragraph.controls.iter()
            .any(|control| matches!(control, Control::AutoNumber(number) if number.number_type == kind));
        numbered |= own;
        if own { paragraph.text.trim_start_matches(' ') } else { paragraph.text.as_str() }
    }).collect::<Vec<_>>().join("\n");
    (text, numbered)
}

/// A choice by the number HWP stores, when HWPX named it.
fn stored_choice(key: &str, value: &str) -> String {
    let names: &[&str] = match key {
        "BackStyle" => &["TRANSPARENT", "OPAQUE"],
        "ScrollBars" => &["NONE", "VERTICAL", "HORIZONTAL", "BOTH"],
        "TabKeyBehavior" => &["NEXT_OBJECT", "INSERT_TAB"],
        "AlignText" => &["LEFT", "CENTER", "RIGHT"],
        "Type" => &["HORIZONTAL", "VERTICAL"],
        _ => &[],
    };
    names.iter().position(|name| *name == value).map_or_else(|| value.to_owned(), |at| at.to_string())
}

fn form_data(form: &FormObject, script_items: Vec<String>) -> FormData {
    let mut items: Vec<(String, String)> = (0..).map_while(|index| {
        let value = form.properties.get(&format!("listItem{index}"))?;
        Some((value.clone(), form.properties.get(&format!("listItemDisplay{index}")).cloned().unwrap_or_default()))
    }).collect();
    if items.iter().all(|(value, shown)| value.is_empty() && shown.is_empty()) {
        items = script_items.into_iter().map(|item| (item, String::new())).collect();
    }
    let mut properties: Vec<(String, String)> = form.properties.iter().filter(|(key, _)| !key.starts_with("listItem"))
        .map(|(key, value)| (key.clone(), stored_choice(key, value))).collect();
    properties.sort();
    FormData {
        kind: super::form_objects::kind_of(form.form_type), name: form.name.clone(), caption: form.caption.clone(), text: form.text.clone(),
        value: form.value, width: form.width, height: form.height, fore: form.fore_color, back: form.back_color, enabled: form.enabled,
        items, properties,
    }
}

fn collect_forms(core: &DocumentCore, node: &RenderNode, found: &mut Vec<PlacedControl>) {
    if !node.visible {
        return;
    }
    if let RenderNodeType::FormObject(form) = &node.node_type {
        let location = match form.cell_location {
            None => FieldLocation { section_index: form.section_index, para_index: form.para_index, nested_path: Vec::new() },
            Some((para_index, control_index, cell_index, inner)) => FieldLocation {
                section_index: form.section_index, para_index,
                nested_path: vec![NestedEntry::TableCell { control_index, cell_index, para_index: inner }],
            },
        };
        let holds = |location: &FieldLocation| core.paragraph_at(location)
            .is_some_and(|paragraph| matches!(paragraph.controls.get(form.control_index), Some(Control::Form(found)) if found.name == form.name));
        // A form in a text box names its place as a cell does.
        let location = if holds(&location) {
            Some(location)
        } else {
            form.cell_location.map(|(para_index, control_index, _, inner)| FieldLocation {
                section_index: form.section_index, para_index,
                nested_path: vec![NestedEntry::TextBox { control_index, para_index: inner }],
            }).filter(|location| holds(location))
        };
        if let Some(paragraph) = location.and_then(|location| paragraph_of(core, &location)) {
            found.push(PlacedControl { place: ControlPlace { paragraph, control: form.control_index }, bounds: page_rect(node.bbox) });
        }
    }
    node.children.iter().for_each(|child| collect_forms(core, child, found));
}

impl EngineDocument {
    pub(crate) fn memo_views(&self) -> Vec<MemoView> {
        self.placed_memos().into_iter().map(|(_, view)| view).collect()
    }

    fn placed_memos(&self) -> Vec<(memo_ops::MemoRecord, MemoView)> {
        let shapes = memo_shapes(&self.core);
        self.core.memo_records().into_iter().filter_map(|memo| {
            let paragraph = paragraph_of(&self.core, &memo.location)?;
            let holder = self.core.paragraph_at(&memo.location)?;
            let Some(Control::Field(field)) = holder.controls.get(memo.control) else { return None };
            let section = self.core.document().sections.get(memo.location.section_index)?;
            let number = field.command.split('/').nth(1).and_then(|id| id.parse::<u16>().ok()).filter(|id| *id != u16::MAX)
                .unwrap_or(section.section_def.memo_shape_id);
            let shape = usize::from(number).checked_sub(1).and_then(|index| shapes.get(index).cloned());
            let view = MemoView {
                place: ControlPlace { paragraph, control: memo.control },
                field_id: memo.field_id,
                bytes: byte_of(&holder.text, memo.start)..byte_of(&holder.text, memo.end),
                author: memo.author.clone(), created: memo.created, text: memo.text.clone(), shape,
                tail: memo.tail.iter().filter_map(|(location, end)| {
                    Some((paragraph_of(&self.core, location)?, byte_of(&self.core.paragraph_at(location)?.text, *end)))
                }).collect(),
            };
            Some((memo, view))
        }).collect()
    }

    /// The memos whose text is drawn on a page, with the boxes of that text.
    pub(crate) fn page_memos(&self, page: u32) -> Vec<(MemoView, Vec<crate::Rect>)> {
        let (records, views): (Vec<_>, Vec<_>) = self.placed_memos().into_iter().unzip();
        if records.is_empty() {
            return Vec::new();
        }
        self.core.memo_page_boxes(page, &records).into_iter()
            .map(|(index, boxes)| (views[index].clone(), boxes.into_iter().map(page_rect).collect())).collect()
    }

    pub(crate) fn note_views(&self) -> Vec<NoteView> {
        let mut found = Vec::new();
        self.core.visit_places(&mut |location, paragraph| {
            if !paragraph.controls.iter().any(|control| matches!(control, Control::Footnote(_) | Control::Endnote(_))) {
                return;
            }
            let Some(place) = paragraph_of(&self.core, location) else { return };
            for (control, (value, scalar)) in paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate() {
                let (kind, number, shape, user, before, after, (text, numbered)) = match value {
                    Control::Footnote(note) => (BodyNoteKind::Footnote, note.number, note.number_shape, note.user_char,
                        note.before_decoration_letter, note.after_decoration_letter, note_text(&note.paragraphs, AutoNumberType::Footnote)),
                    Control::Endnote(note) => (BodyNoteKind::Endnote, note.number, note.number_shape, note.user_char,
                        note.before_decoration_letter, note.after_decoration_letter, note_text(&note.paragraphs, AutoNumberType::Endnote)),
                    _ => continue,
                };
                found.push(NoteView {
                    place: ControlPlace { paragraph: place.clone(), control }, kind, byte: byte_of(&paragraph.text, scalar),
                    marker: ::rhwp::model::footnote::note_marker_text(number, shape, user, before, after), text, numbered,
                });
            }
        });
        found
    }

    pub(crate) fn form_views(&self) -> Vec<FormView> {
        let mut found = Vec::new();
        self.core.visit_places(&mut |location, paragraph| {
            if !paragraph.controls.iter().any(|control| matches!(control, Control::Form(_))) {
                return;
            }
            let Some(place) = paragraph_of(&self.core, location) else { return };
            for (control, (value, scalar)) in paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate() {
                let Control::Form(form) = value else { continue };
                let list = matches!(form.form_type, FormType::ComboBox | FormType::ListBox);
                found.push(FormView {
                    place: ControlPlace { paragraph: place.clone(), control }, byte: byte_of(&paragraph.text, scalar),
                    data: form_data(form, if list { self.core.form_script_items(&form.name) } else { Vec::new() }),
                });
            }
        });
        found
    }

    /// The 양식 개체 drawn on a page.
    pub(crate) fn page_forms(&self, page: u32) -> Vec<PlacedControl> {
        let Ok(tree) = self.core.build_page_render_tree(page) else { return Vec::new() };
        let mut found = Vec::new();
        collect_forms(&self.core, &tree.root, &mut found);
        found
    }

    /// The font, size (1/100 pt), 진하게 and 기울임 a form object's text is drawn in.
    pub(crate) fn form_font(&self, place: &ControlPlace) -> Option<(String, i32, bool, bool)> {
        let location = location_of(&self.core, &place.paragraph)?;
        let Some(Control::Form(form)) = self.core.paragraph_at(&location)?.controls.get(place.control) else { return None };
        let id: usize = form.properties.get("CharShapeID").and_then(|id| id.parse().ok()).unwrap_or(0);
        let info = &self.core.document().doc_info;
        let shape = info.char_shapes.get(id)?;
        let font = info.font_faces.first().and_then(|fonts| fonts.get(usize::from(shape.font_ids[0])))
            .map(|font| font.name.clone()).unwrap_or_default();
        Some((font, shape.base_size, shape.bold, shape.italic))
    }
}
