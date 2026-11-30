//! Wrapper calls that the host, the services and app modules used to make directly.
//!
//! Each entry takes and returns Jueony values, so its caller no longer names a wrapper type.
//! Translation helpers stay private to the adapter in the parent module.

use super::*;

/// A blank document that only resolves new-document defaults: its paper and its font declarations.
pub(crate) struct BlankTemplate(Document);

// The profile settings that read the template's fonts are built for Windows only.
#[cfg_attr(not(windows), allow(dead_code))]
impl BlankTemplate {
    /// The unmodified blank template of this build.
    pub(crate) fn new() -> Result<Self, DocumentError> {
        rhwp_wrap::new_document(NewDocument::default()).map(Self).map_err(|_| DocumentError::EngineFailure)
    }

    /// The blank template with optional paper and template font IDs applied.
    /// Defaults the template cannot take are an invalid range, as for an edit.
    pub(crate) fn with_defaults(
        paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>,
    ) -> Result<Self, DocumentError> {
        rhwp_wrap::new_document_with_defaults(paper.map(engine_page_setup), font_ids)
            .map(Self)
            .map_err(|_| DocumentError::InvalidRange)
    }

    /// Font IDs at the start of the first body paragraph, in the template's native language order.
    pub(crate) fn body_font_ids(&self) -> Result<[u16; 7], DocumentError> {
        let start = rhwp_wrap::TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        self.0.body_font_ids_at(start).map_err(character_query_error)
    }

    /// Declared faces of one language slot as stored ID and name pairs.
    pub(crate) fn font_declarations(&self, language: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        self.0.font_declarations(language).map_err(edit_error)
    }

    /// Hands the prepared blank document to the editing service as a new engine document.
    pub(crate) fn into_document(self) -> Document {
        self.0
    }
}

#[cfg(windows)]
impl RhwpWrap {
    /// A detached HWPX review copy with one blank direct story in its second section.
    /// None when the saved source lies outside the scoped writer's input contract.
    pub(crate) fn encode_blank_story_review_copy(
        source: &[u8], kind: HeaderFooterKind,
    ) -> Result<Option<Vec<u8>>, DocumentError> {
        rhwp_wrap::encode_blank_story_review_copy(source, engine_story_kind(kind))
            .map_err(|_| DocumentError::EngineFailure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_template_reports_fonts_and_rejects_defaults_it_cannot_take() {
        let blank = BlankTemplate::new().unwrap();
        let template = blank.body_font_ids().unwrap();
        for (language, id) in template.into_iter().enumerate() {
            let declared = blank.font_declarations(language).unwrap();
            assert!(declared.iter().any(|(candidate, _)| *candidate == id), "language {language}");
        }
        assert!(blank.font_declarations(7).is_err());

        let same = BlankTemplate::with_defaults(None, Some(template)).unwrap();
        assert_eq!(same.body_font_ids().unwrap(), template);
        assert!(matches!(BlankTemplate::with_defaults(None, Some([u16::MAX; 7])), Err(DocumentError::InvalidRange)));
        let document = BlankTemplate::with_defaults(None, None).unwrap().into_document();
        assert_eq!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "");
    }
}
