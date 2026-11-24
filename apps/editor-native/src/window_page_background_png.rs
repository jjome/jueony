use super::*;

use sha2::{Digest, Sha256};
use std::path::Path;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

impl WindowState {
    pub(super) fn change_section_png_background(&self, hwnd: HWND) {
        let target = self.preview.borrow().body_insertion();
        let Ok(target) = target else {
            return self.set_notice(hwnd, "본문에 캐럿을 두고 첫 쪽 배경 그림을 선택하세요.");
        };
        let path = match open_png(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        self.approve_section_png_background(hwnd, target, &path, || {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let question = format!("‘{name}’을 현재 구역의 첫 쪽 배경으로 넣을까요?");
            let question: Vec<_> = question.encode_utf16().chain([0]).collect();
            unsafe {
                MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), w!("구역 첫 쪽 PNG 배경"), MB_YESNO) == IDYES
            }
        });
    }

    fn approve_section_png_background(
        &self, hwnd: HWND, target: (jueony_editor_native::DocumentVersion, jueony_editor_native::TextPosition),
        path: &Path, approve: impl FnOnce() -> bool,
    ) {
        let Ok(original) = crate::picture_input::read_local_background_png(path) else {
            return self.set_notice(hwnd, "고정 로컬 드라이브에서 1 MiB 이하의 PNG 파일을 선택하세요.");
        };
        let approved_sha: [u8; 32] = Sha256::digest(&original).into();
        if !approve() {
            return;
        }
        let applied = crate::picture_input::read_local_background_png(path).and_then(|bytes| {
            if bytes != original {
                return Err(jueony_editor_native::DocumentError::InvalidImage);
            }
            self.preview.borrow_mut().apply_section_png_background(target, &bytes, approved_sha)
        });
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "PNG가 바뀌었거나 현재 구역 또는 그림 형식이 지원 범위 밖입니다."),
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, open};
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, SendMessageW};

    #[test]
    fn native_first_page_png_background_approval_repaints_and_reopens() {
        on_test_desktop("PageBackgroundPng", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(exercise);
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    #[test]
    fn native_background_png_picker_selects_and_cancels_on_private_desktop() {
        on_test_desktop("PageBackgroundPngPicker", |desktop| {
            windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
            windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
            let result = std::panic::catch_unwind(crate::image_file_dialog::tests::exercise_synthetic_png_picker);
            assert!(unsafe { SetThreadDesktop(previous) }.as_bool());
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        });
    }

    fn exercise() {
        let window = Window::create().unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("synthetic.png");
        let png = |rgb: [u8; 3]| {
            let mut bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut bytes, 12, 12);
                encoder.set_color(png::ColorType::Rgb);
                encoder.set_depth(png::BitDepth::Eight);
                encoder.write_header().unwrap().write_image_data(&rgb.repeat(144)).unwrap();
            }
            bytes
        };
        let image = png([123, 61, 227]);
        let changed = png([76, 234, 81]);
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "첫쪽다음",
        }).unwrap();
        fixture.insert_page_break(rhwp_wrap::TextPosition { paragraph: first, byte: "첫쪽".len() }).unwrap();
        for (wire, format, ext) in [
            (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
            (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
        ] {
            let original = fixture.encode(wire).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&source, &original).unwrap();
            {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(source.clone()).unwrap();
                window.state.sync_active_tsf(&mut preview);
            }
            let state = &window.state;
            let target = state.preview.borrow().body_insertion().unwrap();
            std::fs::write(&path, &image).unwrap();
            assert_eq!(crate::picture_input::read_local_background_png(&path), Ok(image.clone()));
            assert!(crate::picture_input::read_local_background_png(Path::new(r"\\invalid\share\image.png")).is_err());
            state.approve_section_png_background(window.hwnd, target, &path, || false);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), target);
            state.approve_section_png_background(window.hwnd, target, &path, || {
                std::fs::write(&path, &changed).unwrap();
                true
            });
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), target);
            std::fs::write(&path, b"not PNG").unwrap();
            state.approve_section_png_background(window.hwnd, target, &path, || true);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), target);
            std::fs::write(&path, &image).unwrap();

            state.approve_section_png_background(window.hwnd, target, &path, || true);
            assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, target.0.revision + 1);
            assert_eq!(state.preview.borrow().page().unwrap().png_background.as_ref().unwrap().png, image);
            state.first_frame.set(false);
            window.draw_initial_frame().unwrap();
            let output = scratch.path().join(format!("edited.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut editor = open();
            let saved = editor.open_file(output).unwrap();
            let pages = editor.page_layout(saved, 0..2).unwrap().pages;
            assert_eq!(pages[0].png_background.as_ref().unwrap().png, image);
            assert!(pages[1].png_background.is_none());
            let expected: [u8; 32] = Sha256::digest(&image).into();
            assert_eq!(editor.section_png_background_sha256(saved, 0), Ok(Some(expected)));
            assert!(editor.encode_document(saved, format).is_ok());
            let pdf = editor.pdf_bytes(saved, 0..1).unwrap();
            assert!(pdf.starts_with(b"%PDF-"));
            let contains_image = |bytes: &[u8]| bytes.windows(15).any(|span| span == b"/Subtype /Image");
            assert!(contains_image(&pdf));
            assert!(!contains_image(&editor.pdf_bytes(saved, 1..2).unwrap()));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert!(state.preview.borrow().page().unwrap().png_background.is_none());
            assert_eq!(std::fs::read(source).unwrap(), original);
            let mut complex = rhwp_wrap::open_document(&original).unwrap();
            complex.set_section_columns(0, 2, rhwp_wrap::PageLength(1200)).unwrap();
            let complex_path = scratch.path().join(format!("complex.{ext}"));
            std::fs::write(&complex_path, complex.encode(wire).unwrap()).unwrap();
            {
                let mut preview = state.preview.borrow_mut();
                preview.open_file(complex_path).unwrap();
                state.sync_active_tsf(&mut preview);
            }
            let target = state.preview.borrow().body_insertion().unwrap();
            state.approve_section_png_background(window.hwnd, target, &path, || true);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), target);
            assert!(state.preview.borrow().page().unwrap().png_background.is_none());
        }
    }
}
