use jueony_editor_native::{DocumentError, DocumentFormat, open};
use sha2::{Digest, Sha256};

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
    0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
    120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
    0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn versioned_png_background_protects_source_and_undoes_in_both_formats() {
    let mut editor = open();
    let fixture = editor.create_document().unwrap();
    let sha: [u8; 32] = Sha256::digest(PNG).into();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let file = editor.encode_document(fixture, format).unwrap();
        let source = editor.open_document(&file).unwrap();
        let baseline = editor.encode_document(source, format).unwrap();
        assert_eq!(editor.set_section_png_background(source, 0, PNG, [0; 32]), Err(DocumentError::Unsupported));
        assert_eq!(editor.section_png_background_sha256(source, 0), Ok(None));
        let edited = editor.set_section_png_background(source, 0, PNG, sha).unwrap_or_else(|e| panic!("{format:?}: {e:?}"));
        assert_eq!(edited.revision, source.revision + 1);
        assert_eq!(editor.set_section_png_background(source, 0, PNG, sha), Err(DocumentError::StaleVersion));
        assert_eq!(editor.set_section_png_background(edited, 0, PNG, sha), Ok(edited));
        let saved = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.section_png_background_sha256(reopened, 0), Ok(Some(sha)));
        assert_eq!(editor.set_section_solid_background(reopened, 0, None), Err(DocumentError::Unsupported));
        let restored = editor.undo(edited).unwrap();
        assert_eq!(editor.section_png_background_sha256(restored, 0), Ok(None));
        assert_eq!(editor.encode_document(restored, format).unwrap(), baseline);
        let redone = editor.redo(restored).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
    }
}
