use super::*;

use crate::{file_dialog::modal_test::{REVIEW_ARCHIVE_REQUEST, REVIEW_ATTACHMENT_REQUEST}, profile_directory::MACRO_TEST_PROFILE};
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, io::{Cursor, Read, Write}};
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK, SendMessageW};

use super::window_form_copy_test::{before_macro_review_response, drive_macro_steps, set_macro_test_input};
use super::window_tabs_test::on_test_desktop;

#[test]
#[ignore = "requires the Win32 file picker and isolated desktop"]
fn native_review_bundle_saves_only_approved_new_zip_in_both_formats() {
    const BODY: &str = "합성 공문 검토 문서";
    const MEMO: &str = "붙임 내용 확인";
    const ATTACHMENT: &[u8] = b"synthetic attachment\r\n";
    on_test_desktop("BusinessReviewBundle", |_| {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        let invoke = || unsafe {
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ExportReviewBundle as usize)), None);
        };
        invoke();
        assert_eq!(window.state.preview.borrow().notice(), Some("검토 묶음에 담을 본문 문서를 먼저 저장하세요."));

        for ext in ["hwp", "hwpx"] {
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let version = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..0 }, replacement: BODY,
            }).unwrap();
            let source_name = format!("검토 본문.{ext}");
            let source = scratch.path().join(&source_name);
            editor.save_new_file(version, source.clone()).unwrap();
            let original = std::fs::read(&source).unwrap();
            let attachment_name = format!("붙임 {ext}.txt");
            let attachment = scratch.path().join(&attachment_name);
            std::fs::write(&attachment, ATTACHMENT).unwrap();
            window.state.open_document_path(window.hwnd, source.clone());
            let document = window.state.preview.borrow().document_version();
            let tab = window.state.active_document_tab();
            let output = scratch.path().join(format!("review-{ext}.zip"));
            let occupied = scratch.path().join(format!("occupied-{ext}.zip"));
            std::fs::write(&occupied, b"existing ZIP path").unwrap();

            let run = |answer, output: &Path, save_expected| {
                REVIEW_ATTACHMENT_REQUEST.set(Some(attachment.clone()));
                set_macro_test_input(Some(MEMO));
                drive_macro_steps(&window, VecDeque::from([
                    ("검토 묶음 붙임", IDYES.0 as usize),
                    ("검토 묶음 메모", IDOK.0 as usize),
                    ("문서 검토 묶음 확인", answer),
                ]), Some((output.to_owned(), false)), save_expected, invoke);
                assert!(REVIEW_ATTACHMENT_REQUEST.take().is_none());
                set_macro_test_input(None);
                assert_eq!(window.state.active_document_tab(), tab);
                assert_eq!(window.state.preview.borrow().document_version(), document);
                assert_eq!(std::fs::read(&source).unwrap(), original);
            };

            run(IDCANCEL.0 as usize, &output, false);
            assert!(!output.exists());
            let replace = attachment.clone();
            before_macro_review_response(move || {
                let previous = replace.with_extension("old");
                std::fs::rename(&replace, &previous).unwrap();
                std::fs::copy(previous, replace).unwrap();
            });
            run(IDOK.0 as usize, &output, true);
            assert!(!output.exists());
            assert_eq!(window.state.preview.borrow().notice(), Some("검토한 본문 또는 붙임 파일이 변경되었습니다. 다시 선택하세요."));
            std::fs::remove_file(&attachment).unwrap();
            std::fs::rename(attachment.with_extension("old"), &attachment).unwrap();
            run(IDOK.0 as usize, &occupied, true);
            assert_eq!(std::fs::read(occupied).unwrap(), b"existing ZIP path");

            run(IDOK.0 as usize, &output, true);
            assert_eq!(window.state.preview.borrow().notice(), Some("문서 검토 묶음을 저장했습니다."));
            let bytes = std::fs::read(&output).unwrap();
            let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
            assert_eq!(archive.len(), 3);
            let mut entry = |path: &str| {
                let mut data = Vec::new();
                archive.by_name(path).unwrap().read_to_end(&mut data).unwrap();
                data
            };
            let manifest_bytes = entry("검토 기록.json");
            let manifest: serde_json::Value = serde_json::from_slice(&manifest_bytes).unwrap();
            assert_eq!(manifest["version"], 1);
            assert_eq!(manifest["purpose"], "review");
            assert_eq!(manifest["status"], "draft");
            assert_eq!(manifest["notes"], MEMO);
            let body_path = format!("본문/{source_name}");
            let attachment_path = format!("붙임/{attachment_name}");
            for (record, path, expected) in [
                (&manifest["document"], body_path.as_str(), original.as_slice()),
                (&manifest["attachments"][0], attachment_path.as_str(), ATTACHMENT),
            ] {
                assert_eq!(record["path"], path);
                assert_eq!(record["bytes"], expected.len());
                assert_eq!(record["sha256"], format!("{:x}", Sha256::digest(expected)));
                assert_eq!(entry(path), expected);
            }
            let reopened = editor.open_document(&entry(&body_path)).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok(BODY));
            assert_eq!(std::fs::read(attachment).unwrap(), ATTACHMENT);

            let expected_format = if ext == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
            run_review_open(&window, &output, Some(IDCANCEL.0 as usize));
            assert_eq!(window.state.active_document_tab(), tab);
            assert_eq!(window.state.preview.borrow().document_version(), document);
            run_review_open(&window, &output, Some(IDOK.0 as usize));
            assert_ne!(window.state.active_document_tab(), tab);
            assert_eq!(window.state.preview.borrow().notice(), Some("검증한 본문을 제목 없는 새 탭에 열었습니다."));
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, BODY);
            assert_eq!(window.state.preview.borrow().preferred_format(), expected_format);
            assert!(window.state.preview.borrow().file_path().is_none());
            close_detached_body(&window);
            assert_eq!(window.state.active_document_tab(), tab);
            assert_eq!(window.state.preview.borrow().document_version(), document);

            let replacement = output.clone();
            before_macro_review_response(move || {
                let previous = replacement.with_extension("old");
                std::fs::rename(&replacement, &previous).unwrap();
                std::fs::copy(previous, replacement).unwrap();
            });
            run_review_open(&window, &output, Some(IDOK.0 as usize));
            assert_eq!(window.state.active_document_tab(), tab);
            assert_eq!(window.state.preview.borrow().notice(), Some("검토 묶음 파일이 변경되었습니다. 다시 선택하세요."));
            assert_eq!(std::fs::read(&output).unwrap(), bytes);

            let bad = scratch.path().join(format!("invalid-{ext}.zip"));
            let members = [
                (body_path.as_str(), original.as_slice()),
                (attachment_path.as_str(), b"synthetic attachment\n\r".as_slice()),
                ("검토 기록.json", manifest_bytes.as_slice()),
            ];
            let corrupt = make_archive(&members);
            std::fs::write(&bad, &corrupt).unwrap();
            run_review_open(&window, &bad, None);
            assert_eq!(window.state.active_document_tab(), tab);
            assert!(window.state.preview.borrow().notice().unwrap().contains("검토 기록과 파일이 일치하지 않습니다."));
            assert_eq!(std::fs::read(&bad).unwrap(), corrupt);

            let listed = [
                (body_path.as_str(), original.as_slice()),
                (attachment_path.as_str(), ATTACHMENT),
                ("검토 기록.json", manifest_bytes.as_slice()),
            ];
            let mut extras = listed.to_vec();
            extras.push(("붙임/목록 밖.txt", b""));
            std::fs::write(&bad, make_archive(&extras)).unwrap();
            run_review_open(&window, &bad, None);
            assert_eq!(window.state.active_document_tab(), tab);
            assert!(window.state.preview.borrow().notice().unwrap().contains("파일 목록과 용량"));

            if ext == "hwpx" {
                let alias = attachment_path.to_ascii_uppercase();
                let mut duplicate = listed.to_vec();
                duplicate.push((&alias, ATTACHMENT));
                let mut raw = make_archive(&duplicate);
                let alias = alias.as_bytes();
                let duplicate_name = attachment_path.as_bytes();
                let positions: Vec<_> = raw.windows(alias.len()).enumerate()
                    .filter_map(|(index, window)| (window == alias).then_some(index)).collect();
                assert_eq!(positions.len(), 2, "an additional local and central member share the same name");
                for index in positions {
                    raw[index..index + alias.len()].copy_from_slice(duplicate_name);
                }
                std::fs::write(&bad, raw).unwrap();
                run_review_open(&window, &bad, None);
                assert_eq!(window.state.active_document_tab(), tab);
                assert!(window.state.preview.borrow().notice().unwrap().contains("파일 목록과 용량"));
            }
        }
        if let Some(path) = std::env::var_os("JUEONY_LEGACY_REVIEW_ZIP") {
            let path = PathBuf::from(path);
            let bytes = std::fs::read(&path).unwrap();
            let hash = format!("{:x}", Sha256::digest(&bytes));
            assert_eq!(hash, "33ae79d83d7b0bda9f0385d274bb94c2ba6a0f847ba634e1df09158d23f38b4f");
            let legacy = scratch.path().join(format!("검토-{hash}.zip"));
            std::fs::write(&legacy, &bytes).unwrap();
            let original_tab = window.state.active_document_tab();
            run_review_open(&window, &legacy, Some(IDOK.0 as usize));
            assert_ne!(window.state.active_document_tab(), original_tab);
            let preview = window.state.preview.borrow();
            assert!(preview.page().is_some());
            assert!(preview.file_path().is_none());
            assert_eq!(preview.preferred_format(), DocumentFormat::Hwpx);
            drop(preview);
            close_detached_body(&window);
            assert_eq!(window.state.active_document_tab(), original_tab);
            assert_eq!(std::fs::read(legacy).unwrap(), bytes);
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

fn run_review_open(window: &Window, path: &Path, answer: Option<usize>) {
    REVIEW_ARCHIVE_REQUEST.set(Some(path.to_owned()));
    let steps = answer.map(|answer| ("검토 묶음 본문 열기 확인", answer)).into_iter().collect();
    drive_macro_steps(window, steps, None, true, || unsafe {
        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::OpenReviewBundle as usize)), None);
    });
    assert!(REVIEW_ARCHIVE_REQUEST.take().is_none());
}

fn close_detached_body(window: &Window) {
    drive_macro_steps(window, VecDeque::from([("Jueony", IDNO.0 as usize)]), None, true,
        || window.state.close_active_tab(window.hwnd));
}

fn make_archive(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for &(path, bytes) in members {
        archive.start_file(path, zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}
