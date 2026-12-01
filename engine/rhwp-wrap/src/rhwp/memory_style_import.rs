//! N013: importing portable styles into a document created in memory.
//!
//! An import is normally proved by saving the planned document in its file's
//! format, reopening it and comparing the model. A document created in memory is
//! the engine's blank template plus edits and has no file form yet, so that
//! comparison cannot hold for it: the reopened copy rebuilds caches, streams and
//! records that only the in-memory model carries (an HWPX check of the live model
//! always failed with `EditFailed`). Either format may be chosen at the first
//! save, so the package is imported into an HWP and an HWPX copy of this revision,
//! each with that format's own proof, and both copies must append the same style
//! records and nothing else. The live document appends those records, and its own
//! HWP and HWPX saves must read them back the same before the edit is kept.
//!
//! Each refusal prints the step and the underlying engine error to stderr, so a
//! failing run shows more than the mapped error.

use ::rhwp::model::{document::Document as EngineModel, raw_provenance::section_model_digest, style::Style};

use super::EngineDocument;
use crate::{DocumentFormat, EditDocumentError, PortableStylePackage};

type Signature = (String, String, u8, u8, i16, u16, u16, bool);

/// What both formats keep of a style declaration. The HWP writer stores language 0 as 1042.
fn style_signature(style: &Style) -> Signature {
    let language = if style.lang_id == 0 { 1042 } else { style.lang_id };
    (
        style.local_name.clone(), style.english_name.clone(), style.style_type, style.next_style_id,
        language, style.para_shape_id, style.char_shape_id, style.lock_form,
    )
}

/// The DocInfo lists other than the styles; the import must not append to them.
fn resource_counts(model: &EngineModel) -> [usize; 8] {
    let info = &model.doc_info;
    [
        info.char_shapes.len(), info.para_shapes.len(), info.border_fills.len(), info.tab_defs.len(),
        info.numberings.len(), info.bullets.len(), info.font_faces.iter().map(|faces| faces.len()).sum(),
        info.bin_data_list.len(),
    ]
}

fn report(step: &str, detail: impl std::fmt::Debug) {
    eprintln!("[rhwp-wrap N013] import into a document created in memory: {step}: {detail:?}");
}

impl EngineDocument {
    /// Imports a portable package into a document created in memory and never
    /// opened from a file, as one edit. See the module comment for the proof.
    pub(crate) fn import_portable_styles_in_memory(
        &mut self, package: &PortableStylePackage,
    ) -> Result<Vec<u8>, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        if self.opened_format.is_some() {
            report("refused", "the document was opened from a file; use its own format");
            return Err(unsupported);
        }
        let live = self.core.document();
        let first = live.doc_info.styles.len();
        let (para_shapes, char_shapes) = (live.doc_info.para_shapes.len(), live.doc_info.char_shapes.len());

        let mut proved: Option<(Vec<u8>, Vec<Style>)> = None;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = self.encode(format).map_err(|error| {
                report(&format!("{format:?} copy encode"), error);
                unsupported
            })?;
            let mut copy = crate::open_document(&bytes).map_err(|error| {
                report(&format!("{format:?} copy open"), error);
                unsupported
            })?;
            let before = copy.inner.core.document();
            let (copy_first, counts) = (before.doc_info.styles.len(), resource_counts(before));
            let ids = copy.import_portable_styles_with_validation_format(package, Some(format)).map_err(|error| {
                report(&format!("{format:?} copy import"), error);
                error
            })?;
            let model = copy.inner.core.document();
            let styles = &model.doc_info.styles;
            let expected_ids = (first..first + ids.len()).map(u8::try_from)
                .collect::<Result<Vec<_>, _>>().map_err(|_| unsupported)?;
            if copy_first != first || ids != expected_ids || styles.len() != first + ids.len()
                || resource_counts(model) != counts
            {
                report(&format!("{format:?} copy appended more than styles"), (copy_first, &ids, styles.len()));
                return Err(unsupported);
            }
            let records: Vec<Style> = styles[first..].iter().map(|style| {
                let mut style = style.clone();
                style.raw_data = None;
                style
            }).collect();
            if records.iter().any(|style| {
                usize::from(style.para_shape_id) >= para_shapes || usize::from(style.char_shape_id) >= char_shapes
            }) {
                report(&format!("{format:?} copy bound a shape the live document lacks"), &ids);
                return Err(unsupported);
            }
            proved = match proved.take() {
                None => Some((ids, records)),
                Some((known_ids, known)) => {
                    if known_ids != ids || known.iter().map(style_signature).ne(records.iter().map(style_signature)) {
                        report("HWP and HWPX copies appended different styles", (&known_ids, &ids));
                        return Err(unsupported);
                    }
                    Some((known_ids, known))
                }
            };
        }
        let (ids, records) = proved.ok_or(unsupported)?;
        let expected: Vec<Signature> = records.iter().map(style_signature).collect();
        let mut planned = self.core.document().clone();
        planned.doc_info.styles.extend(records);
        planned.doc_info.raw_stream_dirty = true;
        let sections: Vec<[u8; 32]> = planned.sections.iter().map(section_model_digest).collect();

        self.atomic_edit(move |core| {
            core.set_document(planned);
            let appended = |model: &EngineModel| {
                let styles = &model.doc_info.styles;
                styles.len() == first + ids.len() && styles[first..].iter().map(style_signature).eq(expected.iter().cloned())
            };
            let actual = core.document();
            if !appended(actual) || !actual.sections.iter().map(section_model_digest).eq(sections.iter().copied()) {
                report("live document after the edit", "styles or sections differ from the plan");
                return Err(failed);
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let saved = match format {
                    DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                    DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
                }.map_err(|error| {
                    report(&format!("live {format:?} save"), error);
                    unsupported
                })?;
                if !saved.content_loss().is_empty() {
                    report(&format!("live {format:?} save"), "content loss");
                    return Err(unsupported);
                }
                let reopened = Self::open(&saved.into_bytes()).map_err(|error| {
                    report(&format!("live {format:?} reopen"), error);
                    unsupported
                })?;
                if !appended(reopened.core.document()) {
                    report(&format!("live {format:?} save"), "the reopened styles differ from the copies");
                    return Err(failed);
                }
            }
            Ok(ids)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument,
        TextRange,
    };

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const NAME: &str = "N013 기관 제목";
    const TEXT: &str = "저장 전🙂본문";

    /// A one-style package exported from an HWPX copy of a new document.
    fn package() -> crate::PortableStylePackage {
        let mut author = new_document(NewDocument::default()).unwrap();
        let style = author.create_paragraph_style(0, NAME).unwrap();
        let author = open_document(&author.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let package: serde_json::Value = serde_json::from_slice(
            &author.inner.export_portable_paragraph_styles(&[style], false, None).unwrap(),
        ).unwrap();
        let style = &package["styles"][0];
        crate::PortableStylePackage::Paragraphs(vec![crate::PortableParagraphStyleEntry {
            definition: crate::PortableParagraphStyleDefinition {
                name: NAME.into(),
                english_name: style["englishName"].as_str().unwrap_or("").to_owned(),
                paragraph: style["para"].clone(),
                character: style["char"].clone(),
            },
            next_package_index: 0,
        }])
    }

    #[test]
    fn n013_in_memory_import_holds_for_both_first_saves() {
        let package = package();
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let first = document.inner.core.document().doc_info.styles.len();
        let checkpoint = document.checkpoint().unwrap();
        let ids = document.import_portable_styles_before_first_save(&package)
            .unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(ids, vec![u8::try_from(first).unwrap()]);
        assert!(document.paragraph_style_declarations().contains(&(ids[0], NAME.into())));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.paragraph_style_declarations().contains(&(ids[0], NAME.into())), "{format:?}");
            assert_eq!(reopened.paragraph_text(BODY), Ok(TEXT), "{format:?}");
        }
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(document.inner.core.document().doc_info.styles.len(), first, "one edit");

        // A document opened from a file proves the import in its own format.
        let mut opened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(opened.import_portable_styles_before_first_save(&package), Err(EditDocumentError::UnsupportedContent));
    }
}
