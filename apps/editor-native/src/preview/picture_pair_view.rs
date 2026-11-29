use super::{Preview, TextDrag, PointerPosition, document_page};
use crate::render::{DirectObjectHighlight, DirectObjectPaint, PaintedEquation, PaintedPicture};
use jueony_editor_native::{
    BodyObjectAddress, DocumentPage, DocumentVersion, PageRect, TextPosition,
    view_preferences::{BodyPictureAddress, CellDocumentFingerprint, DocumentContentFingerprint, OrderedDirectObjectAddress, StoredDirectObjectTriple, StoredDirectObjectView, StoredEquationPair, StoredEquationPictureTriple, StoredMixedObjectSelection, StoredOrderedDirectObjects, StoredPicturePair, ViewSourceGeneration},
    workspaces::WorkspaceId,
};

pub(crate) type TripleScope = (Option<crate::document_tabs::DocumentTabId>, WorkspaceId, ViewSourceGeneration);

#[derive(Clone, Copy)]
pub(super) struct DirectObjectTriple {
    version: DocumentVersion,
    page: u32,
    scope: TripleScope,
    paint: DirectObjectPaint,
    order: [MixedObjectOwner; 3],
    fourth: Option<MixedObjectOwner>,
}

#[derive(Clone, Copy)]
pub(super) struct PendingDirectObjectTriple {
    version: DocumentVersion,
    page: u32,
    scope: TripleScope,
    paint: DirectObjectPaint,
    order: [MixedObjectOwner; 3],
    fourth: Option<MixedObjectOwner>,
}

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
            if let [picture] = page.pictures.as_slice() {
                return (picture.inline && picture.owner == Some(owner)).then_some(picture.bounds);
            }
            direct_object_frame(page).and_then(|frame| frame.into_iter().find(|(candidate, _)| {
                *candidate == MixedObjectOwner::InlinePicture(owner)
            })).or_else(|| four_object_frame(page)?.0.into_iter().find(|(candidate, _)| {
                *candidate == MixedObjectOwner::InlinePicture(owner)
            })).map(|(_, bounds)| bounds)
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

fn direct_object_frame(page: &DocumentPage) -> Option<[(MixedObjectOwner, PageRect); 3]> {
    use MixedObjectOwner::{Equation, InlinePicture};
    let equation = |item: &jueony_editor_native::PageEquation| (Equation(item.owner), item.bounds);
    let objects = match (page.equations.as_slice(), page.pictures.as_slice()) {
        ([item], [first, last]) if first.png != last.png && !item.script.is_empty() => {
            let [(a, ab), (b, bb)] = eligible_pair(page)?;
            [(InlinePicture(a), ab), (InlinePicture(b), bb), equation(item)]
        }
        ([first, last], [picture]) if picture.inline && !picture.png.is_empty()
            && !first.script.is_empty() && !last.script.is_empty() && first.script != last.script => {
            [equation(first), equation(last), (InlinePicture(picture.owner?), picture.bounds)]
        }
        _ => return None,
    };
    let [(a, ab), (b, bb), (c, cb)] = objects;
    if a.address() == b.address() || a.address() == c.address() || b.address() == c.address()
        || rectangles_overlap(ab, bb) || rectangles_overlap(ab, cb) || rectangles_overlap(bb, cb)
        || [ab, bb, cb].iter().any(|r| ![r.x, r.y, r.width, r.height].into_iter().all(f64::is_finite)
            || r.width <= 0.0 || r.height <= 0.0)
    {
        return None;
    }
    Some(objects)
}

fn direct_object_paint(page: &DocumentPage) -> Option<DirectObjectPaint> {
    match (page.equations.as_slice(), page.pictures.as_slice()) {
        ([equation], [first, last]) => Some(DirectObjectPaint::TwoPictures {
            equation: PaintedEquation::from_equation(equation)?, pictures: [first.owner?, last.owner?],
        }),
        ([first, last], [picture]) => {
            let first = PaintedEquation::from_equation(first)?;
            let last = PaintedEquation::from_equation(last)?;
            (first.payload != last.payload).then_some(DirectObjectPaint::TwoEquations {
                equations: [first, last],
                picture: PaintedPicture { owner: picture.owner?, payload: DocumentContentFingerprint::of(&picture.png) },
            })
        }
        _ => None,
    }
}

fn four_object_frame(page: &DocumentPage) -> Option<([(MixedObjectOwner, PageRect); 4], DirectObjectPaint)> {
    let [first, second] = page.equations.as_slice() else { return None };
    let [left, right] = page.pictures.as_slice() else { return None };
    if first.script.is_empty() || second.script.is_empty() || first.script == second.script
        || !left.inline || !right.inline || left.png.is_empty() || right.png.is_empty() || left.png == right.png
    {
        return None;
    }
    let equations = [PaintedEquation::from_equation(first)?, PaintedEquation::from_equation(second)?];
    let picture = |item: &jueony_editor_native::PagePicture| Some(PaintedPicture {
        owner: item.owner?, payload: DocumentContentFingerprint::of(&item.png),
    });
    let pictures = [picture(left)?, picture(right)?];
    let objects = [
        (MixedObjectOwner::Equation(first.owner), first.bounds),
        (MixedObjectOwner::Equation(second.owner), second.bounds),
        (MixedObjectOwner::InlinePicture(pictures[0].owner), left.bounds),
        (MixedObjectOwner::InlinePicture(pictures[1].owner), right.bounds),
    ];
    for (index, (owner, bounds)) in objects.iter().copied().enumerate() {
        if ![bounds.x, bounds.y, bounds.width, bounds.height].into_iter().all(f64::is_finite)
            || bounds.width <= 0.0 || bounds.height <= 0.0
            || objects[..index].iter().any(|(other, rect)| owner.address() == other.address()
                || rectangles_overlap(bounds, *rect))
        {
            return None;
        }
    }
    Some((objects, DirectObjectPaint::Four { equations, pictures }))
}

fn picture_owner(address: BodyPictureAddress) -> MixedObjectOwner {
    MixedObjectOwner::InlinePicture(BodyObjectAddress {
        anchor: jueony_editor_native::Paragraph { section: address.section as usize, index: address.paragraph as usize },
        control: address.control as usize,
    })
}

fn insert_click(singles: [MixedObjectOwner; 2], middle: MixedObjectOwner, at: u8) -> Option<[MixedObjectOwner; 3]> {
    let [first, last] = singles;
    match at {
        0 => Some([middle, first, last]),
        1 => Some([first, middle, last]),
        2 => Some([first, last, middle]),
        _ => None,
    }
}

impl Preview {
    pub(crate) fn begin_direct_object_triple_drag(
        &mut self, x: f64, y: f64, verify_scope: impl FnOnce(&Self) -> Option<TripleScope>,
    ) -> Option<TextDrag> {
        if self.has_unsaved_changes() { return None; }
        let page = self.page()?;
        let index = page.index;
        if (self.picture_pair_owners().is_some() || self.mixed_object_owners().is_some() || self.direct_object_triple_active())
            && let Some((objects, paint)) = four_object_frame(page)
        {
            let hit = objects.into_iter().find(|(_, r)| {
                x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
            })?.0;
            if !self.direct_object_frame_was_painted(paint) {
                return None;
            }
            let drag = TextDrag { version: self.version, anchor: PointerPosition::Picture };
            if let Some(mut selected) = self.direct_object_triple.get() {
                if selected.version != self.version || selected.page != index || selected.paint != paint
                    || selected.scope != verify_scope(self)?
                {
                    return None;
                }
                if selected.order.contains(&hit) || selected.fourth == Some(hit) {
                    return Some(drag);
                }
                if selected.fourth.is_some() {
                    return None;
                }
                let caret = TextPosition { paragraph: hit.address().anchor, byte: 0 };
                self.set_pointer_selection(caret, caret)?;
                selected.fourth = Some(hit);
                self.direct_object_triple.set(Some(selected));
                self.show_notice("그림 두 개와 수식 두 개를 선택했습니다.");
                return Some(drag);
            }
            let pair = if let Some(pair) = self.mixed_object_owners() {
                if pair.contains(&hit) {
                    return verify_scope(self).map(|_| drag);
                }
                pair
            } else {
                if !matches!(hit, MixedObjectOwner::Equation(_)) { return None; }
                self.picture_pair_owners()?.map(MixedObjectOwner::InlinePicture)
            };
            if !pair.iter().all(|owner| objects.iter().any(|(candidate, _)| owner == candidate)) {
                return None;
            }
            let scope = verify_scope(self)?;
            let caret = TextPosition { paragraph: hit.address().anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
            let [first, second] = pair;
            let order = [first, second, hit];
            self.direct_object_triple.set(Some(DirectObjectTriple {
                version: self.version, page: index, scope, paint, order, fourth: None,
            }));
            self.show_notice("개체 세 개를 선택했습니다.");
            return Some(drag);
        }
        let objects = direct_object_frame(page)?;
        let paint = direct_object_paint(page)?;
        if !self.direct_object_frame_was_painted(paint) {
            return None;
        }
        let hit = objects.into_iter().find(|(_, r)| {
            x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
        })?.0;
        let drag = TextDrag { version: self.version, anchor: PointerPosition::Picture };
        if let Some(previous) = self.direct_object_triple.get() {
            if previous.version != self.version || previous.page != index || previous.paint != paint { return None; }
            return (previous.scope == verify_scope(self)?).then_some(drag);
        }
        // A view pair becomes a triple only when a third distinct owner is clicked.
        let order = if let Some([first, last]) = self.mixed_object_owners() {
            if first == last || hit == first || hit == last
                || ![first, last].into_iter().all(|owner| objects.iter().any(|entry| entry.0 == owner))
            {
                return None;
            }
            [first, last, hit]
        } else if let Some([first, last]) = self.picture_pair_owners() {
            // Keep the existing persistent v9 pair until the equation is explicitly added.
            if !matches!(hit, MixedObjectOwner::Equation(_))
                || ![first, last].into_iter().all(|id| {
                    objects.iter().any(|(owner, _)| *owner == MixedObjectOwner::InlinePicture(id))
                })
            {
                return None;
            }
            [MixedObjectOwner::InlinePicture(first), MixedObjectOwner::InlinePicture(last), hit]
        } else {
            return None;
        };
        let scope = verify_scope(self)?;
        if paint.is_two_equations() {
            self.mixed_object_focus.set(None);
        } else {
            let caret = TextPosition { paragraph: hit.address().anchor, byte: 0 };
            self.set_pointer_selection(caret, caret)?;
        }
        self.direct_object_triple.set(Some(DirectObjectTriple { version: self.version, page: index, scope, paint, order, fourth: None }));
        self.show_notice(if paint.is_two_equations() {
            "수식 두 개와 그림을 선택했습니다."
        } else {
            "그림 두 개와 수식을 선택했습니다."
        });
        Some(drag)
    }

    fn direct_object_frame_was_painted(&self, paint: DirectObjectPaint) -> bool {
        self.painted_object_owners.borrow().as_ref().is_some_and(|(version, index, painted)| {
            *version == self.version && self.page().is_some_and(|page| page.index == *index)
                && paint.matches(&painted.equations, &painted.pictures)
        })
    }

    pub(crate) fn direct_object_triple_active(&self) -> bool { self.direct_object_triple.get().is_some() }

    pub(crate) fn has_read_only_direct_objects(&self) -> bool {
        self.mixed_object_owners().is_some() || self.pending_mixed_object_restore()
            || self.direct_object_triple_active() || self.pending_direct_object_triple()
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn has_painted_two_equations_and_picture(
        &self, equations: [PaintedEquation; 2], picture: PaintedPicture,
    ) -> bool {
        self.direct_object_frame_was_painted(DirectObjectPaint::TwoEquations { equations, picture })
    }

    pub(crate) fn capture_direct_object_view(
        &self, fingerprint: CellDocumentFingerprint, scope: TripleScope,
    ) -> Option<StoredDirectObjectView> {
        use MixedObjectOwner::{Equation, InlinePicture};
        let selection = self.direct_object_triple.get()?;
        let frame = self.direct_object_highlight(scope)?;
        let page = self.page()?;
        let paint = match frame.paint {
            DirectObjectPaint::Four { .. } => four_object_frame(page)?.1,
            _ => direct_object_paint(page)?,
        };
        if paint != frame.paint || !self.direct_object_frame_was_painted(frame.paint) {
            return None;
        }
        match frame.paint {
            DirectObjectPaint::TwoPictures { equation, .. } => {
                let equation_at = selection.order.iter().position(|owner| *owner == Equation(equation.owner))?;
                let mut pictures = selection.order.into_iter().filter_map(|owner| match owner {
                    InlinePicture(address) => saved_address(address),
                    _ => None,
                });
                StoredDirectObjectTriple::capture(fingerprint, &self.editor, self.version, page, equation.owner,
                    [pictures.next()?, pictures.next()?], equation_at as u8, scope.2)
                    .map(StoredDirectObjectView::TwoPictures)
            }
            DirectObjectPaint::TwoEquations { picture, .. } => {
                let picture_at = selection.order.iter().position(|owner| *owner == InlinePicture(picture.owner))?;
                let mut equations = selection.order.into_iter().filter_map(|owner| match owner {
                    Equation(address) => Some(address),
                    _ => None,
                });
                StoredEquationPictureTriple::capture(fingerprint, &self.editor, self.version, page,
                    [equations.next()?, equations.next()?], saved_address(picture.owner)?, picture_at as u8, scope.2)
                    .map(StoredDirectObjectView::TwoEquations)
            }
            DirectObjectPaint::Four { .. } => {
                let [first, second, third] = selection.order;
                let ordered_address = |owner| match owner {
                    Equation(address) => Some(OrderedDirectObjectAddress::Equation(address)),
                    InlinePicture(address) => saved_address(address).map(OrderedDirectObjectAddress::InlinePicture),
                };
                let order = [ordered_address(first)?, ordered_address(second)?, ordered_address(third)?,
                    ordered_address(selection.fourth?)?];
                StoredOrderedDirectObjects::capture(fingerprint, &self.editor, self.version, page, &order, scope.2)
                    .map(StoredDirectObjectView::Ordered)
            }
        }
    }

    pub(crate) fn restore_direct_object_view(
        &mut self, fingerprint: CellDocumentFingerprint, saved: StoredDirectObjectView,
        tab: Option<crate::document_tabs::DocumentTabId>, workspace: WorkspaceId,
    ) {
        use MixedObjectOwner::Equation;
        let Ok(page) = document_page(&self.editor, self.version, saved.page()) else { return; };
        let Ok(source) = self.verified_view_source() else { return; };
        let restore_order = || match saved {
            StoredDirectObjectView::TwoPictures(saved) => {
                let (equation, pictures, equation_at) =
                    saved.restore(fingerprint, &self.editor, self.version, &page, source.generation)?;
                Some((insert_click(pictures.map(picture_owner), Equation(equation), equation_at)?, None))
            }
            StoredDirectObjectView::TwoEquations(saved) => {
                let (equations, picture, picture_at) =
                    saved.restore(fingerprint, &self.editor, self.version, &page, source.generation)?;
                Some((insert_click(equations.map(Equation), picture_owner(picture), picture_at)?, None))
            }
            StoredDirectObjectView::Four(saved) => {
                let (pictures, equations, positions) =
                    saved.restore(fingerprint, &self.editor, self.version, &page, source.generation)?;
                let mut pictures = pictures.map(picture_owner).into_iter();
                let mut equations = equations.map(Equation).into_iter();
                let mut owner = |index| if positions.contains(&index) { equations.next() } else { pictures.next() };
                Some(([owner(0)?, owner(1)?, owner(2)?], Some(owner(3)?)))
            }
            StoredDirectObjectView::Ordered(saved) => {
                let order: [OrderedDirectObjectAddress; 4] =
                    saved.restore(fingerprint, &self.editor, self.version, &page, source.generation)?
                        .try_into().ok()?;
                let [first, second, third, fourth] = order.map(|owner| match owner {
                    OrderedDirectObjectAddress::Equation(address) => Equation(address),
                    OrderedDirectObjectAddress::InlinePicture(address) => picture_owner(address),
                });
                Some(([first, second, third], Some(fourth)))
            }
        };
        let Some((order, fourth)) = restore_order() else { return; };
        let paint = if fourth.is_some() {
            let Some((_, paint)) = four_object_frame(&page) else { return; };
            paint
        } else {
            if direct_object_frame(&page).is_none() { return; }
            let Some(paint) = direct_object_paint(&page) else { return; };
            paint
        };
        if !paint.is_two_equations() {
            let caret = TextPosition { paragraph: fourth.unwrap_or(order[2]).address().anchor, byte: 0 };
            if self.set_pointer_selection(caret, caret).is_none() { return; }
        }
        self.record_painted_object_owners(None);
        self.pending_direct_object_triple.set(Some(PendingDirectObjectTriple {
            version: self.version, page: page.index, scope: (tab, workspace, source.generation), paint, order, fourth,
        }));
        self.page = Some(page);
    }

    pub(crate) fn pending_direct_object_triple(&self) -> bool { self.pending_direct_object_triple.get().is_some() }

    pub(crate) fn attach_direct_object_restore_tab(&self, tab: Option<crate::document_tabs::DocumentTabId>) {
        if let Some(mut pending) = self.pending_direct_object_triple.get() {
            pending.scope.0 = tab;
            self.pending_direct_object_triple.set(Some(pending));
        }
    }

    pub(crate) fn publish_direct_object_triple(&self, scope: TripleScope) -> bool {
        let Some(pending) = self.pending_direct_object_triple.take() else { return false; };
        if self.version != pending.version || scope != pending.scope { return false; }
        let Some(page) = self.page().filter(|page| page.index == pending.page) else { return false; };
        let eligible = match pending.paint {
            DirectObjectPaint::Four { .. } => four_object_frame(page).is_some_and(|(_, paint)| paint == pending.paint),
            _ => direct_object_frame(page).is_some(),
        };
        if !eligible || !self.direct_object_frame_was_painted(pending.paint) { return false; }
        self.direct_object_triple.set(Some(DirectObjectTriple {
            version: pending.version, page: pending.page, scope, paint: pending.paint, order: pending.order, fourth: pending.fourth,
        }));
        true
    }

    pub(crate) fn direct_object_highlight(&self, scope: TripleScope) -> Option<DirectObjectHighlight> {
        let selection = self.direct_object_triple.get()?;
        let page = self.page()?;
        if selection.scope != scope || selection.version != self.version || selection.page != page.index { return None; }
        let triple;
        let four;
        let objects = match selection.paint {
            DirectObjectPaint::Four { .. } => {
                let (objects, paint) = four_object_frame(page)?;
                if paint != selection.paint { return None; }
                four = objects;
                four.as_slice()
            }
            _ => {
                triple = direct_object_frame(page)?;
                triple.as_slice()
            }
        };
        let bounds = selection.order.into_iter().chain(selection.fourth)
            .map(|owner| objects.iter().find(|(candidate, _)| *candidate == owner).map(|(_, bounds)| *bounds))
            .collect::<Option<Vec<_>>>()?;
        Some(DirectObjectHighlight {
            paint: selection.paint,
            bounds,
        })
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn selected_direct_object_triple(&self) -> Option<[MixedObjectOwner; 3]> {
        self.direct_object_triple.get().map(|selection| selection.order)
    }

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
                if equation != picture && self.mixed_owners_were_painted(order) => "수식과 그림을 선택했습니다.",
            (MixedObjectOwner::Equation(first), MixedObjectOwner::Equation(second))
                if first != second && self.mixed_owners_were_painted(order) => "수식 두 개를 선택했습니다.",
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
        self.direct_object_triple.set(None);
        self.pending_direct_object_triple.set(None);
    }

    pub(crate) fn stage_mixed_objects_for_resize(&self) {
        // Retire the previous drawable selection before publishing the new viewport.
        // Pending owners remain read-only and are validated by the normal first-paint path.
        if let Some((version, page, owners)) = self.mixed_object_focus.take()
            && version == self.version && self.page().is_some_and(|current| current.index == page)
            && self.mixed_owners_were_painted(owners)
        {
            self.pending_mixed_object_restore.set(Some((version, page, owners)));
        }
        if let Some(selected) = self.direct_object_triple.get() {
            if self.direct_object_highlight(selected.scope).is_some()
                && self.direct_object_frame_was_painted(selected.paint)
            {
                self.pending_direct_object_triple.set(Some(PendingDirectObjectTriple {
                    version: selected.version,
                    page: selected.page,
                    scope: selected.scope,
                    paint: selected.paint,
                    order: selected.order,
                    fourth: selected.fourth,
                }));
            }
            self.direct_object_triple.set(None);
        }
        self.record_painted_object_owners(None);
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
        if let Some((objects, paint)) = self.page().and_then(four_object_frame) {
            return owners[0] != owners[1]
                && owners.iter().all(|owner| objects.iter().any(|(candidate, _)| owner == candidate))
                && self.direct_object_frame_was_painted(paint);
        }
        if let [MixedObjectOwner::Equation(first), MixedObjectOwner::Equation(second)] = owners {
            return self.has_painted_equation_pair([first, second]);
        }
        if let Some(page) = self.page() && page.pictures.len() == 2 {
            return direct_object_frame(page).is_some_and(|frame| {
                owners.into_iter().all(|owner| frame.iter().any(|(present, _)| *present == owner))
            })
                && direct_object_paint(page).is_some_and(|paint| self.direct_object_frame_was_painted(paint));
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
        let lost = self.mixed_object_owners().is_some_and(|owners| !self.mixed_owners_were_painted(owners))
            || self.direct_object_triple.get().is_some_and(|selection| {
                self.direct_object_highlight(selection.scope).is_none_or(|frame| {
                    !self.direct_object_frame_was_painted(frame.paint)
                })
            });
        if lost { self.clear_mixed_object_focus(); }
        !lost
    }

    pub(crate) fn has_ordered_object_selection(&self) -> bool {
        self.picture_pair_owners().is_some() || self.has_read_only_direct_objects()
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
