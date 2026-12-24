//! 개요 번호 모양: the level marks of the outline numbering a document's sections share.

use super::preservation::doc_info_can_rebuild;
use super::EngineDocument;
use crate::{DocumentFormat, EditDocumentError};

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
    pub(crate) fn set_outline_scheme(&mut self, levels: &[(&str, u8); 7]) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if levels.iter().any(|(format, code)| {
            format.chars().count() > 500 || format.chars().any(char::is_control)
                || !LAID_OUT_FORMATS.contains(code)
        }) {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        let index = outline_index(document)?;
        if !doc_info_can_rebuild(document) || document.layout_profile().hwp3_native_layout() {
            return Err(unsupported);
        }
        let current = &document.doc_info.numberings[index];
        if levels.iter().enumerate().all(|(level, (format, code))| {
            current.level_formats[level] == *format && current.heads[level].number_format == *code
        }) {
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
                    definition.heads[level].attr = (definition.heads[level].attr & !(0x0f << 5)) | (u32::from(*code) << 5);
                }
                definition.raw_data = None;
                definition.raw_para_heads = None;
                definition.raw_para_heads_namespaces = None;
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
    use crate::{DocumentFormat, EditDocumentError, NewDocument, new_document, open_document};

    const ROMAN: [(&str, u8); 7] = [("^1.", 2), ("^2.", 4), ("^3.", 0), ("^4)", 5), ("(^5)", 0), ("(^6)", 5), ("^7", 1)];

    #[test]
    fn an_outline_scheme_is_set_once_and_survives_saving() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let seed = new_document(NewDocument::default()).unwrap();
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = document.outline_scheme().unwrap();
            assert_eq!(document.set_outline_scheme(&ROMAN), Ok(true), "{format:?}");
            assert_eq!(document.set_outline_scheme(&ROMAN), Ok(false), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let kept = reopened.outline_scheme().unwrap();
            assert_ne!(kept, before);
            for (level, (text, code)) in ROMAN.iter().enumerate() {
                assert_eq!((kept[level].0.as_str(), kept[level].1), (*text, *code), "{format:?} level {level}");
            }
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
                assert_eq!(document.set_outline_scheme(&levels), Ok(true), "{format:?} {levels:?}");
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
            assert_eq!(document.set_outline_scheme(&levels), Err(EditDocumentError::InvalidRange));
        }
        assert_eq!(document.outline_scheme().unwrap(), before);
    }
}
