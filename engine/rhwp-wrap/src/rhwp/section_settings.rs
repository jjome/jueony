//! 구역 설정 (한글 Ctrl+N,G): 한 구역의 시작 쪽 번호, 그림·표·수식 시작 번호, 첫 쪽 감추기,
//! 빈 줄 감추기와 단 사이 간격.
//!
//! 엔진의 `set_section_def_native`가 값을 바꾸고, 결과 구역 모델을 예상과 비교한 뒤 HWP와
//! HWPX로 저장해 다시 열었을 때도 같은 값인지 확인한다. 어느 하나라도 어긋나면 편집 전
//! 체크포인트로 되돌린다. 기본 탭 간격은 `section_tabs`가 따로 맡는다.

use ::rhwp::model::{control::Control, document::{Section, SectionDef}, raw_provenance::{record_digest, section_model_digest}};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::EngineDocument;
use crate::{DocumentFormat, EditDocumentError, PageLength};

/// 구역 첫 쪽의 쪽 번호를 어떻게 매기는지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionPageStart {
    /// 앞 구역에 이어서.
    Continue,
    /// 다음 홀수 번호에서 시작한다.
    Odd,
    /// 다음 짝수 번호에서 시작한다.
    Even,
    /// 사용자가 정한 번호(1–65535)에서 시작한다.
    Number(u16),
}

/// 구역 설정 창이 다루는 한 구역의 속성.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionSettings {
    pub page_start: SectionPageStart,
    /// 그림 시작 번호. 0이면 앞 구역에 이어서 매긴다.
    pub picture_start: u16,
    /// 표 시작 번호. 0이면 이어서.
    pub table_start: u16,
    /// 수식 시작 번호. 0이면 이어서.
    pub equation_start: u16,
    /// 구역 첫 쪽에만 머리말을 감춘다.
    pub hide_first_header: bool,
    /// 구역 첫 쪽에만 꼬리말을 감춘다.
    pub hide_first_footer: bool,
    /// 구역 첫 쪽에만 바탕쪽을 감춘다.
    pub hide_first_master_page: bool,
    /// 구역 첫 쪽에만 쪽 테두리를 감춘다.
    pub hide_first_border: bool,
    /// 구역 첫 쪽에만 쪽 배경을 감춘다.
    pub hide_first_fill: bool,
    /// 쪽 머리의 빈 줄 두 개까지를 감춘다.
    pub hide_empty_lines: bool,
    /// 단 설정 나누기로 바뀐 단 영역 사이의 간격(HWPUNIT, 0–32767).
    pub column_spacing: PageLength,
}

fn read_settings(definition: &SectionDef) -> Result<SectionSettings, EditDocumentError> {
    let page_start = match (definition.page_num, definition.page_num_type) {
        (0, 0) => SectionPageStart::Continue,
        (0, 1) => SectionPageStart::Odd,
        (0, 2) => SectionPageStart::Even,
        (number, 0) => SectionPageStart::Number(number),
        _ => return Err(EditDocumentError::UnsupportedContent),
    };
    let column_spacing = u32::try_from(definition.column_spacing).map_err(|_| EditDocumentError::UnsupportedContent)?;
    Ok(SectionSettings {
        page_start,
        picture_start: definition.picture_num,
        table_start: definition.table_num,
        equation_start: definition.equation_num,
        hide_first_header: definition.hide_header,
        hide_first_footer: definition.hide_footer,
        hide_first_master_page: definition.hide_master_page,
        hide_first_border: definition.hide_border,
        hide_first_fill: definition.hide_fill,
        hide_empty_lines: definition.hide_empty_line,
        column_spacing: PageLength(column_spacing),
    })
}

/// 엔진이 `apply_section_def_json`에서 하는 것과 같게 값과 속성 비트를 바꾼다.
fn write_settings(definition: &mut SectionDef, settings: SectionSettings) {
    let (page_num, page_num_type) = match settings.page_start {
        SectionPageStart::Continue => (0, 0),
        SectionPageStart::Odd => (0, 1),
        SectionPageStart::Even => (0, 2),
        SectionPageStart::Number(number) => (number, 0),
    };
    definition.page_num = page_num;
    definition.page_num_type = page_num_type;
    definition.picture_num = settings.picture_start;
    definition.table_num = settings.table_start;
    definition.equation_num = settings.equation_start;
    definition.column_spacing = settings.column_spacing.0 as i16;
    definition.hide_header = settings.hide_first_header;
    definition.hide_footer = settings.hide_first_footer;
    definition.hide_master_page = settings.hide_first_master_page;
    definition.hide_border = settings.hide_first_border;
    definition.hide_fill = settings.hide_first_fill;
    definition.hide_empty_line = settings.hide_empty_lines;
    for (mask, value) in [
        (0x0001, settings.hide_first_header), (0x0002, settings.hide_first_footer),
        (0x0004, settings.hide_first_master_page), (0x0008, settings.hide_first_border),
        (0x0010, settings.hide_first_fill), (0x0008_0000, settings.hide_empty_lines),
    ] {
        if value { definition.flags |= mask } else { definition.flags &= !mask }
    }
    definition.flags = (definition.flags & !0x0030_0000) | ((u32::from(page_num_type) & 0x03) << 20);
}

fn settings_json(settings: SectionSettings) -> String {
    let (page_num, page_num_type) = match settings.page_start {
        SectionPageStart::Continue => (0, 0),
        SectionPageStart::Odd => (0, 1),
        SectionPageStart::Even => (0, 2),
        SectionPageStart::Number(number) => (number, 0),
    };
    format!(
        concat!(
            r#"{{"pageNum":{},"pageNumType":{},"pictureNum":{},"tableNum":{},"equationNum":{},"columnSpacing":{},"#,
            r#""hideHeader":{},"hideFooter":{},"hideMasterPage":{},"hideBorder":{},"hideFill":{},"hideEmptyLine":{}}}"#,
        ),
        page_num, page_num_type, settings.picture_start, settings.table_start, settings.equation_start,
        settings.column_spacing.0, settings.hide_first_header, settings.hide_first_footer,
        settings.hide_first_master_page, settings.hide_first_border, settings.hide_first_fill, settings.hide_empty_lines,
    )
}

/// 줄 배치 캐시를 뺀 구역 모델이 예상과 같은지. 빈 줄 감추기는 쪽 배치를 다시 하므로 캐시는
/// 실제 것을 쓴다. `matches_updated_section`과 달리 캐시가 없는 문단(해결되지 않은 탭 옆처럼
/// 저장본에 캐시를 두지 않는 문단)도 받아들인다: 구역 설정은 줄을 다시 접지 않는다.
fn matches_without_line_caches(mut expected: Section, actual: &Section) -> bool {
    if expected.paragraphs.len() != actual.paragraphs.len() {
        return false;
    }
    for (expected, actual) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
        expected.line_segs.clone_from(&actual.line_segs);
        expected.layout_only_fill_lines = actual.layout_only_fill_lines;
        expected.hwpx_axis_shift = actual.hwpx_axis_shift;
    }
    section_model_digest(&expected) == section_model_digest(actual)
}

/// 구역 머리 문단의 구역 정의 제어 하나. 모델의 구역 정의와 같은 기록이어야 한다.
fn single_owner(section: &mut Section) -> Option<&mut SectionDef> {
    let definition = record_digest(&section.section_def);
    let mut owners = section.paragraphs.iter_mut().enumerate().flat_map(|(index, paragraph)| {
        paragraph.controls.iter_mut().filter_map(move |control| match control {
            Control::SectionDef(owner) => Some((index, owner)),
            _ => None,
        })
    });
    let (0, owner) = owners.next()? else { return None };
    if owners.next().is_some() || record_digest(owner.as_ref()) != definition {
        return None;
    }
    Some(owner.as_mut())
}

impl EngineDocument {
    pub(crate) fn section_settings(&self, index: usize) -> Result<SectionSettings, EditDocumentError> {
        let section = self.core.document().sections.get(index).ok_or(EditDocumentError::ParagraphNotFound)?;
        read_settings(&section.section_def)
    }

    /// 구역 `index`에 설정을 쓴다. 바뀐 것이 없으면 `Ok(false)`.
    pub(crate) fn set_section_settings(&mut self, index: usize, settings: SectionSettings) -> Result<bool, EditDocumentError> {
        self.set_section_settings_with(index, settings, |core, index, json| {
            core.set_section_def_native(index, json).map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn set_section_settings_with(
        &mut self, index: usize, settings: SectionSettings,
        apply: impl FnOnce(&mut ::rhwp::DocumentCore, usize, &str) -> Result<(), EditDocumentError>,
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let current = self.section_settings(index)?;
        if settings.column_spacing.0 > i16::MAX as u32
            || matches!(settings.page_start, SectionPageStart::Number(0))
        {
            return Err(InvalidRange);
        }
        if current == settings {
            return Ok(false);
        }
        let document = self.core.document();
        let original = &document.sections[index];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(UnsupportedContent);
        }
        write_settings(single_owner(&mut expected).ok_or(UnsupportedContent)?, settings);
        write_settings(&mut expected.section_def, settings);
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let formats = match self.opened_format {
            Some(format) => vec![format],
            None => vec![DocumentFormat::Hwp, DocumentFormat::Hwpx],
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let json = settings_json(settings);
        let result = apply(&mut self.core, index, &json).and_then(|()| {
            let document = self.core.document();
            let actual = document.sections.get(index).ok_or(EditFailed)?;
            if !matches_without_line_caches(expected, actual)
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != resources
                || self.section_settings(index)? != settings
            {
                return Err(EditFailed);
            }
            for format in formats {
                let bytes = self.encode(format).map_err(|_| EditFailed)?;
                let reopened = EngineDocument::open(&bytes).map_err(|_| EditFailed)?;
                if reopened.section_settings(index)? != settings
                    || reopened.core.document().sections.len() != self.core.document().sections.len()
                {
                    return Err(EditFailed);
                }
            }
            Ok(())
        });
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

    fn edited() -> SectionSettings {
        SectionSettings {
            page_start: SectionPageStart::Number(5),
            picture_start: 3,
            table_start: 2,
            equation_start: 7,
            hide_first_header: true,
            hide_first_footer: false,
            hide_first_master_page: true,
            hide_first_border: true,
            hide_first_fill: false,
            hide_empty_lines: true,
            column_spacing: PageLength(1700),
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
    fn section_settings_survive_both_formats_and_leave_the_neighbor_alone() {
        let source = two_sections();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let neighbor = document.section_settings(1).unwrap();
            let current = document.section_settings(0).unwrap();
            assert_eq!(current.page_start, SectionPageStart::Continue, "{format:?}");
            assert_eq!(document.set_section_settings(0, current), Ok(false));
            let settings = edited();
            assert_eq!(document.set_section_settings(0, settings), Ok(true), "{format:?}");
            assert_eq!(document.section_settings(0), Ok(settings));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_settings(0), Ok(settings), "{format:?}");
            assert_eq!(reopened.section_settings(1), Ok(neighbor), "{format:?}");
            for start in [SectionPageStart::Odd, SectionPageStart::Even, SectionPageStart::Continue] {
                let next = SectionSettings { page_start: start, ..settings };
                assert_eq!(document.set_section_settings(0, next), Ok(true), "{format:?} {start:?}");
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.section_settings(0), Ok(next), "{format:?} {start:?}");
            }
        }
    }

    /// A paragraph beside an unresolved tab is saved without a line cache; changing the section's
    /// settings must still be accepted there.
    #[test]
    fn section_settings_accept_paragraphs_saved_without_a_line_cache() {
        let fixture = include_bytes!("../../../../apps/editor-native/tests/fixtures/section-default-tabs.hwpx");
        let seed = open_document(fixture).unwrap();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let base = document.section_settings(0).unwrap();
            let settings = SectionSettings { page_start: SectionPageStart::Number(3), hide_empty_lines: true, ..base };
            assert_eq!(document.set_section_settings(0, settings), Ok(true), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_settings(0), Ok(settings), "{format:?}");
        }
    }

    #[test]
    fn section_settings_refuse_bad_values_and_roll_back_unexpected_edits() {
        let source = two_sections();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let base = document.section_settings(0).unwrap();
            let zero = SectionSettings { page_start: SectionPageStart::Number(0), ..base };
            assert_eq!(document.set_section_settings(0, zero), Err(EditDocumentError::InvalidRange));
            let wide = SectionSettings { column_spacing: PageLength(40_000), ..base };
            assert_eq!(document.set_section_settings(0, wide), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.set_section_settings(9, base), Err(EditDocumentError::ParagraphNotFound));
            // 엔진이 다른 구역까지 바꾸면 편집 전으로 되돌린다.
            assert_eq!(document.inner.set_section_settings_with(0, edited(), |core, index, json| {
                core.set_section_def_native(index, json).unwrap();
                core.insert_text_native(1, 0, 0, "뜻밖 ").unwrap();
                Ok(())
            }), Err(EditDocumentError::EditFailed));
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
            assert_eq!(document.section_settings(0), Ok(base));
        }
    }
}
