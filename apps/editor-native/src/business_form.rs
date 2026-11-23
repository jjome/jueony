use std::{collections::BTreeMap, path::PathBuf};

use crate::macro_replay::{DocumentMacro, ReplayError};
use crate::{DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, SaveReceipt};

pub struct BusinessForm {
    template: Vec<u8>,
    recipe: DocumentMacro,
}

impl BusinessForm {
    pub fn new(template: Vec<u8>, recipe: DocumentMacro) -> Self {
        Self { template, recipe }
    }

    pub fn preview(&self, values: &BTreeMap<String, String>) -> Result<FormReview, ReplayError> {
        let (editor, version) = self.recipe.stage(&self.template, values)?;
        Ok(FormReview { editor, version })
    }
}

pub struct FormReview {
    editor: Jueony,
    version: DocumentVersion,
}

impl FormReview {
    pub fn document_bytes(&self, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.editor.encode_document(self.version, format)
    }

    pub fn approve(self) -> ApprovedForm {
        ApprovedForm(self)
    }
}

pub struct ApprovedForm(FormReview);

impl ApprovedForm {
    /// Publish the reviewed document to a new destination using exclusive file creation.
    pub fn save_new_file(&mut self, path: PathBuf) -> Result<SaveReceipt, FileError> {
        self.0.editor.save_new_file(self.0.version, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macro_recipe::BodyReplacementRecipe;
    use crate::macro_replay::VariableType;
    use crate::{Paragraph, ReplaceText, TextRange, open};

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
            recipe.add_replacement(BodyReplacementRecipe::new("COUNT", "${count}").unwrap());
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
            broken.add_replacement(BodyReplacementRecipe::new("COUNT", "99").unwrap());
            broken.add_replacement(BodyReplacementRecipe::new("missing", "failure").unwrap());
            let broken = BusinessForm::new(input.clone(), broken);
            assert_eq!(broken.preview(&BTreeMap::new()).err(), Some(ReplayError::MissingMatch));
            assert_eq!(std::fs::read(source).unwrap(), input);
        }
    }
}
