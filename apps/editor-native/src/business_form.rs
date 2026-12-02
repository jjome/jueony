use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use crate::file_storage::FileBinding;
use crate::macro_replay::{DocumentMacro, ReplayError};
use crate::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, HeaderFooterAddress, HeaderFooterKind,
    Jueony, ReplaceHeaderFooterText, SaveReceipt,
};

#[path = "business_form_fields.rs"]
mod fields;
pub use fields::{BodyFormError, BodyFormFieldReview, BodyFormFields, BodyFormSuggestionInput, BodyFormSuggestions};
pub use fields::{valid_form_field_name, valid_form_field_value};
// N040 Agent: `business_form::agent` fills the open document's markers through a reviewed copy.
#[cfg(windows)]
pub use fields::agent;

#[cfg(windows)]
#[path = "business_form_template_binding.rs"]
mod template_binding;
#[cfg(windows)]
pub use template_binding::LocalBusinessFormBinding;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BasicDraft {
    OfficialLetter,
    Plan,
    Results,
}

impl BasicDraft {
    pub const MARKER: &'static str = "초안 내용";
    pub const NOTICE: &'static str = "연습용 기본 초안";

    pub const ENCLOSURE_VARIABLE: &'static str = "enclosure";
    pub const ENCLOSURE_VARIABLES: [&str; 2] = [Self::ENCLOSURE_VARIABLE, "enclosure2"];
    pub const ENCLOSURE_MAX_UNITS: usize = 160;

    pub fn valid_enclosure_title(title: &str) -> bool {
        title.encode_utf16().count() <= Self::ENCLOSURE_MAX_UNITS
            && !title.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
    }

    pub fn template(self) -> &'static str {
        match self {
            Self::OfficialLetter => "공문 · 제목: ${title} / 수신: ${recipient} / 요청: ${request}",
            Self::Plan => "계획 · 제목: ${title} / 목적: ${purpose} / 일정: ${schedule}",
            Self::Results => "결과 보고 · 제목: ${title} / 수행 내용: ${activity} / 결과: ${outcome}",
        }
    }

    pub fn preview(self, values: &BTreeMap<String, String>) -> Result<FormReview, ReplayError> {
        use crate::macro_recipe::MacroRecipeError;
        use crate::macro_replay::VariableType;
        use crate::{Paragraph, ReplaceText, TextPosition, TextRange};

        let fields = match self {
            Self::OfficialLetter => ["title", "recipient", "request"],
            Self::Plan => ["title", "purpose", "schedule"],
            Self::Results => ["title", "activity", "outcome"],
        };
        let mut recipe = DocumentMacro::default();
        for field in fields {
            if values.get(field).is_none_or(|value| value.trim().is_empty()) {
                return Err(ReplayError::InvalidVariable(field.into()));
            }
            recipe.declare_variable(field, VariableType::Text)?;
        }
        let mut replacement = self.template().to_owned();
        if self == Self::OfficialLetter {
            let mut titles = Vec::new();
            for name in Self::ENCLOSURE_VARIABLES {
                let Some(title) = values.get(name) else { continue };
                if !Self::valid_enclosure_title(title) {
                    return Err(ReplayError::InvalidVariable(name.into()));
                }
                recipe.declare_variable(name, VariableType::Text)?;
                if !title.trim().is_empty() {
                    titles.push(name);
                }
            }
            match titles.as_slice() {
                [first, second] => replacement.push_str(&format!(" / 붙임 1: ${{{first}}} / 붙임 2: ${{{second}}}")),
                [only] => replacement.push_str(&format!(" / 붙임: ${{{only}}}")),
                _ => {}
            }
        }
        recipe.add_replacement(Self::MARKER, &replacement)?;

        let document_error = |error| ReplayError::Recipe(MacroRecipeError::Document(error));
        let mut editor = crate::open();
        let version = editor.create_document().map_err(document_error)?;
        let top = Paragraph { section: 0, index: 0 };
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: top, bytes: 0..0 }, replacement: Self::NOTICE,
        }).map_err(document_error)?;
        let split = editor.split_paragraph(version, TextPosition { paragraph: top, byte: Self::NOTICE.len() })
            .map_err(document_error)?;
        let version = editor.replace_text(ReplaceText {
            version: split.version,
            range: TextRange { paragraph: split.caret.paragraph, bytes: 0..0 },
            replacement: Self::MARKER,
        }).map_err(document_error)?;
        let source = editor.encode_document(version, DocumentFormat::Hwpx).map_err(document_error)?;
        BusinessForm::new(source, recipe).preview(values)
    }
}

pub struct BusinessForm {
    template: Vec<u8>,
    recipe: DocumentMacro,
    source: Option<Arc<FileBinding>>,
}

pub struct BusinessFormTemplate {
    bytes: Vec<u8>,
    source: Arc<FileBinding>,
}

impl BusinessFormTemplate {
    /// Read a selected template and remember its file identity before collecting inputs.
    pub fn open(path: PathBuf) -> Result<Self, FileError> {
        let (binding, bytes) = FileBinding::open_existing(path)?;
        Ok(Self { bytes, source: Arc::new(binding) })
    }

    pub fn format(&self) -> DocumentFormat {
        self.source.format()
    }

    pub fn with_recipe(self, recipe: DocumentMacro) -> BusinessForm {
        BusinessForm { template: self.bytes, recipe, source: Some(self.source) }
    }

    pub fn preview_story_replacement(
        self, page: u32, kind: HeaderFooterKind, needle: &str, replacement: &str,
    ) -> Result<StoryFormReview, ReplayError> {
        if needle.is_empty() || needle == replacement || needle.chars().chain(replacement.chars())
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
        {
            return Err(ReplayError::ChangedText);
        }
        let replay_error = |error| ReplayError::Recipe(crate::macro_recipe::document_error(error));
        let mut editor = crate::open();
        let version = editor.open_document(&self.bytes).map_err(replay_error)?;
        let address = editor.direct_page_header_footer(version, page, kind).map_err(replay_error)?
            .ok_or(ReplayError::MissingMatch)?;
        let (before, after, version, after_style) = if let Some((before, original_style)) =
            editor.header_footer_form(version, page, address)
        {
            let rows: Vec<_> = before.split("\r\n").collect();
            let (paragraph, range) = find_story_match(&rows, needle)?;
            let offset = rows[..paragraph].iter().map(|row| row.len() + 2).sum::<usize>();
            let mut after = before.clone();
            after.replace_range(offset + range.start..offset + range.end, replacement);
            let version = editor.replace_header_footer_form_text(page, paragraph, ReplaceHeaderFooterText {
                version, address, bytes: range, replacement,
            }).map_err(replay_error)?;
            let (checked, styles) = editor.header_footer_form(version, page, address)
                .ok_or(ReplayError::ChangedText)?;
            let other_styles_match = styles.len() == original_style.len()
                && styles.iter().zip(&original_style).enumerate().all(|(index, (new, old))| index == paragraph || new == old);
            if checked != after || !other_styles_match {
                return Err(ReplayError::ChangedText);
            }
            (before, after, version, Some(styles))
        } else {
            let before = editor.header_footer_text(version, address).map_err(replay_error)?.to_owned();
            let (_, range) = find_story_match(&[&before], needle)?;
            let mut after = before.clone();
            after.replace_range(range.clone(), replacement);
            let version = editor.replace_single_line_header_footer_text(ReplaceHeaderFooterText {
                version, address, bytes: range, replacement,
            }).map_err(replay_error)?;
            (before, after, version, None)
        };

        let encoded = editor.encode_document(version, self.format()).map_err(replay_error)?;
        let mut reopened = crate::open();
        let saved = reopened.open_document(&encoded).map_err(replay_error)?;
        let projection_matches = if let Some(styles) = after_style {
            reopened.header_footer_form(saved, page, address)
                .is_some_and(|(text, reopened_style)| text == after && reopened_style == styles)
        } else {
            reopened.header_footer_text(saved, address).map_err(replay_error)? == after
        };
        if !projection_matches || reopened.direct_page_header_footer(saved, page, kind).map_err(replay_error)? != Some(address) {
            return Err(ReplayError::ChangedText);
        }
        let form = FormReview { editor, version, source: Some(self.source) };
        Ok(StoryFormReview { form, address, before, after })
    }
}

fn find_story_match(rows: &[&str], needle: &str) -> Result<(usize, std::ops::Range<usize>), ReplayError> {
    let mut matches = rows.iter().enumerate().flat_map(|(paragraph, text)| {
        text.match_indices(needle).map(move |(start, _)| (paragraph, start..start + needle.len()))
    });
    let first = matches.next().ok_or(ReplayError::MissingMatch)?;
    if matches.next().is_some() {
        return Err(ReplayError::Recipe(crate::macro_recipe::MacroRecipeError::ChangedMatches));
    }
    Ok(first)
}

pub struct StoryFormReview {
    form: FormReview,
    address: HeaderFooterAddress,
    before: String,
    after: String,
}

impl StoryFormReview {
    pub fn story(&self) -> HeaderFooterAddress { self.address }

    pub fn text(&self) -> (&str, &str) { (&self.before, &self.after) }

    pub fn approve(self) -> ApprovedForm { self.form.approve() }
}

impl BusinessForm {
    pub fn new(template: Vec<u8>, recipe: DocumentMacro) -> Self {
        Self { template, recipe, source: None }
    }

    /// Capture an existing template through the document file protection boundary.
    pub fn open_template(path: PathBuf, recipe: DocumentMacro) -> Result<Self, FileError> {
        Ok(BusinessFormTemplate::open(path)?.with_recipe(recipe))
    }

    pub fn verify_source(&self) -> Result<(), FileError> {
        self.source.as_ref().map_or(Ok(()), |source| source.verify_source())
    }

    pub fn preview(&self, values: &BTreeMap<String, String>) -> Result<FormReview, ReplayError> {
        let (editor, version) = self.recipe.stage(&self.template, values)?;
        Ok(FormReview { editor, version, source: self.source.clone() })
    }
}

pub struct FormReview {
    editor: Jueony,
    version: DocumentVersion,
    source: Option<Arc<FileBinding>>,
}

impl FormReview {
    pub fn paragraph(&self, paragraph: crate::Paragraph) -> Result<&str, DocumentError> {
        self.editor.paragraph(self.version, paragraph)
    }

    pub fn document_bytes(&self, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.editor.encode_document(self.version, format)
    }

    pub fn approve(self) -> ApprovedForm {
        ApprovedForm(self)
    }
}

pub struct ApprovedForm(FormReview);

impl ApprovedForm {
    /// Prepare a separate, unbound editing copy from a verified file template.
    pub fn verified_copy_bytes(&self) -> Result<(Vec<u8>, DocumentFormat), FileError> {
        let source = self.0.source.as_ref().ok_or(FileError::NoFileBinding)?;
        #[cfg(windows)]
        let _source_guard = source.hold_verified_source()?;
        let format = source.format();
        let bytes = self.0.document_bytes(format).map_err(FileError::Document)?;
        #[cfg(not(windows))]
        source.verify_source()?;
        Ok((bytes, format))
    }

    /// Publish the reviewed document to a new destination using exclusive file creation.
    pub fn save_new_file(&mut self, path: PathBuf) -> Result<SaveReceipt, FileError> {
        let Some(source) = &self.0.source else {
            return self.0.editor.save_new_file(self.0.version, path);
        };
        let mut target = FileBinding::new_target(path)?;
        if source.format() != target.format() {
            return Err(FileError::FormatMismatch);
        }
        #[cfg(windows)]
        let _source_guard = source.hold_verified_source()?;
        let bytes = self.0.document_bytes(target.format()).map_err(FileError::Document)?;
        #[cfg(not(windows))]
        source.verify_source()?;
        target.save(self.0.version, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macro_replay::VariableType;
    use crate::{Paragraph, ReplaceText, TextRange, open};

    #[test]
    fn official_letter_enclosure_is_optional_and_saved_as_reviewed_text() {
        let mut values = BTreeMap::from([
            ("title".into(), "제목".into()),
            ("recipient".into(), "수신처".into()),
            ("request".into(), "검토 요청".into()),
        ]);
        let draft = BasicDraft::OfficialLetter;
        let body = Paragraph { section: 0, index: 1 };
        let old = "공문 · 제목: 제목 / 수신: 수신처 / 요청: 검토 요청";
        assert_eq!(draft.preview(&values).unwrap().paragraph(body).unwrap(), old);
        for empty in ["", " 　"] {
            values.insert(BasicDraft::ENCLOSURE_VARIABLE.into(), empty.into());
            assert_eq!(draft.preview(&values).unwrap().paragraph(body).unwrap(), old);
        }
        for invalid in ["줄\n바꿈", "제어\u{7f}", "줄\u{2028}구분", &"𐀀".repeat(81)] {
            values.insert(BasicDraft::ENCLOSURE_VARIABLE.into(), invalid.into());
            assert_eq!(draft.preview(&values).err(), Some(ReplayError::InvalidVariable("enclosure".into())));
        }
        assert!(BasicDraft::valid_enclosure_title(&"𐀀".repeat(80)));

        let title = "설명서 ① 📝 ${title}";
        values.insert(BasicDraft::ENCLOSURE_VARIABLE.into(), title.into());
        assert_eq!(draft.preview(&values).unwrap().paragraph(body).unwrap(), format!("{old} / 붙임: {title}"));
        values.insert("enclosure2".into(), "점검표 🧾".into());
        values.remove(BasicDraft::ENCLOSURE_VARIABLE);
        assert_eq!(draft.preview(&values).unwrap().paragraph(body).unwrap(), format!("{old} / 붙임: 점검표 🧾"));
        values.insert(BasicDraft::ENCLOSURE_VARIABLE.into(), title.into());
        values.insert("enclosure2".into(), "크".repeat(161));
        assert_eq!(draft.preview(&values).err(), Some(ReplayError::InvalidVariable("enclosure2".into())));
        values.insert("enclosure2".into(), "점검표 🧾".into());
        let expected = format!("{old} / 붙임 1: {title} / 붙임 2: 점검표 🧾");
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("approved.hwpx");
        let occupied = directory.path().join("existing.hwpx");
        std::fs::write(&occupied, b"existing").unwrap();
        let review = draft.preview(&values).unwrap();
        assert_eq!(review.paragraph(body).unwrap(), expected);
        drop(review);
        assert!(!target.exists());

        let mut approved = draft.preview(&values).unwrap().approve();
        assert_eq!(approved.save_new_file(occupied.clone()), Err(FileError::TargetExists));
        assert_eq!(std::fs::read(occupied).unwrap(), b"existing");
        assert_eq!(approved.save_new_file(target.clone()).unwrap().format, DocumentFormat::Hwpx);
        let mut reopened = open();
        let version = reopened.open_file(target).unwrap();
        assert_eq!(reopened.paragraph(version, body).unwrap(), expected);
        let notice = Paragraph { section: 0, index: 0 };
        assert_eq!(reopened.paragraph(version, notice).unwrap(), BasicDraft::NOTICE);
    }

    #[test]
    fn nr23_file_template_requires_approval_and_protects_the_bound_source_and_destination() {
        for (format, ext, other_ext) in [
            (DocumentFormat::Hwp, "hwp", "hwpx"),
            (DocumentFormat::Hwpx, "hwpx", "hwp"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join(format!("source.{ext}"));
            let output = dir.path().join(format!("output.{ext}"));
            let occupied = dir.path().join(format!("occupied.{ext}"));
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "부서: DEPT",
            }).unwrap();
            editor.save_new_file(version, source.clone()).unwrap();
            let original = std::fs::read(&source).unwrap();
            std::fs::write(&occupied, b"existing destination").unwrap();
            let mut recipe = DocumentMacro::default();
            recipe.declare_variable("department", VariableType::Text).unwrap();
            recipe.add_replacement("DEPT", "${department}").unwrap();
            assert!(matches!(
                BusinessForm::open_template(dir.path().join(format!("missing.{ext}")), recipe.clone()),
                Err(FileError::NotFound)
            ));
            let form = BusinessForm::open_template(source.clone(), recipe).unwrap();
            let values = BTreeMap::from([("department".into(), "기록팀".into())]);

            drop(form.preview(&values).unwrap());
            assert!(!output.exists());
            assert_eq!(std::fs::read(&source).unwrap(), original);

            let mut approved = form.preview(&values).unwrap().approve();
            let (copy_bytes, copy_format) = approved.verified_copy_bytes().unwrap();
            assert_eq!(copy_format, format);
            let copy = editor.open_document(&copy_bytes).unwrap();
            assert_eq!(editor.paragraph(copy, paragraph).unwrap(), "부서: 기록팀");
            assert!(matches!(editor.save_document(copy), Err(FileError::NoFileBinding)));
            assert!(!output.exists());
            assert_eq!(std::fs::read(&source).unwrap(), original);

            let wrong_format = dir.path().join(format!("output.{other_ext}"));
            assert_eq!(approved.save_new_file(wrong_format.clone()), Err(FileError::FormatMismatch));
            assert!(!wrong_format.exists());
            assert_eq!(approved.save_new_file(source.clone()), Err(FileError::TargetExists));
            assert_eq!(approved.save_new_file(occupied.clone()), Err(FileError::TargetExists));
            assert_eq!(std::fs::read(&occupied).unwrap(), b"existing destination");
            assert_eq!(approved.save_new_file(output.clone()).unwrap().format, format);
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph(saved, paragraph).unwrap(), "부서: 기록팀");
            assert_eq!(std::fs::read(&source).unwrap(), original);

            let mut stale = form.preview(&values).unwrap().approve();
            let failed = dir.path().join(format!("failed.{ext}"));
            std::fs::write(&source, b"external change").unwrap();
            assert_eq!(stale.verified_copy_bytes(), Err(FileError::ExternalChange));
            assert_eq!(stale.save_new_file(failed.clone()), Err(FileError::ExternalChange));
            assert_eq!(std::fs::read(&source).unwrap(), b"external change");
            assert!(!failed.exists());
            std::fs::remove_file(&source).unwrap();
            assert_eq!(stale.save_new_file(source.clone()), Err(FileError::NotFound));
            assert!(!source.exists());
            assert!(!failed.exists());
        }
    }

    #[test]
    fn nr23_form_replays_and_publishes_only_reviewed_copies() {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut original = open();
            let blank = original.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let recorded_range = TextRange { paragraph, bytes: 0..0 };
            let version = original.replace_text(ReplaceText {
                version: blank,
                range: recorded_range.clone(),
                replacement: "보고 건수: COUNT",
            }).unwrap();
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join(format!("source.{extension}"));
            original.save_new_file(version, source.clone()).unwrap();
            let input = std::fs::read(&source).unwrap();

            let mut recorder = open();
            let recording = recorder.open_document(&input).unwrap();
            let mut recipe = DocumentMacro::default();
            recipe.record_replace(&mut recorder, ReplaceText {
                version: recording,
                range: recorded_range,
                replacement: "결과 ",
            }).unwrap();
            recipe.declare_variable("count", VariableType::Integer).unwrap();
            recipe.add_replacement("COUNT", "${count}").unwrap();
            let form = BusinessForm::new(input.clone(), recipe);
            let values = |count: &str| BTreeMap::from([("count".to_owned(), count.to_owned())]);

            assert_eq!(form.preview(&values("1.5")).err(), Some(ReplayError::InvalidVariable("count".into())));
            for count in ["12", "34"] {
                let review = form.preview(&values(count)).unwrap();
                let mut verifier = open();
                let draft = verifier.open_document(&review.document_bytes(format).unwrap()).unwrap();
                let expected = format!("결과 보고 건수: {count}");
                assert_eq!(verifier.paragraph(draft, paragraph).unwrap(), expected);
                let mut approved = review.approve();
                assert_eq!(approved.save_new_file(source.clone()), Err(FileError::TargetExists));
                let output = dir.path().join(format!("output-{count}.{extension}"));
                approved.save_new_file(output.clone()).unwrap();
                let saved = verifier.open_file(output).unwrap();
                assert_eq!(verifier.paragraph(saved, paragraph).unwrap(), expected);
            }

            let mut broken = DocumentMacro::default();
            broken.add_replacement("COUNT", "99").unwrap();
            broken.add_replacement("missing", "failure").unwrap();
            let broken = BusinessForm::new(input.clone(), broken);
            assert_eq!(broken.preview(&BTreeMap::new()).err(), Some(ReplayError::MissingMatch));
            assert_eq!(std::fs::read(source).unwrap(), input);
        }
    }
}
