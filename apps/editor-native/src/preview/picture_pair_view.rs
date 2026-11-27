use super::{Preview, TextDrag, PointerPosition, document_page};
use jueony_editor_native::{
    BodyObjectAddress, DocumentPage, PageRect, TextPosition,
    view_preferences::{BodyPictureAddress, CellDocumentFingerprint, StoredPicturePair},
};

fn saved_address(owner: BodyObjectAddress) -> Option<BodyPictureAddress> {
    Some(BodyPictureAddress {
        section: owner.anchor.section.try_into().ok()?,
        paragraph: owner.anchor.index.try_into().ok()?,
        control: owner.control.try_into().ok()?,
    })
}

fn eligible_pair(page: &DocumentPage) -> Option<[(BodyObjectAddress, PageRect); 2]> {
    let [first, last] = page.pictures.as_slice() else { return None };
    let (a, b) = (first.bounds, last.bounds);
    let overlaps = a.x < b.x + b.width && b.x < a.x + a.width
        && a.y < b.y + b.height && b.y < a.y + a.height;
    let (first_owner, last_owner) = (first.owner?, last.owner?);
    (first.inline && last.inline && !overlaps && first_owner != last_owner)
        .then_some([(first_owner, a), (last_owner, b)])
}

impl Preview {
    pub(crate) fn begin_picture_pair_drag(&mut self, x: f64, y: f64, extend: bool) -> Option<TextDrag> {
        if !extend {
            return None;
        }
        let page = self.page()?;
        let index = page.index;
        let pair = eligible_pair(page)?;
        let hit = pair.into_iter().find(|(_, bounds)| {
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        })?.0;
        let order = if let Some(order) = self.picture_pair_owners() {
            if order[1] == hit { order } else { [order[1], hit] }
        } else {
            let (version, selected_page, prior) = self.picture_focus?;
            if version != self.version || selected_page != index || prior == hit
                || !pair.iter().any(|(owner, _)| *owner == prior)
            {
                return None;
            }
            [prior, hit]
        };
        let caret = TextPosition { paragraph: hit.anchor, byte: 0 };
        self.set_pointer_selection(caret, caret)?;
        self.picture_pair_focus = Some((self.version, index, order));
        self.show_notice("그림 두 개를 선택했습니다.");
        Some(TextDrag { version: self.version, anchor: PointerPosition::Picture })
    }

    pub(crate) fn picture_pair_owners(&self) -> Option<[BodyObjectAddress; 2]> {
        let (version, page, order) = self.picture_pair_focus?;
        (self.version == version && self.page()?.index == page).then_some(order)
    }

    pub(crate) fn picture_pair_highlights(&self) -> Option<[PageRect; 2]> {
        let [first, last] = self.picture_pair_owners()?;
        let pair = eligible_pair(self.page()?)?;
        let bounds = |owner| pair.iter().find(|(candidate, _)| *candidate == owner).map(|(_, rect)| *rect);
        Some([bounds(first)?, bounds(last)?])
    }

    pub(crate) fn clear_picture_pair_focus(&mut self) {
        self.picture_pair_focus = None;
    }

    pub(crate) fn has_picture_focus(&self) -> bool {
        self.picture_focus.is_some() || self.picture_pair_owners().is_some()
    }

    pub(crate) fn capture_picture_pair_view(&self, fingerprint: CellDocumentFingerprint) -> Option<StoredPicturePair> {
        let [first, last] = self.picture_pair_owners()?;
        StoredPicturePair::capture(fingerprint, &self.editor, self.version, self.page()?.index,
            [saved_address(first)?, saved_address(last)?]).ok()
    }

    pub(crate) fn restore_picture_pair_view(&mut self, fingerprint: CellDocumentFingerprint, saved: StoredPicturePair) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return };
        let Some([(first, _), (last, _)]) = eligible_pair(&page) else { return };
        let (Some(a), Some(b)) = (saved_address(first), saved_address(last)) else { return };
        let Ok([_, active]) = saved.restore(fingerprint, &self.editor, self.version, page.index, [a, b]) else { return };
        let order = if active == b { [first, last] } else { [last, first] };
        let caret = TextPosition { paragraph: order[1].anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_some() {
            self.picture_pair_focus = Some((self.version, page.index, order));
            self.page = Some(page);
        }
    }
}
