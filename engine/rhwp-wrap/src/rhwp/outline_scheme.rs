//! 개요 번호 모양: the level marks of the outline numbering a document's sections share.

use super::preservation::doc_info_can_rebuild;
use super::EngineDocument;
use crate::{DocumentFormat, EditDocumentError};

/// 개요 번호 모양 as Hangul 2024 stores one (12-24): ten levels' text and number kind, 자동 내어 쓰기
/// for every level and each level's 본문과의 거리 in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutlineScheme<'a> {
    pub levels: [(&'a str, u8); 10],
    pub auto_indent: bool,
    pub text_offsets: [u8; 10],
}

impl<'a> OutlineScheme<'a> {
    /// Seven levels from 1, the last three blank, with Hangul's usual 자동 내어 쓰기 and distance.
    pub fn of_seven(levels: [(&'a str, u8); 7]) -> Self {
        Self { levels: std::array::from_fn(|level| levels.get(level).copied().unwrap_or(("", 0))), auto_indent: true, text_offsets: [50; 10] }
    }

    /// The ten levels as the engine's extension for both formats.
    fn heads_xml(&self) -> String {
        (0..10).map(|level| {
            let (text, code) = self.levels[level];
            let checkable = u8::from(code % 2 == 1);
            let attributes = format!(
                "start=\"1\" level=\"{}\" align=\"LEFT\" useInstWidth=\"1\" autoIndent=\"{}\" widthAdjust=\"0\" \
                 textOffsetType=\"PERCENT\" textOffset=\"{}\" numFormat=\"{}\" charPrIDRef=\"4294967295\" checkable=\"{checkable}\"",
                level + 1, u8::from(self.auto_indent), self.text_offsets[level], super::list_definition::FORMAT_NAMES[usize::from(code)],
            );
            if text.is_empty() {
                format!("<hh:paraHead {attributes}/>")
            } else {
                let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                format!("<hh:paraHead {attributes}>{text}</hh:paraHead>")
            }
        }).collect()
    }
}

/// The number format codes the engine lays out; any other code would be drawn as digits.
const LAID_OUT_FORMATS: [u8; 10] = [0, 1, 2, 3, 4, 5, 8, 10, 12, 13];

fn outline_index(document: &::rhwp::model::document::Document) -> Result<usize, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let first = document.sections.first().ok_or(unsupported)?.section_def.outline_numbering_id;
    if document.sections.iter().any(|section| section.section_def.outline_numbering_id != first) {
        return Err(unsupported);
    }
    let index = usize::from(first.checked_sub(1).ok_or(unsupported)?);
    if index >= document.doc_info.numberings.len() {
        return Err(unsupported);
    }
    Ok(index)
}

impl EngineDocument {
    /// Each outline level's format string (`^1.`, `(^3)`) with its number format code.
    pub(crate) fn outline_scheme(&self) -> Result<[(String, u8); 7], EditDocumentError> {
        let document = self.core.document();
        let definition = &document.doc_info.numberings[outline_index(document)?];
        Ok(std::array::from_fn(|level| (definition.level_formats[level].clone(), definition.heads[level].number_format)))
    }

    /// Gives every outline level a new mark and lays the document out again. The change is
    /// kept only when the document still saves in its own format with the same marks.
    pub(crate) fn set_outline_scheme(&mut self, scheme: &OutlineScheme<'_>) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let levels: [(&str, u8); 7] = std::array::from_fn(|level| scheme.levels[level]);
        // Levels 8 to 10 are stored but not laid out by the engine, so any of Hangul's kinds goes there.
        if scheme.levels.iter().any(|(format, code)| {
            format.chars().count() > 500 || format.chars().any(char::is_control) || *code >= super::list_definition::NUMBER_FORMAT_COUNT
        }) || scheme.text_offsets.iter().any(|offset| *offset > 100) || levels.iter().any(|(_, code)| !LAID_OUT_FORMATS.contains(code)) {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        let index = outline_index(document)?;
        if !doc_info_can_rebuild(document) || document.layout_profile().hwp3_native_layout() {
            return Err(unsupported);
        }
        // Documents before 5.1 have no room for levels 8 to 10.
        let extension = self.stores_extended_numbering_levels().then(|| scheme.heads_xml());
        let indent_bit = u32::from(scheme.auto_indent) << 3;
        let offsets = scheme.text_offsets;
        let current = &document.doc_info.numberings[index];
        if levels.iter().enumerate().all(|(level, (format, code))| {
            current.level_formats[level] == *format && current.heads[level].number_format == *code
                && current.heads[level].attr & (1 << 3) == indent_bit && current.heads[level].text_distance == i16::from(offsets[level])
        }) && (extension.is_none() || current.raw_para_heads == extension) {
            return Ok(false);
        }
        let wanted: [(String, u8); 7] = std::array::from_fn(|level| (levels[level].0.to_owned(), levels[level].1));
        let format = self.opened_format;
        self.atomic_edit(move |core| {
            let failed = EditDocumentError::EditFailed;
            {
                let resources = &mut core.document_mut().doc_info;
                let definition = resources.numberings.get_mut(index).ok_or(failed)?;
                for (level, (text, code)) in wanted.iter().enumerate() {
                    definition.level_formats[level] = text.clone();
                    definition.heads[level].number_format = *code;
                    definition.heads[level].attr = (definition.heads[level].attr & !((0x0f << 5) | (1 << 3))) | (u32::from(*code) << 5) | indent_bit;
                    definition.heads[level].text_distance = i16::from(offsets[level]);
                }
                definition.raw_data = None;
                definition.raw_para_heads_namespaces = extension.is_some()
                    .then(|| vec![("hh".to_owned(), "http://www.hancom.co.kr/hwpml/2011/head".to_owned())]);
                definition.raw_para_heads = extension;
                resources.raw_stream_dirty = true;
            }
            // An empty section request resolves the styles again and lays every page out.
            core.set_section_def_all_native("{}").map_err(|_| failed)?;
            let saved = match format {
                Some(DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
                _ => core.export_hwp_with_adapter_snapshot_with_report(),
            }.map_err(|_| unsupported)?;
            if !saved.content_loss().is_empty() {
                return Err(unsupported);
            }
            let reopened = Self::open(&saved.into_bytes()).map_err(|_| unsupported)?;
            let kept = reopened.core.document().doc_info.numberings.get(index).ok_or(unsupported)?;
            if wanted.iter().enumerate().any(|(level, (text, code))| {
                kept.level_formats[level] != *text || kept.heads[level].number_format != *code
            }) {
                return Err(unsupported);
            }
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::OutlineScheme;
    use crate::{DocumentFormat, EditDocumentError, NewDocument, new_document, open_document};

    const ROMAN: [(&str, u8); 7] = [("^1.", 2), ("^2.", 4), ("^3.", 0), ("^4)", 5), ("(^5)", 0), ("(^6)", 5), ("^7", 1)];

    #[test]
    fn an_outline_scheme_is_set_once_and_survives_saving() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let seed = new_document(NewDocument::default()).unwrap();
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = document.outline_scheme().unwrap();
            assert_eq!(document.set_outline_scheme(&OutlineScheme::of_seven(ROMAN)), Ok(true), "{format:?}");
            assert_eq!(document.set_outline_scheme(&OutlineScheme::of_seven(ROMAN)), Ok(false), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let kept = reopened.outline_scheme().unwrap();
            assert_ne!(kept, before);
            for (level, (text, code)) in ROMAN.iter().enumerate() {
                assert_eq!((kept[level].0.as_str(), kept[level].1), (*text, *code), "{format:?} level {level}");
            }
        }
    }

    /// Hangul 2024's 공문서 scheme, as its own dialog stores it (12-24): ten levels, no 자동 내어 쓰기.
    #[test]
    fn a_whole_scheme_is_stored_as_hangul_stores_it() {
        let hangul = r#"<hh:paraHead start="1" level="1" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="DIGIT" charPrIDRef="4294967295" checkable="0">^1.</hh:paraHead><hh:paraHead start="1" level="2" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="HANGUL_SYLLABLE" charPrIDRef="4294967295" checkable="0">^2.</hh:paraHead><hh:paraHead start="1" level="3" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="DIGIT" charPrIDRef="4294967295" checkable="0">^3)</hh:paraHead><hh:paraHead start="1" level="4" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="HANGUL_SYLLABLE" charPrIDRef="4294967295" checkable="0">^4)</hh:paraHead><hh:paraHead start="1" level="5" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="DIGIT" charPrIDRef="4294967295" checkable="0">(^5)</hh:paraHead><hh:paraHead start="1" level="6" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="HANGUL_SYLLABLE" charPrIDRef="4294967295" checkable="0">(^6)</hh:paraHead><hh:paraHead start="1" level="7" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="CIRCLED_DIGIT" charPrIDRef="4294967295" checkable="1">^7</hh:paraHead><hh:paraHead start="1" level="8" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="CIRCLED_HANGUL_SYLLABLE" charPrIDRef="4294967295" checkable="1">^8</hh:paraHead><hh:paraHead start="1" level="9" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="DIGIT" charPrIDRef="4294967295" checkable="0"/><hh:paraHead start="1" level="10" align="LEFT" useInstWidth="1" autoIndent="0" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="DIGIT" charPrIDRef="4294967295" checkable="0"/>"#;
        let scheme = OutlineScheme {
            levels: [("^1.", 0), ("^2.", 8), ("^3)", 0), ("^4)", 8), ("(^5)", 0), ("(^6)", 8), ("^7", 1), ("^8", 9), ("", 0), ("", 0)],
            auto_indent: false,
            text_offsets: [50; 10],
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let seed = new_document(NewDocument::default()).unwrap();
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(document.set_outline_scheme(&scheme), Ok(true), "{format:?}");
            assert_eq!(document.set_outline_scheme(&scheme), Ok(false), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let kept = &reopened.inner.core.document().doc_info.numberings[0];
            // Read back from HWP, an empty level is spelled with a closing tag.
            let stored = kept.raw_para_heads.as_deref().map(|heads| heads.replace("></hh:paraHead>", "/>"));
            assert_eq!(stored.as_deref(), Some(hangul), "{format:?}");
            assert!(kept.heads.iter().all(|head| head.attr & (1 << 3) == 0), "{format:?}");
        }
    }

    #[test]
    fn fixed_and_empty_marks_survive_saving() {
        // Hangul 2024's own marks for these two schemes (12-24).
        let bullets: [(&str, u8); 7] = [("\u{F06C}", 0), ("\u{F06E}", 0), ("▶", 0), ("\u{F09F}", 0), ("\u{F0A7}", 0), ("\u{25B8}", 0), ("-", 0)];
        let none: [(&str, u8); 7] = [("", 0); 7];
        let chapters: [(&str, u8); 7] = [("제^1장", 0), ("제^2절", 0), ("제^3항", 0), ("-", 0), ("", 0), ("", 0), ("", 0)];
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for levels in [bullets, chapters, none] {
                let seed = new_document(NewDocument::default()).unwrap();
                let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
                assert_eq!(document.set_outline_scheme(&OutlineScheme::of_seven(levels)), Ok(true), "{format:?} {levels:?}");
                let kept = open_document(&document.encode(format).unwrap()).unwrap().outline_scheme().unwrap();
                for (level, (text, code)) in levels.iter().enumerate() {
                    assert_eq!((kept[level].0.as_str(), kept[level].1), (*text, *code), "{format:?} level {level}");
                }
            }
        }
    }

    #[test]
    fn marks_the_engine_cannot_number_are_refused() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let before = document.outline_scheme().unwrap();
        let mut empty = ROMAN;
        empty[2].0 = "^3\u{7}";
        let mut unknown = ROMAN;
        unknown[0].1 = 7;
        for levels in [empty, unknown] {
            assert_eq!(document.set_outline_scheme(&OutlineScheme::of_seven(levels)), Err(EditDocumentError::InvalidRange));
        }
        assert_eq!(document.outline_scheme().unwrap(), before);
    }
}
