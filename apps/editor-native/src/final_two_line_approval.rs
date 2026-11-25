use crate::macro_store::{MacroStore, MacroStoreError};
use crate::macro_store::final_two_line::{FinalTwoLineDirection, FinalTwoLineFormat, FinalTwoLineRecording};
use super::{DocumentError, DocumentFormat, DocumentVersion, Jueony, TextPosition};
use crate::view_preferences::DocumentContentFingerprint;
use crate::workspaces::WorkspaceId;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;

/// Current workspace, document tab/version, and collapsed body caret supplied by the editor session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FinalTwoLineTarget {
    pub workspace: WorkspaceId,
    pub version: DocumentVersion,
    pub caret: TextPosition,
}

pub struct FinalTwoLineReview {
    owner: Arc<()>,
    target: FinalTwoLineTarget,
    format: DocumentFormat,
    source: (PathBuf, DocumentContentFingerprint),
    content: [u8; 32],
    lines: [String; 2],
    evidence: rhwp_wrap::FinalTwoLinePasteEvidence,
}

pub struct ApprovedFinalTwoLinePaste(FinalTwoLineReview);

impl FinalTwoLineReview {
    pub fn prepare(
        editor: &Jueony, target: FinalTwoLineTarget, lines: [&str; 2],
    ) -> Result<Self, DocumentError> {
        let format = editor.host.bound_format(target.version)?;
        let source = editor.view_source(target.version).map_err(|_| DocumentError::InvalidDocument)?;
        let bytes = editor.encode_document(target.version, format)?;
        let content = Sha256::digest(&bytes).into();
        let mut copy = rhwp_wrap::open_document(&bytes).map_err(|_| DocumentError::InvalidDocument)?;
        let caret = rhwp_wrap::TextPosition {
            paragraph: rhwp_wrap::BodyParagraph {
                section: target.caret.paragraph.section,
                paragraph: target.caret.paragraph.index,
            },
            byte: target.caret.byte,
        };
        let evidence = copy.review_final_two_line_paste(caret, lines).map_err(|_| DocumentError::Unsupported)?;
        copy.paste_body(caret, caret, &lines).map_err(|_| DocumentError::EngineFailure)?;
        let copy_format = match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        let encoded = copy.encode(copy_format).map_err(|_| DocumentError::ContentLoss)?;
        let reopened = rhwp_wrap::open_document(&encoded).map_err(|_| DocumentError::InvalidDocument)?;
        reopened.verify_final_two_line_paste(&evidence).map_err(|_| DocumentError::EngineFailure)?;
        Ok(Self { owner: editor.host_identity(), target, format, source, content, lines: lines.map(str::to_owned), evidence })
    }

    fn recording(&self) -> FinalTwoLineRecording {
        let (source, local_style, english_style, rtl) = self.evidence.source_style();
        FinalTwoLineRecording {
            format: match self.format {
                DocumentFormat::Hwp => FinalTwoLineFormat::Hwp,
                DocumentFormat::Hwpx => FinalTwoLineFormat::Hwpx,
            },
            source: source.to_owned(),
            lines: self.lines.clone(),
            local_style: local_style.to_owned(),
            english_style: english_style.to_owned(),
            resolved_format: Some(self.evidence.resolved_format()),
            direction: match rtl {
                None => FinalTwoLineDirection::Default,
                Some(false) => FinalTwoLineDirection::Ltr,
                Some(true) => FinalTwoLineDirection::Rtl,
            },
        }
    }

    /// Check that a stored recording contains matching evidence for this freshly reviewed document.
    pub fn verify_recording(&self, recorded: &FinalTwoLineRecording) -> Result<(), DocumentError> {
        if recorded.resolved_format.is_none() || self.recording() != *recorded {
            return Err(DocumentError::StaleVersion);
        }
        Ok(())
    }

    pub fn approve(self) -> ApprovedFinalTwoLinePaste {
        ApprovedFinalTwoLinePaste(self)
    }
}

impl ApprovedFinalTwoLinePaste {
    pub fn apply_and_record(
        self, editor: &mut Jueony, current: FinalTwoLineTarget, store: &MacroStore, name: &str,
    ) -> Result<Result<DocumentVersion, MacroStoreError>, DocumentError> {
        let recipe = self.0.recording();
        self.apply(editor, current, || store.save_final_two_line_recording(current.workspace, name, &recipe))
    }

    pub fn replay(
        self, editor: &mut Jueony, current: FinalTwoLineTarget, store: &MacroStore, name: &str,
        recorded: &FinalTwoLineRecording,
    ) -> Result<Result<DocumentVersion, MacroStoreError>, DocumentError> {
        self.0.verify_recording(recorded)?;
        self.apply(editor, current, || store.require_final_two_line_recording(current.workspace, name, recorded))
    }

    fn apply(
        self, editor: &mut Jueony, current: FinalTwoLineTarget,
        finish: impl FnOnce() -> Result<(), MacroStoreError>,
    ) -> Result<Result<DocumentVersion, MacroStoreError>, DocumentError> {
        let review = self.0;
        if !Arc::ptr_eq(&review.owner, &editor.host_identity()) || current != review.target
            || editor.host.bound_format(current.version)? != review.format
            || editor.view_source(current.version).map_or(true, |source| source != review.source)
            || <[u8; 32]>::from(Sha256::digest(editor.encode_document(current.version, review.format)?)) != review.content
        {
            return Err(DocumentError::StaleVersion);
        }
        editor.host.final_two_line_paste_with_recording(
            current.version, current.caret, review.lines.each_ref().map(String::as_str), &review.evidence,
            finish,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    use crate::Paragraph;
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn final_two_line_v1_cannot_distinguish_original_character_format() {
        use crate::{CharacterFormat, FontWeight, FormatBodyText, TextRange};

        let scratch = tempfile::tempdir().unwrap();
        let mut work = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = work.apply(
            WorkspaceCommand::CreateWorkspace { name: "N039 formatting witness" },
        ).unwrap() else { panic!("expected a workspace") };
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let start = TextPosition { paragraph, byte: 0 };
        let text = "본문 가";
        let plain = editor.paste_body(blank, start, start, text).unwrap().version;
        let caret = TextPosition { paragraph, byte: text.len() };
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let original = scratch.path().join(format!("plain.{ext}"));
            fs::write(&original, editor.encode_document(plain, format).unwrap()).unwrap();
            let opened = editor.open_file(original).unwrap();
            let lines = ["첫 줄", "둘째 줄"];
            let plain_review = FinalTwoLineReview::prepare(
                &editor, FinalTwoLineTarget { workspace, version: opened, caret }, lines,
            ).unwrap();
            let styled = editor.set_body_character_format(FormatBodyText {
                version: opened,
                range: TextRange { paragraph, bytes: text.len() - "가".len()..text.len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let styled_path = scratch.path().join(format!("bold.{ext}"));
            fs::write(&styled_path, editor.encode_document(styled, format).unwrap()).unwrap();
            let reopened = editor.open_file(styled_path).unwrap();
            let styled_review = FinalTwoLineReview::prepare(
                &editor, FinalTwoLineTarget { workspace, version: reopened, caret }, lines,
            ).unwrap();

            // Both reviews produce the exact same persisted record, despite distinct saved shape evidence.
            let plain_record = plain_review.recording();
            let styled_record = styled_review.recording();
            assert_ne!(plain_record.resolved_format, styled_record.resolved_format);
            assert_eq!(plain_review.verify_recording(&plain_record), Ok(()));
            assert_eq!(styled_review.verify_recording(&plain_record), Err(DocumentError::StaleVersion));
            let legacy = FinalTwoLineRecording { resolved_format: None, ..plain_record.clone() };
            assert_eq!(plain_review.verify_recording(&legacy), Err(DocumentError::StaleVersion));
            assert_eq!(
                FinalTwoLineRecording { resolved_format: None, ..plain_record },
                FinalTwoLineRecording { resolved_format: None, ..styled_record },
            );
            assert_ne!(plain_review.evidence, styled_review.evidence);
        }
    }

    #[test]
    fn final_two_line_local_approval_is_atomic_in_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let mut work = WorkspaceStore::open(scratch.path()).unwrap();
        let store = MacroStore::open(scratch.path()).unwrap();
        let mut workspace = |name| match work.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            _ => panic!("expected a workspace"),
        };
        let first_workspace = workspace("N039 review");
        let second_workspace = workspace("N039 other");
        let mut editor = crate::open();
        let blank = editor.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let start = TextPosition { paragraph, byte: 0 };
        let input = "기존🙂";
        let seeded = editor.paste_body(blank, start, start, input).unwrap().version;
        let caret = TextPosition { paragraph, byte: input.len() };
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let source = scratch.path().join(format!("source.{extension}"));
            let original = editor.encode_document(seeded, format).unwrap();
            std::fs::write(&source, &original).unwrap();
            let version = editor.open_file(source.clone()).unwrap();
            let other_tab = editor.open_file(source.clone()).unwrap();
            let target = FinalTwoLineTarget { workspace: first_workspace, version, caret };
            let lines = [" 첫🚀", "둘째"];
            let review = |editor: &Jueony| FinalTwoLineReview::prepare(editor, target, lines).unwrap().approve();
            let before = editor.encode_document(version, format).unwrap();
            assert!(FinalTwoLineReview::prepare(&editor, target, ["only", ""]).is_err());
            let name = format!("two-line-{extension}");
            let legacy = scratch.path().join(format!("macro-definitions-{}.recordings.json", first_workspace.get()));
            let snapshot = serde_json::to_vec(&serde_json::json!({
                "schema":1, "workspace":first_workspace, "definitions":[{
                    "name":"v1", "recipe":{"variables":{},"commands":[{
                        "kind":"replace","section":0,"paragraph":0,"start":0,"end":1,
                        "paragraph_before":"a","replacement":"b"
                    }]}
                }]
            })).unwrap();
            fs::write(&legacy, &snapshot).unwrap();
            for current in [
                FinalTwoLineTarget { workspace: second_workspace, ..target },
                FinalTwoLineTarget { version: other_tab, ..target },
                FinalTwoLineTarget { caret: start, ..target },
            ] {
                assert!(matches!(review(&editor).apply_and_record(&mut editor, current, &store, &name),
                    Err(DocumentError::StaleVersion)));
            }
            let replacement_review = review(&editor);
            let moved = source.with_extension(format!("original.{extension}"));
            fs::rename(&source, &moved).unwrap();
            fs::copy(&moved, &source).unwrap();
            assert_eq!(fs::read(&source).unwrap(), original);
            assert!(matches!(replacement_review.apply_and_record(&mut editor, target, &store, &name),
                Err(DocumentError::StaleVersion)));
            assert!(store.load_final_two_line_recording(first_workspace, &name).unwrap().is_none());
            fs::remove_file(&source).unwrap();
            fs::rename(moved, &source).unwrap();

            let preparation = FinalTwoLineReview::prepare(&editor, target, lines).unwrap();
            let recipe = preparation.recording();
            store.save_final_two_line_recording(first_workspace, &format!("fixture-{extension}"), &recipe).unwrap();
            let records = scratch.path().join(format!("macro-definitions-{}.final-two-line-recordings.json", first_workspace.get()));
            // Exercise the recorded replay path independently of recording publication.
            let replay_name = format!("fixture-{extension}");
            let replay_snapshot = fs::read(&records).unwrap();
            drop(FinalTwoLineReview::prepare(&editor, target, lines).unwrap());
            assert!(matches!(review(&editor).replay(
                &mut editor, FinalTwoLineTarget { version: other_tab, ..target }, &store, &replay_name, &recipe,
            ), Err(DocumentError::StaleVersion)));
            assert_eq!(editor.encode_document(other_tab, format).unwrap(), before);
            assert_eq!(editor.undo(other_tab), Err(DocumentError::HistoryUnavailable));

            let edited_tab = editor.open_file(source.clone()).unwrap();
            let edited_target = FinalTwoLineTarget { version: edited_tab, ..target };
            let approval = FinalTwoLineReview::prepare(&editor, edited_target, lines).unwrap().approve();
            let updated = editor.paste_body(edited_tab, caret, caret, "외부 편집").unwrap().version;
            assert!(matches!(approval.replay(
                &mut editor, FinalTwoLineTarget { version: updated, ..edited_target }, &store, &replay_name, &recipe,
            ), Err(DocumentError::StaleVersion)));
            assert_eq!(editor.paragraph(updated, paragraph), Ok("기존🙂외부 편집"));
            let undone = editor.undo(updated).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(fs::read(&records).unwrap(), replay_snapshot);

            let previous = fs::read(&records).unwrap();
            let blocker = OpenOptions::new().read(true).share_mode(3).open(&records).unwrap();
            assert!(matches!(preparation.approve().apply_and_record(&mut editor, target, &store, &name),
                Ok(Err(MacroStoreError::Io(error))) if matches!(error.raw_os_error(), Some(5 | 32))));
            assert_eq!(fs::read(&records).unwrap(), previous);
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            drop(blocker);

            let stale = review(&editor);
            let applied = review(&editor).apply_and_record(&mut editor, target, &store, &name).unwrap().unwrap();
            assert_eq!(applied.revision, version.revision + 1);
            assert!(matches!(stale.apply_and_record(&mut editor, target, &store, &name), Err(DocumentError::StaleVersion)));
            assert_eq!(store.load_final_two_line_recording(first_workspace, &name).unwrap(), Some(recipe));
            assert!(store.load_final_two_line_recording(second_workspace, &name).unwrap().is_none());
            assert!(store.load_recording(first_workspace, "v1").unwrap().is_some());
            assert_eq!(fs::read(&legacy).unwrap(), snapshot);
            let output = scratch.path().join(format!("copy.{extension}"));
            editor.save_new_file(applied, output.clone()).unwrap();
            let mut fresh = crate::open();
            let reopened = fresh.open_file(output).unwrap();
            assert_eq!(fresh.paragraph(reopened, paragraph), Ok("기존🙂 첫🚀"));
            assert_eq!(fresh.paragraph(reopened, Paragraph { index: 1, ..paragraph }), Ok("둘째"));
            let undone = editor.undo(applied).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(source).unwrap(), original);
        }
    }
}
