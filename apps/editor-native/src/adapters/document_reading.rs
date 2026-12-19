//! XML 문서, 점자 and DAISY calls: the wrapper's values as Jueony's and back.

use super::*;
use crate::document_reading as app;

fn spec(field: &app::XmlFieldSpec) -> rhwp_wrap::XmlFieldSpec {
    rhwp_wrap::XmlFieldSpec {
        key: field.key, name: field.name.clone(), guide: field.guide.clone(), memo: field.memo.clone(), value: field.value.clone(),
    }
}

fn engine_edit(edit: &app::XmlFormEdit) -> rhwp_wrap::XmlFormEdit {
    use rhwp_wrap::{XmlFormEdit as E, XmlFormPart as P, XmlFormPlace};
    match edit {
        app::XmlFormEdit::SetTemplate(streams) => E::SetTemplate(streams.as_ref().map(|streams| rhwp_wrap::XmlFormStreams {
            schema: streams.schema.clone(), mapping: streams.mapping.clone(), name: streams.name.clone(),
        })),
        app::XmlFormEdit::InsertInBody { at, field } => E::InsertField { at: XmlFormPlace::Body(engine_position(*at)), field: spec(field) },
        app::XmlFormEdit::InsertInCell { at, field } => E::InsertField {
            at: XmlFormPlace::Cell {
                paragraph: rhwp_wrap::CellParagraph {
                    table: engine_table(at.paragraph.table), row: at.paragraph.row, column: at.paragraph.column, paragraph: at.paragraph.paragraph,
                },
                byte: at.byte,
            },
            field: spec(field),
        },
        app::XmlFormEdit::SetValue { key, value } => E::SetValue { key: *key, value: value.clone() },
        app::XmlFormEdit::SetSpec { key, name, guide, memo } => {
            E::SetSpec { key: *key, name: name.clone(), guide: guide.clone(), memo: memo.clone() }
        }
        app::XmlFormEdit::RemoveField { key } => E::RemoveField { key: *key },
        app::XmlFormEdit::Duplicate { keys, copies } => E::Duplicate { keys: keys.clone(), copies: copies.clone() },
        app::XmlFormEdit::DeleteUnit { keys } => E::DeleteUnit { keys: keys.clone() },
        app::XmlFormEdit::Append { after, parts } => E::Append {
            after: body_paragraph(*after),
            parts: parts.iter().map(|part| match part {
                app::XmlFormPart::Heading(text) => P::Heading(text.clone()),
                app::XmlFormPart::Line { label, field } => P::Line { label: label.clone(), field: spec(field) },
                app::XmlFormPart::Table { columns } => {
                    P::Table { columns: columns.iter().map(|(label, field)| (label.clone(), spec(field))).collect() }
                }
            }).collect(),
        },
    }
}

pub(super) fn xml_form_streams(document: &Document) -> Option<app::XmlFormStreams> {
    document.xml_form_streams().map(|streams| app::XmlFormStreams { schema: streams.schema, mapping: streams.mapping, name: streams.name })
}

pub(super) fn xml_form_fields(document: &Document) -> Vec<app::XmlFormField> {
    document.xml_form_fields().into_iter().map(|field| {
        let anchor = app_paragraph(field.root);
        let place = match field.steps.as_slice() {
            [] => app::XmlFieldPlace::Body(TextPosition { paragraph: anchor, byte: field.byte }),
            [rhwp_wrap::XmlFormStep::Cell { control, row, column, paragraph, .. }] => app::XmlFieldPlace::Cell(CellTextPosition {
                paragraph: CellParagraph { table: TableAddress { anchor, control: *control }, row: *row, column: *column, paragraph: *paragraph },
                byte: field.byte,
            }),
            _ => app::XmlFieldPlace::Inside(anchor),
        };
        app::XmlFormField { key: field.key, name: field.name, guide: field.guide, memo: field.memo, value: field.value, place }
    }).collect()
}

pub(super) fn edit_xml_form(document: &mut Document, edits: &[app::XmlFormEdit]) -> Result<bool, DocumentError> {
    let edits: Vec<_> = edits.iter().map(engine_edit).collect();
    document.edit_xml_form(&edits).map(|applied| applied.changed).map_err(edit_error)
}

fn blocks(read: Vec<rhwp_wrap::ReadingBlock>) -> Vec<app::ReadingBlock> {
    use rhwp_wrap::ReadingBlock as E;
    read.into_iter().map(|block| match block {
        E::Paragraph(line) => app::ReadingBlock::Paragraph(app::ReadingParagraph {
            style: line.style,
            level: line.level,
            head: line.head,
            list: line.list,
            inlines: line.inlines.into_iter().map(|inline| match inline {
                rhwp_wrap::ReadingInline::Text { text, bold, italic } => app::ReadingInline::Text { text, bold, italic },
                rhwp_wrap::ReadingInline::Note(index) => app::ReadingInline::Note(index),
                rhwp_wrap::ReadingInline::Equation(script) => app::ReadingInline::Equation(script),
            }).collect(),
            at: app_paragraph(line.at),
        }),
        E::Table { rows, caption } => app::ReadingBlock::Table {
            rows: rows.into_iter().map(|row| row.into_iter().map(|cell| app::ReadingCell {
                header: cell.header, row_span: cell.row_span, col_span: cell.col_span, blocks: blocks(cell.blocks),
            }).collect()).collect(),
            caption: blocks(caption),
        },
        E::Picture { description, extension, data, caption } => {
            app::ReadingBlock::Picture { description, extension, data, caption: blocks(caption) }
        }
        E::Box { description, blocks: inside } => app::ReadingBlock::Box { description, blocks: blocks(inside) },
    }).collect()
}

pub(super) fn reading_content(document: &Document) -> app::ReadingContent {
    let read = document.reading_content();
    app::ReadingContent {
        blocks: blocks(read.blocks),
        notes: read.notes.into_iter()
            .map(|note| app::ReadingNote { endnote: note.endnote, number: note.number, blocks: blocks(note.blocks) }).collect(),
    }
}

pub(super) fn add_reading_styles(document: &mut Document, styles: &[app::ReadingStyle]) -> Result<usize, DocumentError> {
    let styles: Vec<_> = styles.iter().map(|style| rhwp_wrap::ReadingStyle {
        name: style.name.clone(), english_name: style.english_name.clone(), level: style.level, size: style.size,
        bold: style.bold, italic: style.italic, margin_left: style.margin_left, center: style.center,
    }).collect();
    document.add_reading_styles(&styles).map_err(edit_error)
}
