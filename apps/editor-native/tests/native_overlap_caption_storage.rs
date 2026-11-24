use jueony_editor_native::{
    BodyObjectAddress, BodyObjectStory, DocumentError, DocumentFormat, DocumentVersion, Jueony,
    Paragraph, ReplaceBodyObjectText, ReplaceText, TextRange, open,
};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const POSITIVE: &[u8] = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g105-g106-caption-positive.hwp");
const NEGATIVE: &[u8] = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g105-g106-caption-negative.hwp");
const LEADING: Paragraph = Paragraph { section: 0, index: 0 };

fn edit_leading(editor: &mut Jueony, version: DocumentVersion) -> DocumentVersion {
    editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph: LEADING, bytes: 0.."앞".len() },
        replacement: "가",
    }).unwrap()
}

fn reopen(path: &Path, expected: &[u8], pages: &[jueony_editor_native::DocumentPage], first: &str) {
    assert_eq!(fs::read(path).unwrap(), expected);
    let mut editor = open();
    let version = editor.open_file(path.to_owned()).unwrap();
    assert_eq!(editor.page_layout(version, 0..1).unwrap().pages, pages);
    assert_eq!(editor.paragraph(version, LEADING), Ok(first));
}

#[test]
fn combined_hwp_overlap_file_saves_preserve_caption_offset_and_undo() {
    let tmp = tempfile::tempdir().unwrap();
    for (name, bytes, source_hash) in [
        ("positive", POSITIVE, "26eaf40bc2880304211af21fe66bb491885beb59b47c7c61952137d9f0cdcc88"),
        ("negative", NEGATIVE, "5053db1dc2a7251340a20bd4e2fe0cb52c90e224915adc455598cba75f5b5e3f"),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), source_hash);
        let source = tmp.path().join(format!("{name}-source.hwp"));
        let copy = tmp.path().join(format!("{name}-copy.hwp"));
        let bound = tmp.path().join(format!("{name}-bound.hwp"));
        fs::write(&source, bytes).unwrap();
        fs::write(&bound, bytes).unwrap();
        let mut editor = open();
        let original = editor.open_file(source.clone()).unwrap();
        let original_layout = editor.page_layout(original, 0..1).unwrap();
        assert_eq!(original_layout.total_pages, 1);
        assert_eq!(original_layout.pages[0].tables.len(), 2);
        let owner = BodyObjectAddress { anchor: Paragraph { section: 0, index: 2 }, control: 0 };
        assert_eq!(editor.body_object_text(original, owner, BodyObjectStory::Caption, 0), Ok("표  "));
        assert_eq!(editor.replace_body_object_text(ReplaceBodyObjectText {
            version: original, owner, story: BodyObjectStory::Caption, paragraph: 0,
            bytes: 0.."표".len(), replacement: "가",
        }), Err(DocumentError::Unsupported));
        assert!(editor.undo(original).is_err());
        assert_eq!(editor.save_document(original).unwrap().format, DocumentFormat::Hwp);
        assert_eq!(fs::read(&source).unwrap(), bytes);

        let edited = edit_leading(&mut editor, original);
        let edited_layout = editor.page_layout(edited, 0..1).unwrap();
        assert_eq!(edited_layout.pages[0].tables, original_layout.pages[0].tables);
        assert_eq!(editor.save_new_file(edited, copy.clone()).unwrap().format, DocumentFormat::Hwp);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        let edited_bytes = fs::read(&copy).unwrap();
        assert_ne!(&edited_bytes, bytes);
        reopen(&copy, &edited_bytes, &edited_layout.pages, "가 본문");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.save_document(undone).unwrap().path, copy);
        reopen(&copy, bytes, &original_layout.pages, "앞 본문");

        let mut editor = open();
        let normal = editor.open_file(bound.clone()).unwrap();
        let edited = edit_leading(&mut editor, normal);
        assert_eq!(editor.save_document(edited).unwrap().path, bound);
        reopen(&bound, &edited_bytes, &edited_layout.pages, "가 본문");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.save_document(undone).unwrap().path, bound);
        reopen(&bound, bytes, &original_layout.pages, "앞 본문");
        assert_eq!(fs::read(source).unwrap(), bytes);
        println!("{name}: saved edited SHA-256 {:x}, Undo restored input bytes", Sha256::digest(edited_bytes));
    }
}

#[test]
#[ignore = "requires the generated N001_MATRIX_DIR corpus from overlap_tail_storage"]
fn n001_caption_direction_matrix_save_as_matches_raw_reopened_projection() {
    let corpus = std::path::PathBuf::from(std::env::var_os("N001_MATRIX_DIR").unwrap());
    let scratch = tempfile::tempdir().unwrap();
    for placement in ["above", "below", "right"] {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let name = format!("{placement}.{extension}");
            let original = fs::read(corpus.join(&name)).unwrap();
            let expected = fs::read(corpus.join(format!("{placement}-edited.{extension}"))).unwrap();
            let source = scratch.path().join(&name);
            let output = scratch.path().join(format!("{placement}-copy.{extension}"));
            fs::write(&source, &original).unwrap();
            let mut editor = open();
            let version = editor.open_file(source.clone()).unwrap();
            let edited = edit_leading(&mut editor, version);
            let live = editor.page_layout(edited, 0..1).unwrap();
            let receipt = editor.save_new_file(edited, output.clone()).unwrap();
            assert_eq!((receipt.format, receipt.path), (format, output.clone()));
            reopen(&output, &expected, &live.pages, "가 본문");
            assert_eq!(fs::read(&source).unwrap(), original);
        }
    }
}
