//! 개체 속성: one reading and one setting of everything Hangul 2024's 개체 속성 dialog shows for a
//! body drawing object, text box, picture, group, equation or OLE object.
//!
//! [`ObjectLook`] holds plain numbers: lengths in HWPUNIT (1/7200 inch), colours as [red, green,
//! blue], transparencies in percent. A part that does not apply to the object is `None`, and
//! setting a look leaves such parts alone. Setting writes the engine's model and lays the body out
//! again as one edit, for HWP and HWPX alike. [`EngineDocument::set_object_looks`] takes several
//! objects at once. Reading back after a turn gives a moved offset (the middle stays where it was),
//! and after a crop or a 그림 여백 change a size that follows it.

use ::rhwp::model::control::{Control, Equation};
use ::rhwp::model::image::{EffectPoint, ImageEffect, Picture, PictureGlow, PictureReflection, PictureShadow};
use ::rhwp::model::shape::{
    CommonObjAttr, DrawingObjAttr, HorzAlign, HorzRelTo, ObjectNumberingType, ShapeComponentAttr, ShapeObject, SizeCriterion,
    TextFlow, TextWrap, VertAlign, VertRelTo,
};
use ::rhwp::model::style::{Fill, FillType, GradientFill, ImageFill, ImageFillMode, ShapeBorderLine, SolidFill};
use ::rhwp::model::table::VerticalAlign;
use ::rhwp::model::Padding;
use ::rhwp::serializer::picture_effects::{color_rgb, number, rgb_color};

use super::object_turns::{self, Turn};
use super::inner_address::{object_control, object_control_mut, relayout_inner};
use super::{DocumentCore, EngineDocument};
use crate::{AppliedEdit, BodyObjectAddress, EditDocumentError};

/// What kind of object a look was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Line,
    Rectangle,
    Ellipse,
    Arc,
    Polygon,
    Curve,
    Group,
    Picture,
    Chart,
    Ole,
    Equation,
}

/// 선.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectLine {
    pub color: [u8; 3],
    pub width: i32,
    /// 0 선 없음, 1 실선, 2 점선, 3 파선, 4 일점 쇄선, 5 이점 쇄선, 6 긴 파선, 7 원형 점선, 8 이중선,
    /// 9 가는선-굵은선, 10 굵은선-가는선, 11 삼중선.
    pub kind: u8,
    /// 끝 모양: 0 둥글게, 1 평평하게, 2 사각형.
    pub cap: u8,
    /// 화살표 시작 모양 and 끝 모양: 0 없음, 1 화살 모양, 2 선 모양, 3 오목한 화살 모양, 4 속이 찬
    /// 다이아몬드, 5 속이 찬 원, 6 속이 찬 사각형, 7 빈 다이아몬드, 8 빈 원, 9 빈 사각형.
    pub arrows: [u8; 2],
    /// 화살표 시작 크기 and 끝 크기: 0 작은-작은 … 8 큰-큰 (너비 × 3 + 길이).
    pub arrow_sizes: [u8; 2],
    /// Where the outline runs on the edge: 0 가운데, 1 바깥쪽, 2 안쪽.
    pub outline: u8,
}

/// 그러데이션.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectGradient {
    /// 1 줄무늬, 2 원형, 3 원뿔형, 4 사각형.
    pub kind: u8,
    pub angle: i16,
    pub center: [i16; 2],
    /// 번짐 정도 (0 to 255) and 번짐 중심 (0 to 100).
    pub steps: i16,
    pub step_center: u8,
    pub colors: Vec<[u8; 3]>,
    /// Where each colour stands (0 to 100); empty for even steps.
    pub positions: Vec<i32>,
}

/// 채우기.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectFill {
    /// 0 채우기 없음, 1 색, 2 그러데이션, 3 그림.
    pub kind: u8,
    pub color: [u8; 3],
    /// 무늬 모양: 0 없음, 1 가로줄, 2 세로줄, 3 역대각선, 4 대각선, 5 십자, 6 격자.
    pub pattern: u8,
    pub pattern_color: [u8; 3],
    pub gradient: Option<ObjectGradient>,
    /// 그림 채우기 유형, in the 채우기 유형 list's order: 0 바둑판식으로 모두 … 5 크기에 맞추어 ….
    pub picture_mode: u8,
    /// A picture (PNG or JPEG) to fill with; `None` keeps the stored one.
    pub new_picture: Option<Vec<u8>>,
    /// 투명도 (0 to 100).
    pub transparency: u8,
}

/// 그림자 of a drawing object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectShadow {
    /// 0 없음, 1 왼쪽 위, 2 오른쪽 위, 3 왼쪽 아래, 4 오른쪽 아래, 5 가운데 (no direction).
    pub kind: u8,
    pub color: [u8; 3],
    pub offset: [i32; 2],
    pub transparency: u8,
}

/// 글상자.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectTextBox {
    /// 안쪽 여백: 왼쪽, 오른쪽, 위쪽, 아래쪽.
    pub margin: [i16; 4],
    /// 세로 정렬: 0 위, 1 가운데, 2 아래.
    pub align: u8,
    /// 글자 방향: 0 가로, 1 세로, 2 세로 (영문 세움).
    pub direction: u8,
    /// 한 줄로 입력.
    pub single_line: bool,
}

/// 그림자 of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureShadowLook {
    pub inside: bool,
    pub color: [u8; 3],
    pub transparency: u8,
    /// 흐리게 and 거리 (HWPUNIT), 각도 (degrees).
    pub blur: i32,
    pub distance: i32,
    pub angle: i32,
    /// 크기 (percent) and 기울기 (degrees): 가로, 세로.
    pub scale: [i32; 2],
    pub skew: [i32; 2],
}

/// 네온.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureGlowLook {
    pub color: [u8; 3],
    pub transparency: u8,
    pub size: i32,
}

/// 반사.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureReflectionLook {
    /// The transparency the reflection starts with; it fades out at `size` percent of the height.
    pub transparency: u8,
    pub size: u8,
    pub distance: i32,
    pub blur: i32,
}

/// 그림.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectPicture {
    /// Read only: the whole picture's own size, which the crop is measured in.
    pub original: [u32; 2],
    /// 자르기: what is cut off 왼쪽, 오른쪽, 위쪽, 아래쪽, in the picture's own size.
    pub crop: [i32; 4],
    /// 그림 여백: 왼쪽, 오른쪽, 위쪽, 아래쪽.
    pub margin: [i16; 4],
    /// 0 원래 그림에서, 1 회색조, 2 흑백, 3 무늬.
    pub effect: u8,
    pub brightness: i8,
    pub contrast: i8,
    pub transparency: u8,
    pub shadow: Option<PictureShadowLook>,
    pub glow: Option<PictureGlowLook>,
    /// 옅은 테두리 크기.
    pub soft_edge: Option<i32>,
    pub reflection: Option<PictureReflectionLook>,
}

/// 수식.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectEquation {
    pub font: String,
    /// 글자 크기 in hundredths of a point.
    pub size: u32,
    pub color: [u8; 3],
    pub baseline: i16,
    /// 줄 단위 (the equation takes the line's height) rather than 글자 단위.
    pub line_mode: bool,
}

/// Everything 개체 속성 shows for one object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectLook {
    /// Read only.
    pub kind: ObjectKind,
    /// The object's own size, before any turn. Hundredths of a percent for a relative basis.
    pub width: u32,
    pub height: u32,
    /// 너비 기준: 0 종이, 1 쪽, 2 단, 3 문단, 4 고정 값; 높이 기준: 0 종이, 1 쪽, 4 고정 값.
    pub width_basis: u8,
    pub height_basis: u8,
    pub size_protect: bool,
    pub treat_as_char: bool,
    /// 본문과의 배치: 0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로.
    pub wrap: u8,
    /// 본문 위치: 0 양쪽, 1 왼쪽, 2 오른쪽, 3 큰 쪽.
    pub wrap_side: u8,
    /// 가로 기준: 0 종이, 1 쪽, 2 단, 3 문단; 정렬: 0 왼쪽, 1 가운데, 2 오른쪽, 3 안쪽, 4 바깥쪽.
    pub horz_rel: u8,
    pub horz_align: u8,
    pub horz_offset: i32,
    /// 세로 기준: 0 종이, 1 쪽, 2 문단; 정렬: 0 위, 1 가운데, 2 아래, 3 안쪽, 4 바깥쪽.
    pub vert_rel: u8,
    pub vert_align: u8,
    pub vert_offset: i32,
    /// 쪽 영역 안으로 제한, 서로 겹침 허용 and 개체와 조판 부호를 항상 같은 쪽에 놓기.
    pub limit_to_page: bool,
    pub allow_overlap: bool,
    pub keep_with_anchor: bool,
    /// 개체 보호하기.
    pub locked: bool,
    /// 번호 종류: 0 없음, 1 그림, 2 표, 3 수식.
    pub numbering: u8,
    pub description: String,
    /// Read only; `reorder_objects` changes it.
    pub z_order: i32,
    /// 회전각 in degrees clockwise, 좌우 대칭, 상하 대칭 and 기울이기 (가로, 세로; degrees). A straight
    /// line keeps these in its end points, so it reads 0 again after it was turned.
    pub rotation: i16,
    pub flip: [bool; 2],
    pub skew: [i16; 2],
    /// 바깥 여백: 왼쪽, 오른쪽, 위쪽, 아래쪽.
    pub margin: [i16; 4],
    pub line: Option<ObjectLine>,
    pub fill: Option<ObjectFill>,
    pub shadow: Option<ObjectShadow>,
    pub text_box: Option<ObjectTextBox>,
    /// 사각형 모서리 곡률 (0 to 100 percent).
    pub corner: Option<u8>,
    /// 호: 0 호, 1 부채꼴, 2 활.
    pub arc: Option<u8>,
    pub picture: Option<ObjectPicture>,
    pub equation: Option<ObjectEquation>,
}

fn rgb(color: u32) -> [u8; 3] {
    let [r, g, b, _] = color.to_le_bytes();
    [r, g, b]
}

fn color_ref([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

fn percent(alpha: u8) -> u8 {
    (f64::from(alpha) * 100.0 / 255.0).round() as u8
}

fn alpha_byte(percent: u8) -> u8 {
    (f64::from(percent.min(100)) * 255.0 / 100.0).round() as u8
}

const BASES: [SizeCriterion; 5] =
    [SizeCriterion::Paper, SizeCriterion::Page, SizeCriterion::Column, SizeCriterion::Para, SizeCriterion::Absolute];
const WRAPS: [TextWrap; 4] = [TextWrap::Square, TextWrap::TopAndBottom, TextWrap::InFrontOfText, TextWrap::BehindText];
const FLOWS: [TextFlow; 4] = [TextFlow::BothSides, TextFlow::LeftOnly, TextFlow::RightOnly, TextFlow::LargestOnly];
const HORZ_RELS: [HorzRelTo; 4] = [HorzRelTo::Paper, HorzRelTo::Page, HorzRelTo::Column, HorzRelTo::Para];
const HORZ_ALIGNS: [HorzAlign; 5] = [HorzAlign::Left, HorzAlign::Center, HorzAlign::Right, HorzAlign::Inside, HorzAlign::Outside];
const VERT_RELS: [VertRelTo; 3] = [VertRelTo::Paper, VertRelTo::Page, VertRelTo::Para];
const VERT_ALIGNS: [VertAlign; 5] = [VertAlign::Top, VertAlign::Center, VertAlign::Bottom, VertAlign::Inside, VertAlign::Outside];
const NUMBERINGS: [ObjectNumberingType; 4] =
    [ObjectNumberingType::None, ObjectNumberingType::Picture, ObjectNumberingType::Table, ObjectNumberingType::Equation];
const EFFECTS: [ImageEffect; 4] = [ImageEffect::RealPic, ImageEffect::GrayScale, ImageEffect::BlackWhite, ImageEffect::Pattern8x8];

fn code<T: PartialEq>(list: &[T], value: &T) -> u8 {
    list.iter().position(|known| known == value).unwrap_or(0) as u8
}

fn pick<T: Copy>(list: &[T], code: u8) -> Result<T, EditDocumentError> {
    list.get(usize::from(code)).copied().ok_or(EditDocumentError::InvalidRange)
}

fn line_look(line: &ShapeBorderLine) -> ObjectLine {
    let arrow = |shape: u32, filled: bool| match shape & 0x3F {
        shape @ 1..=3 => shape as u8,
        shape @ 4..=6 => shape as u8 + if filled { 0 } else { 3 },
        _ => 0,
    };
    ObjectLine {
        color: rgb(line.color),
        width: line.width,
        kind: (line.attr & 0x3F) as u8,
        cap: ((line.attr >> 6) & 0x0F) as u8,
        arrows: [arrow(line.attr >> 10, (line.attr >> 30) & 1 != 0), arrow(line.attr >> 16, line.attr >> 31 != 0)],
        arrow_sizes: [((line.attr >> 22) & 0x0F) as u8, ((line.attr >> 26) & 0x0F) as u8],
        outline: line.outline_style,
    }
}

fn set_line(line: &mut ShapeBorderLine, look: &ObjectLine) -> Result<(), EditDocumentError> {
    if line_look(line) == *look {
        return Ok(());
    }
    if look.kind > 17 || look.cap > 2 || look.outline > 2 || !(0..=7200).contains(&look.width)
        || look.arrows.iter().any(|arrow| *arrow > 9) || look.arrow_sizes.iter().any(|size| *size > 8)
    {
        return Err(EditDocumentError::InvalidRange);
    }
    let mut attr = line.attr;
    let mut put = |at: u32, bits: u32, value: u32| attr = (attr & !(bits << at)) | (value << at);
    put(0, 0x3F, u32::from(look.kind));
    put(6, 0x0F, u32::from(look.cap));
    for (side, (arrow, size)) in (0_u32..).zip(look.arrows.into_iter().zip(look.arrow_sizes)) {
        let shape = if arrow > 6 { arrow - 3 } else { arrow };
        put(10 + 6 * side, 0x3F, u32::from(shape));
        put(22 + 4 * side, 0x0F, u32::from(size));
        put(30 + side, 1, u32::from(arrow <= 6));
    }
    line.attr = attr;
    line.color = color_ref(look.color);
    line.width = look.width;
    line.outline_style = look.outline;
    Ok(())
}

fn fill_look(fill: &Fill) -> ObjectFill {
    let solid = fill.solid.unwrap_or(SolidFill { background_color: 0x00FF_FFFF, pattern_color: 0, pattern_type: -1 });
    ObjectFill {
        kind: match fill.fill_type {
            FillType::None => 0,
            // A face of no colour and no pattern shows nothing.
            FillType::Solid if solid.background_color >> 24 != 0 && solid.pattern_type <= 0 => 0,
            FillType::Solid => 1,
            FillType::Gradient => 2,
            FillType::Image => 3,
        },
        color: rgb(solid.background_color),
        pattern: solid.pattern_type.clamp(0, 6) as u8,
        pattern_color: rgb(solid.pattern_color),
        gradient: fill.gradient.as_ref().map(|gradient| ObjectGradient {
            kind: gradient.gradient_type.clamp(1, 4) as u8,
            angle: gradient.angle,
            center: [gradient.center_x, gradient.center_y],
            steps: gradient.blur,
            step_center: gradient.step_center,
            colors: gradient.colors.iter().copied().map(rgb).collect(),
            positions: gradient.positions.clone(),
        }),
        picture_mode: fill.image.as_ref().map_or(5, |image| match image.fill_mode {
            ImageFillMode::Total | ImageFillMode::Zoom => 5,
            mode => code(&super::table_picture_fill::MODES, &mode),
        }),
        new_picture: None,
        transparency: percent(fill.alpha),
    }
}

fn set_fill(fill: &mut Fill, look: &ObjectFill, new_picture: Option<u16>) -> Result<(), EditDocumentError> {
    use EditDocumentError::InvalidRange;
    let old = fill_look(fill);
    if (ObjectFill { new_picture: None, ..look.clone() }) == old && new_picture.is_none() {
        return Ok(());
    }
    if look.kind > 3 || look.pattern > 6 || look.transparency > 100 {
        return Err(InvalidRange);
    }
    let alpha = if old.transparency == look.transparency { fill.alpha } else { alpha_byte(look.transparency) };
    *fill = match look.kind {
        0 => Fill { alpha, ..Fill::default() },
        1 => Fill {
            fill_type: FillType::Solid,
            solid: Some(SolidFill {
                background_color: color_ref(look.color),
                pattern_color: color_ref(look.pattern_color),
                pattern_type: if look.pattern == 0 { -1 } else { i32::from(look.pattern) },
            }),
            alpha,
            ..Fill::default()
        },
        2 => {
            let gradient = look.gradient.as_ref().ok_or(InvalidRange)?;
            let count = gradient.colors.len();
            if !(1..=4).contains(&gradient.kind) || !(2..=256).contains(&count)
                || !(gradient.positions.is_empty() || gradient.positions.len() == count)
            {
                return Err(InvalidRange);
            }
            Fill {
                fill_type: FillType::Gradient,
                gradient: Some(GradientFill {
                    gradient_type: i16::from(gradient.kind),
                    angle: gradient.angle,
                    center_x: gradient.center[0],
                    center_y: gradient.center[1],
                    blur: gradient.steps,
                    step_center: gradient.step_center,
                    colors: gradient.colors.iter().copied().map(color_ref).collect(),
                    // Two colours stand at the ends; more say where they stand.
                    positions: if count > 2 && gradient.positions.is_empty() {
                        (0..count).map(|at| (at * 100 / (count - 1)) as i32).collect()
                    } else {
                        gradient.positions.clone()
                    },
                }),
                alpha,
                ..Fill::default()
            }
        }
        _ => {
            let mode = *super::table_picture_fill::MODES.get(usize::from(look.picture_mode)).ok_or(InvalidRange)?;
            let image = match new_picture {
                Some(id) => ImageFill { bin_data_id: id, fill_mode: mode, brightness: 0, contrast: 0, effect: 0 },
                None => ImageFill { fill_mode: mode, ..fill.image.clone().ok_or(InvalidRange)? },
            };
            Fill { fill_type: FillType::Image, image: Some(image), alpha, ..Fill::default() }
        }
    };
    Ok(())
}

/// A number as HWPX stores effect values, to a thousandth.
fn text(value: f64) -> Option<String> {
    Some(format!("{}", (value * 1000.0).round() / 1000.0))
}

/// A stored transparency share (0 to 1, or 0 to 100) as percent.
fn share(value: Option<&String>, default: f32) -> u8 {
    let value = number(value, default);
    (if value > 1.0 { value } else { value * 100.0 }).round().clamp(0.0, 100.0) as u8
}

fn picture_look(picture: &Picture, (width, height): (u32, u32)) -> ObjectPicture {
    let crop = &picture.crop;
    let cut = if crop.right > crop.left && crop.bottom > crop.top {
        [crop.left.max(0), (width as i32 - crop.right).max(0), crop.top.max(0), (height as i32 - crop.bottom).max(0)]
    } else {
        [0; 4]
    };
    let (brightness, contrast) = picture.display_tone();
    let effects = &picture.effects;
    let whole = |value: Option<&String>, default: f32| number(value, default).round() as i32;
    let pair = |point: Option<&EffectPoint>, default: f32, scale: f32| {
        [point.and_then(|point| point.x.as_ref()), point.and_then(|point| point.y.as_ref())]
            .map(|part| (number(part, default) * scale).round() as i32)
    };
    ObjectPicture {
        original: [width, height],
        crop: cut,
        margin: [picture.padding.left, picture.padding.right, picture.padding.top, picture.padding.bottom],
        effect: code(&EFFECTS, &picture.image_attr.effect),
        brightness,
        contrast,
        transparency: picture.image_attr.transparency.min(100),
        shadow: effects.shadow.as_ref().map(|shadow| PictureShadowLook {
            inside: shadow.style.as_deref() == Some("INSIDE"),
            color: color_rgb(shadow.color.as_ref()),
            transparency: share(shadow.alpha.as_ref(), 0.5),
            blur: whole(shadow.radius.as_ref(), 300.0),
            distance: whole(shadow.distance.as_ref(), 300.0),
            angle: whole(shadow.direction.as_ref(), 45.0),
            scale: pair(shadow.scale.as_ref(), 1.0, 100.0),
            skew: pair(shadow.skew.as_ref(), 0.0, 1.0),
        }),
        glow: effects.glow.as_ref().map(|glow| PictureGlowLook {
            color: color_rgb(glow.color.as_ref()),
            transparency: share(glow.alpha.as_ref(), 0.4),
            size: whole(glow.radius.as_ref(), 500.0),
        }),
        soft_edge: effects.soft_edge.as_ref().map(|radius| whole(Some(radius), 0.0)),
        reflection: effects.reflection.as_ref().map(|reflection| PictureReflectionLook {
            transparency: share(reflection.alpha.0.as_ref(), 0.5),
            size: share(reflection.pos.1.as_ref(), 0.5),
            distance: whole(reflection.distance.as_ref(), 0.0),
            blur: whole(reflection.radius.as_ref(), 0.0),
        }),
    }
}

fn set_picture(picture: &mut Picture, old: &ObjectPicture, look: &ObjectPicture) -> Result<(), EditDocumentError> {
    use EditDocumentError::InvalidRange;
    if !(-100..=100).contains(&look.brightness) || !(-100..=100).contains(&look.contrast) || look.transparency > 100
        || look.margin.iter().any(|side| *side < 0)
    {
        return Err(InvalidRange);
    }
    if old.crop != look.crop {
        let [left, right, top, bottom] = look.crop;
        let [width, height] = old.original.map(|side| side as i32);
        if look.crop.iter().any(|side| *side < 0) || left.saturating_add(right) >= width || top.saturating_add(bottom) >= height {
            return Err(InvalidRange);
        }
        picture.crop.left = left;
        picture.crop.right = width - right;
        picture.crop.top = top;
        picture.crop.bottom = height - bottom;
        // The crop's own scale goes with it, in HWP too.
        picture.img_dim = (old.original[0], old.original[1]);
        let at = ::rhwp::serializer::picture_effects::size_offset(&picture.raw_picture_extra);
        if let Some(stored) = picture.raw_picture_extra.get_mut(at..at + 8) {
            stored[..4].copy_from_slice(&old.original[0].to_le_bytes());
            stored[4..].copy_from_slice(&old.original[1].to_le_bytes());
        }
    }
    let [left, right, top, bottom] = look.margin;
    picture.padding = Padding { left, right, top, bottom };
    picture.image_attr.effect = pick(&EFFECTS, look.effect)?;
    if (old.brightness, old.contrast) != (look.brightness, look.contrast) {
        picture.set_display_tone(look.brightness, look.contrast);
    }
    picture.image_attr.transparency = look.transparency;
    let effects = &mut picture.effects;
    if old.shadow != look.shadow {
        effects.shadow = look.shadow.map(|shadow| PictureShadow {
            style: Some(if shadow.inside { "INSIDE" } else { "OUTSIDE" }.to_owned()),
            alpha: text(f64::from(shadow.transparency.min(100)) / 100.0),
            radius: text(f64::from(shadow.blur.max(0))),
            direction: text(f64::from(shadow.angle.rem_euclid(360))),
            distance: text(f64::from(shadow.distance.max(0))),
            align_style: Some("CENTER".to_owned()),
            rotation_style: Some("0".to_owned()),
            skew: Some(EffectPoint { x: text(f64::from(shadow.skew[0])), y: text(f64::from(shadow.skew[1])) }),
            scale: Some(EffectPoint { x: text(f64::from(shadow.scale[0]) / 100.0), y: text(f64::from(shadow.scale[1]) / 100.0) }),
            color: Some(rgb_color(shadow.color)),
        });
    }
    if old.glow != look.glow {
        effects.glow = look.glow.map(|glow| PictureGlow {
            alpha: text(f64::from(glow.transparency.min(100)) / 100.0),
            radius: text(f64::from(glow.size.max(0))),
            color: Some(rgb_color(glow.color)),
        });
    }
    if old.soft_edge != look.soft_edge {
        effects.soft_edge = look.soft_edge.and_then(|radius| text(f64::from(radius.max(0))));
    }
    if old.reflection != look.reflection {
        effects.reflection = look.reflection.map(|reflection| PictureReflection {
            align_style: Some("BOTTOM_LEFT".to_owned()),
            radius: text(f64::from(reflection.blur.max(0))),
            direction: Some("90".to_owned()),
            distance: text(f64::from(reflection.distance.max(0))),
            rotation_style: Some("0".to_owned()),
            fade_direction: Some("90".to_owned()),
            skew: Some(EffectPoint { x: Some("0".to_owned()), y: Some("0".to_owned()) }),
            scale: Some(EffectPoint { x: Some("1".to_owned()), y: Some("-1".to_owned()) }),
            alpha: (text(f64::from(reflection.transparency.min(100)) / 100.0), Some("1".to_owned())),
            pos: (Some("0".to_owned()), text(f64::from(reflection.size.clamp(1, 100)) / 100.0)),
        });
    }
    Ok(())
}

/// The parts of a control a look reads and sets.
pub(super) struct Parts<'a> {
    pub kind: ObjectKind,
    pub common: &'a CommonObjAttr,
    pub attr: Option<&'a ShapeComponentAttr>,
    pub drawing: Option<&'a DrawingObjAttr>,
}

pub(super) fn parts(control: &Control) -> Option<Parts<'_>> {
    Some(match control {
        Control::Picture(picture) => Parts { kind: ObjectKind::Picture, common: &picture.common, attr: Some(&picture.shape_attr), drawing: None },
        Control::Equation(equation) => Parts { kind: ObjectKind::Equation, common: &equation.common, attr: None, drawing: None },
        Control::Shape(shape) => {
            let kind = match shape.as_ref() {
                ShapeObject::Line(_) => ObjectKind::Line,
                ShapeObject::Rectangle(_) => ObjectKind::Rectangle,
                ShapeObject::Ellipse(_) => ObjectKind::Ellipse,
                ShapeObject::Arc(_) => ObjectKind::Arc,
                ShapeObject::Polygon(_) => ObjectKind::Polygon,
                ShapeObject::Curve(_) => ObjectKind::Curve,
                ShapeObject::Group(_) => ObjectKind::Group,
                ShapeObject::Picture(_) => ObjectKind::Picture,
                ShapeObject::Chart(_) => ObjectKind::Chart,
                ShapeObject::Ole(ole) if ole.chart_id_ref.is_some() => ObjectKind::Chart,
                ShapeObject::Ole(_) => ObjectKind::Ole,
            };
            Parts { kind, common: shape.common(), attr: Some(shape.shape_attr()), drawing: shape.drawing() }
        }
        _ => return None,
    })
}

pub(super) fn picture_of(control: &Control) -> Option<&Picture> {
    match control {
        Control::Picture(picture) => Some(picture),
        Control::Shape(shape) => match shape.as_ref() {
            ShapeObject::Picture(picture) => Some(picture),
            _ => None,
        },
        _ => None,
    }
}

fn picture_of_mut(control: &mut Control) -> Option<&mut Picture> {
    match control {
        Control::Picture(picture) => Some(picture),
        Control::Shape(shape) => match shape.as_mut() {
            ShapeObject::Picture(picture) => Some(picture),
            _ => None,
        },
        _ => None,
    }
}

fn common_mut(control: &mut Control) -> Option<&mut CommonObjAttr> {
    match control {
        Control::Picture(picture) => Some(&mut picture.common),
        Control::Equation(equation) => Some(&mut equation.common),
        Control::Shape(shape) => Some(shape.common_mut()),
        _ => None,
    }
}

fn equation_look(equation: &Equation) -> ObjectEquation {
    ObjectEquation {
        font: equation.font_name.clone(),
        size: equation.font_size,
        color: rgb(equation.color),
        baseline: equation.baseline,
        line_mode: equation.attr & 1 != 0,
    }
}

/// The whole picture's own size, which its crop is measured in: what the file says, or the
/// picture's pixels at 96 dpi, as the engine draws a crop without a stored size.
fn picture_extent(core: &DocumentCore, picture: &Picture) -> (u32, u32) {
    if picture.img_dim.0 > 0 && picture.img_dim.1 > 0 {
        return picture.img_dim;
    }
    let crop = &picture.crop;
    if crop.left == 0 && crop.top == 0 && crop.right > 0 && crop.bottom > 0 {
        return (crop.right as u32, crop.bottom as u32);
    }
    let pixels = picture.image_attr.bin_data_id.checked_sub(1)
        .and_then(|at| core.document().bin_data_content.get(usize::from(at)))
        .and_then(|asset| asset.data.load_limited_shared(16 * 1024 * 1024))
        .and_then(|bytes| crate::PictureImageFormat::measure(bytes.as_ref()).ok())
        .map(|(_, width, height)| (width.saturating_mul(75), height.saturating_mul(75)));
    let attr = &picture.shape_attr;
    pixels.unwrap_or_else(|| if attr.original_width > 0 && attr.original_height > 0 {
        (attr.original_width, attr.original_height)
    } else {
        (picture.common.width, picture.common.height)
    })
}

/// The look of one control.
pub(super) fn look_of(core: &DocumentCore, control: &Control) -> Option<ObjectLook> {
    let Parts { kind, common, attr, drawing } = parts(control)?;
    let turn = attr.map_or_else(Turn::default, |attr| object_turns::turn_of(kind, attr));
    let picture = picture_of(control);
    let (width, height) = attr.map_or((common.width, common.height), |attr| {
        object_turns::own_size(common, attr, &turn, picture.map(|picture| &picture.padding))
    });
    let drawn = drawing.filter(|_| kind != ObjectKind::Chart);
    Some(ObjectLook {
        kind,
        width,
        height,
        width_basis: code(&BASES, &common.width_criterion),
        height_basis: code(&BASES, &common.height_criterion),
        size_protect: common.size_protect,
        treat_as_char: common.treat_as_char,
        wrap: code(&WRAPS, &common.text_wrap),
        wrap_side: code(&FLOWS, &common.text_flow),
        horz_rel: code(&HORZ_RELS, &common.horz_rel_to),
        horz_align: code(&HORZ_ALIGNS, &common.horz_align),
        horz_offset: common.horizontal_offset as i32,
        vert_rel: code(&VERT_RELS, &common.vert_rel_to),
        vert_align: code(&VERT_ALIGNS, &common.vert_align),
        vert_offset: common.vertical_offset as i32,
        limit_to_page: common.flow_with_text,
        allow_overlap: common.allow_overlap,
        keep_with_anchor: common.prevent_page_break != 0,
        locked: common.locked || picture.is_some_and(|picture| picture.lock),
        numbering: code(&NUMBERINGS, &common.numbering_type),
        description: common.description.clone(),
        z_order: common.z_order,
        rotation: turn.rotation,
        flip: turn.flip,
        skew: turn.skew,
        margin: [common.margin.left, common.margin.right, common.margin.top, common.margin.bottom],
        line: picture.map(|picture| line_look(&picture_border(picture))).or_else(|| drawn.map(|drawing| line_look(&drawing.border_line))),
        fill: drawn.filter(|_| !matches!(kind, ObjectKind::Line | ObjectKind::Ole)).map(|drawing| fill_look(&drawing.fill)),
        shadow: drawn.filter(|_| kind != ObjectKind::Ole).map(|drawing| ObjectShadow {
            kind: drawing.shadow_type.min(5) as u8,
            color: rgb(drawing.shadow_color),
            offset: [drawing.shadow_offset_x, drawing.shadow_offset_y],
            transparency: percent(drawing.shadow_alpha),
        }),
        text_box: drawing.and_then(|drawing| drawing.text_box.as_ref()).map(|text_box| ObjectTextBox {
            margin: [text_box.margin_left, text_box.margin_right, text_box.margin_top, text_box.margin_bottom],
            align: match text_box.vertical_align { VerticalAlign::Top => 0, VerticalAlign::Center => 1, VerticalAlign::Bottom => 2 },
            direction: if text_box.list_attr & 7 == 0 { 0 } else if text_box.vertical_all { 2 } else { 1 },
            single_line: (text_box.list_attr >> 3) & 3 == 1,
        }),
        corner: match control {
            Control::Shape(shape) => match shape.as_ref() {
                ShapeObject::Rectangle(rectangle) => Some(rectangle.round_rate),
                _ => None,
            },
            _ => None,
        },
        arc: match control {
            Control::Shape(shape) => match shape.as_ref() {
                ShapeObject::Arc(arc) => Some(arc.arc_type),
                _ => None,
            },
            _ => None,
        },
        picture: picture.map(|picture| picture_look(picture, picture_extent(core, picture))),
        equation: match control {
            Control::Equation(equation) => Some(equation_look(equation)),
            _ => None,
        },
    })
}

/// A picture's 선, whose colour and width stand apart from its attributes.
fn picture_border(picture: &Picture) -> ShapeBorderLine {
    ShapeBorderLine {
        color: picture.border_color,
        width: picture.border_width,
        attr: picture.border_attr.attr,
        outline_style: picture.border_attr.outline_style,
    }
}

/// Gives one object inside a cell, box or note a look and lays it out again.
pub(super) fn give_look(core: &mut DocumentCore, object: BodyObjectAddress, old: &ObjectLook, look: &ObjectLook) -> Result<(), EditDocumentError> {
    apply_look(object_control_mut(core, object).ok_or(EditDocumentError::InvalidRange)?, old, look, None)?;
    relayout_inner(core, object, true)
}

/// Whether going from `old` to `new` changes where text or the object stands.
fn moves(old: &ObjectLook, new: &ObjectLook) -> bool {
    let cropped = |look: &ObjectLook| look.picture.as_ref().map(|picture| (picture.crop, picture.margin));
    (old.width, old.height, old.width_basis, old.height_basis, old.treat_as_char, old.wrap, old.wrap_side)
        != (new.width, new.height, new.width_basis, new.height_basis, new.treat_as_char, new.wrap, new.wrap_side)
        || (old.horz_rel, old.horz_align, old.horz_offset, old.vert_rel, old.vert_align, old.vert_offset)
            != (new.horz_rel, new.horz_align, new.horz_offset, new.vert_rel, new.vert_align, new.vert_offset)
        || (old.limit_to_page, old.allow_overlap, old.keep_with_anchor, old.rotation, old.skew, old.margin)
            != (new.limit_to_page, new.allow_overlap, new.keep_with_anchor, new.rotation, new.skew, new.margin)
        || cropped(old) != cropped(new)
        || old.equation != new.equation
}

/// A crop or 그림 여백 changed by itself takes the size with it, so the picture keeps its scale.
fn follow_picture(old: &ObjectLook, look: &ObjectLook) -> ObjectLook {
    let mut look = look.clone();
    let (Some(was), Some(now)) = (&old.picture, &look.picture) else { return look };
    if (old.width, old.height) != (look.width, look.height) || look.width_basis != 4 || look.height_basis != 4
        || (was.crop, was.margin) == (now.crop, now.margin)
    {
        return look;
    }
    // One axis: its length without the old margins, as much longer or shorter as the shown part.
    let follow = |length: u32, whole: u32, first: usize| {
        let sides = |values: [i32; 4]| values[first].saturating_add(values[first + 1]);
        let (before, after) = (sides(was.margin.map(i32::from)), sides(now.margin.map(i32::from)));
        let (old_shown, new_shown) = (f64::from(whole as i32 - sides(was.crop)), f64::from(whole as i32 - sides(now.crop)));
        let ratio = if old_shown > 0.0 && new_shown > 0.0 { new_shown / old_shown } else { 1.0 };
        ((f64::from((length as i32 - before).max(1)) * ratio).round() as i32 + after).max(1) as u32
    };
    let (width, height) = (follow(look.width, was.original[0], 0), follow(look.height, was.original[1], 2));
    look.width = width;
    look.height = height;
    look
}

/// Writes `look` into `control`, which reads as `old`.
fn apply_look(control: &mut Control, old: &ObjectLook, look: &ObjectLook, fill_picture: Option<u16>) -> Result<(), EditDocumentError> {
    use EditDocumentError::{InvalidRange, UnsupportedContent};
    let look = &follow_picture(old, look);
    let wrap = pick(&WRAPS, look.wrap)?;
    let flow = pick(&FLOWS, look.wrap_side)?;
    let (horz_rel, horz_align) = (pick(&HORZ_RELS, look.horz_rel)?, pick(&HORZ_ALIGNS, look.horz_align)?);
    let (vert_rel, vert_align) = (pick(&VERT_RELS, look.vert_rel)?, pick(&VERT_ALIGNS, look.vert_align)?);
    let (width_basis, height_basis) = (pick(&BASES, look.width_basis)?, pick(&BASES, look.height_basis)?);
    let numbering = pick(&NUMBERINGS, look.numbering)?;
    if matches!(look.height_basis, 2 | 3) || look.width > 2_000_000 || look.height > 2_000_000
        || (look.width == 0 && old.width != 0) || (look.height == 0 && old.height != 0)
        || look.margin.iter().any(|side| *side < 0) || look.skew.iter().any(|angle| !(-80..=80).contains(angle))
        || look.description.chars().count() > 4000 || look.description.contains('\0')
    {
        return Err(InvalidRange);
    }
    if let (Some(picture), Some(was), Some(now)) = (picture_of_mut(control), &old.picture, &look.picture) {
        set_picture(picture, was, now)?;
    }
    object_turns::place(control, old, look)?;
    if let Some(picture) = picture_of_mut(control) {
        if let Some(line) = &look.line {
            let mut border = picture_border(picture);
            set_line(&mut border, line)?;
            picture.border_color = border.color;
            picture.border_width = border.width;
            picture.border_attr = border;
        }
        picture.lock = look.locked;
    }
    if let (Control::Equation(equation), Some(wanted)) = (&mut *control, &look.equation) {
        if wanted.size == 0 || wanted.size > 409_600 || wanted.font.chars().any(char::is_control) {
            return Err(InvalidRange);
        }
        equation.font_name.clone_from(&wanted.font);
        equation.font_size = wanted.size;
        equation.color = color_ref(wanted.color);
        equation.baseline = wanted.baseline;
        equation.attr = (equation.attr & !1) | u32::from(wanted.line_mode);
    }
    if let Control::Shape(shape) = &mut *control {
        match shape.as_mut() {
            ShapeObject::Rectangle(rectangle) => rectangle.round_rate = look.corner.filter(|corner| *corner <= 100).ok_or(InvalidRange)?,
            ShapeObject::Arc(arc) => arc.arc_type = look.arc.filter(|kind| *kind <= 2).ok_or(InvalidRange)?,
            _ => {}
        }
        if let Some(drawing) = shape.drawing_mut() {
            if let Some(line) = &look.line {
                set_line(&mut drawing.border_line, line)?;
            }
            if let Some(fill) = &look.fill {
                set_fill(&mut drawing.fill, fill, fill_picture)?;
            }
            if let Some(shadow) = look.shadow.filter(|shadow| Some(*shadow) != old.shadow) {
                if shadow.kind > 5 || shadow.transparency > 100 || shadow.offset.iter().any(|side| side.abs() > 100_000) {
                    return Err(InvalidRange);
                }
                drawing.shadow_type = u32::from(shadow.kind);
                drawing.shadow_color = color_ref(shadow.color);
                [drawing.shadow_offset_x, drawing.shadow_offset_y] = shadow.offset;
                drawing.shadow_alpha = alpha_byte(shadow.transparency);
            }
            if let (Some(text_box), Some(wanted)) = (drawing.text_box.as_mut(), look.text_box.filter(|wanted| Some(*wanted) != old.text_box)) {
                if wanted.align > 2 || wanted.direction > 2 || wanted.margin.iter().any(|side| *side < 0) {
                    return Err(InvalidRange);
                }
                [text_box.margin_left, text_box.margin_right, text_box.margin_top, text_box.margin_bottom] = wanted.margin;
                text_box.vertical_align = [VerticalAlign::Top, VerticalAlign::Center, VerticalAlign::Bottom][usize::from(wanted.align)];
                let stored = (text_box.list_attr >> 3) & 3;
                let wrap = if wanted.single_line { 1 } else if stored == 1 { 0 } else { stored };
                text_box.list_attr = (text_box.list_attr & !0x7F) | u32::from(wanted.direction != 0) | (wrap << 3) | (u32::from(wanted.align) << 5);
                text_box.vertical_all = wanted.direction == 2;
            }
        }
        if let ShapeObject::Ole(ole) = shape.as_mut() {
            if ole.chart_id_ref.is_none() {
                super::ole_edit::refresh_ole_record(ole);
            }
        }
    }
    let common = common_mut(control).ok_or(UnsupportedContent)?;
    common.width_criterion = width_basis;
    common.height_criterion = height_basis;
    common.size_protect = look.size_protect;
    common.text_wrap = wrap;
    common.text_flow = flow;
    common.horz_rel_to = horz_rel;
    common.horz_align = horz_align;
    common.vert_rel_to = vert_rel;
    common.vert_align = vert_align;
    common.flow_with_text = look.limit_to_page;
    common.allow_overlap = look.allow_overlap;
    common.prevent_page_break = i32::from(look.keep_with_anchor);
    common.locked = look.locked;
    if common.numbering_type != numbering {
        common.numbering_type = numbering;
        common.attr = (common.attr & !(0x7 << 26)) | (u32::from(look.numbering) << 26);
        common.hwp5_gen_shape_attr_bit26 = look.numbering & 1 != 0;
        common.hwp5_gen_shape_attr_bit28 = false;
    }
    common.description.clone_from(&look.description);
    let [left, right, top, bottom] = look.margin;
    common.margin = Padding { left, right, top, bottom };
    if look.treat_as_char && !common.treat_as_char {
        // An inline object stands at its place in the text: no offset, measured from the paragraph.
        common.horz_rel_to = HorzRelTo::Para;
        common.vert_rel_to = VertRelTo::Para;
        common.horz_align = HorzAlign::Left;
        common.vert_align = VertAlign::Top;
        common.horizontal_offset = 0;
        common.vertical_offset = 0;
    }
    common.treat_as_char = look.treat_as_char;
    Ok(())
}

impl EngineDocument {
    /// The 개체 속성 of the body object at `object`; none for a table, a note or a missing object.
    pub(crate) fn object_look(&self, object: BodyObjectAddress) -> Option<ObjectLook> {
        look_of(&self.core, object_control(&self.core, object)?)
    }

    /// Gives each body object its look, all as one edit; `changed` is false when all had it.
    pub(crate) fn set_object_looks(&mut self, looks: &[(BodyObjectAddress, ObjectLook)]) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let first = looks.first().ok_or(InvalidRange)?.0;
        let mut changes = Vec::new();
        for (object, look) in looks {
            let old = self.object_look(*object).ok_or(InvalidRange)?;
            if old.kind != look.kind {
                return Err(InvalidRange);
            }
            if old != *look {
                changes.push((*object, old, look));
            }
        }
        if changes.is_empty() {
            return Ok(AppliedEdit { changed: false, affected_from: first.anchor, insertion_end: None });
        }
        let needs_bytes = changes.iter().any(|(_, _, look)| look.fill.as_ref().is_some_and(|fill| fill.new_picture.is_some()));
        if needs_bytes && !super::preservation::doc_info_can_rebuild(self.core.document()) {
            return Err(UnsupportedContent);
        }
        self.atomic_edit(|core| {
            let mut pictures = Vec::with_capacity(changes.len());
            for (_, _, look) in &changes {
                let bytes = look.fill.as_ref().filter(|fill| fill.kind == 3).and_then(|fill| fill.new_picture.as_deref());
                pictures.push(match bytes {
                    Some(bytes) => {
                        let extension = super::table_picture_fill::picture_extension(bytes).ok_or(InvalidRange)?;
                        let registered = core.register_page_background_image_native(bytes, extension).map_err(|_| UnsupportedContent)?;
                        let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| EditFailed)?;
                        Some(response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok()).filter(|id| *id != 0).ok_or(EditFailed)?)
                    }
                    None => None,
                });
            }
            let mut flow = false;
            let mut resized = false;
            for ((object, old, look), picture) in changes.iter().zip(pictures) {
                flow |= (old.treat_as_char || old.wrap < 2) && moves(old, look);
                resized |= (old.width, old.height, old.text_box) != (look.width, look.height, look.text_box);
                // Writes the section from the model rather than its stored bytes.
                let control = object_control_mut(core, *object).ok_or(InvalidRange)?;
                apply_look(control, old, look, picture)?;
            }
            for (object, old, look) in changes.iter().filter(|(object, _, _)| object.is_inner()) {
                let resized = (old.width, old.height, old.text_box) != (look.width, look.height, look.text_box);
                relayout_inner(core, *object, resized)?;
            }
            let places: Vec<(usize, usize, usize, bool)> = changes.iter().filter(|(object, _, _)| !object.is_inner())
                .map(|(object, old, look)| (object.anchor.section, object.anchor.paragraph, object.control, moves(old, look))).collect();
            if !places.is_empty() {
                core.relayout_changed_objects_native(&places, flow, resized).map_err(|_| EditFailed)?;
            }
            // 연결선 go with an object moved or resized here as with one that was dragged.
            if changes.iter().any(|(_, old, look)| moves(old, look)) {
                super::object_geometry::follow_connectors(core, &mut [], false)?;
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first.anchor, insertion_end: None })
    }
}
