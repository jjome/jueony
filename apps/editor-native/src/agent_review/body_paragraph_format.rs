use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::{BodyCharacterFormat, BodyUnderline, EditReceipt, Paragraph, ParagraphAlignment, ParagraphGeometry};
use jueony_editor_native::macro_store::legacy_body_exchange::LegacyParagraphGeometry;

#[derive(Clone, Copy)]
pub(crate) enum ParagraphFormatChoice {
    Align(ParagraphAlignment),
    SpaceBefore(i32),
    SpaceAfter(i32),
    Indent(i32),
    Margins { left: i32, right: i32 },
    LineSpacing(i32),
    LegacyGeometry(LegacyParagraphGeometry),
}

impl ParagraphFormatChoice {
    pub(crate) fn from_input(input: &str) -> Option<Self> {
        use ParagraphAlignment::{Center, Left, Right};
        match input.trim() {
            "1" => return Some(Self::Align(Left)),
            "2" => return Some(Self::Align(Center)),
            "3" => return Some(Self::Align(Right)),
            "4" => return Some(Self::SpaceAfter(1200)),
            _ => {}
        }
        let mut fields = input.split_whitespace();
        let option = fields.next()?;
        let points: i32 = fields.next()?.parse().ok()?;
        if option == "8" {
            let right: i32 = fields.next()?.parse().ok()?;
            if fields.next().is_some() || !(0..=999).contains(&points) || !(0..=999).contains(&right) {
                return None;
            }
            return Some(Self::Margins { left: points * 200, right: right * 200 });
        }
        if fields.next().is_some() { return None; }
        match option {
            "5" if (0..=999).contains(&points) => Some(Self::SpaceBefore(points * 200)),
            "6" if (0..=999).contains(&points) => Some(Self::SpaceAfter(points * 200)),
            "7" if (-999..=999).contains(&points) => Some(Self::Indent(points * 200)),
            "9" if (100..=300).contains(&points) => Some(Self::LineSpacing(points)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParagraphFormatContext {
    pub(crate) version: DocumentVersion,
    pub(crate) caret: TextPosition,
    pub(crate) scope: NextStyleScope,
    pub(crate) format: DocumentFormat,
}

pub(crate) struct BodyParagraphFormatReview {
    owner: Arc<()>,
    context: ParagraphFormatContext,
    choice: ParagraphFormatChoice,
    before: ParagraphFormatValues,
    after: ParagraphFormatValues,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ParagraphFormatValues {
    alignment: ParagraphAlignment,
    geometry: ParagraphGeometry,
    line_spacing: Option<i32>,
}

fn read_format(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, choice: ParagraphFormatChoice)
    -> Result<ParagraphFormatValues, AgentEditError>
{
    let line_spacing = matches!(choice, ParagraphFormatChoice::LineSpacing(_))
        .then(|| editor.body_percent_line_spacing(version, paragraph)).transpose().map_err(document_error)?;
    Ok(ParagraphFormatValues {
        alignment: editor.paragraph_alignment(version, paragraph).map_err(document_error)?,
        geometry: editor.paragraph_geometry(version, paragraph).map_err(document_error)?,
        line_spacing,
    })
}

fn read_text_and_shapes(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph)
    -> Result<(String, Vec<(BodyCharacterFormat, [u16; 7], BodyUnderline)>), AgentEditError>
{
    let text = editor.paragraph(version, paragraph).map_err(document_error)?.to_owned();
    let shapes = text.char_indices().map(|(byte, _)| {
        let at = TextPosition { paragraph, byte };
        Ok((editor.body_character_format_at(version, at).map_err(document_error)?,
            editor.body_font_ids_at(version, at).map_err(document_error)?,
            editor.body_underline_at(version, at).map_err(document_error)?))
    }).collect::<Result<_, AgentEditError>>()?;
    Ok((text, shapes))
}

impl BodyParagraphFormatReview {
    pub(crate) fn prepare_legacy(
        editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, format: DocumentFormat,
        geometry: LegacyParagraphGeometry,
    ) -> Result<Self, AgentEditError> {
        let caret = TextPosition { paragraph, byte: 0 };
        let context = ParagraphFormatContext { version, caret, scope: (None, None), format };
        Self::prepare(editor, context, ParagraphFormatChoice::LegacyGeometry(geometry))
    }

    pub(crate) fn apply_legacy(self, editor: &mut Jueony, version: DocumentVersion) -> Result<EditReceipt, AgentEditError> {
        let context = ParagraphFormatContext { version, ..self.context };
        let caret = context.caret;
        self.apply(editor, context).map(|version| EditReceipt { version, caret })
    }

    pub(crate) fn prepare(editor: &Jueony, context: ParagraphFormatContext, choice: ParagraphFormatChoice)
        -> Result<Self, AgentEditError>
    {
        let before = read_format(editor, context.version, context.caret.paragraph, choice)?;
        let mut after = before;
        match choice {
            ParagraphFormatChoice::Align(alignment) => after.alignment = alignment,
            ParagraphFormatChoice::SpaceBefore(value) => after.geometry.spacing_before = value,
            ParagraphFormatChoice::SpaceAfter(value) => after.geometry.spacing_after = value,
            ParagraphFormatChoice::Indent(value) => after.geometry.indent = value,
            ParagraphFormatChoice::Margins { left, right } => {
                after.geometry.margin_left = left;
                after.geometry.margin_right = right;
            }
            ParagraphFormatChoice::LineSpacing(percent) => after.line_spacing = Some(percent),
            ParagraphFormatChoice::LegacyGeometry(geometry) => {
                after.geometry.margin_left = geometry.margin_left.unwrap_or(before.geometry.margin_left);
                after.geometry.margin_right = geometry.margin_right.unwrap_or(before.geometry.margin_right);
                after.geometry.indent = geometry.indent.unwrap_or(before.geometry.indent);
            }
        }
        if before == after { return Err(AgentEditError::OutsideScope); }
        let review = Self { owner: editor.review_identity(), context, choice, before, after };
        review.check(editor, &review.context)?;
        Ok(review)
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        use ParagraphAlignment::*;
        let describe = |ParagraphFormatValues { alignment, geometry, line_spacing }| match self.choice {
            ParagraphFormatChoice::Align(_) => match alignment {
                Justify => "양쪽", Left => "왼쪽", Right => "오른쪽", Center => "가운데",
                Distribute => "배분", Split => "나눔",
            }.to_owned(),
            ParagraphFormatChoice::SpaceBefore(_) => format!("문단 앞 간격 {}pt", f64::from(geometry.spacing_before) / 200.0),
            ParagraphFormatChoice::SpaceAfter(_) => format!("문단 뒤 간격 {}pt", f64::from(geometry.spacing_after) / 200.0),
            ParagraphFormatChoice::Indent(_) => format!("첫 줄 위치 {}pt", f64::from(geometry.indent) / 200.0),
            ParagraphFormatChoice::Margins { .. } => [
                ("왼쪽", geometry.margin_left, self.before.geometry.margin_left != self.after.geometry.margin_left),
                ("오른쪽", geometry.margin_right, self.before.geometry.margin_right != self.after.geometry.margin_right),
            ].into_iter().filter(|(_, _, changed)| *changed)
                .map(|(label, value, _)| format!("{label} {}pt", f64::from(value) / 200.0))
                .collect::<Vec<_>>().join(" / "),
            ParagraphFormatChoice::LineSpacing(_) => format!("줄 간격 {}%", line_spacing.expect("reviewed line spacing")),
            ParagraphFormatChoice::LegacyGeometry(_) => format!("왼쪽 {}pt / 오른쪽 {}pt / 첫 줄 {}pt",
                f64::from(geometry.margin_left) / 200.0, f64::from(geometry.margin_right) / 200.0,
                f64::from(geometry.indent) / 200.0),
        };
        let paragraph = self.context.caret.paragraph;
        let target = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
        AgentReviewText {
            before: format!("{target}\n{}", describe(self.before)),
            after: format!("{target}\n{}", describe(self.after)),
            changed: 1,
        }
    }

    /// The paragraph format value that changes in one body paragraph, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        // The approval text is the paragraph address and one described value on each side.
        let text = self.comparison();
        let split = |side: &str| side.split_once('\n').map_or((side.to_owned(), String::new()),
            |(location, value)| (location.to_owned(), value.to_owned()));
        let ((location, before), (_, after)) = (split(&text.before), split(&text.after));
        vec![StructureUnit::replace(StructureKind::Paragraph, &location, &before, &after)]
    }

    pub(crate) fn check(&self, editor: &Jueony, context: &ParagraphFormatContext) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.context.version.document != context.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.context.version != context.version { return Err(AgentEditError::StaleRevision); }
        if self.context != *context || (context.scope.0.is_none() && !matches!(self.choice, ParagraphFormatChoice::LegacyGeometry(_))) {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_document_edit_policy(context.version).map_err(document_error)?;
        editor.check_body_format_source(context.version, context.caret).map_err(document_error)?;
        if matches!(self.choice, ParagraphFormatChoice::Margins { .. } | ParagraphFormatChoice::LegacyGeometry(_))
            && editor.section_columns(context.version, context.caret.paragraph.section).map_err(document_error)?.0 != 1
        {
            return Err(AgentEditError::OutsideScope);
        }
        if read_format(editor, context.version, context.caret.paragraph, self.choice)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(editor, context.version)
    }

    pub(crate) fn apply(self, editor: &mut Jueony, context: ParagraphFormatContext)
        -> Result<DocumentVersion, AgentEditError>
    {
        self.check(editor, &context)?;
        let paragraph = context.caret.paragraph;
        let original = read_text_and_shapes(editor, context.version, paragraph)?;
        let verify = |copy: &Jueony, version| {
            if read_format(copy, version, paragraph, self.choice)? != self.after
                || read_text_and_shapes(copy, version, paragraph)? != original
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        let edit = |copy: &mut Jueony, version| {
            match self.choice {
                ParagraphFormatChoice::Align(alignment) => copy.set_paragraph_alignment(version, paragraph, alignment),
                ParagraphFormatChoice::LineSpacing(percent) => copy.set_body_percent_line_spacing(version, paragraph, percent),
                _ => copy.set_paragraph_geometry(version, paragraph, self.after.geometry),
            }.map_err(document_error)
        };
        preflight_document(editor, context.version, context.format, |copy, version| {
            let edited = edit(copy, version)?;
            verify(copy, edited)?;
            Ok(edited)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, copy, new| {
            verify_copy(before, old, copy, new)?;
            if read_format(before, old, paragraph, self.choice)? != read_format(copy, new, paragraph, self.choice)?
                || read_text_and_shapes(copy, new, paragraph)? != original
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        edit(editor, context.version)
    }
}
