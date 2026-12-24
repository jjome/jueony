//! 글머리표 및 문단 번호's 사용자 정의: a new numbering with its own format on every level, a bullet
//! of any character and a picture bullet, put on every paragraph a block reaches.

use ::rhwp::model::style::{Bullet, Numbering};

use super::text_format::{CharacterChange, FormatTarget, ParagraphChange, ParagraphHead};
use super::*;

/// The number kinds a level can have, by HWP code (표 41: 1 ① I i A a Ⓐ ⓐ 가 ㉮ ㄱ ㉠ 일 一 ㊀).
pub const NUMBER_FORMAT_COUNT: u8 = 15;

pub(super) const FORMAT_NAMES: [&str; NUMBER_FORMAT_COUNT as usize] = [
    "DIGIT", "CIRCLED_DIGIT", "ROMAN_CAPITAL", "ROMAN_SMALL", "LATIN_CAPITAL", "LATIN_SMALL", "CIRCLED_LATIN_CAPITAL",
    "CIRCLED_LATIN_SMALL", "HANGUL_SYLLABLE", "CIRCLED_HANGUL_SYLLABLE", "HANGUL_JAMO", "CIRCLED_HANGUL_JAMO",
    "HANGUL_PHONETIC", "IDEOGRAPH", "CIRCLED_IDEOGRAPH",
];

/// A numbering of 사용자 정의: each of its ten levels' text (`^1` is level 1's number,
/// `^:` level 10's) with its number kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberingSpec {
    pub levels: [(String, u8); 10],
    /// 1수준 시작 번호.
    pub start: u16,
}

/// A list the document does not have yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewList {
    Numbering { spec: NumberingSpec, level: u8 },
    Bullet(char),
    /// 확인용 글머리표: the mark and the character it becomes when the paragraph is ticked.
    CheckBullet(char, char),
    /// A PNG or JPEG picture drawn in a square of the text's size.
    PictureBullet(Vec<u8>),
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The definition of `spec`. A document of seven levels keeps levels 8 to 10 only when they say
/// something; blank ones are as in Hangul's own new numbering.
fn numbering(spec: &NumberingSpec, extended: bool) -> Numbering {
    let extended = extended || spec.levels[7..].iter().any(|(text, _)| !text.is_empty());
    let mut definition = super::paragraph_alignment::hangul_default_numbering(extended);
    for (level, (format, code)) in spec.levels.iter().take(7).enumerate() {
        let head = &mut definition.heads[level];
        head.number_format = *code;
        head.attr = (head.attr & !(0x0f << 5)) | (u32::from(*code) << 5);
        definition.level_formats[level].clone_from(format);
    }
    definition.level_start_numbers[0] = u32::from(spec.start);
    // A numbering chosen in Hangul 2024's 문단 번호 모양 list is stored with its start number, 1 too
    // (12-24); only the numbering Hangul makes by itself for 문단 번호 적용 keeps 0.
    definition.start_number = spec.start;
    if extended {
        definition.raw_para_heads = Some((0..10).map(|level| {
            let (text, code) = spec.levels.get(level).map_or(("", 0), |(text, code)| (text.as_str(), *code));
            let start = if level == 0 { spec.start } else { 1 };
            // Hangul 2024 writes 1 for the odd number kinds (① i a ⓐ ㉮ ㉠ 一), as its own lists show (12-24).
            let checkable = u8::from(code % 2 == 1);
            let attributes = format!(
                "start=\"{start}\" level=\"{}\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"1\" widthAdjust=\"0\" \
                 textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"{}\" charPrIDRef=\"4294967295\" checkable=\"{checkable}\"",
                level + 1, FORMAT_NAMES[usize::from(code)],
            );
            if text.is_empty() {
                format!("<hh:paraHead {attributes}/>")
            } else {
                format!("<hh:paraHead {attributes}>{}</hh:paraHead>", escaped(text))
            }
        }).collect());
    }
    definition
}

impl EngineDocument {
    /// Adds `list` to the document and puts it on every paragraph `target` reaches, as one edit. A
    /// bullet the document already has is used again.
    pub(crate) fn give_new_list(&mut self, target: &FormatTarget, list: &NewList) -> Result<bool, EditDocumentError> {
        let invalid = EditDocumentError::InvalidRange;
        match list {
            NewList::Numbering { spec, level } => {
                let fits = |(text, code): &(String, u8)| {
                    text.chars().count() <= 500 && !text.chars().any(char::is_control) && *code < NUMBER_FORMAT_COUNT
                };
                if *level > 9 || spec.start == 0 || !spec.levels.iter().all(fits) {
                    return Err(invalid);
                }
            }
            NewList::Bullet(character) => {
                if character.is_control() || character.is_whitespace() || character.len_utf16() != 1 {
                    return Err(invalid);
                }
            }
            NewList::CheckBullet(open, ticked) => {
                if [open, ticked].into_iter().any(|mark| mark.is_control() || mark.is_whitespace() || mark.len_utf16() != 1) {
                    return Err(invalid);
                }
            }
            NewList::PictureBullet(bytes) => {
                super::table_picture_fill::picture_extension(bytes).ok_or(invalid)?;
            }
        }
        let extended = self.stores_extended_numbering_levels();
        self.change_format_with(target, &CharacterChange::default(), &ParagraphChange::default(), |core| {
            let unsupported = EditDocumentError::UnsupportedContent;
            let added = |length: usize| u16::try_from(length + 1).map_err(|_| unsupported);
            let bullet = match list {
                NewList::Numbering { spec, level } => {
                    let info = &mut core.document_mut().doc_info;
                    let id = added(info.numberings.len())?;
                    info.numberings.push(numbering(spec, extended));
                    info.raw_stream_dirty = true;
                    return Ok(Some(ParagraphHead::Number(id, *level)));
                }
                NewList::Bullet(character) => {
                    let known = core.document().doc_info.bullets.iter().position(|bullet| {
                        bullet.bullet_char == *character && bullet.image_bullet == 0 && bullet.check_bullet_char == '\0'
                    });
                    if let Some(index) = known {
                        return Ok(Some(ParagraphHead::Bullet(added(index)?)));
                    }
                    Bullet { char_shape_id: u32::MAX, ..Bullet::basic(*character) }
                }
                // Hangul 2024 stores the ticked character beside the mark (12-24).
                NewList::CheckBullet(open, ticked) => {
                    let known = core.document().doc_info.bullets.iter().position(|bullet| {
                        bullet.bullet_char == *open && bullet.image_bullet == 0 && bullet.check_bullet_char == *ticked
                    });
                    if let Some(index) = known {
                        return Ok(Some(ParagraphHead::Bullet(added(index)?)));
                    }
                    Bullet { char_shape_id: u32::MAX, check_bullet_char: *ticked, ..Bullet::basic(*open) }
                }
                NewList::PictureBullet(bytes) => {
                    let extension = super::table_picture_fill::picture_extension(bytes).ok_or(invalid)?;
                    let registered = core.register_page_background_image_native(bytes, extension).map_err(|_| invalid)?;
                    let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| EditDocumentError::EditFailed)?;
                    let id = response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok()).filter(|id| *id != 0)
                        .ok_or(EditDocumentError::EditFailed)?;
                    // Hangul 2024 stores ● as the character of a picture bullet (12-24).
                    let mut bullet = Bullet { char_shape_id: u32::MAX, image_bullet: 1, ..Bullet::basic('\u{25CF}') };
                    bullet.set_image_bin_id(id);
                    bullet
                }
            };
            let info = &mut core.document_mut().doc_info;
            let id = added(info.bullets.len())?;
            info.bullets.push(bullet);
            info.bullet_count = info.bullets.len() as u32;
            info.raw_stream_dirty = true;
            Ok(Some(ParagraphHead::Bullet(id)))
        })
    }

    /// The ten levels of numbering `id` (1-based), for 사용자 정의 to start from.
    pub(crate) fn numbering_spec(&self, id: u16) -> Option<NumberingSpec> {
        let definition = self.core.document().doc_info.numberings.get(usize::from(id.checked_sub(1)?))?;
        Some(NumberingSpec {
            levels: std::array::from_fn(|level| definition.level(level).map_or((String::new(), 0), |level| {
                (level.format, level.head.number_format.min(NUMBER_FORMAT_COUNT - 1))
            })),
            start: u16::try_from(definition.level_start_numbers[0]).unwrap_or(1).max(1),
        })
    }

    /// The document's picture bullets: each one's number (1-based) and the stored picture.
    pub(crate) fn picture_bullets(&self) -> Vec<(u16, Vec<u8>)> {
        let document = self.core.document();
        document.doc_info.bullets.iter().enumerate().filter(|(_, bullet)| bullet.image_bullet != 0).filter_map(|(index, bullet)| {
            let asset = document.bin_data_content.get(usize::from(bullet.image_bin_id().checked_sub(1)?))?;
            Some((u16::try_from(index + 1).ok()?, asset.data.load_limited(10 * 1024 * 1024)?))
        }).collect()
    }
}
