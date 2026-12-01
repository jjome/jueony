use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::{BodyCharacterFormat, BodyUnderline, CharacterFormat, EditReceipt, FontSlant, FontWeight, FormatBodyText, Paragraph};

#[derive(Clone, Copy, PartialEq, Eq)]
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

#[derive(Clone, Copy)]
pub(crate) enum BodyFormatChoice {
    Weight(FontWeight),
    Slant(FontSlant),
    WeightAndSlant(FontWeight, FontSlant),
    Underline(bool),
    Size(i32),
    Strike(bool),
    Color([u8; 3]),
    Font { language: usize, id: u16 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CharacterReadback {
    format: BodyCharacterFormat,
    fonts: [u16; 7],
    underline: BodyUnderline,
    size: i32,
    strike: Option<bool>,
    color: [u8; 4],
}

impl CharacterReadback {
    fn read(editor: &Jueony, version: DocumentVersion, at: TextPosition) -> Result<Self, AgentEditError> {
        Ok(Self {
            format: editor.body_character_format_at(version, at).map_err(document_error)?,
            fonts: editor.body_font_ids_at(version, at).map_err(document_error)?,
            underline: editor.body_underline_at(version, at).map_err(document_error)?,
            size: editor.body_font_size_at(version, at).map_err(document_error)?,
            strike: editor.body_strike_at(version, at).map_err(document_error)?,
            color: editor.body_text_color_at(version, at).map_err(document_error)?,
        })
    }
}

impl BodyFormatChoice {
    fn apply_to(self, mut state: CharacterReadback) -> CharacterReadback {
        match self {
            Self::Weight(weight) => state.format.weight = weight,
            Self::Slant(slant) => state.format.slant = slant,
            Self::WeightAndSlant(weight, slant) => state.format = BodyCharacterFormat { weight, slant },
            Self::Underline(enabled) => state.underline = if enabled { BodyUnderline::Single } else { BodyUnderline::Off },
            Self::Size(size) => state.size = size,
            Self::Strike(enabled) => state.strike = Some(enabled),
            Self::Color([red, green, blue]) => state.color = [red, green, blue, 0],
            Self::Font { language, id } => state.fonts[language] = id,
        }
        state
    }

    fn label(self, editor: &Jueony, version: DocumentVersion, state: CharacterReadback) -> Result<String, AgentEditError> {
        Ok(match self {
            Self::Weight(_) => match state.format.weight {
                FontWeight::Bold => "굵게".into(),
                FontWeight::Regular => "일반 굵기".into(),
            },
            Self::Slant(_) => match state.format.slant {
                FontSlant::Italic => "기울임".into(),
                FontSlant::Upright => "일반 기울기".into(),
            },
            Self::WeightAndSlant(weight, slant) => format!("{}, {}",
                Self::Weight(weight).label(editor, version, state)?,
                Self::Slant(slant).label(editor, version, state)?),
            Self::Underline(_) => match state.underline {
                BodyUnderline::Off => "밑줄 없음".into(),
                BodyUnderline::Single => "단일 밑줄".into(),
                BodyUnderline::Other => return Err(AgentEditError::OutsideScope),
            },
            Self::Strike(_) => match state.strike {
                Some(true) => "단일 취소선".into(),
                Some(false) => "취소선 없음".into(),
                None => return Err(AgentEditError::OutsideScope),
            },
            Self::Color(_) => {
                let [red, green, blue, reserved] = state.color;
                if reserved != 0 || state.strike.is_none() {
                    return Err(AgentEditError::OutsideScope);
                }
                format!("#{red:02X}{green:02X}{blue:02X}")
            }
            Self::Size(_) => format!("{}.{:02} pt", state.size / 100, state.size % 100),
            Self::Font { language, .. } => {
                let name = editor.font_declarations(version, language).map_err(document_error)?
                    .into_iter().find(|(id, _)| *id == state.fonts[language])
                    .ok_or(AgentEditError::OutsideScope)?.1;
                format!("언어 슬롯 {} · 글꼴 {} · ID {}", language + 1, name, state.fonts[language])
            }
        })
    }
}

pub(crate) struct BodyWeightReview {
    owner: Arc<()>,
    context: BodyWeightContext,
    choice: BodyFormatChoice,
    before: CharacterReadback,
    before_label: String,
    after_label: String,
}

impl BodyWeightReview {
    pub(crate) fn prepare(editor: &Jueony, context: BodyWeightContext, choice: BodyFormatChoice) -> Result<Self, AgentEditError> {
        if context.scope.0.is_none() {
            return Err(AgentEditError::OutsideScope);
        }
        Self::prepare_range(editor, context, choice)
    }

    pub(crate) fn prepare_legacy(
        editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, format: DocumentFormat, properties: CharacterFormat,
    ) -> Result<Self, AgentEditError> {
        let choice = match (properties.weight, properties.slant) {
            (Some(weight), Some(slant)) => BodyFormatChoice::WeightAndSlant(weight, slant),
            (Some(weight), None) => BodyFormatChoice::Weight(weight),
            (None, Some(slant)) => BodyFormatChoice::Slant(slant),
            (None, None) => return Err(AgentEditError::OutsideScope),
        };
        let len = editor.paragraph(version, paragraph).map_err(document_error)?.len();
        let anchor = TextPosition { paragraph, byte: 0 };
        let caret = TextPosition { paragraph, byte: len };
        Self::prepare_range(editor, BodyWeightContext { version, caret, anchor, scope: (None, None), format }, choice)
    }

    pub(crate) fn legacy_labels(&self) -> (&str, &str) {
        (&self.before_label, &self.after_label)
    }

    pub(crate) fn apply_legacy(self, editor: &mut Jueony, version: DocumentVersion) -> Result<EditReceipt, AgentEditError> {
        let context = BodyWeightContext { version, ..self.context };
        let caret = context.anchor;
        self.apply(editor, context).map(|version| EditReceipt { version, caret })
    }

    fn prepare_range(editor: &Jueony, context: BodyWeightContext, choice: BodyFormatChoice) -> Result<Self, AgentEditError> {
        if context.caret == context.anchor || context.caret.paragraph != context.anchor.paragraph {
            return Err(AgentEditError::OutsideScope);
        }
        let range = context.range();
        if !editor.body_range_has_single_character_shape(context.version, range.clone()).map_err(document_error)? {
            return Err(AgentEditError::OutsideScope);
        }
        let start = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
        if matches!(choice, BodyFormatChoice::Font { language, .. } if language >= 7) {
            return Err(AgentEditError::OutsideScope);
        }
        if matches!(choice, BodyFormatChoice::Size(size) if !(100..=20_000).contains(&size)) {
            return Err(AgentEditError::OutsideScope);
        }
        let before = CharacterReadback::read(editor, context.version, start)?;
        let after = choice.apply_to(before);
        if before == after {
            return Err(AgentEditError::OutsideScope);
        }
        let before_label = choice.label(editor, context.version, before)?;
        let after_label = choice.label(editor, context.version, after)?;
        let review = Self { owner: editor.review_identity(), context, choice, before, before_label, after_label };
        review.check(editor, &review.context)?;
        Ok(review)
    }

    pub(crate) fn is_weight(&self) -> bool {
        matches!(self.choice, BodyFormatChoice::Weight(_))
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The selected range of one body paragraph and its character format, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places its unit from the same values.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let range = self.context.range();
        let target = format!("구역 {} · 문단 {} · 선택 범위 {}–{} (UTF-8 바이트)",
            range.paragraph.section + 1, range.paragraph.index + 1, range.bytes.start, range.bytes.end);
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::Paragraph, &target, &self.before_label, &self.after_label))
            .both(&target).both("\n").sides(&self.before_label, &self.after_label);
        text.finish()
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
        let styles = |copy: &Jueony, version| -> Result<Vec<CharacterReadback>, AgentEditError> {
            if copy.paragraph(version, range.paragraph).map_err(document_error)? != text {
                return Err(AgentEditError::PreflightReadback);
            }
            text.char_indices().map(|(byte, _)| {
                let at = TextPosition { paragraph: range.paragraph, byte };
                CharacterReadback::read(copy, version, at)
            }).collect()
        };
        let before = styles(editor, context.version)?;
        let mut expected = before.clone();
        for ((byte, _), style) in text.char_indices().zip(&mut expected) {
            if range.bytes.contains(&byte) {
                if *style != self.before { return Err(AgentEditError::ChangedContext); }
                *style = self.choice.apply_to(*style);
            }
        }
        let edit = |copy: &mut Jueony, version| {
            let format = match self.choice {
                BodyFormatChoice::Weight(weight) => CharacterFormat { weight: Some(weight), slant: None },
                BodyFormatChoice::Slant(slant) => CharacterFormat { weight: None, slant: Some(slant) },
                BodyFormatChoice::WeightAndSlant(weight, slant) => CharacterFormat { weight: Some(weight), slant: Some(slant) },
                BodyFormatChoice::Underline(enabled) => {
                    return copy.set_body_underline(version, range.clone(), enabled).map_err(document_error);
                }
                BodyFormatChoice::Strike(enabled) => {
                    return copy.set_body_strike(version, range.clone(), enabled).map_err(document_error);
                }
                BodyFormatChoice::Color(rgb) => {
                    return copy.set_body_text_color(version, range.clone(), rgb).map_err(document_error);
                }
                BodyFormatChoice::Size(size) => {
                    return copy.set_body_font_size(version, range.clone(), size).map_err(document_error);
                }
                BodyFormatChoice::Font { .. } => {
                    let after = self.choice.apply_to(self.before);
                    if self.choice.label(copy, version, after)? != self.after_label {
                        return Err(AgentEditError::PreflightReadback);
                    }
                    return copy.set_body_font_ids(version, range.clone(), after.fonts).map_err(document_error);
                }
            };
            copy.set_body_character_format(FormatBodyText { version, range: range.clone(), format }).map_err(document_error)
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
