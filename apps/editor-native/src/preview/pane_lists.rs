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
            let mut here: Vec<ListedObject> = page.drawings.objects.iter().filter_map(|object| {
                let owner = object.path.body_owner()?;
                use jueony_editor_native::PageObjectKind as Kind;
                let kind = match object.kind {
                    Kind::Table => "표",
                    Kind::Picture => "그림",
                    Kind::Equation => "수식",
                    Kind::Chart => "차트",
                    Kind::Ole => "OLE 개체",
                    Kind::Group => "묶음",
                    Kind::TextArt => "글맵시",
                    Kind::TextBox => "글상자",
                    Kind::Rectangle | Kind::Shape => "도형",
                    Kind::Form => "양식 개체",
                };
                // A table that goes on to the next page is listed where it starts.
                (!objects.iter().any(|listed| listed.owner == owner)).then_some(ListedObject { page: index, owner, kind, bounds: object.bounds })
            }).collect();
            here.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y).then(a.bounds.x.total_cmp(&b.bounds.x)));
            here.dedup_by(|a, b| a.owner == b.owner);
            objects.extend(here);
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
