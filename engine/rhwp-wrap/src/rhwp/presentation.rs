//! 프레젠테이션 설정 (한글 도구 > 프레젠테이션 설정, Ctrl+K,P가 처음 묻는 '프레젠테이션 구역').
//!
//! 한글은 구역마다 배경 화면, 화면 전환 효과, 효과음, 검은색 글자를 흰색으로, 자동 시연과 전환
//! 시간, 적용 범위를 구역 정의의 CTRL_DATA 매개변수 집합으로 저장한다(HWPX는 `<hp:secPr>` 끝의
//! `<hp:presentation>`). 엔진 패치 `-tz`가 두 꼴을 같은 CTRL_DATA로 읽고 쓰며, 여기서는 구역 머리
//! 문단의 구역 정의 칸 하나만 바꾸고 HWP와 HWPX로 저장해 다시 열어도 같은지 확인한다.

use ::rhwp::model::{control::Control, document::Section, paragraph::Paragraph};
pub use ::rhwp::model::presentation::{
    Presentation, PresentationColor, PresentationFill, PresentationGradation, PresentationImage, EFFECT_NAMES,
    IMAGE_MODE_NAMES,
};

use super::preservation::{copy_section_model, document_resource_state};
use super::EngineDocument;
use crate::{DocumentFormat, EditDocumentError};

/// 전환 시간의 한글 범위(초).
pub const PRESENTATION_SHOW_TIME: std::ops::RangeInclusive<u32> = 1..=600;

/// 새 배경 그림이나 효과음 파일. 설정과 함께 문서에 포함한다.
#[derive(Clone, Copy, Debug)]
pub enum PresentationAsset<'a> {
    /// PNG 또는 JPEG 바이트와 확장자("png", "jpg").
    Picture(&'a [u8], &'a str),
    /// WAV 바이트.
    Sound(&'a [u8]),
}

fn owner_slot(paragraph: &Paragraph) -> Option<usize> {
    let mut owners = paragraph.controls.iter().enumerate().filter(|(_, control)| matches!(control, Control::SectionDef(_)));
    let (slot, _) = owners.next()?;
    owners.next().is_none().then_some(slot)
}

fn read(section: &Section) -> Result<Option<Presentation>, EditDocumentError> {
    let paragraph = section.paragraphs.first().ok_or(EditDocumentError::UnsupportedContent)?;
    let slot = owner_slot(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
    match paragraph.ctrl_data_records.get(slot) {
        Some(Some(data)) => Presentation::from_ctrl_data(data).map(Some).ok_or(EditDocumentError::UnsupportedContent),
        _ => Ok(None),
    }
}

/// 한글이 받아들이는 값인지.
fn valid(value: &Presentation, bin_count: usize) -> bool {
    let bin = |id: u16| id != 0 && usize::from(id) <= bin_count;
    let fill = &value.fill;
    (value.effect as usize) < EFFECT_NAMES.len()
        && (!value.autoshow || PRESENTATION_SHOW_TIME.contains(&value.show_time))
        && value.apply_to.map_or(true, |scope| scope <= 1)
        && (value.sound == 0 || bin(value.sound))
        && (fill.color.is_some() || fill.gradation.is_some() || fill.image.is_some())
        && fill.gradation.as_ref().map_or(true, |gradation| {
            (1..=4).contains(&gradation.kind) && (2..=10).contains(&gradation.colors.len())
                && (0..=255).contains(&gradation.step) && gradation.step_center <= 100
                && (0..=359).contains(&gradation.angle)
                && (0..=100).contains(&gradation.center_x) && (0..=100).contains(&gradation.center_y)
        })
        && fill.image.map_or(true, |image| bin(image.bin_data_id) && usize::from(image.mode) < IMAGE_MODE_NAMES.len()
            && (-100..=100).contains(&image.bright) && (-100..=100).contains(&image.contrast) && image.effect <= 3)
}

impl EngineDocument {
    /// 구역 `index`의 프레젠테이션 설정. 프레젠테이션 구역이 아니면 `None`.
    pub(crate) fn section_presentation(&self, index: usize) -> Result<Option<Presentation>, EditDocumentError> {
        read(self.core.document().sections.get(index).ok_or(EditDocumentError::ParagraphNotFound)?)
    }

    /// 문서의 모든 구역의 프레젠테이션 설정, 구역 순서대로.
    pub(crate) fn presentation_sections(&self) -> Result<Vec<Option<Presentation>>, EditDocumentError> {
        self.core.document().sections.iter().map(read).collect()
    }

    /// 프레젠테이션 BinData(배경 그림, 효과음)의 바이트.
    pub(crate) fn presentation_asset(&self, id: u16) -> Option<Vec<u8>> {
        let document = self.core.document();
        let storage = document.doc_info.bin_data_list.get(usize::from(id).checked_sub(1)?)?.storage_id;
        document.bin_data_content.iter().find(|content| content.id == storage)
            .and_then(|content| content.data.load_limited(::rhwp::model::bin_data::MAX_BIN_DATA_BYTES))
    }

    /// 구역 `sections`마다 같은 프레젠테이션 설정을 쓴다(`None`이면 지운다). `assets`(그림 하나,
    /// 효과음 하나까지)는 먼저 문서에 포함하고 그 번호를 그림 또는 효과음 칸에 넣는다. 모두
    /// 들어가거나 아무것도 바뀌지 않으며, 바뀐 것이 있으면 `Ok(true)`.
    pub(crate) fn set_presentation_sections(
        &mut self, sections: std::ops::Range<usize>, value: Option<Presentation>, assets: &[PresentationAsset<'_>],
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        let count = self.core.document().sections.len();
        if sections.is_empty() || sections.end > count {
            return Err(ParagraphNotFound);
        }
        let mut current = Vec::new();
        for index in sections.clone() {
            current.push(self.section_presentation(index)?);
        }
        if assets.is_empty() && current.iter().all(|stored| *stored == value) {
            return Ok(false);
        }
        let pictures = assets.iter().filter(|asset| matches!(asset, PresentationAsset::Picture(..))).count();
        if (!assets.is_empty() && value.is_none()) || pictures > 1 || assets.len() - pictures > 1 {
            return Err(InvalidRange);
        }
        let bins = self.core.document().doc_info.bin_data_list.len();
        if let Some(value) = &value {
            // 새 자산은 아직 번호가 없으므로 다음 번호들로 검사한다.
            let mut probe = value.clone();
            for (offset, asset) in assets.iter().enumerate() {
                let id = (bins + 1 + offset) as u16;
                match asset {
                    PresentationAsset::Picture(..) => {
                        probe.fill.image.get_or_insert(PresentationImage {
                            bin_data_id: 0, mode: 5, bright: 0, contrast: 0, effect: 0, alpha: 0,
                        }).bin_data_id = id;
                    }
                    PresentationAsset::Sound(_) => probe.sound = id,
                }
            }
            if !valid(&probe, bins + assets.len()) {
                return Err(InvalidRange);
            }
        }
        let formats = match self.opened_format {
            Some(format) => vec![format],
            None => vec![DocumentFormat::Hwp, DocumentFormat::Hwpx],
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            let mut value = value;
            for (offset, asset) in assets.iter().enumerate() {
                let Some(stored) = value.as_mut() else { return Err(InvalidRange) };
                let id = match *asset {
                    PresentationAsset::Picture(bytes, extension) => {
                        let registered = self.core.register_page_background_image_native(bytes, extension)
                            .map_err(|_| InvalidRange)?;
                        let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| EditFailed)?;
                        let id = response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok())
                            .filter(|id| *id != 0).ok_or(EditFailed)?;
                        stored.fill.image.get_or_insert(PresentationImage {
                            bin_data_id: 0, mode: 5, bright: 0, contrast: 0, effect: 0, alpha: 0,
                        }).bin_data_id = id;
                        id
                    }
                    PresentationAsset::Sound(bytes) => {
                        let id = self.core.register_presentation_sound_native(bytes).map_err(|_| InvalidRange)?;
                        stored.sound = id;
                        id
                    }
                };
                if usize::from(id) != bins + 1 + offset {
                    return Err(EditFailed);
                }
            }
            let document = self.core.document();
            let resources = document_resource_state(document);
            let mut updated = document.clone();
            let mut expected = Vec::new();
            for index in sections.clone() {
                let section = &mut updated.sections[index];
                let paragraph = section.paragraphs.first_mut().ok_or(UnsupportedContent)?;
                let slot = owner_slot(paragraph).ok_or(UnsupportedContent)?;
                paragraph.align_ctrl_data_records();
                paragraph.ctrl_data_records[slot] = value.as_ref().map(Presentation::to_ctrl_data);
                section.raw_stream = None;
                expected.push(copy_section_model(section));
            }
            let untouched: Vec<_> = (0..count).filter(|index| !sections.contains(index))
                .map(|index| copy_section_model(&updated.sections[index])).collect();
            self.core.set_document(updated);

            let document = self.core.document();
            let neighbors: Vec<_> = (0..count).filter(|index| !sections.contains(index))
                .map(|index| copy_section_model(&document.sections[index])).collect();
            let digest = |section: &Section| ::rhwp::model::raw_provenance::section_model_digest(section);
            if document_resource_state(document) != resources
                || neighbors.iter().map(digest).ne(untouched.iter().map(digest))
                || sections.clone().zip(&expected).any(|(index, model)| digest(&copy_section_model(&document.sections[index])) != digest(model))
            {
                return Err(EditFailed);
            }
            for format in formats {
                let bytes = self.encode(format).map_err(|_| EditFailed)?;
                let reopened = EngineDocument::open(&bytes).map_err(|_| EditFailed)?;
                if reopened.core.document().sections.len() != count {
                    return Err(EditFailed);
                }
                for index in sections.clone() {
                    if reopened.section_presentation(index)? != value {
                        return Err(EditFailed);
                    }
                }
                if let Some(image) = value.as_ref().and_then(|value| value.fill.image) {
                    if reopened.presentation_asset(image.bin_data_id) != self.presentation_asset(image.bin_data_id) {
                        return Err(EditFailed);
                    }
                }
            }
            Ok(())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, NewDocument};

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn bytes(text: &str) -> Vec<u8> {
        text.split_whitespace().map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect()
    }

    /// 한글 2024가 k11.hwpx(수평 커튼 열기, 흰 단색)를 열어 HWP로 저장한 CTRL_DATA.
    const HANGUL_CURTAIN: &str = "1B 02 01 00 00 00 19 02 00 80 19 02 06 00 00 00 04 40 09 00 00 00 00 00 05 40 09 00 FF FF FF FF 03 40 05 00 00 00 00 00 02 40 05 00 00 00 00 00 00 40 09 00 0B 00 00 00 66 02 00 80 66 02 08 00 00 00 01 40 09 00 01 00 00 00 18 40 06 00 00 00 00 00 16 40 05 00 FF FF FF FF 15 40 09 00 FF FF FF 00 14 40 09 00 FF FF FF 00 2F 40 06 00 01 00 00 00 31 40 06 00 00 00 00 00 30 40 06 00 00 00 00 00";

    #[test]
    fn hangul_ctrl_data_round_trips_byte_for_byte() {
        let data = bytes(HANGUL_CURTAIN);
        let value = Presentation::from_ctrl_data(&data).unwrap();
        assert_eq!(value.effect, 11);
        assert_eq!(EFFECT_NAMES[11], "cuttonHorzOut", "한글이 쓰는 철자");
        assert_eq!(value.apply_to, Some(0));
        assert_eq!(value.to_ctrl_data(), data);
    }

    #[test]
    fn session_form_with_reversed_items_reads_the_same_fields() {
        // 한글이 같은 세션에서 만든 꼴(항목 8개, 0x7001 포함)을 HWP로 다시 저장한 순서.
        let data = bytes("1B 02 01 00 00 00 19 02 00 80 19 02 08 00 00 00 03 40 02 00 01 00 00 00 02 40 02 00 01 00 00 00 01 40 02 80 00 00 00 40 09 00 07 00 00 00 66 02 00 80 66 02 09 00 00 00 01 40 09 00 01 00 00 00 1E 40 02 80 00 00 16 40 02 00 FF FF FF FF 15 40 09 00 FF FF FF 00 14 40 09 00 FF FF FF 00 21 40 02 00 00 00 00 00 22 40 02 00 00 00 00 00 20 40 05 00 00 00 00 00 24 40 05 00 05 00 00 00 04 40 06 00 FF FF FF FF 05 40 09 00 01 00 00 00 01 70 06 00 03 00 00 00");
        let value = Presentation::from_ctrl_data(&data).unwrap();
        assert_eq!((value.effect, value.invert_text, value.autoshow, value.show_time, value.apply_to), (7, true, true, 1, None));
        assert_eq!(value.fill.color.unwrap().face, 0x00FF_FFFF);
        assert!(value.fill.image.is_none());
    }

    #[test]
    fn gradation_picture_and_sound_match_hangul_layout() {
        // f2: 줄무늬형 빨강→파랑, 왼쪽으로 펼치기, 검은 글자를 흰색으로.
        let f2 = bytes("1B 02 01 00 00 00 19 02 00 80 19 02 06 00 00 00 04 40 09 00 00 00 00 00 05 40 09 00 FF FF FF FF 03 40 05 00 00 00 00 00 02 40 05 00 01 00 00 00 00 40 09 00 01 00 00 00 66 02 00 80 66 02 0E 00 00 00 0B 40 06 00 00 00 00 00 0A 40 06 00 32 00 00 00 09 40 01 80 0A 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 08 40 01 80 0A 00 00 00 05 00 FF 00 00 00 05 00 00 00 FF 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 05 00 00 00 00 00 07 40 05 00 02 00 00 00 06 40 05 00 FF 00 00 00 05 40 05 00 00 00 00 00 04 40 05 00 00 00 00 00 03 40 05 00 5A 00 00 00 02 40 05 00 01 00 00 00 01 40 09 00 04 00 00 00 2F 40 06 00 00 00 00 00 31 40 06 00 00 00 00 00 30 40 06 00 01 00 00 00");
        let value = Presentation::from_ctrl_data(&f2).unwrap();
        let gradation = value.fill.gradation.clone().unwrap();
        assert_eq!((gradation.kind, gradation.angle, gradation.step, gradation.step_center), (1, 90, 255, 50));
        assert_eq!(gradation.colors, vec![0x0000_00FF, 0x00FF_0000]);
        assert!(value.invert_text);
        assert_eq!(value.to_ctrl_data(), f2);
        // f6: 그림(크기에 맞추어, 회색조, 밝기 10, 대비 -20).
        let f6 = bytes("1B 02 01 00 00 00 19 02 00 80 19 02 06 00 00 00 04 40 09 00 00 00 00 00 05 40 09 00 FF FF FF FF 03 40 05 00 00 00 00 00 02 40 05 00 00 00 00 00 00 40 09 00 09 00 00 00 66 02 00 80 66 02 0B 00 00 00 01 40 09 00 02 00 00 00 1F 40 06 00 01 00 00 00 1E 40 02 80 01 00 24 40 05 00 05 00 00 00 22 40 02 00 EC FF FF FF 21 40 02 00 0A 00 00 00 20 40 06 00 01 00 00 00 2F 40 06 00 00 00 00 00 31 40 06 00 01 00 00 00 33 40 06 00 00 00 00 00 30 40 06 00 00 00 00 00");
        let value = Presentation::from_ctrl_data(&f6).unwrap();
        assert_eq!(value.fill.image, Some(PresentationImage { bin_data_id: 1, mode: 5, bright: 10, contrast: -20, effect: 1, alpha: 0 }));
        assert_eq!(value.to_ctrl_data(), f6);
        // f7: 효과음 BinData 1, 아래쪽 블라인드, 남색 바탕.
        let f7 = bytes("1B 02 01 00 00 00 19 02 00 80 19 02 07 00 00 00 04 40 09 00 00 00 00 00 05 40 09 00 FF FF FF FF 03 40 05 00 00 00 00 00 02 40 05 00 00 00 00 00 01 40 02 80 01 00 00 40 09 00 0A 00 00 00 66 02 00 80 66 02 08 00 00 00 01 40 09 00 01 00 00 00 18 40 06 00 00 00 00 00 16 40 05 00 FF FF FF FF 15 40 09 00 00 00 00 00 14 40 09 00 20 40 60 00 2F 40 06 00 01 00 00 00 31 40 06 00 00 00 00 00 30 40 06 00 00 00 00 00");
        let value = Presentation::from_ctrl_data(&f7).unwrap();
        assert_eq!((value.sound, value.effect, value.fill.color.unwrap().face), (1, 10, 0x0060_4020));
        assert_eq!(value.to_ctrl_data(), f7);
    }

    #[test]
    fn hwpx_element_is_written_like_hangul() {
        let value = Presentation {
            effect: 19, autoshow: true, show_time: 600,
            fill: PresentationFill { color: Some(PresentationColor { face: 0x00CC_6633, hatch: 0, hatch_style: -1, alpha: 0 }), ..Default::default() },
            ..Presentation::default()
        };
        assert_eq!(value.to_hwpx_xml(), r##"<hp:presentation effect="random" soundIDRef="" invertText="0" autoshow="1" showtime="600" applyto="WholeDoc"><hc:fillBrush><hc:winBrush faceColor="#3366CC" hatchColor="#000000" alpha="0"/></hc:fillBrush></hp:presentation>"##);
        let gradation = Presentation {
            effect: 6, apply_to: Some(1),
            fill: PresentationFill { gradation: Some(PresentationGradation {
                kind: 2, angle: 0, center_x: 30, center_y: 70, step: 100, step_center: 20, colors: vec![0x0030_2010, 0x00D0_E0F0], alpha: 0,
            }), ..Default::default() },
            ..Presentation::default()
        };
        assert_eq!(gradation.to_hwpx_xml(), r##"<hp:presentation effect="rectIn" soundIDRef="" invertText="0" autoshow="0" showtime="4294967295" applyto="NewSection"><hc:fillBrush><hc:gradation type="RADIAL" angle="0" centerX="30" centerY="70" step="100" colorNum="2" stepCenter="20" alpha="0"><hc:color value="#102030"/><hc:color value="#F0E0D0"/></hc:gradation></hc:fillBrush></hp:presentation>"##);
    }

    fn sample() -> Presentation {
        Presentation {
            effect: 7, invert_text: true, autoshow: true, show_time: 12,
            fill: PresentationFill { gradation: Some(PresentationGradation {
                kind: 1, angle: 90, center_x: 0, center_y: 0, step: 255, step_center: 50, colors: vec![0x0000_00FF, 0x00FF_0000], alpha: 0,
            }), ..Default::default() },
            ..Presentation::default()
        }
    }

    fn two_sections() -> crate::Document {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "가나다").unwrap();
        core.insert_section_break_native(0, 0, 3).unwrap();
        core.insert_text_native(1, 0, 0, "다음").unwrap();
        source
    }

    #[test]
    fn presentation_survives_both_formats_and_cross_conversion() {
        let source = two_sections();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            assert_eq!(document.section_presentation(0), Ok(None), "{format:?}");
            assert_eq!(document.set_presentation_sections(0..2, None, &[]), Ok(false));
            let value = sample();
            assert_eq!(document.set_presentation_sections(0..2, Some(value.clone()), &[]), Ok(true), "{format:?}");
            assert_eq!(document.set_presentation_sections(0..2, Some(value.clone()), &[]), Ok(false));
            for other in FORMATS {
                let saved = document.encode(other).unwrap();
                let reopened = open_document(&saved).unwrap();
                assert_eq!(reopened.section_presentation(0), Ok(Some(value.clone())), "{format:?} -> {other:?}");
                assert_eq!(reopened.section_presentation(1), Ok(Some(value.clone())), "{format:?} -> {other:?}");
            }
            // 현재 구역만 지우면 다른 구역은 그대로다.
            assert_eq!(document.set_presentation_sections(1..2, None, &[]), Ok(true));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_presentation(0), Ok(Some(value)), "{format:?}");
            assert_eq!(reopened.section_presentation(1), Ok(None), "{format:?}");
        }
    }

    /// Writes sample documents for reading back in Hangul 2024 (set JUEONY_PRESENTATION_SAMPLES).
    #[test]
    #[ignore = "writes sample files for a manual Hangul check"]
    fn write_samples_for_hangul() {
        let Some(dir) = std::env::var_os("JUEONY_PRESENTATION_SAMPLES") else { return };
        let dir = std::path::PathBuf::from(dir);
        let picture = std::fs::read(dir.join("bg.png")).unwrap();
        let sound = std::fs::read(dir.join("snd.wav")).unwrap();
        let colour = Presentation {
            effect: 19, autoshow: true, show_time: 600,
            fill: PresentationFill { color: Some(PresentationColor { face: 0x00CC_6633, hatch: 0, hatch_style: -1, alpha: 0 }), ..Default::default() },
            ..Presentation::default()
        };
        // Hangul's own resaves of earlier samples, when present, read back with their assets.
        for (name, effect) in [("j3.hj.hwpx", 13), ("j3.hj.hwp", 13), ("f7.hj.hwpx", 10), ("f7.hj.hwp", 10)] {
            let Ok(bytes) = std::fs::read(dir.join(name)) else { continue };
            let document = open_document(&bytes).unwrap();
            let value = document.section_presentation(0).unwrap().unwrap();
            assert_eq!(value.effect, effect, "{name}");
            assert_ne!(value.sound, 0, "{name}");
            assert_eq!(document.presentation_asset(value.sound).as_deref(), Some(sound.as_slice()), "{name}");
            if let Some(image) = value.fill.image {
                assert_eq!(document.presentation_asset(image.bin_data_id).as_deref(), Some(picture.as_slice()), "{name}");
            }
        }
        let mut pictured = sample();
        pictured.effect = 13;
        pictured.fill.image = Some(PresentationImage { bin_data_id: 0, mode: 6, bright: 10, contrast: -20, effect: 1, alpha: 0 });
        for format in FORMATS {
            let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
            let mut document = open_document(&two_sections().encode(format).unwrap()).unwrap();
            document.set_presentation_sections(0..2, Some(sample()), &[]).unwrap();
            std::fs::write(dir.join(format!("j1.{extension}")), document.encode(format).unwrap()).unwrap();
            let mut document = open_document(&two_sections().encode(format).unwrap()).unwrap();
            document.set_presentation_sections(0..1, Some(colour.clone()), &[]).unwrap();
            std::fs::write(dir.join(format!("j2.{extension}")), document.encode(format).unwrap()).unwrap();
            let mut document = open_document(&two_sections().encode(format).unwrap()).unwrap();
            document.set_presentation_sections(0..2, Some(pictured.clone()), &[PresentationAsset::Picture(&picture, "png"), PresentationAsset::Sound(&sound)]).unwrap();
            std::fs::write(dir.join(format!("j3.{extension}")), document.encode(format).unwrap()).unwrap();
        }
    }

    #[test]
    fn picture_and_sound_are_embedded_with_the_settings() {
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
            0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
            120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
            0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let mut wav = b"RIFF\x28\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x40\x1f\x00\x00\x01\x00\x08\x00data\x04\x00\x00\x00".to_vec();
        wav.extend_from_slice(&[128, 160, 128, 96]);
        for format in FORMATS {
            let mut document = open_document(&two_sections().encode(format).unwrap()).unwrap();
            let mut value = sample();
            value.fill.image = Some(PresentationImage { bin_data_id: 0, mode: 6, bright: 10, contrast: -20, effect: 1, alpha: 0 });
            assert_eq!(document.set_presentation_sections(0..1, Some(value.clone()), &[PresentationAsset::Picture(PNG, "png")]), Ok(true), "{format:?}");
            let stored = document.section_presentation(0).unwrap().unwrap();
            let image = stored.fill.image.unwrap();
            assert_ne!(image.bin_data_id, 0);
            assert_eq!(document.presentation_asset(image.bin_data_id).as_deref(), Some(PNG));
            assert_eq!(document.set_presentation_sections(0..1, Some(stored.clone()), &[PresentationAsset::Sound(&wav)]), Ok(true), "{format:?}");
            let stored = document.section_presentation(0).unwrap().unwrap();
            assert_ne!(stored.sound, 0);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_presentation(0), Ok(Some(stored.clone())), "{format:?}");
            assert_eq!(reopened.presentation_asset(stored.sound).as_deref(), Some(wav.as_slice()), "{format:?}");
            // 잘못된 값은 아무것도 바꾸지 않는다.
            let before = document.encode(format).unwrap();
            let bad = Presentation { effect: 20, ..stored.clone() };
            assert_eq!(document.set_presentation_sections(0..1, Some(bad), &[]), Err(EditDocumentError::InvalidRange));
            let slow = Presentation { autoshow: true, show_time: 601, ..stored };
            assert_eq!(document.set_presentation_sections(0..1, Some(slow), &[]), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
        }
    }
}
