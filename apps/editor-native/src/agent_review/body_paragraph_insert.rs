use super::*;
use jueony_editor_native::{
    BodyCharacterFormat, BodyScript, BodyUnderline, DocumentSourceLocation, Paragraph,
    ParagraphAlignment, ParagraphGeometry, ParagraphTabs,
};

/// The trusted caller supplies the current selection, never an address from a model response.
#[derive(Clone, Copy)]
pub(crate) struct BodyInsertTarget {
    pub(crate) location: DocumentSourceLocation,
    pub(crate) anchor: Option<usize>,
    pub(crate) caret: usize,
}

impl BodyInsertTarget {
    fn position(self) -> Result<TextPosition, AgentEditError> {
        match self.location {
            DocumentSourceLocation::Body(paragraph) if self.anchor.is_none_or(|at| at == self.caret) =>
                Ok(TextPosition { paragraph, byte: self.caret }),
            _ => Err(AgentEditError::ProtectedRange),
        }
    }
}

pub(crate) struct BodyParagraphInsertReview {
    owner: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    capture: AgentEditCapture,
    insertion: String,
    expected: Vec<String>,
    format: DocumentFormat,
}

pub(crate) struct ApprovedBodyParagraphInsert(BodyParagraphInsertReview);

impl BodyParagraphInsertReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, target: BodyInsertTarget,
        insertion: &str, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        const MAX_PARAGRAPH_CHARS: usize = 120;
        let parts: Vec<_> = insertion.splitn(4, '\n').collect();
        if !(2..=3).contains(&parts.len()) || parts.iter().any(|part| {
            part.trim().is_empty() || part.chars().take(MAX_PARAGRAPH_CHARS + 1).count() > MAX_PARAGRAPH_CHARS
                || part.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        }) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let at = target.position()?;
        if !editor.tables(version, at.paragraph).map_err(document_error)?.is_empty() {
            return Err(AgentEditError::ProtectedRange);
        }
        let paragraph = editor.paragraph(version, at.paragraph).map_err(document_error)?;
        // Interior carets leave both original fragments available for exact readback.
        if at.byte == 0 || at.byte >= paragraph.len() || !paragraph.is_char_boundary(at.byte) {
            return Err(AgentEditError::InvalidRange);
        }
        editor.check_body_format_source(version, at).map_err(document_error)?;
        // This port also rejects other stored heading types, including bullets and outlines.
        if editor.paragraph_numbering(version, at.paragraph).map_err(document_error)?.is_some() {
            return Err(AgentEditError::ProtectedRange);
        }
        let capture = AgentEditCapture::capture(editor, version, TextRange {
            paragraph: at.paragraph, bytes: 0..paragraph.len(),
        })?;
        let mut expected: Vec<_> = parts.into_iter().map(str::to_owned).collect();
        expected[0].insert_str(0, &paragraph[..at.byte]);
        expected.last_mut().unwrap().push_str(&paragraph[at.byte..]);
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, at, capture, insertion: insertion.to_owned(), expected, format })
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The split body paragraph and each paragraph it inserts after it, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places a unit at the line of each changed or added paragraph.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let original = self.capture.selected_text();
        let mut text = ReviewTextBuilder::default();
        text.both(&format!("구역 {} · 문단 {} · 글자 뒤 {} · 리비전 {}\n",
            self.at.paragraph.section + 1, self.at.paragraph.index + 1,
            original[..self.at.byte].chars().count(), self.version.revision));
        text.sides("대상 문단 수: 1\n", &format!("대상 문단 수: {}\n", self.expected.len()));
        for (offset, paragraph) in self.expected.iter().enumerate() {
            let location = format!("문단 {}", self.paragraph_at(offset).index + 1);
            if offset == 0 {
                if paragraph != original {
                    text.unit(StructureUnit::replace(StructureKind::Paragraph, &location, original, paragraph));
                }
                text.sides(&format!("{location}: {original}"), &format!("{location}: {paragraph}"));
            } else {
                text.sides("", "\n")
                    .unit(StructureUnit::insert(StructureKind::Paragraph, &location, paragraph))
                    .sides("", &format!("{location}: {paragraph}"));
            }
        }
        text.finish()
    }

    pub(crate) fn approve(self) -> ApprovedBodyParagraphInsert {
        ApprovedBodyParagraphInsert(self)
    }

    fn paragraph_at(&self, offset: usize) -> Paragraph {
        Paragraph { index: self.at.paragraph.index + offset, ..self.at.paragraph }
    }

    pub(crate) fn check_target(
        &self, editor: &Jueony, version: DocumentVersion, target: BodyInsertTarget,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || version.document != self.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != self.version {
            return Err(AgentEditError::StaleRevision);
        }
        if target.position()? != self.at {
            return Err(AgentEditError::ChangedContext);
        }
        self.capture.validate_context(editor, version)?;
        verify_bound_source(editor, version)
    }

    fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let paragraph = self.at.paragraph;
        let style = editor.paragraph_style(self.version, paragraph).map_err(document_error)?;
        let geometry = editor.paragraph_geometry(self.version, paragraph).map_err(document_error)?;
        let character = editor.body_character_format_at(self.version, self.at).map_err(document_error)?;
        let fonts = editor.body_font_ids_at(self.version, self.at).map_err(document_error)?;
        let underline = editor.body_underline_at(self.version, self.at).map_err(document_error)?;
        let verify = |copy: &Jueony, version| {
            for (offset, expected) in self.expected.iter().enumerate() {
                let paragraph = self.paragraph_at(offset);
                let range = TextRange { paragraph, bytes: 0..expected.len() };
                let first = TextPosition { paragraph, byte: 0 };
                if copy.paragraph(version, paragraph) != Ok(expected.as_str())
                    || copy.paragraph_style(version, paragraph) != Ok(style)
                    || copy.paragraph_geometry(version, paragraph) != Ok(geometry)
                    || copy.body_range_has_single_character_shape(version, range) != Ok(true)
                    || copy.body_character_format_at(version, first) != Ok(character)
                    || copy.body_font_ids_at(version, first) != Ok(fonts)
                    || copy.body_underline_at(version, first) != Ok(underline)
                {
                    return Err(AgentEditError::PreflightReadback);
                }
            }
            Ok(())
        };
        preflight_document(editor, self.version, self.format, |copy, version| {
            let receipt = copy.paste_body(version, self.at, self.at, &self.insertion).map_err(document_error)?;
            verify(copy, receipt.version)?;
            Ok(receipt.version)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)
    }
}

impl ApprovedBodyParagraphInsert {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, target: BodyInsertTarget,
    ) -> Result<EditReceipt, AgentEditError> {
        let review = self.0;
        review.check_target(editor, version, target)?;
        review.preflight(editor)?;
        editor.paste_body(version, review.at, review.at, &review.insertion).map_err(document_error)
    }
}

#[derive(PartialEq, Eq)]
pub(crate) struct LegacyPlainParagraph {
    text: String,
    style: LegacyParagraphStyle,
}

#[derive(PartialEq, Eq)]
struct LegacyParagraphStyle {
    alignment: ParagraphAlignment,
    geometry: ParagraphGeometry,
    tabs: ParagraphTabs,
    character: BodyCharacterFormat,
    font: [u16; 7],
    font_size: i32,
    color: [u8; 4],
    underline: BodyUnderline,
    strike: Option<bool>,
    script: BodyScript,
}

impl LegacyPlainParagraph {
    pub(crate) fn text(&self) -> &str { &self.text }

    pub(crate) fn read(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph) -> Result<Option<Self>, AgentEditError> {
        let text = match editor.paragraph(version, paragraph) {
            Ok(text) => text,
            Err(DocumentError::InvalidRange) => return Ok(None),
            Err(error) => return Err(document_error(error)),
        };
        let at = TextPosition { paragraph, byte: 0 };
        editor.check_body_format_source(version, at).map_err(document_error)?;
        if text.is_empty() || editor.paragraph_style(version, paragraph).map_err(document_error)? != 0
            || editor.paragraph_numbering(version, paragraph).map_err(document_error)?.is_some()
            || editor.paragraph_solid_border(version, paragraph).map_err(document_error)?.is_some()
            || editor.paragraph_solid_background(version, paragraph).map_err(document_error)?.is_some()
            || !editor.body_range_has_single_character_shape(version, TextRange { paragraph, bytes: 0..text.len() })
                .map_err(document_error)?
        {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(Some(Self {
            text: text.into(),
            style: LegacyParagraphStyle {
                alignment: editor.paragraph_alignment(version, paragraph).map_err(document_error)?,
                geometry: editor.paragraph_geometry(version, paragraph).map_err(document_error)?,
                tabs: editor.paragraph_tabs(version, paragraph).map_err(document_error)?,
                character: editor.body_character_format_at(version, at).map_err(document_error)?,
                font: editor.body_font_ids_at(version, at).map_err(document_error)?,
                font_size: editor.body_font_size_at(version, at).map_err(document_error)?,
                color: editor.body_text_color_at(version, at).map_err(document_error)?,
                underline: editor.body_underline_at(version, at).map_err(document_error)?,
                strike: editor.body_strike_at(version, at).map_err(document_error)?,
                script: editor.body_script_at(version, at).map_err(document_error)?,
            },
        }))
    }
}

pub(crate) struct LegacyBodyAppendReview {
    owner: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    capture: AgentEditCapture,
    anchor: LegacyPlainParagraph,
    following: Option<LegacyPlainParagraph>,
    inserted: Vec<String>,
    format: DocumentFormat,
}

impl LegacyBodyAppendReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, target: Paragraph,
        inserted: &[String], format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        let anchor = LegacyPlainParagraph::read(editor, version, target)?.ok_or(AgentEditError::InvalidRange)?;
        let at = TextPosition { paragraph: target, byte: anchor.text.len() };
        let following = LegacyPlainParagraph::read(editor, version, Paragraph { index: target.index + 1, ..target })?;
        let capture = AgentEditCapture::capture(editor, version, TextRange { paragraph: target, bytes: 0..at.byte })?;
        verify_bound_source(editor, version)?;
        Ok(Self { owner: editor.review_identity(), version, at, capture, anchor, following, inserted: inserted.to_vec(), format })
    }

    /// Applies the reviewed paragraphs after the anchor as one native history entry.
    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<EditReceipt, AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || version.document != self.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != self.version {
            return Err(AgentEditError::StaleRevision);
        }
        self.capture.validate_context(editor, version)?;
        let paragraph = |offset| Paragraph { index: self.at.paragraph.index + offset, ..self.at.paragraph };
        let insertion = format!("\n{}", self.inserted.join("\n"));
        preflight_document(editor, version, self.format, |copy, version| {
            let edit = copy.paste_body(version, self.at, self.at, &insertion).map_err(document_error)?;
            if LegacyPlainParagraph::read(copy, edit.version, paragraph(0))?.as_ref() != Some(&self.anchor)
                || LegacyPlainParagraph::read(copy, edit.version, paragraph(self.inserted.len() + 1))? != self.following
            {
                return Err(AgentEditError::PreflightReadback);
            }
            for (index, text) in self.inserted.iter().enumerate() {
                let inserted = LegacyPlainParagraph::read(copy, edit.version, paragraph(index + 1))?
                    .ok_or(AgentEditError::PreflightReadback)?;
                if inserted.text != *text || inserted.style != self.anchor.style {
                    return Err(AgentEditError::PreflightReadback);
                }
            }
            Ok(edit.version)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        editor.paste_body(version, self.at, self.at, &insertion).map_err(document_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{CellParagraph, CharacterFormat, FontSlant, FontWeight, FormatBodyText};

    const TEXT: &str = "앞🧩뒤";
    const START: &str = "앞🧩";

    fn paragraph(index: usize) -> Paragraph {
        Paragraph { section: 0, index }
    }

    fn at(index: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: paragraph(index), byte }
    }

    fn target(caret: usize) -> BodyInsertTarget {
        BodyInsertTarget { location: DocumentSourceLocation::Body(paragraph(1)), anchor: None, caret }
    }

    fn seed() -> (Jueony, DocumentVersion) {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let original = editor.paste_body(blank, at(0, 0), at(0, 0), "이전\n앞🧩뒤\n다음").unwrap().version;
        let styled = editor.set_body_character_format(FormatBodyText {
            version: original, range: TextRange { paragraph: paragraph(1), bytes: 0..TEXT.len() },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
        }).unwrap();
        let mut geometry = editor.paragraph_geometry(styled, paragraph(1)).unwrap();
        geometry.spacing_after = 1200;
        let styled = editor.set_paragraph_geometry(styled, paragraph(1), geometry).unwrap();
        (editor, styled)
    }

    #[test]
    fn a002_approved_insert_round_trips_both_formats_in_one_edit() {
        let (seed, seeded) = seed();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(seeded, format).unwrap();
            for (parts, expected) in [
                ("하나\n둘", vec!["이전", "앞🧩하나", "둘뒤", "다음"]),
                ("하나\n🧪둘\n셋", vec!["이전", "앞🧩하나", "🧪둘", "셋뒤", "다음"]),
            ] {
                let scratch = tempfile::tempdir().unwrap();
                let source = scratch.path().join(format!("source.{extension}"));
                std::fs::write(&source, &original).unwrap();
                let mut editor = open();
                let base = editor.open_file(source.clone()).unwrap();
                let baseline = editor.encode_document(base, format).unwrap();
                let scope = target(START.len());
                let prepare = |editor: &Jueony| BodyParagraphInsertReview::prepare(editor, base, scope, parts, format).unwrap();
                let review = prepare(&editor);
                // The approval text counts the target paragraphs and numbers each one (bf14fdecf).
                let inserted = &expected[1..expected.len() - 1];
                let shown = inserted.iter().enumerate()
                    .map(|(offset, text)| format!("문단 {}: {text}", offset + 2)).collect::<Vec<_>>().join("\n");
                assert!(review.comparison().before.ends_with(&format!("대상 문단 수: 1\n문단 2: {TEXT}")));
                assert!(review.comparison().after.ends_with(&format!("대상 문단 수: {}\n{shown}", inserted.len())));
                // The split paragraph changes and every following one is added.
                assert_eq!(review.structure_units().len(), inserted.len());
                drop(review);
                assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));
                assert_eq!(editor.encode_document(base, format).unwrap(), baseline);
                let style = editor.paragraph_style(base, paragraph(1)).unwrap();
                let shape = editor.body_character_format_at(base, at(1, 0)).unwrap();
                let normal = editor.body_character_format_at(base, at(0, 0)).unwrap();
                assert_ne!(shape, normal);
                let geometry = editor.paragraph_geometry(base, paragraph(1)).unwrap();
                let outside = editor.paragraph_geometry(base, paragraph(0)).unwrap();
                assert_ne!(geometry, outside);
                let review = prepare(&editor).approve();
                let result = review.apply(&mut editor, base, scope).unwrap();
                assert_eq!(result.version.revision, base.revision + 1);
                assert_eq!(result.caret, at(expected.len() - 2, parts.rsplit('\n').next().unwrap().len()));
                let destination = scratch.path().join(format!("approved.{extension}"));
                editor.save_new_file(result.version, destination.clone()).unwrap();
                let mut reopened = open();
                let saved = reopened.open_file(destination).unwrap();
                for (index, expected) in expected.iter().enumerate() {
                    assert_eq!(reopened.paragraph(saved, paragraph(index)), Ok(*expected));
                    let inserted = index != 0 && *expected != "다음";
                    for (byte, _) in expected.char_indices() {
                        assert_eq!(reopened.body_character_format_at(saved, at(index, byte)),
                            Ok(if inserted { shape } else { normal }));
                    }
                    assert_eq!(reopened.paragraph_geometry(saved, paragraph(index)),
                        Ok(if inserted { geometry } else { outside }));
                    if inserted {
                        assert_eq!(reopened.paragraph_style(saved, paragraph(index)), Ok(style));
                    }
                }
                let undone = editor.undo(result.version).unwrap();
                assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
                assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(source).unwrap(), original);
            }
            println!("{format:?}: 2 and 3 paragraphs, same-format readback, cancel, and one Undo");
        }
    }

    #[test]
    fn a002_approved_insert_rejects_protected_and_changed_targets() {
        let (mut editor, version) = seed();
        let format = DocumentFormat::Hwpx;
        let text = "하나\n둘";
        let scope = target(START.len());
        let prepare = |editor: &Jueony| BodyParagraphInsertReview::prepare(editor, version, scope, text, format).unwrap();
        for invalid in ["단일", "\n둘", "하나\n둘\n셋\n넷", "하나\r\n둘", "하나\n둘\u{2028}셋"] {
            assert!(matches!(BodyParagraphInsertReview::prepare(&editor, version, scope, invalid, format),
                Err(AgentEditError::InvalidReplacement)));
        }
        assert!(matches!(BodyParagraphInsertReview::prepare(&editor, version, target(START.len() - 1), text, format),
            Err(AgentEditError::InvalidRange)));
        let selected = BodyInsertTarget { anchor: Some(0), ..scope };
        assert!(matches!(BodyParagraphInsertReview::prepare(&editor, version, selected, text, format),
            Err(AgentEditError::ProtectedRange)));
        let approved = prepare(&editor).approve();
        assert_eq!(approved.apply(&mut editor, version, target("앞".len())), Err(AgentEditError::ChangedContext));

        let approved = prepare(&editor).approve();
        let (mut other, different) = seed();
        assert_eq!(approved.apply(&mut other, different, scope), Err(AgentEditError::StaleDocument));

        let approved = prepare(&editor).approve();
        let mixed = editor.set_body_character_format(FormatBodyText {
            version, range: TextRange { paragraph: paragraph(1), bytes: 0.."앞".len() },
            format: CharacterFormat { weight: Some(FontWeight::Regular), slant: None },
        }).unwrap();
        assert_eq!(approved.apply(&mut editor, mixed, scope), Err(AgentEditError::StaleRevision));
        assert!(matches!(BodyParagraphInsertReview::prepare(&editor, mixed, scope, text, format),
            Err(AgentEditError::ProtectedRange)));

        let (mut editor, version) = seed();
        let table_version = editor.insert_table(version, at(1, START.len()), 1, 1).unwrap();
        let (table_paragraph, owner) = (0..5).map(paragraph).find_map(|candidate| {
            let tables = editor.tables(table_version, candidate).ok()?;
            tables.first().copied().map(|table| (candidate, table))
        }).expect("inserted table owner");
        let cell_scope = BodyInsertTarget {
            location: DocumentSourceLocation::Cell(CellParagraph { table: owner, row: 0, column: 0, paragraph: 0 }),
            anchor: None, caret: 0,
        };
        assert!(matches!(BodyParagraphInsertReview::prepare(&editor, table_version, cell_scope, text, format),
            Err(AgentEditError::ProtectedRange)));
        let table_scope = BodyInsertTarget { location: DocumentSourceLocation::Body(table_paragraph), ..scope };
        assert!(matches!(BodyParagraphInsertReview::prepare(&editor, table_version, table_scope, text, format),
            Err(AgentEditError::ProtectedRange)));
    }
}
