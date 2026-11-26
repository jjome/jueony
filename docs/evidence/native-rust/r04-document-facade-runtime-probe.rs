use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, PageLayout, Paragraph,
    ReplaceText, TextRange, open,
};
use std::{fs, path::PathBuf};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const ORIGINAL: &str = "공개 경계 𐐷";
const EDITED: &str = "수정된 본문";

fn first_page(editor: &Jueony, version: DocumentVersion) -> PageLayout {
    editor.page_layout(version, 0..1).unwrap()
}

fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).expect("disposable directory"));
    for (format, extension, other) in [
        (DocumentFormat::Hwp, "hwp", "hwpx"),
        (DocumentFormat::Hwpx, "hwpx", "hwp"),
    ] {
        let source = root.join(format!("source.{extension}"));
        let wrong = root.join(format!("wrong.{other}"));
        let mut writer = open();
        let blank = writer.create_document().unwrap();
        let version = writer.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: ORIGINAL,
        }).unwrap();
        writer.save_new_file(version, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        fs::copy(&source, &wrong).unwrap();

        let mut consumer = open();
        let opened = consumer.open_file(source.clone()).unwrap();
        let page = first_page(&consumer, opened);
        assert_eq!(page.total_pages, 1);
        assert_eq!(page.pages[0].index, 0);
        assert!(page.pages[0].text.iter().any(|run| run.text.contains(ORIGINAL)));
        let encoded = consumer.encode_document(opened, format).unwrap();
        let reopened = consumer.open_document(&encoded).unwrap();
        assert_ne!(reopened.document, opened.document);
        assert_eq!(consumer.paragraph(reopened, FIRST).unwrap(), ORIGINAL);
        assert_eq!(first_page(&consumer, reopened), page);

        assert_eq!(consumer.open_document(&[]), Err(DocumentError::InvalidDocument));
        assert_eq!(consumer.open_document(b"not a supported document"), Err(DocumentError::Unsupported));
        assert_eq!(consumer.open_file(wrong.clone()), Err(FileError::FormatMismatch));
        assert_eq!(consumer.page_layout(opened, 0..2), Err(DocumentError::InvalidPageRange));
        assert_eq!(first_page(&consumer, opened), page);

        let edited = consumer.replace_text(ReplaceText {
            version: opened, range: TextRange { paragraph: FIRST, bytes: 0..ORIGINAL.len() }, replacement: EDITED,
        }).unwrap();
        assert_eq!(edited.document, opened.document);
        assert_ne!(edited, opened);
        assert_eq!(consumer.page_layout(opened, 0..1), Err(DocumentError::StaleVersion));
        assert_eq!(consumer.encode_document(opened, format), Err(DocumentError::StaleVersion));
        assert_eq!(consumer.paragraph(reopened, FIRST).unwrap(), ORIGINAL);
        assert_eq!(consumer.paragraph(edited, FIRST).unwrap(), EDITED);
        let undone = consumer.undo(edited).unwrap();
        assert_eq!(first_page(&consumer, undone), page);
        assert_eq!(fs::read(source).unwrap(), original);
        assert_eq!(fs::read(wrong).unwrap(), original);
        println!("{extension}: public open/layout/encode, typed errors, revision/undo, source preserved");
    }
}
