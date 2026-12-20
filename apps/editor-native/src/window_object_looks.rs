//! Runs the commands on chosen objects (`object_commands`): 개체 속성 and Hangul's direct 선, 채우기,
//! 그림자, 글상자, 회전, 배치, 맞춤, 모양 복사 and 그림 commands, with the lists some of them open.
use super::*;
use crate::document_menu::MenuCommand as M;
use crate::object_property_dialog::{self as dialog, Page};
use crate::preview::object_looks as looks;
use jueony_editor_native::{
    ObjectAlignment, ObjectFill, ObjectGradient, ObjectKind, ObjectLook, ObjectOrder, ObjectPicture, PictureGlowLook, PictureReflectionLook,
    PictureShadowLook,
};

const NEW_LOOK_FILE: &str = "new_object_look.txt";

/// Hundredths of a millimetre as HWP units.
const fn mm100(hundredths: i32) -> i32 {
    (hundredths * 7200 + 1270) / 2540
}

type Change = Box<dyn Fn(&mut ObjectLook)>;
/// A list a command opens: its entries, and what each does to a look.
type Choices = Vec<(String, Change)>;

fn entry(name: impl Into<String>, change: impl Fn(&mut ObjectLook) + 'static) -> (String, Change) {
    (name.into(), Box::new(change))
}

/// A change of the 그림 part, for objects that have one.
fn on_picture(change: impl Fn(&mut ObjectPicture) + 'static) -> Change {
    Box::new(move |look: &mut ObjectLook| {
        if let Some(picture) = look.picture.as_mut() {
            change(picture);
        }
    })
}

fn set_shade(look: &mut ObjectLook, darker: bool) {
    let Some(fill) = look.fill.as_mut() else { return };
    // 음영 goes toward black or white by a tenth, at least one step.
    let step = |colour: &mut [u8; 3]| {
        for part in colour.iter_mut() {
            let value = i32::from(*part);
            let next = if darker { value - (value / 10).max(1) } else { value + ((255 - value) / 10).max(1) };
            *part = next.clamp(0, 255) as u8;
        }
    };
    match fill.kind {
        2 => {
            if let Some(gradient) = fill.gradient.as_mut() {
                gradient.colors.iter_mut().for_each(step);
            }
        }
        3 => {}
        _ => {
            if fill.kind == 0 {
                fill.color = [255; 3];
            }
            fill.kind = 1;
            step(&mut fill.color);
        }
    }
}

/// The whole picture at its own size, colours and edges.
fn original_picture(look: &mut ObjectLook) {
    let Some(picture) = look.picture.as_mut() else { return };
    let original = picture.original;
    *picture = ObjectPicture {
        original, crop: [0; 4], margin: [0; 4], effect: 0, brightness: 0, contrast: 0, transparency: 0,
        shadow: None, glow: None, soft_edge: None, reflection: None,
    };
    (look.width, look.height) = (original[0].max(28), original[1].max(28));
    (look.width_basis, look.height_basis) = (4, 4);
    (look.rotation, look.flip, look.skew) = (0, [false; 2], [0; 2]);
}

/// Jueony's own picture styles: a line, a shadow and the other effects set together.
fn picture_styles() -> Choices {
    type Border = Option<([u8; 3], i32, u8)>;
    fn style(name: &str, line: Border, change: fn(&mut ObjectPicture)) -> (String, Change) {
        entry(name, move |look: &mut ObjectLook| {
            if let Some(border) = look.line.as_mut() {
                match line {
                    Some((color, width, kind)) => (border.color, border.width, border.kind) = (color, width, kind),
                    None => border.kind = 0,
                }
            }
            if let Some(picture) = look.picture.as_mut() {
                (picture.shadow, picture.glow, picture.soft_edge, picture.reflection) = (None, None, None, None);
                change(picture);
            }
        })
    }
    vec![
        style("스타일 없음", None, |_| {}),
        style("얇은 검은 테두리", Some(([0, 0, 0], mm100(20), 1)), |_| {}),
        style("굵은 검은 테두리", Some(([0, 0, 0], mm100(100), 1)), |_| {}),
        style("흰 액자와 그림자", Some(([255, 255, 255], mm100(200), 1)), |picture| {
            picture.shadow = Some(PictureShadowLook { blur: 500, distance: 250, transparency: 55, ..dialog::NEW_SHADOW });
        }),
        style("회색 이중 테두리", Some(([128, 128, 128], mm100(100), 8)), |_| {}),
        style("아래 그림자", None, |picture| {
            picture.shadow = Some(PictureShadowLook { blur: 700, distance: 500, angle: 90, ..dialog::NEW_SHADOW });
        }),
        style("둘레 그림자", None, |picture| {
            picture.shadow = Some(PictureShadowLook { blur: 800, distance: 0, transparency: 40, ..dialog::NEW_SHADOW });
        }),
        style("안쪽 그림자", None, |picture| {
            picture.shadow = Some(PictureShadowLook { inside: true, blur: 600, distance: 200, ..dialog::NEW_SHADOW });
        }),
        style("옅은 테두리", None, |picture| picture.soft_edge = Some(mm100(250))),
        style("반사", None, |picture| picture.reflection = Some(dialog::NEW_REFLECTION)),
        style("테두리와 반사", Some(([255, 255, 255], mm100(100), 1)), |picture| {
            picture.reflection = Some(PictureReflectionLook { size: 35, distance: 100, ..dialog::NEW_REFLECTION });
        }),
        style("푸른 네온", None, |picture| {
            picture.glow = Some(PictureGlowLook { color: [60, 120, 216], ..dialog::NEW_GLOW });
        }),
    ]
}

/// A tile of the 도형 스타일 gallery: fill and line set together, Jueony's own.
pub(super) struct ShapeStyle {
    colour: &'static str,
    kind: &'static str,
    pub(super) fill: Option<[u8; 3]>,
    pub(super) line: Option<[u8; 3]>,
    /// 선 굵기 in hundredths of a millimetre.
    pub(super) width: i32,
}

impl ShapeStyle {
    pub(super) fn name(&self) -> String {
        format!("{} - {}", self.kind, self.colour)
    }
}

const fn shape_style(
    kind: &'static str, colour: &'static str, fill: Option<[u8; 3]>, line: Option<[u8; 3]>, width: i32,
) -> ShapeStyle {
    ShapeStyle { colour, kind, fill, line, width }
}

const FULL: &str = "채우기";
const PALE: &str = "옅은 채우기와 선";
const EDGE: &str = "굵은 선";

pub(super) static SHAPE_STYLES: [ShapeStyle; 18] = [
    shape_style(FULL, "먹색", Some([64, 64, 64]), None, 12), shape_style(FULL, "파랑", Some([31, 78, 140]), None, 12),
    shape_style(FULL, "초록", Some([46, 110, 62]), None, 12), shape_style(FULL, "주황", Some([214, 112, 38]), None, 12),
    shape_style(FULL, "자주", Some([118, 48, 110]), None, 12), shape_style(FULL, "청록", Some([18, 110, 116]), None, 12),
    shape_style(PALE, "먹색", Some([237, 237, 237]), Some([64, 64, 64]), 12), shape_style(PALE, "파랑", Some([224, 236, 248]), Some([31, 78, 140]), 12),
    shape_style(PALE, "초록", Some([228, 242, 229]), Some([46, 110, 62]), 12), shape_style(PALE, "주황", Some([253, 236, 220]), Some([190, 90, 24]), 12),
    shape_style(PALE, "자주", Some([244, 230, 242]), Some([118, 48, 110]), 12), shape_style(PALE, "청록", Some([222, 241, 242]), Some([18, 110, 116]), 12),
    shape_style(EDGE, "먹색", None, Some([64, 64, 64]), 70), shape_style(EDGE, "파랑", None, Some([31, 78, 140]), 70),
    shape_style(EDGE, "초록", None, Some([46, 110, 62]), 70), shape_style(EDGE, "주황", None, Some([214, 112, 38]), 70),
    shape_style(EDGE, "자주", None, Some([118, 48, 110]), 70), shape_style(EDGE, "청록", None, Some([18, 110, 116]), 70),
];

/// 그림 스타일's names, in the order of its list.
pub(super) fn picture_style_names() -> Vec<String> {
    picture_styles().into_iter().map(|(name, _)| name).collect()
}

/// The list `command` opens.
fn choices(command: M) -> Option<Choices> {
    let mut list: Choices = Vec::new();
    match command {
        M::ObjectLineWidth => for width in [10, 12, 15, 20, 25, 30, 40, 50, 60, 70, 100, 150, 200, 300, 400, 500] {
            list.push(entry(format!("{}.{:02} mm", width / 100, width % 100), move |look: &mut ObjectLook| {
                if let Some(line) = look.line.as_mut() {
                    line.width = mm100(width);
                    line.kind = line.kind.max(1);
                }
            }));
        },
        M::ObjectLineKind => for (kind, name) in dialog::LINE_KINDS.iter().enumerate() {
            list.push(entry(*name, move |look: &mut ObjectLook| {
                if let Some(line) = look.line.as_mut() {
                    line.kind = kind as u8;
                }
            }));
        },
        M::ObjectArrowKind => for (side, end) in ["시작 모양", "끝 모양"].into_iter().enumerate() {
            for (arrow, name) in dialog::ARROW_KINDS.iter().enumerate() {
                list.push(entry(format!("{end}: {name}"), move |look: &mut ObjectLook| {
                    let is_line = look.kind == ObjectKind::Line;
                    if let Some(line) = look.line.as_mut().filter(|_| is_line) {
                        line.arrows[side] = arrow as u8;
                    }
                }));
            }
        },
        M::ObjectPattern => for (pattern, name) in dialog::PATTERNS.iter().enumerate() {
            list.push(entry(*name, move |look: &mut ObjectLook| {
                if let Some(fill) = look.fill.as_mut() {
                    fill.kind = 1;
                    fill.pattern = pattern as u8;
                }
            }));
        },
        M::ObjectGradation => for (name, (kind, angle, x, y, from, to)) in crate::gradient_presets::NAMED {
            list.push(entry(name, move |look: &mut ObjectLook| {
                if let Some(fill) = look.fill.as_mut() {
                    let (steps, step_center) = crate::gradient_presets::PRESET_STEP;
                    *fill = ObjectFill {
                        kind: 2,
                        gradient: Some(ObjectGradient {
                            kind, angle: angle as i16, center: [x as i16, y as i16], steps: steps as i16, step_center,
                            colors: vec![from, to], positions: Vec::new(),
                        }),
                        ..fill.clone()
                    };
                }
            }));
        },
        M::ObjectShadowKind => for (name, kind, side) in [
            ("그림자 없음", 0_u8, [0, 0]), ("왼쪽 위", 1, [-1, -1]), ("오른쪽 위", 2, [1, -1]), ("왼쪽 아래", 3, [-1, 1]), ("오른쪽 아래", 4, [1, 1]),
        ] {
            list.push(entry(name, move |look: &mut ObjectLook| {
                if let Some(shadow) = look.shadow.as_mut() {
                    if shadow.kind == 0 && shadow.color == [0; 3] {
                        shadow.color = [178; 3];
                    }
                    let reach = shadow.offset[0].abs().max(shadow.offset[1].abs());
                    let reach = if reach == 0 { mm100(200) } else { reach };
                    shadow.kind = kind;
                    if kind != 0 {
                        shadow.offset = side.map(|side: i32| side * reach);
                    }
                }
            }));
        },
        M::TextBoxMargins => for (name, margin) in [
            ("없음", [0, 0, 0, 0]), ("보통 (1 mm)", [100, 100, 100, 100]), ("좌우 1 mm, 위아래 0.5 mm", [100, 100, 50, 50]),
            ("넓게 (3 mm)", [300, 300, 300, 300]), ("아주 넓게 (5 mm)", [500, 500, 500, 500]),
        ] {
            list.push(entry(name, move |look: &mut ObjectLook| {
                if let Some(text_box) = look.text_box.as_mut() {
                    text_box.margin = margin.map(|side: i32| mm100(side) as i16);
                }
            }));
        },
        M::PictureBrightness | M::PictureContrast => for step in (-5..=5_i8).rev() {
            let value = step * 10;
            let bright = command == M::PictureBrightness;
            list.push((format!("{value:+}%"), on_picture(move |picture| {
                if bright { picture.brightness = value } else { picture.contrast = value }
            })));
        },
        M::PictureTransparency => for step in 0..=9_u8 {
            list.push((format!("{}%", step * 10), on_picture(move |picture| picture.transparency = step * 10)));
        },
        M::PictureShadow => {
            list.push(("그림자 없음".to_owned(), on_picture(|picture| picture.shadow = None)));
            for inside in [false, true] {
                for (name, angle, distance) in [
                    ("오른쪽 아래", 45, 400), ("아래", 90, 400), ("왼쪽 아래", 135, 400), ("오른쪽", 0, 400), ("둘레", 0, 0),
                    ("왼쪽", 180, 400), ("오른쪽 위", 315, 400), ("위", 270, 400), ("왼쪽 위", 225, 400),
                ] {
                    list.push((format!("{}: {name}", if inside { "안쪽" } else { "바깥쪽" }), on_picture(move |picture| {
                        picture.shadow = Some(PictureShadowLook { inside, angle, distance, ..picture.shadow.unwrap_or(dialog::NEW_SHADOW) });
                    })));
                }
            }
        }
        M::PictureReflection => {
            list.push(("반사 없음".to_owned(), on_picture(|picture| picture.reflection = None)));
            for (gap, distance) in [("근접", 0), ("4 pt", 400), ("8 pt", 800)] {
                for (part, size) in [("1/3 크기", 33), ("1/2 크기", 50), ("전체 크기", 100)] {
                    list.push((format!("{part}, {gap}"), on_picture(move |picture| {
                        picture.reflection = Some(PictureReflectionLook { size, distance, ..picture.reflection.unwrap_or(dialog::NEW_REFLECTION) });
                    })));
                }
            }
        }
        M::PictureGlow => {
            list.push(("네온 없음".to_owned(), on_picture(|picture| picture.glow = None)));
            for (name, color) in [
                ("노랑", [255, 192, 0]), ("빨강", [224, 60, 60]), ("초록", [80, 170, 80]), ("파랑", [60, 120, 216]), ("보라", [140, 90, 190]), ("회색", [128, 128, 128]),
            ] {
                for size in [500, 1000, 1500] {
                    list.push((format!("{name}, {} pt", size / 100), on_picture(move |picture| {
                        picture.glow = Some(PictureGlowLook { color, size, ..dialog::NEW_GLOW });
                    })));
                }
            }
        }
        M::PictureSoftEdge => {
            list.push(("옅은 테두리 없음".to_owned(), on_picture(|picture| picture.soft_edge = None)));
            for points in [1, 3, 5, 10, 25, 50] {
                list.push((format!("{points} pt"), on_picture(move |picture| picture.soft_edge = Some(points * 100))));
            }
        }
        M::PictureMargins => for size in [0, 100, 200, 300, 500] {
            let name = if size == 0 { "없음".to_owned() } else { format!("{} mm", size / 100) };
            list.push((name, on_picture(move |picture| picture.margin = [mm100(size) as i16; 4])));
        },
        M::PictureStyle => list = picture_styles(),
        _ => return None,
    }
    Some(list)
}

/// 그림자 이동 by half a millimetre; the kind says which way the shadow falls.
fn nudge_shadow(x: i32, y: i32) -> Change {
    Box::new(move |look: &mut ObjectLook| {
        let Some(shadow) = look.shadow.as_mut() else { return };
        if shadow.kind == 0 && shadow.color == [0; 3] {
            shadow.color = [178; 3];
        }
        shadow.offset = [shadow.offset[0] + x * mm100(50), shadow.offset[1] + y * mm100(50)];
        shadow.kind = match (shadow.offset[0] < 0, shadow.offset[1] < 0) {
            (true, true) => 1,
            (false, true) => 2,
            (true, false) => 3,
            (false, false) => 4,
        };
    })
}

fn turn_by(angle: i16) -> Change {
    Box::new(move |look: &mut ObjectLook| look.rotation = (look.rotation + angle).rem_euclid(360))
}

fn skew_by(x: i16, y: i16) -> Change {
    Box::new(move |look: &mut ObjectLook| look.skew = [(look.skew[0] + x).clamp(-80, 80), (look.skew[1] + y).clamp(-80, 80)])
}

fn place(wrap: u8) -> Change {
    Box::new(move |look: &mut ObjectLook| (look.treat_as_char, look.wrap) = (false, wrap))
}

fn align_text(align: u8) -> Change {
    Box::new(move |look: &mut ObjectLook| {
        if let Some(text_box) = look.text_box.as_mut() {
            text_box.align = align;
        }
    })
}

/// A command that changes looks directly; on/off ones follow `look`, the last chosen object's.
fn direct(command: M, look: &ObjectLook) -> Option<Change> {
    let effect = |effect: u8| {
        let on = look.picture.as_ref().is_some_and(|picture| picture.effect == effect);
        on_picture(move |picture| picture.effect = if on { 0 } else { effect })
    };
    Some(match command {
        M::ObjectNoFill => Box::new(|look: &mut ObjectLook| {
            if let Some(fill) = look.fill.as_mut() {
                fill.kind = 0;
            }
        }),
        M::ObjectShadeDarker => Box::new(|look: &mut ObjectLook| set_shade(look, true)),
        M::ObjectShadeLighter => Box::new(|look: &mut ObjectLook| set_shade(look, false)),
        M::ObjectShadowLeft => nudge_shadow(-1, 0),
        M::ObjectShadowRight => nudge_shadow(1, 0),
        M::ObjectShadowUp => nudge_shadow(0, -1),
        M::ObjectShadowDown => nudge_shadow(0, 1),
        M::TextBoxAlignTop => align_text(0),
        M::TextBoxAlignMiddle => align_text(1),
        M::TextBoxAlignBottom => align_text(2),
        M::ObjectSizeProtect => {
            let on = !look.size_protect;
            Box::new(move |look: &mut ObjectLook| look.size_protect = on)
        }
        M::ObjectRotateLeft => turn_by(-90),
        M::ObjectRotateRight => turn_by(90),
        M::ObjectFlipHorizontal => Box::new(|look: &mut ObjectLook| look.flip[0] = !look.flip[0]),
        M::ObjectFlipVertical => Box::new(|look: &mut ObjectLook| look.flip[1] = !look.flip[1]),
        // A positive 가로 moves the foot to the right, so the top leans left.
        M::ObjectSkewLeft => skew_by(5, 0),
        M::ObjectSkewRight => skew_by(-5, 0),
        M::ObjectSkewUp => skew_by(0, -5),
        M::ObjectSkewDown => skew_by(0, 5),
        M::ObjectTurnReset => Box::new(|look: &mut ObjectLook| (look.rotation, look.flip, look.skew) = (0, [false; 2], [0; 2])),
        M::ObjectTreatAsChar => {
            let on = !look.treat_as_char;
            Box::new(move |look: &mut ObjectLook| look.treat_as_char = on)
        }
        M::ObjectWrapSquare => place(0),
        M::ObjectWrapTopBottom => place(1),
        M::ObjectWrapFront => place(2),
        M::ObjectWrapBehind => place(3),
        M::PictureOriginal => Box::new(original_picture),
        M::PictureGrayscale => effect(1),
        M::PictureBlackWhite => effect(2),
        M::PictureWatermark => {
            let on = look.picture.as_ref().is_some_and(|picture| picture.brightness == 0 || picture.contrast == 0);
            on_picture(move |picture| (picture.brightness, picture.contrast) = if on { (70, -50) } else { (0, 0) })
        }
        _ => return None,
    })
}

fn set_line_colour(look: &mut ObjectLook, colour: [u8; 3]) {
    if let Some(line) = look.line.as_mut() {
        line.color = colour;
        line.kind = line.kind.max(1);
    }
}

fn set_fill_colour(look: &mut ObjectLook, colour: [u8; 3]) {
    if let Some(fill) = look.fill.as_mut() {
        (fill.kind, fill.color) = (1, colour);
    }
}

fn set_shadow_colour(look: &mut ObjectLook, colour: [u8; 3]) {
    if let Some(shadow) = look.shadow.as_mut() {
        shadow.color = colour;
        if shadow.kind == 0 {
            (shadow.kind, shadow.offset) = (4, [mm100(200); 2]);
        }
    }
}

impl WindowState {
    /// Runs a command on the chosen objects.
    pub(super) fn run_object_command(&self, hwnd: HWND, command: M) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if command == M::ResetNewObjectLook {
            jueony_editor_native::set_new_object_look(None);
            if let Some(path) = crate::phrases::named_file(NEW_LOOK_FILE) {
                let _ = std::fs::remove_file(path);
            }
            return self.set_notice(hwnd, "새로 그리는 개체의 속성을 처음대로 되돌렸습니다.");
        }
        // A text box being written in takes its own commands, as in Hangul.
        if let Some(place) = self.edited_text_box() {
            if !self.close_hidden_comment_screen(hwnd) {
                return;
            }
            self.run_object_command(hwnd, command);
            if !matches!(command, M::RemoveTextBox | M::PreviousTextBox | M::NextTextBox | M::LinkTextBoxes) {
                self.open_text_box_screen(hwnd, place, None);
            }
            return;
        }
        let last = self.preview.borrow().chosen_looks().pop();
        let Some((_, look)) = last else {
            return self.set_notice(hwnd, "도형이나 그림 같은 개체를 먼저 고르세요.");
        };
        if command == M::CopyObjectLook {
            return self.copy_object_look_dialog(hwnd);
        }
        if command == M::PreviousTextBox || command == M::NextTextBox {
            let next = command == M::NextTextBox;
            let moved = self.preview.borrow_mut().go_to_linked_text_box(next);
            if moved {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                return self.refresh_file_view(hwnd);
            }
            return self.set_notice(hwnd, if next { "다음으로 연결된 글상자가 없습니다." } else { "앞에 연결된 글상자가 없습니다." });
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "현재 문서의 개체를 바꿀 수 없습니다.");
        }
        let page = match command {
            M::ObjectProperties => Some(None),
            M::ObjectLineProperties => Some(Some(Page::Line)),
            M::ObjectFillProperties => Some(Some(Page::Fill)),
            M::ObjectShadowProperties => Some(Some(Page::Shadow)),
            M::ObjectTextBoxProperties => Some(Some(Page::TextBox)),
            M::PictureEffectProperties => Some(Some(Page::Effects)),
            M::PictureCrop => Some(Some(Page::Picture)),
            _ => None,
        };
        if let Some(page) = page {
            return self.object_properties(hwnd, look, page);
        }
        if let Some(choices) = choices(command) {
            let names: Vec<String> = choices.iter().map(|(name, _)| name.clone()).collect();
            let Some(chosen) = self.object_choice(hwnd, &names) else { return };
            let change = &choices[chosen].1;
            return self.change_chosen_objects(hwnd, |preview| preview.change_chosen_looks(|look| change(look)));
        }
        if let Some(change) = direct(command, &look) {
            return self.change_chosen_objects(hwnd, |preview| preview.change_chosen_looks(|look| change(look)));
        }
        match command {
            M::ObjectLineColour => self.colour_chosen_objects(hwnd, set_line_colour),
            M::ObjectFillColour => self.colour_chosen_objects(hwnd, set_fill_colour),
            M::ObjectShadowColour => self.colour_chosen_objects(hwnd, set_shadow_colour),
            M::ObjectDescription => {
                self.file_prompt.set(true);
                let edited = crate::story_dialog::edit_lines(hwnd, "개체 설명문", "설명", &look.description);
                self.file_prompt.set(false);
                let _ = unsafe { SetFocus(Some(hwnd)) };
                if let Some(text) = edited.ok().flatten() {
                    self.change_chosen_objects(hwnd, |preview| preview.change_chosen_looks(|look| look.description.clone_from(&text)));
                }
            }
            M::ObjectRotateAngle => {
                let Some(text) = self.object_text_prompt(hwnd, "회전각 바꾸기", "회전각 (도, 시계 방향)", &look.rotation.to_string()) else { return };
                match text.trim().trim_end_matches('°').trim().parse::<i32>().ok().filter(|angle| (-360..=360).contains(angle)) {
                    Some(angle) => self.change_chosen_objects(hwnd, |preview| {
                        preview.change_chosen_looks(|look| look.rotation = angle.rem_euclid(360) as i16)
                    }),
                    None => self.set_notice(hwnd, "회전각은 -360에서 360 사이의 정수로 입력하세요."),
                }
            }
            M::ObjectForward => self.change_chosen_objects(hwnd, |preview| preview.order_chosen_objects(ObjectOrder::Forward)),
            M::ObjectBackward => self.change_chosen_objects(hwnd, |preview| preview.order_chosen_objects(ObjectOrder::Backward)),
            M::ObjectToFront => self.change_chosen_objects(hwnd, |preview| preview.order_chosen_objects(ObjectOrder::Front)),
            M::ObjectToBack => self.change_chosen_objects(hwnd, |preview| preview.order_chosen_objects(ObjectOrder::Back)),
            M::ObjectSameWidth => self.change_several_objects(hwnd, 2, |preview| preview.equalize_chosen_objects(true, false)),
            M::ObjectSameHeight => self.change_several_objects(hwnd, 2, |preview| preview.equalize_chosen_objects(false, true)),
            M::ObjectSameSize => self.change_several_objects(hwnd, 2, |preview| preview.equalize_chosen_objects(true, true)),
            M::ObjectAlignTop => self.change_several_objects(hwnd, 2, |preview| preview.align_chosen_objects(ObjectAlignment::Top)),
            M::ObjectAlignMiddle => self.change_several_objects(hwnd, 2, |preview| preview.align_chosen_objects(ObjectAlignment::Middle)),
            M::ObjectAlignBottom => self.change_several_objects(hwnd, 2, |preview| preview.align_chosen_objects(ObjectAlignment::Bottom)),
            M::ObjectAlignLeft => self.change_several_objects(hwnd, 2, |preview| preview.align_chosen_objects(ObjectAlignment::Left)),
            M::ObjectAlignCenter => self.change_several_objects(hwnd, 2, |preview| preview.align_chosen_objects(ObjectAlignment::Center)),
            M::ObjectAlignRight => self.change_several_objects(hwnd, 2, |preview| preview.align_chosen_objects(ObjectAlignment::Right)),
            M::ObjectSpreadAcross => self.change_several_objects(hwnd, 3, |preview| preview.align_chosen_objects(ObjectAlignment::SpreadAcross)),
            M::ObjectSpreadDown => self.change_several_objects(hwnd, 3, |preview| preview.align_chosen_objects(ObjectAlignment::SpreadDown)),
            M::PasteObjectLook => {
                let copied = self.preview.borrow().has_copied_object_look();
                if !copied {
                    return self.set_notice(hwnd, "먼저 개체 모양을 복사하세요.");
                }
                self.change_chosen_objects(hwnd, Preview::paste_object_look);
            }
            M::SetNewObjectLook => {
                let new = self.preview.borrow().new_look_from_chosen();
                let Some(new) = new else {
                    return self.set_notice(hwnd, "이 개체에는 새 개체가 따를 선이나 채우기가 없습니다.");
                };
                if let Some(path) = crate::phrases::named_file(NEW_LOOK_FILE) {
                    let _ = std::fs::write(path, looks::new_look_text(&new));
                }
                jueony_editor_native::set_new_object_look(Some(new));
                self.set_notice(hwnd, "앞으로 그리는 개체는 이 선, 채우기, 그림자와 배치로 시작합니다.");
            }
            M::ShapeAddText => {
                if look.text_box.is_none() {
                    self.change_chosen_objects(hwnd, |preview| preview.set_chosen_text_box(true));
                }
                self.open_chosen_text_box(hwnd);
            }
            M::RemoveTextBox => {
                if look.text_box.is_none() {
                    return self.set_notice(hwnd, "글상자를 먼저 고르세요.");
                }
                let answer = unsafe {
                    MessageBoxW(Some(hwnd), w!("글상자 속성을 없애면 안에 든 글도 지워집니다. 계속할까요?"), w!("글상자 속성 없애기"), MB_YESNO | MB_ICONINFORMATION)
                };
                if answer == IDYES {
                    self.change_chosen_objects(hwnd, |preview| preview.set_chosen_text_box(false));
                }
            }
            M::LinkTextBoxes => {
                let result = self.preview.borrow_mut().link_chosen_text_boxes();
                match result {
                    Ok(None) => self.set_notice(hwnd, "글을 이을 빈 글상자를 누르세요. 다른 쪽으로 넘긴 뒤 눌러도 되고 Esc로 그만둡니다."),
                    Ok(Some(_)) => {
                        self.sync_active_tsf(&mut self.preview.borrow_mut());
                        self.refresh_file_view(hwnd);
                        self.set_notice(hwnd, "글상자를 연결했습니다.");
                    }
                    Err(_) => self.set_notice(hwnd, "글상자에서 빈 글상자로만 연결할 수 있습니다."),
                }
            }
            M::UnlinkTextBoxes => self.change_chosen_objects(hwnd, Preview::unlink_chosen_text_box),
            _ => {}
        }
    }

    /// 개체 속성 for the chosen objects, on `page`; what was changed goes to all of them.
    fn object_properties(&self, hwnd: HWND, look: ObjectLook, page: Option<Page>) {
        let framed = look.kind == ObjectKind::Ole && self.preview.borrow().selected_ole_frame().is_some();
        if framed {
            return self.edit_selected_ole_size(hwnd);
        }
        let tab = self.active_document_tab();
        let version = self.preview.borrow().document_version();
        self.file_prompt.set(true);
        let edited = dialog::edit(hwnd, look.clone(), page);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(edited) = edited else { return };
        if tab != self.active_document_tab() || self.preview.borrow().document_version() != version {
            return self.set_notice(hwnd, "선택한 개체가 바뀌어 개체 속성을 적용하지 않았습니다.");
        }
        self.change_chosen_objects(hwnd, |preview| preview.apply_object_properties(&look, &edited.look));
        if edited.caption {
            let result = self.preview.borrow_mut().insert_caption();
            match result {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                Err(_) => self.set_notice(hwnd, "이 개체에는 캡션을 넣을 수 없습니다. 이미 있는 캡션은 편집 메뉴에서 고치세요."),
            }
        }
    }

    /// Puts a tile of a ribbon gallery on the chosen objects.
    fn apply_object_tile(&self, hwnd: HWND, change: Change) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "현재 문서의 개체를 바꿀 수 없습니다.");
        }
        self.change_chosen_objects(hwnd, |preview| preview.change_chosen_looks(|look| change(look)));
    }

    /// Tile `index` of 도형 스타일.
    pub(super) fn apply_shape_style(&self, hwnd: HWND, index: usize) {
        let Some(style) = SHAPE_STYLES.get(index) else { return };
        let (new_fill, new_line, width) = (style.fill, style.line, mm100(style.width));
        self.apply_object_tile(hwnd, Box::new(move |look: &mut ObjectLook| {
            if let Some(fill) = look.fill.as_mut() {
                match new_fill {
                    Some(colour) => (fill.kind, fill.color, fill.pattern) = (1, colour, 0),
                    None => fill.kind = 0,
                }
            }
            // A line or connector has nothing to fill: it keeps its line and takes the colour.
            let filled = look.fill.is_some();
            if let Some(line) = look.line.as_mut() {
                match new_line.or(if filled { None } else { new_fill }) {
                    Some(colour) => (line.kind, line.color, line.width) = (line.kind.max(1), colour, width),
                    None => line.kind = 0,
                }
            }
        }));
    }

    /// Tile `index` of 그림 스타일.
    pub(super) fn apply_picture_style(&self, hwnd: HWND, index: usize) {
        if let Some((_, change)) = picture_styles().into_iter().nth(index) {
            self.apply_object_tile(hwnd, change);
        }
    }

    /// 개체 속성 (P, 고치기) with its first tab.
    pub(super) fn open_chosen_object_properties(&self, hwnd: HWND) {
        let last = self.preview.borrow().chosen_looks().pop();
        if let Some((_, look)) = last {
            self.object_properties(hwnd, look, None);
        }
    }

    fn colour_chosen_objects(&self, hwnd: HWND, apply: fn(&mut ObjectLook, [u8; 3])) {
        let at = super::window_chrome::list_point();
        self.file_prompt.set(true);
        let chosen = crate::color_palette::pick_colour(hwnd, at);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(colour) = chosen {
            self.change_chosen_objects(hwnd, |preview| preview.change_chosen_looks(|look| apply(look, colour)));
        }
    }

    /// The commands that need several chosen objects.
    fn change_several_objects(&self, hwnd: HWND, count: usize, change: impl FnOnce(&mut Preview) -> std::result::Result<bool, DocumentError>) {
        let chosen = self.preview.borrow().look_owners().len();
        if chosen < count {
            let number = if count == 2 { "둘" } else { "셋" };
            return self.set_notice(hwnd, format!("개체를 {number} 이상 고르세요. Shift를 누른 채 누르면 더 고릅니다."));
        }
        self.change_chosen_objects(hwnd, change);
    }

    /// A press on the page while 글상자 연결 waits links the box under it, whatever page was turned to
    /// meanwhile; a press beside every box gives up and stays an ordinary click.
    pub(super) fn link_text_box_click(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        if self.file_prompt.get() || !self.preview.try_borrow().is_ok_and(|preview| preview.waits_for_linked_box()) {
            return false;
        }
        let Some((x, y)) = self.page_point(hwnd, lparam) else { return false };
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return true;
        }
        let taken = {
            let Ok(mut preview) = self.preview.try_borrow_mut() else { return true };
            let taken = preview.finish_text_box_link(x, y);
            if taken {
                self.sync_active_tsf(&mut preview);
            }
            taken
        };
        if taken {
            self.refresh_file_view(hwnd);
            invalidate(hwnd);
        }
        taken
    }

    /// Esc while 글상자 연결 waits for its second box.
    pub(super) fn cancel_text_box_link(&self, hwnd: HWND) -> bool {
        let stopped = self.preview.try_borrow().is_ok_and(|preview| preview.stop_text_box_link());
        if stopped {
            self.set_notice(hwnd, "글상자 연결을 그만두었습니다.");
        }
        stopped
    }

    fn change_chosen_objects(&self, hwnd: HWND, change: impl FnOnce(&mut Preview) -> std::result::Result<bool, DocumentError>) {
        let result = change(&mut self.preview.borrow_mut());
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "선택한 개체가 바뀌어 적용하지 않았습니다."),
            Err(DocumentError::ProtectedDocument) => self.set_notice(hwnd, "보호된 개체입니다. 개체 속성에서 개체 보호하기를 먼저 끄세요."),
            Err(_) => self.set_notice(hwnd, "선택한 개체에 적용할 수 없습니다."),
        }
    }

    /// A list at the pointer; the chosen entry.
    fn object_choice(&self, hwnd: HWND, names: &[String]) -> Option<usize> {
        let mut at = super::window_chrome::list_point();
        let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut at) };
        self.file_prompt.set(true);
        let chosen = self.chrome_choice(hwnd, at, names, None);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        chosen.filter(|index| *index < names.len())
    }

    fn object_text_prompt(&self, hwnd: HWND, title: &str, label: &str, text: &str) -> Option<String> {
        self.file_prompt.set(true);
        let edited = crate::story_dialog::edit_single_line(hwnd, title, label, text);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        edited.ok().flatten()
    }

    /// 개체 모양 복사: which parts to take along.
    fn copy_object_look_dialog(&self, hwnd: HWND) {
        self.file_prompt.set(true);
        let parts = crate::object_copy_dialog::choose_parts(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(parts) = parts else { return };
        let copied = self.preview.borrow_mut().copy_object_look(parts);
        self.set_notice(hwnd, if copied {
            "개체 모양을 복사했습니다. 다른 개체를 골라 개체 모양 붙이기를 하세요."
        } else {
            "모양을 복사할 개체를 먼저 고르세요."
        });
    }

    /// 두 번 누르기 on a drawing object, picture or group opens its 개체 속성, as in Hangul; a text
    /// box and an equation keep what a click on them does.
    pub(super) fn double_click_object_properties(&self, hwnd: HWND) -> bool {
        let opens = self.preview.try_borrow().is_ok_and(|preview| {
            matches!(preview.chosen_looks().as_slice(), [(_, look)]
                if look.text_box.is_none() && !matches!(look.kind, ObjectKind::Equation | ObjectKind::Ole))
        });
        if opens {
            self.cancel_text_drag(hwnd);
            self.run_object_command(hwnd, M::ObjectProperties);
        }
        opens
    }
}

/// Sets 새 그리기 속성 kept from an earlier run.
pub(super) fn load_new_object_look() {
    let kept = crate::phrases::named_file(NEW_LOOK_FILE).and_then(|path| std::fs::read_to_string(path).ok());
    if let Some(look) = kept.and_then(|text| looks::parse_new_look(&text)) {
        jueony_editor_native::set_new_object_look(Some(look));
    }
}
