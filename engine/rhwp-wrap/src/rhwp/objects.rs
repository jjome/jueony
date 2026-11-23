use ::rhwp::model::{control::Control, shape::ShapeObject};

use super::{body_paragraph, EngineDocument};
use crate::{BodyObject, BodyObjectAddress, BodyObjectKind, BodyParagraph, PageLength};

impl EngineDocument {
    pub(crate) fn body_objects(&self, anchor: BodyParagraph) -> Option<Vec<BodyObject>> {
        let paragraph = body_paragraph(&self.core, anchor)?;
        Some(paragraph.controls.iter().enumerate().filter_map(|(control, object)| {
            let address = BodyObjectAddress { anchor, control };
            describe_object(address, object)
        }).collect())
    }
}

fn describe_object(address: BodyObjectAddress, object: &Control) -> Option<BodyObject> {
    use BodyObjectKind as Kind;

    let (kind, common, caption, text_box) = match object {
        Control::Table(table) => (Kind::Table, &table.common, table.caption.as_ref(), None),
        Control::Picture(picture) => (Kind::Picture, &picture.common, picture.caption.as_ref(), None),
        Control::Equation(equation) => (Kind::Equation, &equation.common, None, None),
        Control::Shape(shape) => {
            let drawing = shape.drawing();
            let text_box = drawing.and_then(|drawing| drawing.text_box.as_ref());
            let drawing_caption = drawing.and_then(|drawing| drawing.caption.as_ref());
            let (kind, caption) = match shape.as_ref() {
                ShapeObject::Group(group) => (Kind::Group, group.caption.as_ref()),
                ShapeObject::Picture(picture) => (Kind::Picture, picture.caption.as_ref()),
                ShapeObject::Chart(chart) => (Kind::Chart, chart.caption.as_ref()),
                ShapeObject::Ole(ole) => (Kind::Ole, ole.caption.as_ref()),
                _ if text_box.is_some() => (Kind::TextBox, drawing_caption),
                _ => (Kind::Shape, drawing_caption),
            };
            (kind, shape.common(), caption, text_box)
        }
        _ => return None,
    };
    Some(BodyObject {
        address,
        kind,
        width: PageLength(common.width),
        height: PageLength(common.height),
        horizontal_offset: PageLength(common.horizontal_offset),
        vertical_offset: PageLength(common.vertical_offset),
        z_order: common.z_order,
        inline: common.treat_as_char,
        locked: common.locked,
        caption_paragraphs: caption.map(|caption| caption.paragraphs.len()),
        text_box_paragraphs: text_box.map(|text_box| text_box.paragraphs.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    #[test]
    fn textbox_and_equation_are_reported_after_same_format_reopen() {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = new_document(NewDocument::default()).unwrap();
        assert_eq!(document.body_objects(anchor), Some(Vec::new()));
        assert_eq!(document.body_objects(BodyParagraph { paragraph: 99, ..anchor }), None);

        let core = &mut document.inner.core;
        core.create_shape_control_native(
            0, 0, 0, 2_250, 1_500, 0, 0, true, "Square", "textbox", false, false, &[],
        ).unwrap();
        core.insert_equation_native(0, 0, 0, "1 over 2", 1_000, 0).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let objects = reopened.body_objects(anchor).unwrap();
            assert_eq!(objects.len(), 2);
            let textbox = objects.iter().find(|object| object.kind == BodyObjectKind::TextBox).unwrap();
            assert_eq!((textbox.width, textbox.height), (PageLength(2_250), PageLength(1_500)));
            assert!(textbox.inline);
            assert_eq!(textbox.text_box_paragraphs, Some(1));
            let equation = objects.iter().find(|object| object.kind == BodyObjectKind::Equation).unwrap();
            assert_eq!(equation.text_box_paragraphs, None);
        }
    }
}
