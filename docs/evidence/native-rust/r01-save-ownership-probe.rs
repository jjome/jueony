use jueony_editor_native::{DocumentError, FileError, Paragraph, ReplaceText, TextRange, open};
use std::{fs, path::PathBuf};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const TEXT: &str = "문서 서비스 공개 저장";

fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).expect("disposable directory"));
    for extension in ["hwp", "hwpx"] {
        let source = root.join(format!("source.{extension}"));
        let wrong = root.join(format!("foreign.{extension}"));
        let mut editor = open();
        let initial = editor.create_document().unwrap();
        editor.save_new_file(initial, source.clone()).unwrap();
        let baseline = fs::read(&source).unwrap();
        let request = |version| ReplaceText {
            version, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        };
        let current = editor.replace_text(request(initial)).unwrap();

        let mut other = open();
        let foreign_initial = other.create_document().unwrap();
        let foreign = other.replace_text(request(foreign_initial)).unwrap();
        assert_eq!(foreign.revision, current.revision);
        assert_eq!(editor.save_document(foreign), Err(FileError::Document(DocumentError::DocumentNotFound)));
        assert_eq!(editor.save_new_file(foreign, wrong.clone()), Err(FileError::Document(DocumentError::DocumentNotFound)));
        assert_eq!(editor.save_document(initial), Err(FileError::Document(DocumentError::StaleVersion)));
        assert_eq!(fs::read(&source).unwrap(), baseline);
        assert!(!wrong.exists());

        let receipt = editor.save_document(current).unwrap();
        assert_eq!(receipt.version, current);
        assert_eq!(receipt.path, source);
        let verified = fs::read(&source).unwrap();
        assert_ne!(verified, baseline);
        let reopened = other.open_document(&verified).unwrap();
        assert_eq!(other.paragraph(reopened, BODY).unwrap(), TEXT);
        println!("{extension}: foreign and stale versions refused, verified save readback reopened");
    }
}
