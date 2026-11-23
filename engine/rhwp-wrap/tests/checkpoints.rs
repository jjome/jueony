use rhwp_wrap::{new_document, BodyParagraph, CheckpointError, DocumentEdit, NewDocument, TextRange};

#[test]
fn checkpoints_restore_content_and_reject_foreign_or_discarded_tokens() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let mut other = new_document(NewDocument::default()).unwrap();
    let empty = document.checkpoint().unwrap();
    let body = BodyParagraph { section: 0, paragraph: 0 };
    document
        .apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: body, bytes: 0..0 },
            replacement: "한글🙂",
        })
        .unwrap();
    let edited = document.checkpoint().unwrap();

    assert_eq!(other.restore_checkpoint(&empty), Err(CheckpointError::InvalidCheckpoint));
    assert_eq!(other.discard_checkpoint(&edited), Err(CheckpointError::InvalidCheckpoint));
    document.restore_checkpoint(&empty).unwrap();
    assert_eq!(document.paragraph_text(body).unwrap(), "");
    document.restore_checkpoint(&edited).unwrap();
    assert_eq!(document.paragraph_text(body).unwrap(), "한글🙂");
    document.discard_checkpoint(&empty).unwrap();
    assert_eq!(document.restore_checkpoint(&empty), Err(CheckpointError::InvalidCheckpoint));
    assert_eq!(document.discard_checkpoint(&empty), Err(CheckpointError::InvalidCheckpoint));
    assert_eq!(document.paragraph_text(body).unwrap(), "한글🙂");
}
