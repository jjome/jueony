use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::{BodyCharacterFormat, BodyUnderline, CharacterFormat, FontWeight, FormatBodyText};

#[derive(PartialEq, Eq)]
pub(crate) struct BodyWeightContext {
    pub(crate) version: DocumentVersion,
    pub(crate) caret: TextPosition,
    pub(crate) anchor: TextPosition,
    pub(crate) scope: NextStyleScope,
    pub(crate) format: DocumentFormat,
}

impl BodyWeightContext {
    fn range(&self) -> TextRange {
        TextRange {
            paragraph: self.caret.paragraph,
            bytes: self.caret.byte.min(self.anchor.byte)..self.caret.byte.max(self.anchor.byte),
        }
    }
}

pub(crate) struct BodyWeightReview {
    owner: Arc<()>,
    context: BodyWeightContext,
    before: FontWeight,
    after: FontWeight,
}

impl BodyWeightReview {
    pub(crate) fn prepare(editor: &Jueony, context: BodyWeightContext, after: FontWeight) -> Result<Self, AgentEditError> {
        if context.scope.0.is_none() || context.caret == context.anchor || context.caret.paragraph != context.anchor.paragraph {
            return Err(AgentEditError::OutsideScope);
        }
        let range = context.range();
        if !editor.body_range_has_single_character_shape(context.version, range.clone()).map_err(document_error)? {
            return Err(AgentEditError::OutsideScope);
        }
        let start = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        let before = editor.body_character_format_at(context.version, start).map_err(document_error)?.weight;
        if before == after {
            return Err(AgentEditError::OutsideScope);
        }
        let review = Self { owner: editor.review_identity(), context, before, after };
        review.check(editor, &review.context)?;
        Ok(review)
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let range = self.context.range();
        let label = |weight| match weight {
            FontWeight::Bold => "굵게",
            FontWeight::Regular => "일반 굵기",
        };
        let target = format!("구역 {} · 문단 {} · 선택 범위 {}–{} (UTF-8 바이트)",
            range.paragraph.section + 1, range.paragraph.index + 1, range.bytes.start, range.bytes.end);
        AgentReviewText { before: format!("{target}\n{}", label(self.before)), after: format!("{target}\n{}", label(self.after)), changed: 1 }
    }

    pub(crate) fn check(&self, editor: &Jueony, context: &BodyWeightContext) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.context.version.document != context.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.context.version != context.version {
            return Err(AgentEditError::StaleRevision);
        }
        if self.context != *context {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_document_edit_policy(context.version).map_err(document_error)?;
        let range = context.range();
        for byte in [range.bytes.start, range.bytes.end] {
            editor.check_body_format_source(context.version, TextPosition { paragraph: range.paragraph, byte })
                .map_err(document_error)?;
        }
        verify_bound_source(editor, context.version)
    }

    pub(crate) fn apply(self, editor: &mut Jueony, context: BodyWeightContext) -> Result<DocumentVersion, AgentEditError> {
        self.check(editor, &context)?;
        let range = context.range();
        let text = editor.paragraph(context.version, range.paragraph).map_err(document_error)?.to_owned();
        let styles = |copy: &Jueony, version| -> Result<Vec<(BodyCharacterFormat, [u16; 7], BodyUnderline)>, AgentEditError> {
            if copy.paragraph(version, range.paragraph).map_err(document_error)? != text {
                return Err(AgentEditError::PreflightReadback);
            }
            text.char_indices().map(|(byte, _)| {
                let at = TextPosition { paragraph: range.paragraph, byte };
                Ok((copy.body_character_format_at(version, at).map_err(document_error)?,
                    copy.body_font_ids_at(version, at).map_err(document_error)?,
                    copy.body_underline_at(version, at).map_err(document_error)?))
            }).collect()
        };
        let before = styles(editor, context.version)?;
        let mut expected = before.clone();
        for ((byte, _), (style, _, _)) in text.char_indices().zip(&mut expected) {
            if range.bytes.contains(&byte) {
                if style.weight != self.before { return Err(AgentEditError::ChangedContext); }
                style.weight = self.after;
            }
        }
        let edit = |copy: &mut Jueony, version| {
            copy.set_body_character_format(FormatBodyText {
                version, range: range.clone(),
                format: CharacterFormat { weight: Some(self.after), slant: None },
            }).map_err(document_error)
        };
        preflight_document(editor, context.version, context.format, |copy, version| {
            let edited = edit(copy, version)?;
            if styles(copy, edited)? != expected { return Err(AgentEditError::PreflightReadback); }
            Ok(edited)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |original, old, copy, new| {
            verify_copy(original, old, copy, new)?;
            if styles(original, old)? != styles(copy, new)? { return Err(AgentEditError::PreflightReadback); }
            Ok(())
        })?;
        edit(editor, context.version)
    }
}
