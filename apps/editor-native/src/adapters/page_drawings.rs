//! The page's objects and the drawing objects' ink, from the wrapper's addresses to the app's.
use super::{app_paragraph, body_paragraph, page_rect};
use crate::{BodyObjectAddress, ObjectPath, ObjectStep, PageDrawing, PageDrawings, PageObject, PageObjectKind};

pub(super) fn app_path(path: &rhwp_wrap::ObjectPath) -> ObjectPath {
    ObjectPath {
        anchor: app_paragraph(rhwp_wrap::BodyParagraph { section: path.section, paragraph: path.paragraph }),
        steps: path.steps.iter().map(|step| ObjectStep { control: step.control, cell: step.cell, paragraph: step.paragraph }).collect(),
        control: path.control,
    }
}

pub(super) fn engine_path(path: &ObjectPath) -> rhwp_wrap::ObjectPath {
    let anchor = body_paragraph(path.anchor);
    rhwp_wrap::ObjectPath {
        section: anchor.section, paragraph: anchor.paragraph,
        steps: path.steps.iter()
            .map(|step| rhwp_wrap::ObjectStep { control: step.control, cell: step.cell, paragraph: step.paragraph }).collect(),
        control: path.control,
    }
}

pub(super) fn app_kind(kind: rhwp_wrap::PageObjectKind) -> PageObjectKind {
    use rhwp_wrap::PageObjectKind as K;
    match kind {
        K::Table => PageObjectKind::Table,
        K::Picture => PageObjectKind::Picture,
        K::Equation => PageObjectKind::Equation,
        K::Chart => PageObjectKind::Chart,
        K::Ole => PageObjectKind::Ole,
        K::Group => PageObjectKind::Group,
        K::TextArt => PageObjectKind::TextArt,
        K::TextBox => PageObjectKind::TextBox,
        K::Rectangle => PageObjectKind::Rectangle,
        K::Shape => PageObjectKind::Shape,
        K::Form => PageObjectKind::Form,
    }
}

pub(super) fn app_drawings(page: &rhwp_wrap::Page) -> PageDrawings {
    let owner = |owner: rhwp_wrap::BodyObjectAddress| BodyObjectAddress { anchor: app_paragraph(owner.anchor), control: owner.control };
    // An OLE object with its own picture is painted from that picture.
    let pictured = |item: &rhwp_wrap::PageDrawing| item.owner.is_some()
        && page.ole_previews.iter().any(|ole| Some(ole.owner) == item.owner && !ole.metafile.is_empty());
    PageDrawings {
        items: page.drawings.items.iter().filter(|item| !pictured(item)).map(|item| PageDrawing {
            owner: item.owner.map(owner),
            plane: item.plane,
            clip: item.clip.map(page_rect),
            bounds: page_rect(item.bounds),
            picture: item.picture,
            native: item.native,
            ink: item.ink.clone(),
        }).collect(),
        objects: page.drawings.objects.iter().map(|object| PageObject {
            owner: owner(object.owner), path: app_path(&object.path), kind: app_kind(object.kind), bounds: page_rect(object.bounds),
        }).collect(),
        own_text: page.drawings.own_text.clone(),
    }
}
