use super::*;
use crate::preview::GradientChange;
use jueony_editor_native::{BackgroundParity, PageGradient};

impl WindowState {
    pub(super) fn change_section_page_gradient(&self, hwnd: HWND, parity: Option<BackgroundParity>) {
        let captured = self.preview.borrow().current_page_gradient(parity);
        let Ok((target, old)) = captured else {
            return self.set_notice(hwnd, "그림이나 복합 배경이 있는 범위에는 두 색 그러데이션을 적용할 수 없습니다.");
        };
        let title = match parity {
            None => "구역 두 색 그러데이션",
            Some(BackgroundParity::Odd) => "홀수 쪽 두 색 그러데이션",
            Some(BackgroundParity::Even) => "짝수 쪽 두 색 그러데이션",
        };
        let color = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
        let initial = old.map(|g| format!("{}, {}, {}", color(g.start), color(g.end), g.angle))
            .unwrap_or_else(|| "#FFFFFF, #BDD7EE, 90".into());
        let input = match crate::story_dialog::edit_single_line(
            hwnd, title, "두 색과 각도 / 두 색만 바꾸기: 단색 #RRGGBB 또는 없음",
            &initial,
        ) {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "그러데이션 설정 창을 열 수 없습니다."),
        };
        let Some(change) = parse_change(&input) else {
            return self.set_notice(hwnd, "두 #RRGGBB 색과 0–360 각도를 입력하거나 단색 #RRGGBB 또는 없음을 선택하세요.");
        };
        let applied = self.preview.borrow_mut().apply_page_gradient(target, parity, change);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 구역에 두 색 그러데이션을 적용할 수 없습니다."),
        }
    }
}

fn parse_change(input: &str) -> Option<GradientChange> {
    let input = input.trim();
    if input == "없음" {
        return Some(GradientChange::Replace(None));
    }
    if let Some(color) = input.strip_prefix("단색 ") {
        let color = parse_solid_background(color).ok()??;
        return Some(GradientChange::Replace(Some(color)));
    }
    parse_gradient(input).map(GradientChange::Gradient)
}

pub(super) fn parse_gradient(input: &str) -> Option<PageGradient> {
    let mut fields = input.split(',').map(str::trim);
    let start = parse_solid_background(fields.next()?).ok()??;
    let end = parse_solid_background(fields.next()?).ok()??;
    let angle = fields.next()?.parse::<u16>().ok()?;
    (fields.next().is_none() && start != end && angle <= 360).then_some(PageGradient { start, end, angle })
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::window_tabs_test::on_test_desktop;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindow, GW_ENABLEDPOPUP, IDCANCEL, IDOK, SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW,
    };

    #[test]
    fn native_two_color_background_menu_renders_and_reopens() {
        on_test_desktop("PageGradient", |desktop| {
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

    fn exercise() {
        use jueony_editor_native::{DocumentFormat, open};
        use sha2::{Digest, Sha256};
        let window = Window::create().unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let fixture_bytes = include_bytes!("../tests/fixtures/section-default-tabs.hwpx");
        let fixture = editor.open_document(fixture_bytes).unwrap();
        let mut image = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut image, 12, 12);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&[123, 61, 227].repeat(144)).unwrap();
        }
        let image_sha: [u8; 32] = Sha256::digest(&image).into();
        let mut image_fixture = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
        let first = rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 };
        image_fixture.apply(rhwp_wrap::DocumentEdit::ReplaceText {
            range: rhwp_wrap::TextRange { paragraph: first, bytes: 0..0 },
            replacement: "FIRST PAGE TEXTSECOND PAGE TEXT",
        }).unwrap();
        image_fixture.insert_page_break(rhwp_wrap::TextPosition { paragraph: first, byte: "FIRST PAGE TEXT".len() }).unwrap();
        let common = "#12AB34, #3490E5, 90";
        let odd_value = "#F5317B, #3490E5, 0";
        let even_value = "#12AB34, #F5317B, 180";
        let even = Some(BackgroundParity::Even);
        let odd = Some(BackgroundParity::Odd);
        for (format, suffix) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(fixture, format).unwrap();
            let baseline = editor.open_document(&original).unwrap();
            let source = scratch.path().join(format!("source.{suffix}"));
            std::fs::write(&source, &original).unwrap();
            {
                let mut preview = window.state.preview.borrow_mut();
                preview.open_file(source.clone()).unwrap();
                window.state.sync_active_tsf(&mut preview);
            }
            let before = window.state.preview.borrow().current_page_gradient(odd).unwrap();
            answer(window.hwnd, MenuCommand::SectionOddGradient, None);
            assert_eq!(window.state.preview.borrow().current_page_gradient(odd), Ok(before));
            answer(window.hwnd, MenuCommand::SectionOddGradient, Some("#12AB34, #12AB34, 90"));
            assert_eq!(window.state.preview.borrow().current_page_gradient(odd), Ok(before));
            answer(window.hwnd, MenuCommand::SectionPageGradient, Some(common));
            answer(window.hwnd, MenuCommand::SectionOddGradient, Some(odd_value));
            answer(window.hwnd, MenuCommand::SectionEvenGradient, Some(even_value));
            assert_eq!(window.state.preview.borrow().current_page_gradient(odd).unwrap().0.0.revision, before.0.0.revision + 3);
            window.state.first_frame.set(false);
            window.draw_initial_frame().unwrap();
            let output = scratch.path().join(format!("gradient.{suffix}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.section_page_gradient(saved, 0, odd), Ok(parse_gradient(odd_value)));
            assert_eq!(editor.section_page_gradient(saved, 0, even), Ok(parse_gradient(even_value)));
            assert_eq!(editor.section_page_gradient(saved, 1, None), Ok(None));
            assert_eq!(editor.page_layout(saved, 1..2), editor.page_layout(baseline, 1..2));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert_eq!(window.state.preview.borrow().current_page_gradient(odd).unwrap().1, parse_gradient(odd_value));
            assert_eq!(window.state.preview.borrow().current_page_gradient(even).unwrap().1, parse_gradient(common));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert_eq!(window.state.preview.borrow().current_page_gradient(odd).unwrap().1, parse_gradient(common));
            let before = window.state.preview.borrow().current_page_gradient(odd).unwrap();
            answer(window.hwnd, MenuCommand::SectionOddGradient, Some("#112233"));
            assert_eq!(window.state.preview.borrow().current_page_gradient(odd), Ok(before));
            answer(window.hwnd, MenuCommand::SectionOddGradient, Some("단색 #112233"));
            assert_eq!(window.state.preview.borrow().page().unwrap().solid_background.unwrap().1, [17, 34, 51]);
            window.state.first_frame.set(false);
            window.draw_initial_frame().unwrap();
            let solid_path = scratch.path().join(format!("solid.{suffix}"));
            window.state.preview.borrow_mut().save_new_file(solid_path.clone()).unwrap();
            let solid = editor.open_file(solid_path).unwrap();
            assert_eq!(editor.section_parity_background(solid, 0, BackgroundParity::Odd), Ok(Some([17, 34, 51])));
            assert_eq!(editor.section_page_gradient(solid, 0, even), Ok(parse_gradient(common)));
            answer(window.hwnd, MenuCommand::SectionPageGradient, Some("없음"));
            let clear_path = scratch.path().join(format!("clear.{suffix}"));
            window.state.preview.borrow_mut().save_new_file(clear_path.clone()).unwrap();
            let clear = editor.open_file(clear_path).unwrap();
            assert_eq!(editor.section_parity_background(clear, 0, BackgroundParity::Odd), Ok(Some([17, 34, 51])));
            assert_eq!(editor.section_parity_background(clear, 0, BackgroundParity::Even), Ok(None));
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None) };
            assert_eq!(window.state.preview.borrow().current_page_gradient(even).unwrap().1, parse_gradient(common));
            assert_eq!(std::fs::read(source).unwrap(), original);

            let image_source = scratch.path().join(format!("image-protected.{suffix}"));
            let wire = if format == DocumentFormat::Hwp { rhwp_wrap::DocumentFormat::Hwp } else { rhwp_wrap::DocumentFormat::Hwpx };
            let protected = editor.open_document(&image_fixture.encode(wire).unwrap()).unwrap();
            let protected = editor.set_section_png_background(protected, 0, &image, image_sha).unwrap();
            let image_input = editor.encode_document(protected, format).unwrap();
            let image_original = editor.open_document(&image_input).unwrap();
            assert_eq!(editor.section_png_background_sha256(image_original, 0), Ok(Some(image_sha)));
            std::fs::write(&image_source, &image_input).unwrap();
            window.state.preview.borrow_mut().open_file(image_source.clone()).unwrap();
            let version = window.state.preview.borrow().body_insertion().unwrap().0;
            assert!(window.state.preview.borrow().current_page_gradient(None).is_err());
            assert!(window.state.preview.borrow().current_solid_background(None).is_err());
            for command in [MenuCommand::SectionPageGradient, MenuCommand::SectionSolidBackground] {
                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
                assert_eq!(window.state.preview.borrow().body_insertion().unwrap().0, version);
            }
            assert_eq!(std::fs::read(image_source).unwrap(), image_input);
        }
    }

    fn answer(owner: HWND, command: MenuCommand, value: Option<&'static str>) {
        thread_local! {
            static RESPONSE: Cell<Option<Option<&'static str>>> = const { Cell::new(None) };
        }
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if dialog == owner { return; }
            let Some(value) = RESPONSE.take() else { return };
            let button = value.map(|value| {
                let text: Vec<_> = value.encode_utf16().chain([0]).collect();
                unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(text.as_ptr())) }.map_or(IDCANCEL, |_| IDOK)
            }).unwrap_or(IDCANCEL);
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
            }
        }
        RESPONSE.set(Some(value));
        assert_ne!(unsafe { SetTimer(Some(owner), 0x363, 30, Some(respond)) }, 0);
        unsafe {
            SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None);
            let _ = KillTimer(Some(owner), 0x363);
        }
        assert!(RESPONSE.take().is_none());
    }
}
