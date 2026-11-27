use jueony_editor_native::{DocumentError, FileError, Paragraph, ReplaceText, TextRange, open};
use std::fs;

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[cfg(windows)]
#[test]
fn protected_edit_session_only_publishes_a_new_encrypted_copy() {
    use jueony_editor_native::PreparedFileOpen;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument};

    let scratch = tempfile::tempdir().unwrap();
    let password = zeroize::Zeroizing::new([b'a'; 16]);
    let wrong = zeroize::Zeroizing::new([b'b'; 16]);
    let editor = open();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = |stem| scratch.path().join(format!("{stem}.{extension}"));
        let source = path("source");
        let target = path("saved");
        let existing = path("existing");
        let rejected = path("rejected");
        let before = "이전 본문";
        let after = "새 본문 𐐷";
        let mut document = rhwp_wrap::new_document(NewDocument::A4Portrait).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: rhwp_wrap::TextRange { paragraph: BodyParagraph { section: 0, paragraph: 0 }, bytes: 0..0 },
            replacement: "이전 본문 · ㅋㅋㅋ",
        }).unwrap();
        let original = document.encode_password_protected_copy(format, &*password).unwrap();
        fs::write(&source, &original).unwrap();
        fs::write(&existing, b"existing").unwrap();
        let prepare = || match editor.prepare_file_open(source.clone()).unwrap() {
            PreparedFileOpen::Protected(ticket) => ticket,
            PreparedFileOpen::Plain(_) => panic!("expected protected input"),
        };
        assert!(matches!(prepare().authenticate_for_copy(&*wrong),
            Err(FileError::Document(DocumentError::ProtectedDocument))));
        let mut session = prepare().authenticate_for_copy(&*password).unwrap();
        let initial = session.revision();
        let range = || TextRange { paragraph: BODY, bytes: 0..before.len() };
        assert_eq!(session.replace_confirmed_body_range(initial, range(), "mismatch", after),
            Err(FileError::Document(DocumentError::InvalidRange)));
        assert_eq!(session.replace_unique_first_paragraph_text(initial, "ㅋㅋ", after),
            Err(FileError::Document(DocumentError::InvalidRange)));
        assert_eq!(session.replace_unique_first_paragraph_text(initial, "없는 원문", after),
            Err(FileError::Document(DocumentError::InvalidRange)));
        let edited = session.replace_unique_first_paragraph_text(initial, before, after).unwrap();
        assert_eq!(session.replace_confirmed_body_range(initial, range(), before, after),
            Err(FileError::Document(DocumentError::StaleVersion)));
        assert_eq!(session.save_new_copy(initial, rejected.clone(), &*password),
            Err(FileError::Document(DocumentError::StaleVersion)));
        assert_eq!(session.save_new_copy(edited, rejected.clone(), &*wrong),
            Err(FileError::Document(DocumentError::ProtectedDocument)));
        assert!(!rejected.exists());
        assert_eq!(session.save_new_copy(edited, existing.clone(), &*password), Err(FileError::TargetExists));
        assert_eq!(session.save_new_copy(edited, source.clone(), &*password), Err(FileError::TargetExists));
        assert_eq!(fs::read(&existing).unwrap(), b"existing");
        assert_eq!(session.save_new_copy(edited, target.clone(), &*password).unwrap(), target);
        let saved = fs::read(&target).unwrap();
        assert!(matches!(rhwp_wrap::open_document(&saved), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
        let page = rhwp_wrap::password_protected_first_page(&saved, format, &*password).unwrap();
        assert!(page.text.iter().any(|run| run.text.contains(after)));
        assert_eq!(fs::read(&source).unwrap(), original);

        let pending = prepare();
        let moved = path("moved");
        fs::rename(&source, &moved).unwrap();
        fs::write(&source, &original).unwrap();
        assert!(matches!(pending.authenticate_for_copy(&*password), Err(FileError::ExternalChange)));
        assert_eq!(session.save_new_copy(edited, rejected.clone(), &*password), Err(FileError::ExternalChange));
        assert!(!rejected.exists());
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&moved).unwrap(), original);
        assert_eq!(fs::read(&target).unwrap(), saved);
    }
}

#[cfg(windows)]
#[test]
fn password_copy_preserves_bound_source_and_undo() {
    password_copy("hwpx");
}

#[cfg(windows)]
#[test]
fn password_copy_preserves_bound_hwp_source_and_undo() {
    password_copy("hwp");
}

#[cfg(windows)]
fn password_copy(extension: &str) {
    use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftSnapshot, PasswordCopyError};

    let (format, wire_format) = if extension == "hwp" {
        (DocumentFormat::Hwp, rhwp_wrap::DocumentFormat::Hwp)
    } else {
        (DocumentFormat::Hwpx, rhwp_wrap::DocumentFormat::Hwpx)
    };
    let save = |editor: &jueony_editor_native::Jueony, version, path, password: &[u8], confirmation: &[u8]| {
        match format {
            DocumentFormat::Hwp => editor.export_password_protected_copy(version, path, format, password, confirmation),
            DocumentFormat::Hwpx => editor.export_password_protected_hwpx_copy(version, path, password, confirmation),
        }
    };

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join(format!("source.{extension}"));
    let copy = directory.path().join(format!("copy.{extension}"));
    let unused = directory.path().join(format!("unused.{extension}"));
    let password = zeroize::Zeroizing::new([b'a'; 16]);
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    editor.save_new_file(blank, source.clone()).unwrap();
    let original = fs::read(&source).unwrap();
    let edited = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: "암호 사본 𐐷",
    }).unwrap();

    assert_eq!(save(&editor, edited, unused.clone(), &*password, &[]),
        Err(PasswordCopyError::InvalidConfirmation));
    assert!(!unused.exists());
    let other = if extension == "hwp" { "hwpx" } else { "hwp" };
    let wrong_path = directory.path().join(format!("wrong.{other}"));
    assert_eq!(save(&editor, edited, wrong_path.clone(), &*password, &*password),
        Err(PasswordCopyError::File(FileError::FormatMismatch)));
    assert!(!wrong_path.exists());
    let recovery_path = directory.path().join("recovery");
    fs::create_dir(&recovery_path).unwrap();
    let recovery = DraftRecovery::open(&recovery_path).unwrap();
    let draft = DraftSnapshot::capture(&editor, edited, format).unwrap();
    let draft_id = recovery.publish(None, &draft).unwrap();
    let receipt = save(&editor, edited, copy.clone(), &*password, &*password).unwrap();
    assert_eq!(receipt.version, edited);
    assert_eq!(receipt.path, copy);
    let protected = fs::read(&copy).unwrap();
    rhwp_wrap::verify_password_protected_copy(&protected, wire_format, &*password).unwrap();
    assert_eq!(editor.open_file(copy.clone()), Err(FileError::Document(DocumentError::ProtectedDocument)));
    assert_eq!(editor.open_document(&protected), Err(DocumentError::ProtectedDocument));
    for invalid in [&[][..], &[b'b'; 16][..]] {
        assert!(matches!(editor.open_protected_file(copy.clone(), invalid),
            Err(FileError::Document(DocumentError::ProtectedDocument))));
    }
    assert!(matches!(editor.open_protected_file(source.clone(), &*password),
        Err(FileError::Document(DocumentError::InvalidDocument))));
    use jueony_editor_native::PreparedFileOpen;
    let PreparedFileOpen::Plain(plain) = editor.prepare_file_open(source.clone()).unwrap() else { panic!("plain selection") };
    let mut independent = open();
    let parsed = independent.attach_prepared_file(plain).unwrap();
    assert_eq!(independent.paragraph(parsed, BODY).unwrap(), "");
    let prepare_protected = |path| match editor.prepare_file_open(path).unwrap() {
        PreparedFileOpen::Protected(ticket) => ticket,
        PreparedFileOpen::Plain(_) => panic!("protected selection"),
    };
    let cancelled = prepare_protected(copy.clone());
    drop(cancelled);
    let rejected = prepare_protected(copy.clone());
    assert!(matches!(rejected.authenticate(&[b'b'; 16]),
        Err(FileError::Document(DocumentError::ProtectedDocument))));
    let locked = prepare_protected(copy.clone())
        .authenticate(&*password).unwrap();
    assert_eq!(locked.path(), copy);
    assert_eq!(locked.format(), format);
    assert_eq!(locked.page_count(), Ok(1));
    assert!(matches!(locked.preview_first_page(&[b'b'; 16]),
        Err(FileError::Document(DocumentError::ProtectedDocument))));
    let page = locked.preview_first_page(&*password).unwrap();
    assert_eq!(page.paint(windows::Win32::Foundation::HWND::default()), Err(FileError::InvalidTarget));
    drop(page);
    assert_eq!(recovery.drafts().unwrap(), vec![draft_id.clone()]);
    let mut restarted = open();
    let restored = recovery.read(&draft_id).unwrap().unwrap().restore(&mut restarted).unwrap();
    assert_eq!(restarted.paragraph(restored, BODY).unwrap(), "암호 사본 𐐷");
    assert_eq!(fs::read(&copy).unwrap(), protected);
    assert_eq!(save(&editor, edited, copy.clone(), &*password, &*password),
        Err(PasswordCopyError::File(FileError::TargetExists)));
    assert_eq!(fs::read(&copy).unwrap(), protected);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(editor.paragraph(edited, BODY).unwrap(), "암호 사본 𐐷");

    fs::write(&source, b"external replacement").unwrap();
    assert_eq!(save(&editor, edited, unused.clone(), &*password, &*password),
        Err(PasswordCopyError::File(FileError::ExternalChange)));
    assert!(!unused.exists());
    assert_eq!(fs::read(&source).unwrap(), b"external replacement");
    fs::write(&source, original).unwrap();
    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.paragraph(undone, BODY).unwrap(), "");
    assert_eq!(editor.save_document(undone).unwrap().path, source);

    let PreparedFileOpen::Protected(before_swap) = editor.prepare_file_open(copy.clone()).unwrap() else { panic!("protected selection") };
    let displaced = directory.path().join(format!("displaced.{extension}"));
    fs::rename(&copy, &displaced).unwrap();
    fs::copy(&displaced, &copy).unwrap();
    assert!(matches!(before_swap.authenticate(&*password), Err(FileError::ExternalChange)));
    assert_eq!(locked.page_count(), Err(FileError::ExternalChange));
    assert!(matches!(locked.preview_first_page(&*password), Err(FileError::ExternalChange)));
    assert_eq!(fs::read(&copy).unwrap(), protected);
    let unlocked_again = editor.open_protected_file(copy, &*password).unwrap();
    assert_eq!(unlocked_again.page_count(), Ok(1));
}

#[test]
fn saves_reopens_and_guards_the_current_file_in_both_formats() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();

    for extension in ["hwp", "hwpx"] {
        let path = directory.path().join(format!("업무 문서.{extension}"));
        let blank = editor.create_document().unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "한글 본문",
        }).unwrap();
        assert_eq!(editor.save_document(edited), Err(FileError::NoFileBinding));
        assert_eq!(editor.save_new_file(edited, path.clone()).unwrap().version, edited);
        assert_eq!(editor.save_new_file(edited, path.clone()), Err(FileError::TargetExists));

        let original = fs::read(&path).unwrap();
        let reopened = editor.open_file(path.clone()).unwrap();
        assert_eq!(editor.paragraph(reopened, BODY).unwrap(), "한글 본문");

        let updated = editor.replace_text(ReplaceText {
            version: edited,
            range: TextRange { paragraph: BODY, bytes: 0.."한글".len() },
            replacement: "새 문서의",
        }).unwrap();
        assert_eq!(editor.save_document(edited), Err(FileError::Document(DocumentError::StaleVersion)));
        assert_eq!(fs::read(&path).unwrap(), original);
        editor.save_document(updated).unwrap();
        assert_ne!(fs::read(&path).unwrap(), original);

        // Replacing the current on-disk contents must not grant fresh write authority.
        fs::write(&path, &original).unwrap();
        assert_eq!(editor.save_document(updated), Err(FileError::ExternalChange));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(editor.paragraph(updated, BODY).unwrap(), "새 문서의 본문");
    }
}

#[test]
fn closed_document_version_cannot_save_after_reopening_the_same_file() {
    use jueony_editor_native::DocumentFormat;

    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = directory.path().join(format!("source.{extension}"));
        let copy = directory.path().join(format!("copy.{extension}"));
        let blank = editor.create_document().unwrap();
        let created = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "한글 🧩",
        }).unwrap();
        editor.save_new_file(created, source.clone()).unwrap();
        editor.close_document(created).unwrap();
        let first = editor.open_file(source.clone()).unwrap();
        editor.close_document(first).unwrap();
        let current = editor.open_file(source.clone()).unwrap();
        assert_eq!(first.revision, current.revision);
        assert_ne!(first.document, current.document);
        let before = fs::read(&source).unwrap();
        let closed = Err(FileError::Document(DocumentError::DocumentNotFound));
        assert_eq!(editor.save_document(first), closed);
        assert_eq!(editor.save_new_file(first, copy.clone()), closed);
        assert!(!copy.exists());
        assert_eq!(fs::read(&source).unwrap(), before);

        let receipt = editor.save_new_file(current, copy.clone()).unwrap();
        assert_eq!((receipt.version, receipt.format), (current, format));
        assert_eq!(fs::canonicalize(receipt.path).unwrap(), fs::canonicalize(&copy).unwrap());
        let reloaded = editor.open_file(copy).unwrap();
        assert_eq!(editor.paragraph(reloaded, BODY), Ok("한글 🧩"));
        assert_eq!(fs::read(source).unwrap(), before);
    }
}

#[test]
fn a_file_with_the_wrong_extension_cannot_acquire_a_binding() {
    let folder = tempfile::tempdir().unwrap();
    let mut editor = open();
    let doc = editor.create_document().unwrap();
    let hwp = folder.path().join("correct.hwp");
    let wrong = folder.path().join("wrong.hwpx");

    editor.save_new_file(doc, hwp.clone()).unwrap();
    fs::copy(hwp, &wrong).unwrap();
    assert_eq!(editor.open_file(wrong), Err(FileError::FormatMismatch));
}

#[test]
fn g094_external_format_change_refuses_regular_save_until_explicit_rebinding() {
    use jueony_editor_native::DocumentFormat::{Hwp, Hwpx};

    for (original_format, original_ext, external_format, external_ext) in [
        (Hwp, "hwp", Hwpx, "hwpx"),
        (Hwpx, "hwpx", Hwp, "hwp"),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join(format!("연결 원본.{original_ext}"));
        let occupied = directory.path().join(format!("기존 대상.{external_ext}"));
        let external_copy = directory.path().join(format!("형식이 맞는 외부본.{external_ext}"));
        let saved_copy = directory.path().join(format!("새 바인딩.{external_ext}"));
        let mut external = open();
        let blank = external.create_document().unwrap();
        let different = external.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "외부 교체",
        }).unwrap();
        let replacement = external.encode_document(different, external_format).unwrap();
        fs::write(&external_copy, &replacement).unwrap();
        fs::write(&occupied, b"occupied").unwrap();

        let mut editor = open();
        let original = editor.create_document().unwrap();
        editor.save_new_file(original, source.clone()).unwrap();
        let original_bytes = fs::read(&source).unwrap();
        let original = editor.open_file(source.clone()).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: original,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "미저장 한글🙂",
        }).unwrap();

        // Truncate and write the existing file in place, without replacing its directory entry.
        fs::write(&source, &replacement).unwrap();
        assert_eq!(editor.save_document(edited), Err(FileError::ExternalChange));
        assert_eq!(editor.open_file(source.clone()), Err(FileError::FormatMismatch));
        assert_eq!(editor.save_new_file(edited, occupied.clone()), Err(FileError::TargetExists));
        assert_eq!(editor.save_document(edited), Err(FileError::ExternalChange));
        assert_eq!(editor.paragraph(edited, BODY), Ok("미저장 한글🙂"));
        assert_eq!(editor.encode_document(original, original_format), Err(DocumentError::StaleVersion));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.paragraph(undone, BODY), Ok(""));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.paragraph(redone, BODY), Ok("미저장 한글🙂"));
        assert_eq!(editor.save_document(redone), Err(FileError::ExternalChange));

        editor.save_new_file(redone, saved_copy.clone()).unwrap();
        let next = editor.replace_text(ReplaceText {
            version: redone,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "재저장 ",
        }).unwrap();
        editor.save_document(next).unwrap();
        let mut reader = open();
        let saved = reader.open_file(saved_copy).unwrap();
        assert_eq!(reader.paragraph(saved, BODY), Ok("재저장 미저장 한글🙂"));
        assert_eq!(fs::read(&source).unwrap(), replacement);
        assert_eq!(fs::read(&occupied).unwrap(), b"occupied");
        assert_ne!(original_bytes, replacement);
        let reopened = editor.open_file(external_copy.clone()).unwrap();
        assert_eq!(editor.paragraph(reopened, BODY), Ok("외부 교체"));
        assert!(fs::read(external_copy).unwrap() == replacement);
        println!("{original_ext} -> {external_ext}: same-file write, save/open refusal, history and explicit rebinding passed");
    }
}

#[test]
fn non_document_extensions_cannot_acquire_a_save_binding() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();
    let document = editor.create_document().unwrap();
    for extension in ["hwt", "docx", "pdf", "txt"] {
        let target = directory.path().join(format!("unsupported.{extension}"));
        assert_eq!(editor.save_new_file(document, target.clone()), Err(FileError::InvalidTarget));
        assert!(!target.exists());
        assert_eq!(editor.save_document(document), Err(FileError::NoFileBinding));
    }
}

#[cfg(windows)]
#[test]
fn a_same_byte_external_replacement_requires_an_explicit_new_binding() {
    let directory = tempfile::tempdir().unwrap();
    for (extension, names) in [
        ("hwp", ["bound", "previous", "pending"]),
        ("hwpx", ["bound", "previous", "pending"]),
        ("hwp", ["원본📄", "이전📄", "대기📄"]),
        ("hwpx", ["원본📄", "이전📄", "대기📄"]),
    ] {
        let [source, previous, copy] = names.map(|name| directory.path().join(format!("{name}.{extension}")));
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        editor.save_new_file(blank, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "저장 대기",
        }).unwrap();

        fs::rename(&source, &previous).unwrap();
        fs::copy(&previous, &source).unwrap();
        assert_eq!(editor.view_source(edited), Err(FileError::ExternalChange));
        assert_eq!(editor.save_document(edited), Err(FileError::ExternalChange));
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&previous).unwrap(), original);
        assert_eq!(editor.paragraph(edited, BODY), Ok("저장 대기"));

        let receipt = editor.save_new_file(edited, copy.clone()).unwrap();
        assert_eq!((receipt.path, receipt.version), (copy.clone(), edited));
        let mut reader = open();
        let reopened = reader.open_file(copy).unwrap();
        assert_eq!(reader.paragraph(reopened, BODY), Ok("저장 대기"));
        assert_eq!(fs::read(source).unwrap(), original);
    }
}
