//! 개체 속성 and the direct object commands on the chosen objects: the look each has, one edit that
//! changes them all, 모양 복사/붙이기, 새 그리기 속성 and 글상자 연결.

use std::cell::{Cell, RefCell};

use super::Preview;
use jueony_editor_native::{
    BodyObjectAddress, DocumentError, DocumentVersion, EditReceipt, NewObjectLook, ObjectAlignment, ObjectChange, ObjectFill, ObjectKind,
    ObjectLine, ObjectLook, ObjectOrder, ObjectPath, ObjectShadow, TextBoxPlace, TextPosition,
};

struct CopiedLook {
    look: ObjectLook,
    /// Bits: 크기, 배치와 바깥 여백, 선, 채우기, 그림자, 글상자 속성, 회전과 대칭, 그림 효과.
    parts: u8,
    fill_picture: Option<Vec<u8>>,
}

thread_local! {
    static COPIED: RefCell<Option<CopiedLook>> = const { RefCell::new(None) };
    /// The text box 글상자 연결 starts from, waiting for a click on the box to go on in, which may be
    /// on another page.
    static LINK_FROM: Cell<Option<(DocumentVersion, TextBoxPlace)>> = const { Cell::new(None) };
}

/// Takes every setting that differs between `was` and `now` over to `target`.
fn carry(was: &ObjectLook, now: &ObjectLook, target: &mut ObjectLook) {
    macro_rules! take {
        ($($field:ident),*) => { $( if was.$field != now.$field { target.$field = now.$field.clone(); } )* };
    }
    take!(width, height, width_basis, height_basis, size_protect, treat_as_char, wrap, wrap_side, horz_rel, horz_align, horz_offset,
        vert_rel, vert_align, vert_offset, limit_to_page, allow_overlap, keep_with_anchor, locked, numbering, description, rotation, flip,
        skew, margin);
    // A part goes to objects that have it.
    macro_rules! take_part {
        ($($field:ident),*) => { $( if was.$field != now.$field && target.$field.is_some() { target.$field = now.$field.clone(); } )* };
    }
    take_part!(line, fill, shadow, text_box, corner, arc, equation);
    if let (Some(was), Some(now), Some(target)) = (&was.picture, &now.picture, target.picture.as_mut()) {
        if was != now {
            let (original, crop) = (target.original, target.crop);
            let cropped = was.crop != now.crop && target.original == now.original;
            *target = now.clone();
            target.original = original;
            if !cropped {
                target.crop = crop;
            }
        }
    }
}

impl Preview {
    /// The chosen drawing objects, pictures, groups, equations and OLE objects, the last one chosen
    /// last; none with a table or text chosen.
    pub(crate) fn look_owners(&self) -> Vec<BodyObjectAddress> {
        if self.has_body_span() {
            return Vec::new();
        }
        let mut owners = self.boxed_owners();
        if owners.is_empty() {
            owners.extend(self.clicked_object()
                .or_else(|| self.selected_equation().map(|equation| equation.owner))
                .or_else(|| self.selected_ole_object().map(|ole| ole.owner)));
        }
        owners.retain(|owner| self.editor.object_look(self.version, *owner).is_ok());
        owners
    }

    /// Whether there is an object the commands of `object_commands` apply to.
    pub(crate) fn has_chosen_object(&self) -> bool {
        !self.has_body_span() && self.boxed_table().is_none()
            && (self.has_box_selection() || self.clicked_object().is_some() || self.selected_equation().is_some()
                || self.selected_ole_object().is_some())
    }

    /// The look of each chosen object.
    pub(crate) fn chosen_looks(&self) -> Vec<(BodyObjectAddress, ObjectLook)> {
        self.look_owners().into_iter()
            .filter_map(|owner| Some((owner, self.editor.object_look(self.version, owner).ok()?))).collect()
    }

    /// Applies one change and keeps `owners` chosen. False when nothing changed.
    pub(crate) fn change_objects(&mut self, owners: &[BodyObjectAddress], change: &ObjectChange) -> Result<bool, DocumentError> {
        let version = self.editor.change_objects(self.version, change)?;
        if version == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        let text_box = self.text_box_focus.map(|(_, _, owner)| owner).filter(|owner| owners == [*owner]);
        self.box_selection = None;
        self.clear_pointer_object_focus();
        self.refresh_story_page(version);
        self.choose_again(owners, text_box);
        Ok(true)
    }

    /// Chooses `owners` again after an edit, going to their page when they left the shown one.
    fn choose_again(&mut self, owners: &[BodyObjectAddress], text_box: Option<BodyObjectAddress>) {
        if let [owner] = owners {
            if self.choose_inner_object(*owner) {
                return;
            }
        }
        if self.choose_objects(owners) == 0 {
            let Some(last) = owners.last() else { return };
            let receipt = EditReceipt { version: self.version, caret: TextPosition { paragraph: last.anchor, byte: 0 } };
            self.apply_edit(Ok(receipt));
            self.choose_objects(owners);
        }
        // A text box chosen by a click stays so, for Enter and F2.
        let shown = text_box.filter(|owner| self.page().is_some_and(|page| page.text_boxes.iter().any(|shown| shown.owner == *owner)));
        if let (Some(owner), Some(index)) = (shown, self.page().map(|page| page.index)) {
            self.box_selection = None;
            self.text_box_focus = Some((self.version, index, owner));
        }
    }

    /// Gives every chosen object the look `edit` makes of its own, as one edit. Objects under 개체
    /// 보호하기 change only when that comes off.
    pub(crate) fn change_chosen_looks(&mut self, mut edit: impl FnMut(&mut ObjectLook)) -> Result<bool, DocumentError> {
        let mut looks = self.chosen_looks();
        if looks.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        for (_, look) in &mut looks {
            let was_locked = look.locked;
            edit(look);
            if was_locked && look.locked {
                return Err(DocumentError::ProtectedDocument);
            }
        }
        let owners: Vec<BodyObjectAddress> = looks.iter().map(|(owner, _)| *owner).collect();
        self.change_objects(&owners, &ObjectChange::Looks(looks))
    }

    /// 개체 속성's 설정: what changed from `was` to `now` goes to every chosen object.
    pub(crate) fn apply_object_properties(&mut self, was: &ObjectLook, now: &ObjectLook) -> Result<bool, DocumentError> {
        if was.locked && now.locked && was != now {
            return Err(DocumentError::ProtectedDocument);
        }
        let mut looks = self.chosen_looks();
        for (_, look) in &mut looks {
            carry(was, now, look);
        }
        let owners: Vec<BodyObjectAddress> = looks.iter().map(|(owner, _)| *owner).collect();
        if owners.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        self.change_objects(&owners, &ObjectChange::Looks(looks))
    }

    /// 앞으로, 뒤로, 맨 앞으로, 맨 뒤로.
    pub(crate) fn order_chosen_objects(&mut self, order: ObjectOrder) -> Result<bool, DocumentError> {
        let owners = self.look_owners();
        self.change_objects(&owners, &ObjectChange::Order(owners.clone(), order))
    }

    /// 맞춤 and 간격 동일.
    pub(crate) fn align_chosen_objects(&mut self, how: ObjectAlignment) -> Result<bool, DocumentError> {
        let owners = self.look_owners();
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        self.change_objects(&owners, &ObjectChange::Align { page, objects: owners.clone(), how })
    }

    /// 너비를 같게, 높이를 같게: every chosen object takes the size of the last one chosen.
    pub(crate) fn equalize_chosen_objects(&mut self, width: bool, height: bool) -> Result<bool, DocumentError> {
        let looks = self.chosen_looks();
        let Some((_, model)) = looks.last().filter(|_| looks.len() > 1).cloned() else { return Err(DocumentError::InvalidRange) };
        self.change_chosen_looks(|look| {
            if look.size_protect {
                return;
            }
            if width {
                (look.width, look.width_basis) = (model.width, model.width_basis);
            }
            if height {
                (look.height, look.height_basis) = (model.height, model.height_basis);
            }
        })
    }

    /// 개체 모양 복사: the last chosen object's look, with the parts chosen by bit.
    pub(crate) fn copy_object_look(&mut self, parts: u8) -> bool {
        let Some((owner, look)) = self.chosen_looks().pop() else { return false };
        let fill_picture = look.fill.as_ref().filter(|fill| fill.kind == 3).and_then(|_| self.editor.object_fill_picture(self.version, owner));
        COPIED.set(Some(CopiedLook { look, parts, fill_picture }));
        true
    }

    pub(crate) fn has_copied_object_look(&self) -> bool {
        COPIED.with_borrow(Option::is_some)
    }

    /// 개체 모양 붙이기 on every chosen object.
    pub(crate) fn paste_object_look(&mut self) -> Result<bool, DocumentError> {
        let Some((from, parts, fill_picture)) = COPIED.with_borrow(|copied| {
            copied.as_ref().map(|copied| (copied.look.clone(), copied.parts, copied.fill_picture.clone()))
        }) else { return Err(DocumentError::InvalidRange) };
        let part = |at: u8| (parts >> at) & 1 != 0;
        self.change_chosen_looks(|look| {
            if part(0) && !look.size_protect {
                (look.width, look.height, look.width_basis, look.height_basis) = (from.width, from.height, from.width_basis, from.height_basis);
            }
            if part(1) {
                (look.treat_as_char, look.wrap, look.wrap_side, look.margin) = (from.treat_as_char, from.wrap, from.wrap_side, from.margin);
                (look.limit_to_page, look.allow_overlap) = (from.limit_to_page, from.allow_overlap);
            }
            let is_line = look.kind == ObjectKind::Line;
            if let (true, Some(line), Some(wanted)) = (part(2), look.line.as_mut(), from.line) {
                *line = ObjectLine { arrows: if is_line { wanted.arrows } else { line.arrows }, ..wanted };
            }
            if let (true, Some(fill), Some(wanted)) = (part(3), look.fill.as_mut(), &from.fill) {
                *fill = ObjectFill { new_picture: fill_picture.clone().filter(|_| wanted.kind == 3), ..wanted.clone() };
            }
            if let (true, Some(shadow), Some(wanted)) = (part(4), look.shadow.as_mut(), from.shadow) {
                *shadow = wanted;
            }
            if let (true, Some(text_box), Some(wanted)) = (part(5), look.text_box.as_mut(), from.text_box) {
                *text_box = wanted;
            }
            if part(6) && !matches!(look.kind, ObjectKind::Equation | ObjectKind::Chart | ObjectKind::Ole | ObjectKind::Line) {
                (look.rotation, look.flip, look.skew) = (from.rotation, from.flip, from.skew);
            }
            if let (true, Some(picture), Some(wanted)) = (part(7), look.picture.as_mut(), &from.picture) {
                let (original, crop, margin) = (picture.original, picture.crop, picture.margin);
                *picture = wanted.clone();
                (picture.original, picture.crop, picture.margin) = (original, crop, margin);
            }
        })
    }

    /// 새 그리기 속성으로: what new shapes start with, from the last chosen object.
    pub(crate) fn new_look_from_chosen(&self) -> Option<NewObjectLook> {
        let (_, look) = self.chosen_looks().pop()?;
        (look.line.is_some() || look.fill.is_some()).then(|| NewObjectLook {
            line: look.line,
            fill: look.fill.filter(|fill| fill.kind != 3),
            shadow: look.shadow,
            wrap: (!look.treat_as_char).then_some(look.wrap),
        })
    }

    /// 도형 안에 글자 넣기 and 글상자 속성 없애기 on the one chosen shape.
    pub(crate) fn set_chosen_text_box(&mut self, text_box: bool) -> Result<bool, DocumentError> {
        let [owner] = self.look_owners()[..] else { return Err(DocumentError::InvalidRange) };
        self.change_objects(&[owner], &if text_box { ObjectChange::AddTextBox(owner) } else { ObjectChange::RemoveTextBox(owner) })
    }

    /// The way to an object of the shown page.
    fn path_of_owner(&self, owner: BodyObjectAddress) -> Option<ObjectPath> {
        if !owner.is_inner() {
            return Some(ObjectPath::body(owner));
        }
        self.page()?.drawings.objects.iter().find(|object| object.owner == owner).map(|object| object.path.clone())
    }

    /// The text box `owner` is, or the first one in that group; of linked ones, the first.
    fn box_of_owner(&self, owner: BodyObjectAddress) -> Option<TextBoxPlace> {
        self.editor.text_box_of(self.version, &self.path_of_owner(owner)?).ok().flatten()
    }

    /// 글상자 연결: two chosen boxes are linked in the order they were chosen; with one, or a group
    /// that holds one, the next click on an empty text box links it. `None` while waiting for that
    /// click.
    pub(crate) fn link_chosen_text_boxes(&mut self) -> Result<Option<bool>, DocumentError> {
        LINK_FROM.set(None);
        match self.look_owners()[..] {
            [from, to] => {
                let (Some(source), Some(target)) = (self.box_of_owner(from), self.box_of_owner(to)) else { return Err(DocumentError::InvalidRange) };
                self.change_objects(&[from, to], &ObjectChange::LinkTextBoxes(source, target)).map(Some)
            }
            [from] => {
                let place = self.box_of_owner(from).ok_or(DocumentError::InvalidRange)?;
                LINK_FROM.set(Some((self.version, place)));
                Ok(None)
            }
            _ => Err(DocumentError::InvalidRange),
        }
    }

    /// Whether 글상자 연결 waits for a click in this document as it stands.
    pub(crate) fn waits_for_linked_box(&self) -> bool {
        LINK_FROM.get().is_some_and(|(version, _)| version == self.version)
    }

    /// Leaves 글상자 연결 without linking (Esc).
    pub(crate) fn stop_text_box_link(&self) -> bool {
        self.waits_for_linked_box() && LINK_FROM.take().is_some()
    }

    /// A click while 글상자 연결 waits: links the text box under it, in a group too. True when the
    /// click was taken.
    pub(crate) fn finish_text_box_link(&mut self, x: f64, y: f64) -> bool {
        let Some((_, from)) = LINK_FROM.take().filter(|(version, _)| *version == self.version) else { return false };
        let Some(under) = self.object_at(x, y) else { return false };
        let to = self.text_box_place_at(x, y).or_else(|| self.box_of_owner(under));
        let linked = to.ok_or(DocumentError::InvalidRange).and_then(|to| {
            let path = to.path();
            let owner = self.page().and_then(|page| page.drawings.objects.iter().find(|object| object.path == path)).map_or(under, |object| object.owner);
            self.change_objects(&[owner], &ObjectChange::LinkTextBoxes(from, to))
        });
        match linked {
            Ok(_) => self.show_notice("글상자를 연결했습니다. 넘치는 글이 이 글상자로 이어집니다."),
            Err(_) => self.show_notice("본문이나 칸 하나처럼 같은 곳에 있는 빈 글상자에만 연결할 수 있습니다."),
        }
        true
    }

    /// 글상자 연결 끊기 after the chosen box.
    pub(crate) fn unlink_chosen_text_box(&mut self) -> Result<bool, DocumentError> {
        let [owner] = self.look_owners()[..] else { return Err(DocumentError::InvalidRange) };
        self.change_objects(&[owner], &ObjectChange::UnlinkTextBox(owner))
    }

    /// 이전 글상자, 다음 글상자: chooses the linked box, on its page.
    pub(crate) fn go_to_linked_text_box(&mut self, next: bool) -> bool {
        let [owner] = self.look_owners()[..] else { return false };
        let Ok((before, after)) = self.editor.linked_text_boxes(self.version, owner) else { return false };
        let Some(target) = (if next { after } else { before }) else { return false };
        self.box_selection = None;
        self.clear_pointer_object_focus();
        self.choose_again(&[target], Some(target));
        true
    }
}

/// `look`, kept for the next start: the line, fill, shadow and placement as plain numbers.
pub(crate) fn new_look_text(look: &NewObjectLook) -> String {
    let rgb = |[r, g, b]: [u8; 3]| format!("{r} {g} {b}");
    let mut lines = Vec::new();
    if let Some(line) = look.line {
        lines.push(format!(
            "line {} {} {} {} {} {} {} {} {}", rgb(line.color), line.width, line.kind, line.cap, line.arrows[0], line.arrows[1],
            line.arrow_sizes[0], line.arrow_sizes[1], line.outline,
        ));
    }
    if let Some(fill) = &look.fill {
        lines.push(format!("fill {} {} {} {} {}", fill.kind, rgb(fill.color), fill.pattern, rgb(fill.pattern_color), fill.transparency));
        if let Some(gradient) = fill.gradient.as_ref().filter(|_| fill.kind == 2) {
            let colours: Vec<String> = gradient.colors.iter().copied().map(rgb).collect();
            lines.push(format!(
                "gradient {} {} {} {} {} {} {}", gradient.kind, gradient.angle, gradient.center[0], gradient.center[1], gradient.steps,
                gradient.step_center, colours.join(" "),
            ));
        }
    }
    if let Some(shadow) = look.shadow {
        lines.push(format!("shadow {} {} {} {} {}", shadow.kind, rgb(shadow.color), shadow.offset[0], shadow.offset[1], shadow.transparency));
    }
    if let Some(wrap) = look.wrap {
        lines.push(format!("wrap {wrap}"));
    }
    lines.join("\n")
}

/// Reads [`new_look_text`] back; lines it does not know are left out.
pub(crate) fn parse_new_look(text: &str) -> Option<NewObjectLook> {
    let mut look = NewObjectLook { line: None, fill: None, shadow: None, wrap: None };
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let numbers: Vec<i32> = words.map(|word| word.parse().ok()).collect::<Option<_>>()?;
        let byte = |at: usize| numbers.get(at).and_then(|value| u8::try_from(*value).ok());
        let rgb = |at: usize| Some([byte(at)?, byte(at + 1)?, byte(at + 2)?]);
        match (name, numbers.len()) {
            ("line", 11) => look.line = Some(ObjectLine {
                color: rgb(0)?, width: numbers[3], kind: byte(4)?, cap: byte(5)?, arrows: [byte(6)?, byte(7)?],
                arrow_sizes: [byte(8)?, byte(9)?], outline: byte(10)?,
            }),
            ("fill", 9) => look.fill = Some(ObjectFill {
                kind: byte(0)?, color: rgb(1)?, pattern: byte(4)?, pattern_color: rgb(5)?, gradient: None, picture_mode: 5, new_picture: None,
                transparency: byte(8)?,
            }),
            ("gradient", count) if count >= 12 && count % 3 == 0 => {
                let colors = (6..count).step_by(3).map(rgb).collect::<Option<Vec<_>>>()?;
                let short = |at: usize| i16::try_from(numbers[at]).ok();
                look.fill.as_mut()?.gradient = Some(jueony_editor_native::ObjectGradient {
                    kind: byte(0)?, angle: short(1)?, center: [short(2)?, short(3)?], steps: short(4)?, step_center: byte(5)?, colors, positions: Vec::new(),
                });
            }
            ("shadow", 7) => look.shadow = Some(ObjectShadow {
                kind: byte(0)?, color: rgb(1)?, offset: [numbers[4], numbers[5]], transparency: byte(6)?,
            }),
            ("wrap", 1) => look.wrap = byte(0).filter(|wrap| *wrap < 4),
            _ => {}
        }
    }
    Some(look)
}
