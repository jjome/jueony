use super::{next_paragraph_style::NextStyleScope, *};
use jueony_editor_native::{BodyCharacterFormat, BodyUnderline, Paragraph, ParagraphAlignment, ParagraphGeometry};

#[derive(Clone, Copy)]
pub(crate) enum ParagraphFormatChoice {
    Align(ParagraphAlignment),
    SpaceBefore(i32),
    SpaceAfter(i32),
    Indent(i32),
    Margins { left: i32, right: i32 },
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
            _ => None,
        }
    }
}

#[derive(PartialEq, Eq)]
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
    before: (ParagraphAlignment, ParagraphGeometry),
    after: (ParagraphAlignment, ParagraphGeometry),
}

fn read_format(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph)
    -> Result<(ParagraphAlignment, ParagraphGeometry), AgentEditError>
{
    Ok((editor.paragraph_alignment(version, paragraph).map_err(document_error)?,
        editor.paragraph_geometry(version, paragraph).map_err(document_error)?))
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
    pub(crate) fn prepare(editor: &Jueony, context: ParagraphFormatContext, choice: ParagraphFormatChoice)
        -> Result<Self, AgentEditError>
    {
        let before = read_format(editor, context.version, context.caret.paragraph)?;
        let mut after = before;
        match choice {
            ParagraphFormatChoice::Align(alignment) => after.0 = alignment,
            ParagraphFormatChoice::SpaceBefore(value) => after.1.spacing_before = value,
            ParagraphFormatChoice::SpaceAfter(value) => after.1.spacing_after = value,
            ParagraphFormatChoice::Indent(value) => after.1.indent = value,
            ParagraphFormatChoice::Margins { left, right } => {
                after.1.margin_left = left;
                after.1.margin_right = right;
            }
        }
        if before == after { return Err(AgentEditError::OutsideScope); }
        let review = Self { owner: editor.review_identity(), context, choice, before, after };
        review.check(editor, &review.context)?;
        Ok(review)
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        use ParagraphAlignment::*;
        let describe = |(alignment, geometry): (ParagraphAlignment, ParagraphGeometry)| match self.choice {
            ParagraphFormatChoice::Align(_) => match alignment {
                Justify => "양쪽", Left => "왼쪽", Right => "오른쪽", Center => "가운데",
                Distribute => "배분", Split => "나눔",
            }.to_owned(),
            ParagraphFormatChoice::SpaceBefore(_) => format!("문단 앞 간격 {}pt", f64::from(geometry.spacing_before) / 200.0),
            ParagraphFormatChoice::SpaceAfter(_) => format!("문단 뒤 간격 {}pt", f64::from(geometry.spacing_after) / 200.0),
            ParagraphFormatChoice::Indent(_) => format!("첫 줄 위치 {}pt", f64::from(geometry.indent) / 200.0),
            ParagraphFormatChoice::Margins { .. } => format!("왼쪽 {}pt / 오른쪽 {}pt",
                f64::from(geometry.margin_left) / 200.0, f64::from(geometry.margin_right) / 200.0),
        };
        let paragraph = self.context.caret.paragraph;
        let target = format!("구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1);
        AgentReviewText {
            before: format!("{target}\n{}", describe(self.before)),
            after: format!("{target}\n{}", describe(self.after)),
            changed: 1,
        }
    }

    pub(crate) fn check(&self, editor: &Jueony, context: &ParagraphFormatContext) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || self.context.version.document != context.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if self.context.version != context.version { return Err(AgentEditError::StaleRevision); }
        if self.context != *context || context.scope.0.is_none() { return Err(AgentEditError::ChangedContext); }
        editor.check_document_edit_policy(context.version).map_err(document_error)?;
        editor.check_body_format_source(context.version, context.caret).map_err(document_error)?;
        if matches!(self.choice, ParagraphFormatChoice::Margins { .. })
            && editor.section_columns(context.version, context.caret.paragraph.section).map_err(document_error)?.0 != 1
        {
            return Err(AgentEditError::OutsideScope);
        }
        if read_format(editor, context.version, context.caret.paragraph)? != self.before {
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
            if read_format(copy, version, paragraph)? != self.after
                || read_text_and_shapes(copy, version, paragraph)? != original
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        };
        let edit = |copy: &mut Jueony, version| {
            match self.choice {
                ParagraphFormatChoice::Align(alignment) => copy.set_paragraph_alignment(version, paragraph, alignment),
                _ => copy.set_paragraph_geometry(version, paragraph, self.after.1),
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
            if read_format(before, old, paragraph)? != read_format(copy, new, paragraph)?
                || read_text_and_shapes(copy, new, paragraph)? != original
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        edit(editor, context.version)
    }
}
