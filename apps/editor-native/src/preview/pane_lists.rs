//! What the task panes list: the outline, the objects and the styles of the document.

use super::*;

/// One heading: where it starts, its level (0 for 1 수준) and its text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Heading {
    pub(crate) at: TextPosition,
    pub(crate) level: u8,
    pub(crate) text: String,
}

/// One object of the body, with the page it is on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ListedObject {
    pub(crate) page: u32,
    pub(crate) owner: BodyObjectAddress,
    pub(crate) kind: &'static str,
    pub(crate) bounds: PageRect,
}

/// The most pages 개체 목록 looks through.
const OBJECT_PAGES: u32 = 300;

impl Preview {
    /// Every body paragraph with an 개요 수준, in order.
    pub(crate) fn outline_headings(&self) -> Vec<Heading> {
        self.body_paragraph_texts().into_iter().filter_map(|(paragraph, text)| {
            let level = self.editor.paragraph_outline(self.version, paragraph).ok()?.level?;
            Some(Heading { at: TextPosition { paragraph, byte: 0 }, level, text })
        }).collect()
    }

    /// The body caret's paragraph, for showing which heading it is under.
    pub(crate) fn caret_paragraph(&self) -> Paragraph {
        self.cell_focus.map_or(self.caret.paragraph, |cell| cell.caret.paragraph.table.anchor)
    }

    pub(crate) fn document_objects(&self) -> Vec<ListedObject> {
        let count = self.page_count().unwrap_or(0).min(OBJECT_PAGES);
        let mut objects: Vec<ListedObject> = Vec::new();
        for index in 0..count {
            let Some(page) = self.page_copy(index) else { continue };
            for (owner, bounds) in object_box::page_box_objects(&page) {
                // A table that goes on to the next page is listed where it starts.
                if objects.iter().any(|object| object.owner == owner) {
                    continue;
                }
                let kind = if page.pictures.iter().any(|picture| picture.owner == Some(owner)) {
                    "그림"
                } else if page.equations.iter().any(|equation| equation.owner == owner) {
                    "수식"
                } else if page.text_boxes.iter().any(|item| item.owner == owner) || page.rotated_text_boxes.iter().any(|item| item.owner == owner) {
                    "글상자"
                } else if page.table_cells.iter().any(|cell| cell.table.anchor == owner.anchor && cell.table.control == owner.control) {
                    "표"
                } else {
                    "도형"
                };
                objects.push(ListedObject { page: index, owner, kind, bounds });
            }
        }
        objects
    }

    /// Shows the page of `object` and chooses it there; false when it cannot be chosen.
    pub(crate) fn choose_listed_object(&mut self, object: &ListedObject) -> bool {
        self.turn_to_page(object.page);
        let b = object.bounds;
        self.select_objects_in_box((b.x - 0.5, b.y - 0.5), (b.x + b.width + 0.5, b.y + b.height + 0.5), false) > 0
    }
}
