//! Changes to body objects that go through the one edit path: 개체 속성, 순서, 맞춤 and 글상자.

use crate::{BodyObjectAddress, ObjectAlignment, ObjectFill, ObjectKind, ObjectLine, ObjectLook, ObjectShadow, TextBoxPlace};

/// 앞으로, 뒤로, 맨 앞으로, 맨 뒤로.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectOrder {
    Forward,
    Backward,
    Front,
    Back,
}

/// One edit of body objects, undone as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectChange {
    /// 개체 속성 of one or more objects.
    Looks(Vec<(BodyObjectAddress, ObjectLook)>),
    Order(Vec<BodyObjectAddress>, ObjectOrder),
    /// 맞춤 and 간격 동일 of objects laid out on a page.
    Align { page: u32, objects: Vec<BodyObjectAddress>, how: ObjectAlignment },
    /// 도형에 글자 넣기 and 글상자 속성 없애기.
    AddTextBox(BodyObjectAddress),
    RemoveTextBox(BodyObjectAddress),
    /// 글상자 연결 from the last box of the chain the first is in to the empty second, and 연결 끊기
    /// after one.
    LinkTextBoxes(TextBoxPlace, TextBoxPlace),
    UnlinkTextBox(BodyObjectAddress),
}

/// 새 그리기 속성: what a newly drawn shape or text box starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewObjectLook {
    pub line: Option<ObjectLine>,
    /// Never a picture.
    pub fill: Option<ObjectFill>,
    pub shadow: Option<ObjectShadow>,
    pub wrap: Option<u8>,
}

static NEW_OBJECT_LOOK: std::sync::Mutex<Option<NewObjectLook>> = std::sync::Mutex::new(None);

/// Sets 새 그리기 속성 for every document, or takes it away.
pub fn set_new_object_look(look: Option<NewObjectLook>) {
    if let Ok(mut stored) = NEW_OBJECT_LOOK.lock() {
        *stored = look;
    }
}

pub fn has_new_object_look() -> bool {
    NEW_OBJECT_LOOK.lock().is_ok_and(|stored| stored.is_some())
}

/// Gives `look`, a new object's, the line, fill, shadow and placement new objects start with.
pub fn apply_new_object_look(look: &mut ObjectLook) {
    let Some(new) = NEW_OBJECT_LOOK.lock().ok().and_then(|stored| stored.clone()) else { return };
    if let (Some(line), Some(wanted)) = (look.line.as_mut(), new.line) {
        *line = ObjectLine { arrows: if look.kind == ObjectKind::Line { wanted.arrows } else { line.arrows }, ..wanted };
    }
    if let (Some(fill), Some(wanted)) = (look.fill.as_mut(), new.fill.filter(|fill| fill.kind != 3)) {
        *fill = wanted;
    }
    if let (Some(shadow), Some(wanted)) = (look.shadow.as_mut(), new.shadow) {
        *shadow = wanted;
    }
    if let Some(wrap) = new.wrap {
        look.wrap = wrap;
    }
}
