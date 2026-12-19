//! Memos, notes and form objects between the engine's types and the editor's.
use super::*;
use crate::annotations as app;

fn app_place(place: rhwp_wrap::ControlPlace) -> app::ControlPlace {
    app::ControlPlace { paragraph: app_comment_paragraph(place.paragraph), control: place.control }
}

pub(super) fn app_comment_paragraph(paragraph: rhwp_wrap::CommentParagraph) -> crate::CommentParagraph {
    use rhwp_wrap::{CommentParagraph as Engine, StoryParagraph as Story};
    match paragraph {
        Engine::Body(anchor) => crate::CommentParagraph::Body(app_paragraph(anchor)),
        Engine::Story(Story::Cell(cell)) => crate::CommentParagraph::Story(crate::StoryParagraph::Cell(app_cell(cell))),
        Engine::Story(Story::TextBox { owner, paragraph }) => crate::CommentParagraph::Story(crate::StoryParagraph::TextBox {
            owner: BodyObjectAddress { anchor: app_paragraph(owner.anchor), control: owner.control }, paragraph,
        }),
        Engine::Whole(story) => crate::CommentParagraph::Whole(story_screen_calls::app_story(story)),
        // The engine lists nothing in 머리말/꼬리말 or inside notes.
        Engine::Story(Story::Note(note)) => crate::CommentParagraph::Body(app_paragraph(note.anchor)),
        Engine::Story(Story::HeaderFooter { owner, .. }) => crate::CommentParagraph::Body(app_paragraph(owner.anchor)),
        Engine::NestedCell(address) => crate::CommentParagraph::NestedCell(crate::NestedCellAddress {
            anchor: app_paragraph(address.anchor),
            path: address.path.iter().map(|step| crate::CellPathStep {
                control: step.control, row: step.row, column: step.column, paragraph: step.paragraph,
            }).collect(),
        }),
        Engine::InnerBox { holder, control, paragraph } => crate::CommentParagraph::InnerBox {
            holder: Box::new(app_comment_paragraph(*holder)), control, paragraph,
        },
        Engine::Note(holder) => crate::CommentParagraph::Note(Box::new(app_comment_paragraph(*holder))),
    }
}

pub(super) fn note_screen(document: &Document, place: &app::ControlPlace, page: u32, typed: Option<&[u8]>) -> Result<crate::StoryScreen, DocumentError> {
    let rhwp_wrap::StoryScreen { document, backdrop, page, area, frame, turn } = document.note_screen(&engine_place(place), page, typed).map_err(edit_error)?;
    Ok(crate::StoryScreen { document, backdrop, page, area, frame, turn })
}

fn engine_place(place: &app::ControlPlace) -> rhwp_wrap::ControlPlace {
    rhwp_wrap::ControlPlace { paragraph: engine_comment_paragraph(&place.paragraph), control: place.control }
}

fn app_memo(memo: rhwp_wrap::MemoView) -> app::MemoView {
    app::MemoView {
        place: app_place(memo.place), field_id: memo.field_id, bytes: memo.bytes, author: memo.author, created: memo.created, text: memo.text,
        shape: memo.shape.map(|shape| app::MemoShape {
            width: shape.width, line: shape.line, weight: shape.weight, edge: shape.edge, fill: shape.fill, active: shape.active,
        }),
        tail: memo.tail.into_iter().map(|(paragraph, byte)| (app_comment_paragraph(paragraph), byte)).collect(),
    }
}

fn app_form(form: rhwp_wrap::FormData) -> app::FormData {
    let rhwp_wrap::FormData { kind, name, caption, text, value, width, height, fore, back, enabled, items, properties } = form;
    app::FormData { kind, name, caption, text, value, width, height, fore, back, enabled, items, properties }
}

fn engine_form(form: &app::FormData) -> rhwp_wrap::FormData {
    let app::FormData { kind, name, caption, text, value, width, height, fore, back, enabled, items, properties } = form.clone();
    rhwp_wrap::FormData { kind, name, caption, text, value, width, height, fore, back, enabled, items, properties }
}

fn page_box(bounds: rhwp_wrap::Rect) -> app::PageBox {
    [bounds.x as f32, bounds.y as f32, bounds.width as f32, bounds.height as f32]
}

pub(super) fn annotations(document: &Document) -> app::Annotations {
    app::Annotations {
        memos: document.memo_views().into_iter().map(app_memo).collect(),
        notes: document.note_views().into_iter().map(|note| app::NoteView {
            place: app_place(note.place),
            kind: match note.kind {
                rhwp_wrap::BodyNoteKind::Footnote => BodyNoteKind::Footnote,
                rhwp_wrap::BodyNoteKind::Endnote => BodyNoteKind::Endnote,
            },
            byte: note.byte, marker: note.marker, text: note.text, numbered: note.numbered,
        }).collect(),
        forms: document.form_views().into_iter().map(|form| app::FormView {
            place: app_place(form.place), byte: form.byte, data: app_form(form.data),
        }).collect(),
    }
}

pub(super) fn page_annotations(document: &Document, page: u32) -> app::PageAnnotations {
    app::PageAnnotations {
        memos: document.page_memos(page).into_iter().map(|(memo, boxes)| (app_memo(memo), boxes.into_iter().map(page_box).collect())).collect(),
        forms: document.page_forms(page).into_iter().map(|form| (app_place(form.place), page_box(form.bounds))).collect(),
        notes: document.page_notes(page).into_iter().map(|note| (app_place(note.place), page_box(note.bounds))).collect(),
    }
}

pub(super) fn form_font(document: &Document, place: &app::ControlPlace) -> Option<app::FormFont> {
    document.form_font(&engine_place(place))
}

pub(super) fn edit(document: &mut Document, edit: &app::AnnotationEdit) -> Result<(), DocumentError> {
    use app::AnnotationEdit as App;
    use rhwp_wrap::AnnotationEdit as Engine;
    let edit = match edit {
        App::InsertMemo { paragraph, bytes, last, word, text, author, created } => Engine::InsertMemo {
            paragraph: engine_comment_paragraph(paragraph), bytes: bytes.clone(), last: *last, word: *word, text: text.clone(),
            author: author.clone(), created: *created,
        },
        App::SetMemo { place, text } => Engine::SetMemo { place: engine_place(place), text: text.clone() },
        App::DeleteMemo(place) => Engine::DeleteMemo(engine_place(place)),
        App::MemoShape { shape, section } => Engine::MemoShape {
            shape: rhwp_wrap::MemoShape {
                width: shape.width, line: shape.line.clone(), weight: shape.weight, edge: shape.edge, fill: shape.fill, active: shape.active,
            },
            section: *section,
        },
        App::DeleteNote(place) => Engine::DeleteNote(engine_place(place)),
        App::ConvertNotes(places) => Engine::ConvertNotes(places.iter().map(engine_place).collect()),
        App::RestoreNoteNumber(place) => Engine::RestoreNoteNumber(engine_place(place)),
        App::SetForms(forms) => Engine::SetForms(forms.iter().map(|(place, data)| (engine_place(place), engine_form(data))).collect()),
        App::DeleteForms(places) => Engine::DeleteForms(places.iter().map(engine_place).collect()),
        App::FormFont { places, font, size, bold, italic, color } => Engine::FormFont {
            places: places.iter().map(engine_place).collect(), font: font.clone(), size: *size, bold: *bold, italic: *italic, color: *color,
        },
    };
    document.edit_annotation(&edit).map_err(|error| match error {
        EditDocumentError::InvalidRange | EditDocumentError::ParagraphNotFound => DocumentError::InvalidRange,
        EditDocumentError::UnsupportedContent => DocumentError::Unsupported,
        _ => DocumentError::EngineFailure,
    })
}
