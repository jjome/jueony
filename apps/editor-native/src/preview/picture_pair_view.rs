use super::{Preview, TextDrag, PointerPosition, document_page};
use jueony_editor_native::{
    BodyObjectAddress, DocumentPage, PageRect, TextPosition,
    view_preferences::{BodyPictureAddress, CellDocumentFingerprint, StoredEquationPair, StoredMixedObjectSelection, StoredPicturePair},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MixedObjectOwner {
    Equation(BodyObjectAddress),
    InlinePicture(BodyObjectAddress),
}

impl MixedObjectOwner {
    fn address(self) -> BodyObjectAddress {
        match self { Self::Equation(owner) | Self::InlinePicture(owner) => owner }
    }
}

fn mixed_object_bounds(page: &DocumentPage, owner: MixedObjectOwner) -> Option<PageRect> {
    match owner {
        MixedObjectOwner::Equation(owner) => {
            let mut matches = page.equations.iter().filter(|equation| equation.owner == owner);
            let equation = matches.next()?;
            (matches.next().is_none() && equation.svg_content.is_some()
                && !page.equations.iter().any(|other| other.owner != owner && other.script == equation.script))
                .then_some(equation.bounds)
        }
        MixedObjectOwner::InlinePicture(owner) => {
            let [picture] = page.pictures.as_slice() else { return None; };
            (picture.inline && picture.owner == Some(owner)).then_some(picture.bounds)
        }
    }
}

fn rectangles_overlap(a: PageRect, b: PageRect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width
        && a.y < b.y + b.height && b.y < a.y + a.height
}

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
    let (first_owner, last_owner) = (first.owner?, last.owner?);
    (first.inline && last.inline && !rectangles_overlap(a, b) && first_owner != last_owner)
        .then_some([(first_owner, a), (last_owner, b)])
}

impl Preview {
    pub(crate) fn begin_mixed_object_drag(&mut self, x: f64, y: f64) -> Option<TextDrag> {
        if self.has_unsaved_changes() { return None; }
        let page = self.page()?;
        let index = page.index;
        let hit = |bounds: PageRect| {
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        };
        let hits = page.equations.iter().filter(|item| hit(item.bounds))
            .map(|item| Some(MixedObjectOwner::Equation(item.owner)))
            .chain(page.pictures.iter().filter(|item| hit(item.bounds))
                .map(|item| item.owner.filter(|_| item.inline).map(MixedObjectOwner::InlinePicture)));
        let mut hits = hits.into_iter();
        let target = hits.next()??;
        if hits.next().is_some() { return None; }
        let order = if let Some(previous) = self.mixed_object_owners() {
            if target == previous[1] { previous } else if target == previous[0] {
                [previous[1], target]
            } else { return None; }
        } else {
            let prior = self.selected_equation().map(|equation| MixedObjectOwner::Equation(equation.owner))
                .or_else(|| {
                    self.picture_selection_bounds()?;
                    Some(MixedObjectOwner::InlinePicture(self.picture_focus?.2))
                })?;
            [prior, target]
        };
        let [a, b] = order;
        let notice = match (a, b) {
            (MixedObjectOwner::Equation(equation), MixedObjectOwner::InlinePicture(picture))
            | (MixedObjectOwner::InlinePicture(picture), MixedObjectOwner::Equation(equation))
                if equation != picture && self.has_painted_equation(equation)
                    && self.has_painted_inline_pictures(&[picture]) => "수식과 그림을 선택했습니다.",
            (MixedObjectOwner::Equation(first), MixedObjectOwner::Equation(second))
                if self.has_painted_equation_pair([first, second]) => "수식 두 개를 선택했습니다.",
            _ => return None,
        };
        if rectangles_overlap(mixed_object_bounds(page, a)?, mixed_object_bounds(page, b)?) {
            return None;
        }
        let caret = TextPosition { paragraph: target.address().anchor, byte: 0 };
        self.set_pointer_selection(caret, caret)?;
        self.mixed_object_focus.set(Some((self.version, index, order)));
        self.show_notice(notice);
        Some(TextDrag { version: self.version, anchor: PointerPosition::Picture })
    }

    pub(crate) fn mixed_object_owners(&self) -> Option<[MixedObjectOwner; 2]> {
        let (version, page, owners) = self.mixed_object_focus.get()?;
        (self.version == version && self.page()?.index == page).then_some(owners)
    }

    pub(crate) fn mixed_object_highlights(&self) -> Option<[PageRect; 2]> {
        let [first, active] = self.mixed_object_owners()?;
        let page = self.page()?;
        Some([mixed_object_bounds(page, first)?, mixed_object_bounds(page, active)?])
    }

    pub(crate) fn clear_mixed_object_focus(&self) {
        self.mixed_object_focus.set(None);
        self.pending_mixed_object_restore.set(None);
    }

    pub(crate) fn pending_mixed_object_restore(&self) -> bool {
        self.pending_mixed_object_restore.get().is_some()
    }

    pub(crate) fn publish_painted_mixed_object_restore(&self) -> bool {
        let Some((version, page, owners)) = self.pending_mixed_object_restore.take() else { return false; };
        if version != self.version || self.page().is_none_or(|current| current.index != page)
            || !self.mixed_owners_were_painted(owners)
        {
            return false;
        }
        self.mixed_object_focus.set(Some((version, page, owners)));
        true
    }

    fn mixed_owners_were_painted(&self, owners: [MixedObjectOwner; 2]) -> bool {
        if let [MixedObjectOwner::Equation(first), MixedObjectOwner::Equation(second)] = owners {
            return self.has_painted_equation_pair([first, second]);
        }
        owners.into_iter().all(|owner| match owner {
            MixedObjectOwner::Equation(owner) => self.has_painted_equation(owner),
            MixedObjectOwner::InlinePicture(owner) => self.has_painted_inline_pictures(&[owner]),
        })
    }

    pub(crate) fn capture_mixed_object_view(&self, fingerprint: CellDocumentFingerprint) -> Option<StoredMixedObjectSelection> {
        let owners = self.mixed_object_owners()?;
        if !self.mixed_owners_were_painted(owners) { return None; }
        let (equation, picture, equation_first) = match owners {
            [MixedObjectOwner::Equation(equation), MixedObjectOwner::InlinePicture(picture)] => (equation, picture, true),
            [MixedObjectOwner::InlinePicture(picture), MixedObjectOwner::Equation(equation)] => (equation, picture, false),
            _ => return None,
        };
        let generation = self.verified_view_source().ok()?.generation;
        StoredMixedObjectSelection::capture(fingerprint, &self.editor, self.version, self.page()?,
            equation, picture, equation_first, generation)
    }

    pub(crate) fn restore_mixed_object_view(&mut self, fingerprint: CellDocumentFingerprint, saved: StoredMixedObjectSelection) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return; };
        let Ok(source) = self.verified_view_source() else { return; };
        let Some((equation, picture, equation_first)) = saved.restore(fingerprint, &self.editor, self.version, &page, source.generation)
        else { return; };
        let mut owners = [MixedObjectOwner::Equation(equation), MixedObjectOwner::InlinePicture(picture)];
        if !equation_first { owners.reverse(); }
        self.stage_painted_object_restore(page, owners);
    }

    pub(crate) fn capture_equation_pair_view(&self, fingerprint: CellDocumentFingerprint) -> Option<StoredEquationPair> {
        let [MixedObjectOwner::Equation(first), MixedObjectOwner::Equation(last)] = self.mixed_object_owners()?
        else { return None; };
        if !self.has_painted_equation_pair([first, last]) { return None; }
        let generation = self.verified_view_source().ok()?.generation;
        StoredEquationPair::capture(fingerprint, self.page()?, [first, last], generation)
    }

    pub(crate) fn restore_equation_pair_view(&mut self, fingerprint: CellDocumentFingerprint, saved: StoredEquationPair) {
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return; };
        let Ok(source) = self.verified_view_source() else { return; };
        let Some(owners) = saved.restore(fingerprint, &page, source.generation) else { return; };
        self.stage_painted_object_restore(page, owners.map(MixedObjectOwner::Equation));
    }

    fn stage_painted_object_restore(&mut self, page: DocumentPage, owners: [MixedObjectOwner; 2]) {
        let caret = TextPosition { paragraph: owners[1].address().anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() { return; }
        self.record_painted_object_owners(None);
        self.pending_mixed_object_restore.set(Some((self.version, page.index, owners)));
        self.page = Some(page);
    }

    pub(crate) fn retain_painted_mixed_objects(&self) -> bool {
        let lost = self.mixed_object_owners().is_some_and(|owners| !self.mixed_owners_were_painted(owners));
        if lost { self.clear_mixed_object_focus(); }
        !lost
    }

    pub(crate) fn has_ordered_object_selection(&self) -> bool {
        self.picture_pair_owners().is_some() || self.mixed_object_owners().is_some()
    }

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
        self.clear_mixed_object_focus();
    }

    pub(crate) fn has_picture_focus(&self) -> bool {
        self.picture_focus.is_some() || self.picture_pair_owners().is_some()
    }

    pub(crate) fn capture_picture_pair_view(&self, fingerprint: CellDocumentFingerprint) -> Option<StoredPicturePair> {
        let [first, last] = self.picture_pair_owners()?;
        if !self.has_painted_inline_pictures(&[first, last]) { return None; }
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
