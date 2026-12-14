use super::*;
use jueony_editor_native::{BodyObjectAddress, BodyObjectStory, DocumentFormat, PageLength, Paragraph, TableAddress};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GetDlgItem, GetWindow, IDOK, PostQuitMessage, SetDlgItemTextW, WM_QUIT,
};

const TIMER: usize = 0x15ca;
const CAPTION_EDIT: i32 = 610;
const REPLACEMENT: &str = "가한글𐐷다";
const DESKTOP_TEST_CHILD: &str = "JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD";

enum Action {
    Cancel,
    Apply,
    ReplaceSourceAndApply { source: PathBuf, displaced: PathBuf },
    SwitchSelection { point: LPARAM, page_x: f64, page_y: f64 },
    SwitchTab(PathBuf),
    Inspect { script: String, bounds: String },
    InspectEditableText { initial: &'static str },
    PictureSize { initial: &'static str, switch_to: Option<(BodyObjectAddress, f64, f64)> },
}

struct Driver {
    state: *const WindowState,
    action: Action,
    text: Option<&'static str>,
    attempts: u32,
}

thread_local! {
    static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) };
    static DELIVERED: Cell<bool> = const { Cell::new(false) };
    /// Why the driver did not deliver its action: the check that failed inside the dialog, or the
    /// owned windows it saw when it gave up.
    static UNDELIVERED: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[test]
fn native_selected_table_caption_modal_recovers_both_formats() {
    on_caption_desktop("native_selected_table_caption_modal_recovers_both_formats", || {
        for (format, ext, fixture) in [
            (DocumentFormat::Hwp, "hwp", include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, "hwpx", include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            exercise(format, ext, fixture);
            println!("{format:?}: cancel, stale selection, stale tab, apply, reopen and undo passed");
            clear_quit();
        }
    });
}

#[test]
fn b079_first_table_caption_menu_edits_only_the_first_paragraph() {
    exercise_b079_first_table_caption::<false>("b079_first_table_caption_menu_edits_only_the_first_paragraph");
}

#[test]
fn b079_first_table_caption_menu_appends_one_verified_digit() {
    exercise_b079_first_table_caption::<true>("b079_first_table_caption_menu_appends_one_verified_digit");
}

fn exercise_b079_first_table_caption<const APPENDS: bool>(test_name: &'static str) {
    use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, GetSubMenu, MF_BYCOMMAND, MF_GRAYED};

    on_caption_desktop(test_name, || {
        let (initial, edited_text) = if APPENDS { ("A1", "A12") } else { ("표 1", "표 2") };
        let fixture = rewrite_object_stories_section(|mut xml| {
            let caption = xml.find("<hp:caption ").unwrap();
            let start = caption + xml[caption..].find("<hp:run ").unwrap();
            let end = start + xml[start..].find("</hp:run>").unwrap() + "</hp:run>".len();
            xml.replace_range(start..end, &format!(r#"<hp:run charPrIDRef="0"><hp:t>{initial}</hp:t></hp:run>"#));
            xml
        });
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let seed = editor.open_document(&fixture).unwrap();
            let anchor = Paragraph { section: 0, index: 1 };
            let table = editor.tables(seed, anchor).unwrap()[0];
            let owner = BodyObjectAddress { anchor, control: table.control };
            let original = editor.encode_document(seed, format).unwrap();
            let baseline = editor.open_document(&original).unwrap();
            let canonical = editor.encode_document(baseline, format).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let work_root = scratch.path().join("work");
            std::fs::create_dir(&work_root).unwrap();
            let name = format!("first-caption.{ext}");
            let input = work_root.join(&name);
            std::fs::write(&input, &original).unwrap();
            let appends = edited_text.len() > initial.len();
            if appends {
                use jueony_editor_native::{DocumentError, ReplaceBodyObjectText};
                let protected = editor.open_file(input.clone()).unwrap();
                editor.bind_workspace_edit_policy(protected, None, input.clone());
                assert_eq!(editor.replace_body_object_text(ReplaceBodyObjectText {
                    version: protected, owner, story: BodyObjectStory::Caption, paragraph: 0,
                    bytes: initial.len()..initial.len(), replacement: "2",
                }), Err(DocumentError::ProtectedDocument));
                assert_eq!(editor.encode_document(protected, format).unwrap(), canonical);
                assert_eq!(std::fs::read(&input).unwrap(), original);
            }
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let policy_context = if appends {
                state.enable_document_tabs(hwnd).unwrap();
                let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
                let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
                let mut store = WorkspaceStore::open(&directory).unwrap();
                store.apply(WorkspaceCommand::CreateWorkspace { name: "N019 synthetic caption" }).unwrap();
                let workspace = store.state().active_workspace().unwrap();
                store.set_work_root(workspace, Some(&work_root)).unwrap();
                let workspace_root = store.state().workspace(workspace).unwrap().work_root().unwrap().clone();
                MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
                state.load_view_profile(profile);
                Some((workspace_root, directory, workspace))
            } else {
                None
            };
            let policy = policy_context.as_ref().map(|(root, directory, workspace)| {
                WorkspaceMutations::for_workspace(root, directory, *workspace).unwrap()
            });
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.open_document_path(hwnd, input.clone());
            window.draw_initial_frame().unwrap();
            let (point, _, _) = point_for(&window, table);
            let send = || command(hwnd, MenuCommand::EditFirstTableCaption);
            let assert_caption_menu = |available| {
                let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
                assert!(!menu.0.is_null());
                unsafe { SendMessageW(hwnd, WM_INITMENUPOPUP, Some(WPARAM(menu.0 as usize)), None); }
                for command in [MenuCommand::EditObjectCaption, MenuCommand::EditFirstTableCaption] {
                    let flags = unsafe { GetMenuState(menu, command as u32, MF_BYCOMMAND) };
                    assert_ne!(flags, u32::MAX);
                    assert_eq!(flags & MF_GRAYED.0 == 0, available, "{format:?} {command:?}");
                }
            };
            let version = state.preview.borrow().document_version();
            assert_caption_menu(false);
            send();
            assert!(state.preview.borrow().is_current_version(version));
            click(hwnd, point);
            assert_eq!(state.preview.borrow().first_table_caption_for_edit().unwrap().original, initial);
            assert_caption_menu(true);
            if let Some(policy) = &policy {
                let relative = FolderRelativePath::parse(std::path::Path::new(&name)).unwrap();
                policy.protect_file(&relative, true).unwrap();
                assert_caption_menu(false);
                send();
                assert!(state.preview.borrow().is_current_version(version));
                assert_eq!(std::fs::read(&input).unwrap(), original);
                policy.protect_file(&relative, false).unwrap();
                assert_caption_menu(true);
            }
            drive_object_modal(&window, Action::InspectEditableText { initial }, None, send);
            if appends {
                let own_tab = state.active_document_tab();
                let other = scratch.path().join(format!("other-caption.{ext}"));
                std::fs::write(&other, &original).unwrap();
                drive_object_modal(&window, Action::SwitchTab(other.clone()), Some(edited_text), send);
                assert_ne!(state.active_document_tab(), own_tab);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_caption_menu(false);
                state.cycle_document_tab(hwnd, false);
                assert_eq!(state.active_document_tab(), own_tab);
                assert!(state.preview.borrow().is_current_version(version));
                assert_eq!(std::fs::read(other).unwrap(), original);
                click(hwnd, point_for(&window, table).0);
                drive_object_modal(&window, Action::Apply, Some("A1Z"), send);
                assert!(state.preview.borrow().is_current_version(version));
            }
            drive_object_modal(&window, Action::Apply, Some("표 123"), send);
            command(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            let before = editor.page_layout(baseline, 0..1).unwrap();
            drive_object_modal(&window, Action::Apply, Some(edited_text), send);
            assert_eq!(state.preview.borrow().document_version().revision, version.revision + 1);
            let edited = scratch.path().join(format!("edited.{ext}"));
            state.preview.borrow_mut().save_new_file(edited.clone()).unwrap();
            let saved = editor.open_file(edited).unwrap();
            assert_eq!(editor.body_object_text(saved, owner, BodyObjectStory::Caption, 0), Ok(edited_text));
            assert_eq!(editor.body_object_text(saved, owner, BodyObjectStory::Caption, 1), Ok("가😀다"));
            let after = editor.page_layout(saved, 0..1).unwrap();
            assert_eq!(after.pages[0].tables, before.pages[0].tables);
            command(hwnd, MenuCommand::Undo);
            let undone = scratch.path().join(format!("undone.{ext}"));
            state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
            assert_eq!(std::fs::read(undone).unwrap(), canonical);
            assert_eq!(std::fs::read(input).unwrap(), original);
            drop(window);
            if appends { MACRO_TEST_PROFILE.set(None); }
            clear_quit();
        }
    });
}

#[test]
fn native_selected_picture_caption_modal_recovers_both_formats() {
    on_caption_desktop("native_selected_picture_caption_modal_recovers_both_formats", || {
        for (format, ext, fixture) in [
            (DocumentFormat::Hwp, "hwp", include_bytes!("../tests/fixtures/picture-caption.hwp").as_slice()),
            (DocumentFormat::Hwpx, "hwpx", include_bytes!("../tests/fixtures/picture-caption.hwpx").as_slice()),
        ] {
            exercise_picture(format, ext, fixture);
            println!("{format:?}: picture selection, modal cancel and apply, reopen and undo passed");
            clear_quit();
        }
    });
}

#[test]
fn native_selected_textbox_modal_recovers_both_formats() {
    on_caption_desktop("native_selected_textbox_modal_recovers_both_formats", || {
        for (format, ext, source) in [
            (DocumentFormat::Hwp, "hwp", include_bytes!("../tests/fixtures/object-stories.hwp").as_slice()),
            (DocumentFormat::Hwpx, "hwpx", include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice()),
        ] {
            exercise_text_box(format, ext, source);
            println!("{format:?}: text box P, wrong owner, TSF guard, cancel, approve, reopen and Undo passed");
            clear_quit();
            exercise_grouped_text_box(format, ext);
            println!("{format:?}: P and paragraph view refused the grouped text box");
            clear_quit();
        }
    });
}

fn exercise_text_box(format: DocumentFormat, ext: &str, source: &[u8]) {
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("textbox.{ext}"));
    std::fs::write(&input, source).unwrap();
    state.open_document_path(hwnd, input.clone());
    let (owner, bounds, table, version) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        let [text_box] = page.text_boxes.as_slice() else { panic!("expected one visible direct text box") };
        (text_box.owner, text_box.bounds, page.table_cells[0].table, version)
    };
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    let key = properties_key(hwnd, 1);
    assert!(!state.route_object_properties_key(hwnd, &key));
    click(hwnd, point_for(&window, table).0);
    assert!(!state.route_object_properties_key(hwnd, &key));
    command(hwnd, MenuCommand::EditTextBox);
    assert_eq!(state.preview.borrow().notice(), Some("편집할 본문 글상자를 선택하세요."));
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.preview.borrow().has_unsaved_changes());

    let point = point_for_bounds(&window, bounds).0;
    click(hwnd, point);
    let read = || state.preview.borrow().selected_text_box_for_edit().unwrap().original;
    let caret = || {
        let preview = state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (snapshot.paragraph, snapshot.caret, snapshot.anchor, snapshot.text.to_owned())
    };
    assert_eq!(read(), "가😀다");
    let before = caret();
    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
    assert!(service.start().unwrap());
    assert!(!state.route_object_properties_key(hwnd, &key));
    service.end().unwrap();
    assert!(state.drain_tsf(hwnd, false));
    assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | PREVIOUS_KEY_STATE)));
    let open = || {
        assert!(!state.route_tsf_key(&key));
        assert!(state.route_object_properties_key(hwnd, &key));
    };
    drive_object_modal(&window, Action::InspectEditableText { initial: "가😀다" }, None, open);
    drive_object_modal(&window, Action::Cancel, Some(REPLACEMENT), open);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caret(), before);
    assert_eq!(read(), "가😀다");
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.preview.borrow().has_unsaved_changes());
    command(hwnd, MenuCommand::Undo);
    assert!(state.preview.borrow().is_current_version(version));
    let displaced = scratch.path().join(format!("displaced.{ext}"));
    drive_object_modal(&window, Action::ReplaceSourceAndApply { source: input.clone(), displaced: displaced.clone() },
        Some(REPLACEMENT), open);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caret(), before);
    assert_eq!(read(), "가😀다");
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.preview.borrow().has_unsaved_changes());
    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&input).unwrap(), source);
    assert_eq!(std::fs::read(&displaced).unwrap(), source);
    std::fs::remove_file(&input).unwrap();
    std::fs::rename(displaced, &input).unwrap();
    drive_object_modal(&window, Action::Apply, Some(REPLACEMENT), open);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caret(), before);
    assert_eq!(read(), REPLACEMENT);
    assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, version.revision + 1);

    let output = scratch.path().join(format!("edited.{ext}"));
    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let mut editor = jueony_editor_native::open();
    let baseline = editor.open_document(source).unwrap();
    let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
    assert_eq!(editor.body_object_owners(reopened, owner.anchor, BodyObjectStory::TextBox).unwrap(), [owner]);
    assert_eq!(editor.body_object_text(reopened, owner, BodyObjectStory::TextBox, 0), Ok(REPLACEMENT));
    assert_eq!(editor.paragraph(reopened, owner.anchor), editor.paragraph(baseline, owner.anchor));
    let saved_layout = editor.page_layout(reopened, 0..1).unwrap();
    let [saved_box] = saved_layout.pages[0].text_boxes.as_slice() else { panic!("expected one direct text box"); };
    assert_eq!((saved_box.owner, saved_box.bounds), (owner, bounds));
    let caption = editor.body_object_owners(reopened, table.anchor, BodyObjectStory::Caption).unwrap()[0];
    assert_eq!(editor.body_object_text(reopened, caption, BodyObjectStory::Caption, 1), Ok("가😀다"));

    command(hwnd, MenuCommand::Undo);
    click(hwnd, point);
    assert_eq!(read(), "가😀다");
    let undone = scratch.path().join(format!("undone.{ext}"));
    state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
    assert_eq!(std::fs::read(undone).unwrap(), editor.encode_document(baseline, format).unwrap());
    assert_eq!(std::fs::read(input).unwrap(), source);
    command(hwnd, MenuCommand::New);
    assert!(!state.route_object_properties_key(hwnd, &key));
    unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('p' as usize)), Some(LPARAM(1))) };
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "p");
    command(hwnd, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
}

fn exercise_grouped_text_box(format: DocumentFormat, ext: &str) {
    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/grouped-textbox.hwpx")).unwrap();
    let source = editor.encode_document(seed, format).unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("grouped.{ext}"));
    std::fs::write(&input, &source).unwrap();
    state.open_document_path(hwnd, input.clone());
    let (version, bounds) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        assert!(page.text_boxes.is_empty());
        assert!(page.basic_rectangle.is_none());
        let grouped = page.text.iter().find(|run| run.text.contains("그룹 표시")).unwrap();
        (version, grouped.bounds)
    };
    click(hwnd, point_for_bounds(&window, bounds).0);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
    assert!(state.preview.borrow().selected_rectangle().is_none());
    let key = properties_key(hwnd, 1);
    assert!(!state.route_tsf_key(&key));
    assert!(!state.route_object_properties_key(hwnd, &key));
    command(hwnd, MenuCommand::ViewTextBoxParagraphs);
    // 35d758e3e widened the read-only text box view to two through eight paragraphs.
    assert_eq!(state.preview.borrow().notice(),
        Some("평문 두 문단에서 여덟 문단까지 있는 본문 글상자를 선택하세요."));
    command(hwnd, MenuCommand::Undo);
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.preview.borrow().has_unsaved_changes());
    assert_eq!(std::fs::read(input).unwrap(), source);

    let unrotated = editor.open_document(include_bytes!("../tests/fixtures/object-stories.hwpx")).unwrap();
    let unrotated = editor.page_layout(unrotated, 0..1).unwrap();
    let original_bounds = unrotated.pages[0].text_boxes[0].bounds;
    let rotated = editor.open_document(&rotated_text_box_fixture()).unwrap();
    let rotated_bytes = editor.encode_document(rotated, format).unwrap();
    let path = scratch.path().join(format!("rotated.{ext}"));
    std::fs::write(&path, &rotated_bytes).unwrap();
    state.open_document_path(hwnd, path.clone());
    let (version, point) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        assert!(page.text_boxes.is_empty());
        assert!(page.basic_rectangle.is_none());
        let run = page.text.iter().find(|run| run.text.contains("가😀다"));
        let bounds = run.map_or(original_bounds, |run| run.bounds);
        (version, point_for_bounds(&window, bounds).0)
    };
    click(hwnd, point);
    assert!(!state.route_object_properties_key(hwnd, &key));
    assert!(state.preview.borrow().is_current_version(version));
    assert_eq!(std::fs::read(path).unwrap(), rotated_bytes);
}

fn clear_quit() {
    let mut message = MSG::default();
    unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
}

#[test]
fn native_textbox_alignment_pixels_survive_same_format_save() {
    on_caption_desktop("native_textbox_alignment_pixels_survive_same_format_save", || {
        use jueony_editor_native::PageRect;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let seed = editor.open_document(include_bytes!("../tests/fixtures/textbox-vertical-alignment.hwpx")).unwrap();
            let source = editor.encode_document(seed, format).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let input = scratch.path().join(format!("alignment.{ext}"));
            let output = scratch.path().join(format!("copy.{ext}"));
            std::fs::write(&input, &source).unwrap();
            state.open_document_path(hwnd, input.clone());
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let layout = || {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let mut boxes = page.text_boxes.clone();
                boxes.sort_by(|left, right| left.bounds.x.total_cmp(&right.bounds.x));
                let runs = page.text.iter().filter(|run| run.text.contains("상자") || run.text.contains("인접"))
                    .map(|run| run.bounds).collect::<Vec<_>>();
                (boxes, runs)
            };
            let (boxes, runs) = layout();
            assert_eq!(boxes.len(), 3);
            assert_eq!(runs.len(), 4);
            let offsets: Vec<_> = boxes.iter().map(|item| {
                let run = runs.iter().find(|run| run.x > item.bounds.x && run.x < item.bounds.x + item.bounds.width)
                    .unwrap();
                run.y - item.bounds.y
            }).collect();
            assert!(offsets[0] + 10.0 < offsets[1] && offsets[1] + 10.0 < offsets[2], "{offsets:?}");

            let pixels = || {
                let pixel = |x, y| {
                    let packed = point_for_bounds(&window, PageRect { x, y, width: 0.0, height: 0.0 }).0.0;
                    (i32::from(packed as u16), i32::from((packed >> 16) as u16))
                };
                let points: Vec<_> = runs.iter().flat_map(|run| {
                    let (left, top) = pixel(run.x, run.y);
                    let (right, bottom) = pixel(run.x + run.width, run.y + run.height);
                    (top..bottom).flat_map(move |y| (left..right).map(move |x| (x, y)))
                }).collect();
                state.renderer.borrow_mut().sample_window_pixels(points.to_vec());
                window.draw_initial_frame().unwrap();
                let pixels = state.renderer.borrow().sampled_window_pixels().to_vec();
                assert_eq!(pixels.len(), points.len());
                assert!(pixels.iter().any(|&color| color < 0x808080), "text pixels missing");
                (points, pixels)
            };
            let before = pixels();
            let saved_view = state.view.get();
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            state.open_document_path(hwnd, output);
            state.view.set(saved_view);
            assert_eq!(layout(), (boxes, runs.clone()));
            assert!(state.preview.borrow().text_snapshot().unwrap().text.contains("인접 본문🙂"));
            assert_eq!(pixels(), before);
            assert_eq!(std::fs::read(input).unwrap(), source);
            println!("{format:?}: Top/Center/Bottom offsets {offsets:?}, nearby body and HWND pixels survived same-format save");
            drop(window);
            clear_quit();
        }
    });
}

#[test]
fn native_basic_rectangle_paints_owner_bounds_in_both_formats() {
    on_caption_desktop("native_basic_rectangle_paints_owner_bounds_in_both_formats", || {
        use jueony_editor_native::PageRect;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = jueony_editor_native::open();
            let seed = editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle.hwpx")).unwrap();
            let source = editor.encode_document(seed, format).unwrap();
            let original = rhwp_wrap::open_document(&source).unwrap();
            let owner = original.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap()
                .into_iter().find(|item| item.kind == rhwp_wrap::BodyObjectKind::Shape).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            let scratch = tempfile::tempdir().unwrap();
            let input = scratch.path().join(format!("rectangle.{ext}"));
            std::fs::write(&input, &source).unwrap();
            state.open_document_path(hwnd, input.clone());
            let (version, rectangle) = {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                assert_eq!(page.index, 0);
                (version, page.basic_rectangle.expect("standalone rectangle must be projected"))
            };
            assert_eq!(rectangle.owner.anchor, Paragraph { section: 0, index: 0 });
            assert_eq!(rectangle.owner.control, owner.address.control);
            assert_eq!(rectangle.bounds, PageRect { x: 160.0, y: 240.0, width: 96.0, height: 48.0 });
            let PageRect { x, y, width, height } = rectangle.bounds;
            let sample = || {
                let points = [(x + width / 2.0, y + height / 2.0), (x, y + height / 2.0), (x - 12.0, y + height / 2.0)]
                    .map(|(x, y)| {
                        let pixel = point_for_bounds(&window, PageRect { x, y, width: 0.0, height: 0.0 }).0.0;
                        (i32::from(pixel as u16), i32::from((pixel >> 16) as u16))
                    });
                state.renderer.borrow_mut().sample_window_pixels(points.to_vec());
                window.draw_initial_frame().unwrap();
                assert_eq!(state.renderer.borrow().sampled_window_pixels(), [14688288, 255, 0xffffff]);
                points
            };
            let original_points = sample();
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let mut view = state.view.get();
            view.change_zoom(1.0, width, height, state.preview.borrow().sheet());
            state.view.set(view);
            assert_ne!(sample(), original_points);
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let key = properties_key(hwnd, 1);
            let zoomed = state.view.get();
            let mut reduced = zoomed;
            reduced.change_zoom(-2.0, width, height, state.preview.borrow().sheet());
            for view in [reduced, zoomed] {
                state.view.set(view);
                let bounds = rectangle.bounds;
                let y = bounds.y + bounds.height / 2.0;
                let point = |x| point_for_bounds(&window, PageRect { x, y, width: 0.0, height: 0.0 }).0;
                let points = [bounds.x - 7.0, bounds.x - 1.0, bounds.x + 8.0].map(point);
                // Clicks probe the stroke's hit pad 7 DIPs outside the edge. The blank paper is read
                // 12 DIPs out, as `sample` does: at the reduced zoom (about 40% in the Hangul-style
                // chrome) 7 DIPs are under three pixels, inside the stroke's anti-aliased fringe.
                let inks = [bounds.x - 12.0, bounds.x - 1.0, bounds.x + 8.0].map(point);
                state.renderer.borrow_mut().sample_window_pixels(inks.iter().map(|point| {
                    (i32::from(point.0 as u16), i32::from((point.0 >> 16) as u16))
                }).collect());
                window.draw_initial_frame().unwrap();
                assert_eq!(state.renderer.borrow().sampled_window_pixels(), [0xffffff, 255, 14688288]);
                for (point, expected) in points.into_iter().zip([false, true, true]) {
                    click(hwnd, point);
                    assert_eq!(state.preview.borrow().selected_rectangle().map(|(shape, _)| shape),
                        expected.then_some(rectangle));
                    assert_eq!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | PREVIOUS_KEY_STATE)), expected);
                }
                click(hwnd, points[0]);
            }
            assert!(!state.route_object_properties_key(hwnd, &key));
            let point = point_for_bounds(&window, rectangle.bounds).0;
            click(hwnd, point);
            assert_eq!(state.preview.borrow().selected_rectangle().map(|(shape, _)| shape), Some(rectangle));
            let body = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                (snapshot.paragraph, snapshot.caret, snapshot.anchor, snapshot.text.to_owned())
            };
            let before = body();
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            assert!(!state.route_object_properties_key(hwnd, &key));
            service.end().unwrap();
            assert!(state.drain_tsf(hwnd, false));
            drive_object_modal(&window, Action::InspectEditableText { initial: "7200, 3600" }, None, || {
                assert!(!state.route_tsf_key(&key));
                assert!(state.route_object_properties_key(hwnd, &key));
            });
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(body(), before);
            command(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            let visible_view = state.view.get();
            let mut hidden_view = visible_view;
            hidden_view.actual_size();
            hidden_view.scroll(0.0, 100.0, width, height, state.preview.borrow().sheet());
            state.view.set(hidden_view);
            assert!(!state.route_object_properties_key(hwnd, &key));
            state.view.set(visible_view);
            command(hwnd, MenuCommand::NewTab);
            assert!(!state.route_object_properties_key(hwnd, &key));
            state.cycle_document_tab(hwnd, false);
            assert!(!state.route_object_properties_key(hwnd, &key));
            click(hwnd, point);
            assert!(state.preview.borrow().selected_rectangle().is_some());
            assert!(state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap());
            assert!(state.preview.borrow().page().unwrap().basic_rectangle.is_none());
            assert!(!state.route_object_properties_key(hwnd, &key));
            window.draw_initial_frame().unwrap();
            assert!(state.renderer.borrow().sampled_window_pixels().iter().all(|&pixel| pixel != 14688288 && pixel != 255));
            assert!(state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap());
            assert_eq!(state.preview.borrow().page().unwrap().basic_rectangle, Some(rectangle));
            assert!(!state.route_object_properties_key(hwnd, &key));
            assert!(state.preview.borrow().is_current_version(version));
            assert!(!state.preview.borrow().has_unsaved_changes());
            let copy = scratch.path().join(format!("copy.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let encoded = std::fs::read(copy).unwrap();
            let reopened = editor.open_document(&encoded).unwrap();
            let baseline = editor.open_document(&source).unwrap();
            assert_eq!(encoded, editor.encode_document(baseline, format).unwrap());
            assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].basic_rectangle, Some(rectangle));
            assert_eq!(std::fs::read(&input).unwrap(), source);
            let original_tab = state.active_document_tab();
            let tab_copy = scratch.path().join(format!("other-rectangle.{ext}"));
            std::fs::write(&tab_copy, &source).unwrap();
            click(hwnd, point_for_bounds(&window, rectangle.bounds).0);
            drive_object_modal(&window, Action::SwitchTab(tab_copy.clone()), Some("7800, 4200"), || {
                assert!(state.route_object_properties_key(hwnd, &key));
            });
            assert_ne!(state.active_document_tab(), original_tab);
            assert_eq!(state.preview.borrow().page().unwrap().basic_rectangle, Some(rectangle));
            assert!(!state.preview.borrow().has_unsaved_changes());
            state.cycle_document_tab(hwnd, false);
            assert_eq!(state.active_document_tab(), original_tab);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(tab_copy).unwrap(), source);

            click(hwnd, point_for_bounds(&window, rectangle.bounds).0);
            drive_object_modal(&window, Action::Apply, Some("7800, 0"), || {
                assert!(state.route_object_properties_key(hwnd, &key));
            });
            assert_eq!(state.preview.borrow().notice(), Some("선택한 사각형의 크기를 변경할 수 없습니다."));
            command(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(state.preview.borrow().page().unwrap().basic_rectangle, Some(rectangle));
            let baseline_text = state.preview.borrow().page().unwrap().text.clone();
            for (text, expected_width, expected_height) in [
                ("7500, 3600", 100.0, 48.0),
                ("7200, 3900", 96.0, 52.0),
                ("7800, 4200", 104.0, 56.0),
            ] {
                let selected_at = point_for_bounds(&window, rectangle.bounds).0;
                click(hwnd, selected_at);
                let (before_resize, _) = state.preview.borrow().page_with_version().unwrap();
                drive_object_modal(&window, Action::Apply, Some(text), || {
                    assert!(state.route_object_properties_key(hwnd, &key));
                });
                let selected = || state.preview.borrow().page().unwrap().basic_rectangle.unwrap();
                let changed = selected();
                assert_eq!((changed.bounds.width, changed.bounds.height), (expected_width, expected_height));
                assert_eq!((changed.owner, changed.fill, changed.stroke), (rectangle.owner, rectangle.fill, rectangle.stroke));
                assert_eq!((changed.bounds.x, changed.bounds.y), (rectangle.bounds.x, rectangle.bounds.y));
                assert_eq!(state.active_document_tab(), original_tab);
                assert_eq!(state.preview.borrow().page().unwrap().text, baseline_text);
                let (after_resize, _) = state.preview.borrow().page_with_version().unwrap();
                assert_eq!(after_resize.revision, before_resize.revision + 1);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(selected(), rectangle);
                command(hwnd, MenuCommand::Redo);
                assert_eq!(selected(), changed);
                let edited_copy = scratch.path().join(format!("resized-{expected_width}.{ext}"));
                state.preview.borrow_mut().save_new_file(edited_copy.clone()).unwrap();
                let reopened = editor.open_document(&std::fs::read(edited_copy).unwrap()).unwrap();
                assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].basic_rectangle, Some(changed));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(selected(), rectangle);
            }
            assert_eq!(std::fs::read(input).unwrap(), source);
            state.preview.borrow_mut().save_new_file(scratch.path().join(format!("restored.{ext}"))).unwrap();
            click(hwnd, point_for_bounds(&window, rectangle.bounds).0);
            assert!(state.preview.borrow().selected_rectangle().is_some());
            command(hwnd, MenuCommand::New);
            assert!(!state.preview.borrow().is_current_version(version));
            assert!(!state.route_object_properties_key(hwnd, &key));
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('p' as usize)), Some(LPARAM(1))) };
            assert_eq!(body().3, "p");
            command(hwnd, MenuCommand::Undo);
            assert_eq!(body().3, "");
            println!("{format:?}: rectangle pixels, click/owner, P size dialog axes and cancel/focus, tab/page guards, Undo/Redo and reopen passed");
            drop(window);
            clear_quit();
        }
    });
}

#[test]
fn native_overlapped_rectangle_yields_to_existing_objects() {
    on_caption_desktop("native_overlapped_rectangle_yields_to_existing_objects", || {
        use jueony_editor_native::PageRect;
        let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
        let fixtures = [
            (true, include_bytes!("../tests/fixtures/basic-rectangle-overlap.hwpx").as_slice()),
            (false, include_bytes!("../tests/fixtures/basic-rectangle-disjoint.hwpx").as_slice()),
        ];
        for (format, ext, overlapping, fixture) in formats.into_iter().flat_map(|(format, ext)| {
            fixtures.map(|(overlapping, fixture)| (format, ext, overlapping, fixture))
        }) {
            let mut editor = jueony_editor_native::open();
            let seed = editor.open_document(fixture).unwrap();
            let source = editor.encode_document(seed, format).unwrap();
            let document = rhwp_wrap::open_document(&source).unwrap();
            let owners = document.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap();
            let rectangle = owners.iter().find(|item| item.kind == rhwp_wrap::BodyObjectKind::Shape).unwrap();
            assert_eq!(rectangle.width.0, if overlapping { 10350 } else { 7200 });
            assert_eq!(rectangle.height.0, 3600);
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join(format!("overlap.{ext}"));
            std::fs::write(&path, &source).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let (version, picture, textbox, equation) = {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                assert_eq!(page.basic_rectangle.is_none(), overlapping);
                let [picture] = page.pictures.as_slice() else { panic!("one visible PNG") };
                let [textbox] = page.text_boxes.as_slice() else { panic!("one visible text box") };
                let [equation] = page.equations.as_slice() else { panic!("one visible equation") };
                (version, picture.clone(), *textbox, equation.clone())
            };
            let click_object = |bounds| {
                let (point, x, y) = point_for_bounds(&window, bounds);
                if overlapping {
                    assert!((118.0..256.0).contains(&x) && (139.0..187.0).contains(&y), "{format:?}: {bounds:?}");
                }
                click(hwnd, point);
                assert!(state.preview.borrow().selected_rectangle().is_none());
                assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | PREVIOUS_KEY_STATE)));
            };
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let original_view = state.view.get();
            let mut zoomed = original_view;
            zoomed.change_zoom(1.0, width, height, state.preview.borrow().sheet());
            for view in [original_view, zoomed] {
                state.view.set(view);
                click_object(picture.bounds);
                assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(picture.bounds));
                click_object(textbox.bounds);
                assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "상자");
                click_object(equation.bounds);
                assert_eq!(state.preview.borrow().selected_equation(), Some(&equation));
                let (x, y) = if overlapping { (196.0, 173.0) } else { (198.0, 266.0) };
                let point = point_for_bounds(&window, PageRect { x, y, width: 0.0, height: 0.0 }).0;
                state.renderer.borrow_mut().sample_window_pixels(vec![(i32::from(point.0 as u16), i32::from((point.0 >> 16) as u16))]);
                window.draw_initial_frame().unwrap();
                assert_eq!(state.renderer.borrow().sampled_window_pixels(), [if overlapping { 0xffffff } else { 14688288 }]);
                click(hwnd, point);
                assert_eq!(state.preview.borrow().selected_rectangle().map(|(shape, _)| shape.owner.control),
                    (!overlapping).then_some(rectangle.address.control));
                assert_eq!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | PREVIOUS_KEY_STATE)), !overlapping);
            }
            command(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(path).unwrap(), source);
            println!("{format:?}: mixed-page PNG, text box and equation; rectangle overlap={overlapping} in both views");
            drop(window);
            clear_quit();
        }
    });
}

#[test]
fn basic_rectangle_stroke_does_not_capture_empty_interior() {
    use jueony_editor_native::{PageBasicRectangle, PageRect};
    let shape = PageBasicRectangle {
        owner: BodyObjectAddress { anchor: Paragraph { section: 0, index: 0 }, control: 2 },
        bounds: PageRect { x: 10.0, y: 20.0, width: 50.0, height: 40.0 },
        fill: None,
        stroke: Some(([0, 0, 0], 4.0)),
    };
    assert!(shape.hits(9.0, 40.0));
    assert!(shape.hits(11.0, 40.0));
    assert!(!shape.hits(7.0, 40.0));
    assert!(!shape.hits(20.0, 40.0));
}

#[test]
fn n015_two_direct_equations_select_in_click_order_from_one_frame_in_both_formats() {
    on_caption_desktop("n015_two_direct_equations_select_in_click_order_from_one_frame_in_both_formats", || {
        use crate::preview::MixedObjectOwner::Equation;
        use jueony_editor_native::view_preferences::ViewPreferencesStore;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N015 두 수식" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("two-equations.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let (canonical, content) = state.preview.borrow().view_source().unwrap();
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &canonical).unwrap();
            let fingerprint = store.cell_fingerprint_for_content(content).unwrap();
            let page = state.preview.borrow().page().unwrap().clone();
            let [first, second] = page.equations.as_slice() else { panic!("expected exactly two direct equations") };
            assert!(page.pictures.is_empty());
            assert_ne!(first.script, second.script);
            let owners = [first.owner, second.owner];
            let points = [first, second].map(|equation| point_for_bounds(&window, equation.bounds).0);
            let version = state.preview.borrow().document_version();
            let tab = state.active_document_tab();
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let extend_click = |point| unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
            };
            assert!(state.preview.borrow().has_painted_equation_pair(owners), "{ext}: two successful draw receipts");
            click(hwnd, points[0]);
            window.draw_initial_frame().unwrap();
            state.change_view(hwnd, |_, _, _, _| {});
            assert!(!state.preview.borrow().has_painted_equation_pair(owners));
            extend_click(points[1]);
            assert!(state.preview.borrow().mixed_object_owners().is_none(), "{ext}: discarded frame");
            for (a, b) in [(0, 1), (1, 0)] {
                click(hwnd, points[a]);
                window.draw_initial_frame().unwrap();
                extend_click(points[b]);
                window.draw_initial_frame().unwrap();
                let preview = state.preview.borrow();
                assert_eq!(preview.mixed_object_owners(), Some([Equation(owners[a]), Equation(owners[b])]));
                assert_eq!(preview.mixed_object_highlights(), Some([page.equations[a].bounds, page.equations[b].bounds]));
                assert!(preview.selected_equation().is_none());
                assert!(preview.picture_pair_owners().is_none());
                assert!(preview.capture_mixed_object_view(fingerprint).is_none());
                drop(preview);
                shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                assert!(state.preview.borrow().mixed_object_owners().is_none());
            }
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().document_version(), version);
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

const DIRECT_TRIPLE_RED: [u8; 4] = [255, 0, 0, 255];
const DIRECT_TRIPLE_BLUE: [u8; 4] = [0, 0, 255, 255];

#[test]
#[ignore = "requires an inactive Win32 desktop and disposable profile"]
fn n015_two_equations_and_one_png_keep_click_order_and_require_a_complete_frame_in_both_formats() {
    on_ignored_caption_desktop("n015_two_equations_and_one_png_keep_click_order_and_require_a_complete_frame_in_both_formats", || {
        use crate::preview::MixedObjectOwner::{Equation, InlinePicture};
        use crate::render::{PaintedEquation, PaintedObjectOwners, PaintedPicture};
        use jueony_editor_native::view_preferences::{
            BodyPictureAddress, DocumentContentFingerprint, StoredDirectObjectView, StoredPictureSelection, ViewPreferencesStore,
        };
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N015 합성 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let authored = two_equation_picture_fixture(&mut editor, "1 over 2", DIRECT_TRIPLE_RED);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("two-equations-one-png.{ext}"));
            let bytes = editor.encode_document(authored, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let encoded = editor.open_document(&bytes).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let page = state.preview.borrow().page().unwrap().clone();
            let [first, second] = page.equations.as_slice() else { panic!("{ext}: two direct equations") };
            let [picture] = page.pictures.as_slice() else { panic!("{ext}: one embedded PNG") };
            let picture_owner = picture.owner.unwrap();
            let painted_picture = PaintedPicture {
                owner: picture_owner,
                payload: DocumentContentFingerprint::of(&picture.png),
            };
            let equation_owners = [first.owner, second.owner];
            let equations = [first, second].map(|entry| PaintedEquation::from_equation(entry).unwrap());
            assert_ne!(equation_owners[0], equation_owners[1]);
            assert!(equations[0].payload != equations[1].payload);
            assert!(!equation_owners.contains(&picture_owner) && picture.inline);
            let bounds = [first.bounds, second.bounds, picture.bounds];
            for (a, b) in [(bounds[0], bounds[1]), (bounds[0], bounds[2]), (bounds[1], bounds[2])] {
                assert!(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y);
            }
            let points = bounds.map(|bounds| point_for_bounds(&window, bounds).0);
            let (binding, version) = {
                let preview = state.preview.borrow();
                (state.mixed_restore_frame_scope(&preview).unwrap(), preview.document_version())
            };
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &binding.2.path).unwrap();
            let fingerprint = store.cell_fingerprint_for_content(binding.2.content).unwrap();
            let address = BodyPictureAddress {
                section: picture_owner.anchor.section.try_into().unwrap(),
                paragraph: picture_owner.anchor.index.try_into().unwrap(),
                control: picture_owner.control.try_into().unwrap(),
            };
            let stamped = StoredPictureSelection::capture(fingerprint, &editor, encoded, address).unwrap();
            assert_eq!(stamped.restore(fingerprint, &editor, encoded).unwrap(), address);
            let point = points[2];
            state.renderer.borrow_mut().sample_window_pixels(vec![(i32::from(point.0 as u16), i32::from((point.0 >> 16) as u16))]);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.renderer.borrow().sampled_window_pixels(), [0x000000ff]);
            let preview = state.preview.borrow();
            assert!(preview.has_painted_two_equations_and_picture(equations, painted_picture), "{ext}: one frame carries both payloads and the PNG");
            assert!(preview.has_painted_equation_pair(equation_owners), "{ext}: v12 can select the equation pair in the verified v14 frame");
            drop(preview);

            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let owners = [Equation(first.owner), Equation(second.owner), InlinePicture(picture_owner)];
            let select = |[a, b, c]: [usize; 3]| {
                click(hwnd, points[a]);
                window.draw_initial_frame().unwrap();
                for index in [b, c] {
                    unsafe {
                        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(points[index]));
                        SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(points[index]));
                    }
                    window.draw_initial_frame().unwrap();
                }
            };
            for order in [[2, 0, 1], [2, 1, 0], [0, 2, 1], [1, 2, 0], [0, 1, 2], [1, 0, 2]] {
                select(order);
                let preview = state.preview.borrow();
                assert_eq!(state.mixed_restore_frame_scope(&preview), Some(binding.clone()));
                assert_eq!(preview.document_version(), version);
                assert_eq!(preview.selected_direct_object_triple(), Some(order.map(|index| owners[index])));
                assert!(preview.has_read_only_direct_objects());
                drop(preview);
                state.persist_document_view();
                let snapshot = store.load().unwrap();
                assert!(matches!(snapshot.direct_object_view(), Some(StoredDirectObjectView::TwoEquations(_))));
                assert!(snapshot.direct_object_triple().is_none());
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                assert!(!state.preview.borrow().has_read_only_direct_objects());
            }
            // A clipped equation is absent from the renderer receipt; a different
            // image digest is rejected even when its owner and bounds stayed put.
            for (seen_equations, seen_picture) in [
                (vec![equations[0]], painted_picture),
                (equations.to_vec(), PaintedPicture { payload: DocumentContentFingerprint::of(b"another bitmap"), ..painted_picture }),
            ] {
                select([0, 1, 2]);
                let preview = state.preview.borrow();
                assert!(preview.has_read_only_direct_objects());
                preview.record_painted_object_owners(Some(PaintedObjectOwners {
                    equations: seen_equations,
                    pictures: vec![seen_picture],
                    floating_pictures: Vec::new(),
                }));
                assert!(!preview.has_painted_two_equations_and_picture(equations, painted_picture));
                assert!(!preview.retain_painted_mixed_objects());
                assert!(preview.selected_direct_object_triple().is_none());
            }
            state.change_view(hwnd, |_, _, _, _| {});
            assert!(!state.preview.borrow().has_painted_two_equations_and_picture(equations, painted_picture));
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

fn fixture_pixel_png(pixel: [u8; 4]) -> Vec<u8> {
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&pixel).unwrap();
    data
}

fn two_equation_picture_fixture(
    editor: &mut jueony_editor_native::Jueony,
    second_equation: &str,
    pixel: [u8; 4],
) -> jueony_editor_native::DocumentVersion {
    let base = include_bytes!("../tests/fixtures/equation-inspector.hwpx");
    let edited;
    let fixture = if second_equation == "1 over 2" {
        base.as_slice()
    } else {
        edited = rewrite_object_stories_section_from(base, |xml| {
            let script = "<hp:script>1 over 2</hp:script>";
            assert_eq!(xml.matches(script).count(), 1);
            xml.replace(script, &format!("<hp:script>{second_equation}</hp:script>"))
        });
        edited.as_slice()
    };
    let version = editor.open_document(fixture).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 };
    assert_eq!(editor.paragraph(version, at.paragraph), Ok(""));
    editor.insert_inline_png(version, at, PageLength(4800), PageLength(2800), &fixture_pixel_png(pixel)).unwrap()
}

#[test]
fn n015_four_direct_owners_extend_the_png_pair_in_both_formats() {
    use jueony_editor_native::view_preferences::ViewPreferencesStore;
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};

    on_caption_desktop("n015_four_direct_owners_extend_the_png_pair_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N015 네 개체 검수" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let authored = four_direct_objects_fixture(&mut editor);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("four.{ext}"));
            let bytes = editor.encode_document(authored, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile.clone());
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let (page, version, scope) = {
                let preview = state.preview.borrow();
                (preview.page().unwrap().clone(), preview.document_version(),
                    state.mixed_restore_frame_scope(&preview).unwrap())
            };
            let [left, right] = page.pictures.as_slice() else { panic!("{ext}: expected two pictures") };
            let [first, second] = page.equations.as_slice() else { panic!("{ext}: expected two equations") };
            let bounds = [left.bounds, right.bounds, second.bounds, first.bounds];
            let points = bounds.map(|rect| point_for_bounds(&window, rect).0);
            let extend = |point| unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
            };
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &scope.2.path).unwrap();
            let selection_scope = (scope.0, workspace, scope.2.generation);
            click(hwnd, points[0]);
            extend(points[1]);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().picture_pair_owners(), Some([left.owner.unwrap(), right.owner.unwrap()]));
            state.persist_document_view();
            let pair = store.load().unwrap().picture_pair().expect("v9 picture pair must remain saveable");

            for (index, expected) in [(2, &bounds[..3]), (3, &bounds[..4]), (2, &bounds[..4])] {
                extend(points[index]);
                window.draw_initial_frame().unwrap();
                let preview = state.preview.borrow();
                assert_eq!(preview.direct_object_highlight(selection_scope).unwrap().bounds.as_slice(), expected);
                assert_eq!(preview.document_version(), version);
                assert!(preview.has_read_only_direct_objects());
                drop(preview);
                state.persist_document_view();
                let saved = store.load().unwrap();
                if expected.len() == 3 {
                    assert_eq!(saved.picture_pair(), Some(pair));
                    assert!(saved.direct_object_view().is_none());
                } else {
                    assert!(saved.picture_pair().is_none());
                    assert!(matches!(saved.direct_object_view(),
                        Some(jueony_editor_native::view_preferences::StoredDirectObjectView::Ordered(_))));
                }
            }
            shortcut(state, hwnd, VK_ESCAPE.0, false, false);
            assert!(!state.preview.borrow().has_ordered_object_selection());
            click(hwnd, points[0]);
            extend(points[1]);
            window.draw_initial_frame().unwrap();
            extend(points[2]);
            window.draw_initial_frame().unwrap();
            assert!(state.preview.borrow().direct_object_triple_active());
            let original = scratch.path().join(format!("original.{ext}"));
            std::fs::rename(&path, &original).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            extend(points[3]);
            window.draw_initial_frame().unwrap();
            assert!(!state.preview.borrow().direct_object_triple_active());
            assert_eq!(state.preview.borrow().document_version(), version);
            assert_eq!(std::fs::read(original).unwrap(), bytes);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

fn four_direct_objects_fixture(editor: &mut jueony_editor_native::Jueony) -> jueony_editor_native::DocumentVersion {
    let seeded = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 };
    assert_eq!(editor.paragraph(seeded, at.paragraph), Ok(""));
    let split = editor.split_paragraph(seeded, at).unwrap();
    let first = editor.insert_inline_png(split.version, at, PageLength(4800), PageLength(2800),
        &fixture_pixel_png(DIRECT_TRIPLE_RED)).unwrap();
    editor.insert_inline_png(first, split.caret, PageLength(4800), PageLength(2800),
        &fixture_pixel_png(DIRECT_TRIPLE_BLUE)).unwrap()
}

fn direct_triple_fixture(
    editor: &mut jueony_editor_native::Jueony,
    equation: &str,
    second_pixel: [u8; 4],
) -> jueony_editor_native::DocumentVersion {
    let fixture = rewrite_object_stories_section_from(
        include_bytes!("../tests/fixtures/equation-inspector.hwpx"),
        |mut xml| {
            let marker = "<hp:script>sqrt {3}</hp:script>";
            assert_eq!(xml.matches(marker).count(), 1);
            let script = xml.find(marker).unwrap();
            let start = xml[..script].rfind("<hp:equation ").unwrap();
            let end = script + xml[script..].find("</hp:equation>").unwrap() + "</hp:equation>".len();
            xml.replace_range(start..end, "");
            xml.replace("<hp:script>1 over 2</hp:script>", &format!("<hp:script>{equation}</hp:script>"))
        },
    );
    let seed = editor.open_document(&fixture).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 };
    assert_eq!(editor.paragraph(seed, at.paragraph), Ok(""));
    let divided = editor.split_paragraph(seed, at).unwrap();
    let first = editor.insert_inline_png(divided.version, at, PageLength(4800), PageLength(2800), &fixture_pixel_png(DIRECT_TRIPLE_RED)).unwrap();
    editor.insert_inline_png(first, divided.caret, PageLength(4800), PageLength(2800), &fixture_pixel_png(second_pixel)).unwrap()
}

#[test]
fn n015_direct_triple_rejects_a_stale_second_png_in_both_formats() {
    use jueony_editor_native::view_preferences::{
        BodyPictureAddress, StoredDirectObjectTriple, StoredPictureSelection, ViewPreferencesStore,
    };
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};

    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let mut workspaces = WorkspaceStore::open(root).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "세 개체 그림 검증" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let mut author = jueony_editor_native::open();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = root.join(format!("original.{ext}"));
        let changed = root.join(format!("changed.{ext}"));
        let original = direct_triple_fixture(&mut author, "1 over 2", DIRECT_TRIPLE_BLUE);
        let original_bytes = author.encode_document(original, format).unwrap();
        let replacement = direct_triple_fixture(&mut author, "1 over 2", [0, 255, 0, 255]);
        let changed_bytes = author.encode_document(replacement, format).unwrap();
        std::fs::write(&source, &original_bytes).unwrap();
        std::fs::write(&changed, &changed_bytes).unwrap();
        let store = ViewPreferencesStore::open_document(root, workspace, &source).unwrap();
        let fingerprint = store.cell_document_fingerprint(&original_bytes).unwrap();
        let mut original_editor = jueony_editor_native::open();
        let original_version = original_editor.open_file(source).unwrap();
        let generation = original_editor.verified_view_source(original_version).unwrap().generation;
        let original_page = original_editor.page_layout(original_version, 0..1).unwrap().pages.pop().unwrap();
        let [equation] = original_page.equations.as_slice() else { panic!("{ext}: expected one equation") };
        let [first, second] = original_page.pictures.as_slice() else { panic!("{ext}: expected two PNGs") };
        let pictures = [first, second].map(|picture| {
            let owner = picture.owner.unwrap();
            BodyPictureAddress {
                section: owner.anchor.section.try_into().unwrap(),
                paragraph: owner.anchor.index.try_into().unwrap(),
                control: owner.control.try_into().unwrap(),
            }
        });
        let captured = StoredDirectObjectTriple::capture(
            fingerprint, &original_editor, original_version, &original_page, equation.owner, pictures, 1, generation,
        ).unwrap();
        store.save_document_direct_object_triple_state(
            &store.load().unwrap(), ViewPreferences::FitWidth, None, captured,
        ).unwrap();
        let saved = store.load().unwrap().direct_object_triple().unwrap();
        assert_eq!(saved, captured);
        let expected = Some((equation.owner, pictures, 1));
        assert_eq!(saved.restore(fingerprint, &original_editor, original_version, &original_page, generation), expected);

        let mut changed_editor = jueony_editor_native::open();
        let changed_version = changed_editor.open_file(changed).unwrap();
        let changed_page = changed_editor.page_layout(changed_version, 0..1).unwrap().pages.pop().unwrap();
        let [changed_first, changed_second] = changed_page.pictures.as_slice() else { panic!("{ext}: expected two changed-page PNGs") };
        assert_eq!(*first, *changed_first, "{ext}");
        assert_eq!(second.owner, changed_second.owner, "{ext}");
        assert_eq!(second.inline, changed_second.inline, "{ext}");
        assert_eq!(second.bounds, changed_second.bounds, "{ext}");
        assert_ne!(second.png, changed_second.png, "{ext}");
        assert_eq!(original_page.equations, changed_page.equations, "{ext}");

        // Keep the outer proofs fixed to test the second owner's asset stamp independently.
        let first_proof = StoredPictureSelection::capture(fingerprint, &original_editor, original_version, pictures[0]).unwrap();
        assert_eq!(first_proof.restore(fingerprint, &changed_editor, changed_version).unwrap(), pictures[0]);
        let current = StoredDirectObjectTriple::capture(
            fingerprint, &changed_editor, changed_version, &changed_page, equation.owner, pictures, 1, generation,
        ).unwrap();
        assert_eq!(current.restore(fingerprint, &changed_editor, changed_version, &changed_page, generation), expected);
        assert_eq!(saved.restore(fingerprint, &changed_editor, changed_version, &changed_page, generation), None, "{ext}");
    }
}

#[test]
fn n015_three_direct_owners_have_ordered_hits_with_one_frame_in_both_formats() {
    on_caption_desktop("n015_three_direct_owners_have_ordered_hits_with_one_frame_in_both_formats", || {
        use crate::preview::MixedObjectOwner::{Equation, InlinePicture};
        use jueony_editor_native::view_preferences::{BodyPictureAddress, ViewPreferencesStore, equation_payload_fingerprint};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowRect, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOREDRAW, SWP_NOZORDER, SetWindowPos,
        };
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N015 세 개체 검수" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let authored = direct_triple_fixture(&mut editor, "1 over 2", DIRECT_TRIPLE_BLUE);
        // The probe returns GetPixel's COLORREF (0x00BBGGRR), without alpha.
        let colorref = |[r, g, b, _]: [u8; 4]| u32::from_le_bytes([r, g, b, 0]);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("three-owners.{ext}"));
            let bytes = editor.encode_document(authored, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let baseline = editor.open_document(&bytes).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let mut frame = windows::Win32::Foundation::RECT::default();
            unsafe { GetWindowRect(hwnd, &mut frame) }.unwrap();
            let original_size = (frame.right - frame.left, frame.bottom - frame.top);
            let resized = (original_size.0 + 64, original_size.1 + 40);
            let resize = |(width, height)| {
                unsafe { SetWindowPos(hwnd, None, 0, 0, width, height,
                    SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOZORDER) }.unwrap();
            };
            let page = state.preview.borrow().page().unwrap().clone();
            let [equation] = page.equations.as_slice() else { panic!("{ext}: one direct equation") };
            let [first, second] = page.pictures.as_slice() else { panic!("{ext}: two direct PNGs") };
            assert_eq!(equation.script, "1 over 2");
            assert!(first.inline && second.inline);
            let pictures = [first.owner.unwrap(), second.owner.unwrap()];
            assert_ne!(pictures[0], pictures[1]);
            assert!(!pictures.contains(&equation.owner));
            assert_ne!(first.png, second.png);
            let bounds = [first.bounds, equation.bounds, second.bounds];
            for (a, b) in [(bounds[0], bounds[1]), (bounds[0], bounds[2]), (bounds[1], bounds[2])] {
                assert!(a.x + a.width <= b.x || b.x + b.width <= a.x
                    || a.y + a.height <= b.y || b.y + b.height <= a.y, "{ext}: disjoint hit bounds");
            }
            let points = bounds.map(|bounds| point_for_bounds(&window, bounds).0);
            let expected = [InlinePicture(pictures[0]), Equation(equation.owner), InlinePicture(pictures[1])];
            let (scope, version) = {
                let preview = state.preview.borrow();
                (state.mixed_restore_frame_scope(&preview).unwrap(), preview.document_version())
            };
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &scope.2.path).unwrap();
            let fingerprint = store.cell_fingerprint_for_content(scope.2.content).unwrap();
            state.renderer.borrow_mut().sample_window_pixels([points[0], points[2]].map(|point| {
                (i32::from(point.0 as u16), i32::from((point.0 >> 16) as u16))
            }).to_vec());
            window.draw_initial_frame().unwrap();
            assert_eq!(state.renderer.borrow().sampled_window_pixels(), [DIRECT_TRIPLE_RED, DIRECT_TRIPLE_BLUE].map(colorref), "{ext}: distinct PNG pixels");
            {
                // Both checks read the one receipt just published, with no clicks,
                // paint or model mutation between the two reads.
                let preview = state.preview.borrow();
                assert_eq!(state.mixed_restore_frame_scope(&preview), Some(scope.clone()));
                assert!(preview.has_painted_equation(equation.owner));
                assert!(preview.has_painted_inline_pictures(&pictures));
            }
            for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
                let actual = order.map(|index| {
                    click(hwnd, points[index]);
                    window.draw_initial_frame().unwrap();
                    let preview = state.preview.borrow();
                    assert_eq!(state.mixed_restore_frame_scope(&preview), Some(scope.clone()));
                    assert_eq!(preview.document_version(), version);
                    assert_eq!(preview.page().unwrap().index, page.index);
                    assert!(!preview.has_ordered_object_selection());
                    if let Some(item) = preview.selected_equation() {
                        assert_eq!(
                            equation_payload_fingerprint(&item.script, item.svg_content.as_deref().unwrap()),
                            equation_payload_fingerprint(&equation.script, equation.svg_content.as_deref().unwrap()),
                        );
                        Equation(item.owner)
                    } else {
                        assert_eq!(preview.picture_selection_bounds(), Some(bounds[index]));
                        let BodyPictureAddress { section, paragraph, control } = preview.capture_picture_view(fingerprint)
                            .unwrap().restore(fingerprint, &editor, baseline).unwrap();
                        InlinePicture(jueony_editor_native::BodyObjectAddress {
                            anchor: Paragraph { section: section as usize, index: paragraph as usize },
                            control: control as usize,
                        })
                    }
                });
                assert_eq!(actual, order.map(|index| expected[index]), "{ext}");
            }
            let extend_click = |point| unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
            };
            assert!(state.preview.borrow_mut().begin_direct_object_triple_drag(-1.0, -1.0, |_| {
                panic!("a miss must not read the source file")
            }).is_none());
            // Exercise all three possible last-object types/owners.
            for (cancel, order) in [[0, 1, 2], [2, 0, 1], [1, 2, 0], [0, 2, 1]].into_iter().enumerate() {
                click(hwnd, points[order[0]]);
                window.draw_initial_frame().unwrap();
                extend_click(points[order[1]]);
                window.draw_initial_frame().unwrap();
                let checked_scope = (scope.0, scope.1, scope.2.generation);
                {
                    let preview = state.preview.borrow();
                    if order[2] == 1 {
                        assert_eq!(preview.picture_pair_highlights(), Some([bounds[order[0]], bounds[order[1]]]));
                    } else {
                        assert_eq!(preview.mixed_object_owners(), Some([expected[order[0]], expected[order[1]]]));
                        assert_eq!(preview.mixed_object_highlights(), Some([bounds[order[0]], bounds[order[1]]]));
                    }
                    assert!(!preview.direct_object_triple_active());
                    assert!(preview.selected_direct_object_triple().is_none());
                }
                if cancel == 0 {
                    let ordered = [expected[order[0]], expected[order[1]]];
                    for size in [resized, original_size] {
                        resize(size);
                        {
                            let preview = state.preview.borrow();
                            assert!(preview.pending_mixed_object_restore(), "{ext}: resize must queue the existing pair");
                            assert!(preview.has_read_only_direct_objects());
                            assert!(preview.mixed_object_owners().is_none());
                            assert!(preview.capture_mixed_object_view(fingerprint).is_none());
                            assert!(!preview.has_painted_equation(equation.owner));
                        }
                        unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'X'))), None); }
                        assert_eq!(state.preview.borrow().document_version(), version);
                        window.draw_initial_frame().unwrap();
                        let preview = state.preview.borrow();
                        assert!(!preview.pending_mixed_object_restore());
                        assert_eq!(preview.mixed_object_owners(), Some(ordered));
                        assert_eq!(preview.mixed_object_highlights(), Some([bounds[order[0]], bounds[order[1]]]));
                        assert_eq!(preview.document_version(), version);
                    }
                }
                extend_click(points[order[1]]);
                assert!(state.preview.borrow().selected_direct_object_triple().is_none(), "duplicate third click");
                extend_click(points[order[2]]);
                window.draw_initial_frame().unwrap();
                {
                    let preview = state.preview.borrow();
                    assert_eq!(preview.selected_direct_object_triple(), Some(order.map(|index| expected[index])));
                    let selection = preview.direct_object_highlight(checked_scope).unwrap();
                    assert_eq!(selection.bounds, order.map(|index| bounds[index]));
                    assert!(preview.has_ordered_object_selection());
                    assert!(preview.picture_pair_owners().is_none() && preview.mixed_object_owners().is_none());
                }
                state.persist_document_view();
                let saved = store.load().unwrap();
                assert!(saved.direct_object_triple().is_some());
                assert!(saved.picture_pair().is_none() && saved.mixed_object_selection().is_none()
                    && saved.equation_pair().is_none() && saved.equation_selection().is_none());
                match cancel {
                    0 => click(hwnd, points[0]),
                    1 => {
                        for size in [resized, original_size] {
                            resize(size);
                            {
                                let preview = state.preview.borrow();
                                assert!(preview.pending_direct_object_triple(), "{ext}: resize must queue the existing triple");
                                assert!(preview.has_read_only_direct_objects());
                                assert!(preview.direct_object_highlight(checked_scope).is_none());
                                assert!(preview.capture_direct_object_view(fingerprint, checked_scope).is_none());
                            }
                            window.draw_initial_frame().unwrap();
                            let preview = state.preview.borrow();
                            assert!(!preview.pending_direct_object_triple());
                            assert_eq!(preview.selected_direct_object_triple(), Some(order.map(|index| expected[index])));
                            assert_eq!(preview.direct_object_highlight(checked_scope).unwrap().bounds, order.map(|index| bounds[index]));
                            assert_eq!(preview.document_version(), version);
                        }
                        shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                    }
                    2 => { shortcut(state, hwnd, VK_ESCAPE.0, false, false); }
                    _ => {
                        state.renderer.borrow_mut().recreate_sample_target_after_draw();
                        window.draw_initial_frame().unwrap();
                    }
                }
                assert!(!state.preview.borrow().direct_object_triple_active());
            }
            click(hwnd, points[0]);
            window.draw_initial_frame().unwrap();
            extend_click(points[2]);
            window.draw_initial_frame().unwrap();
            let saved_pair = state.preview.borrow().capture_picture_pair_view(fingerprint).unwrap();
            state.persist_document_view();
            assert_eq!(store.load().unwrap().picture_pair(), Some(saved_pair));

            // The opposite live picture order may be saved as a triple only after
            // the remaining equation is explicitly added.
            click(hwnd, points[2]);
            window.draw_initial_frame().unwrap();
            extend_click(points[0]);
            window.draw_initial_frame().unwrap();
            assert_ne!(state.preview.borrow().capture_picture_pair_view(fingerprint), Some(saved_pair));
            extend_click(points[1]);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some([expected[2], expected[0], expected[1]]));
            state.persist_document_view();
            let saved = store.load().unwrap();
            assert!(saved.picture_pair().is_none() && saved.direct_object_triple().is_some());
            assert!(state.preview.borrow().capture_picture_pair_view(fingerprint).is_none());
            shortcut(state, hwnd, VK_ESCAPE.0, false, false);
            state.change_view(hwnd, |_, _, _, _| {});
            assert!(!state.preview.borrow().has_painted_inline_pictures(&pictures));
            assert!(!state.preview.borrow().has_painted_equation(equation.owner));
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            click(hwnd, points[0]);
            window.draw_initial_frame().unwrap();
            extend_click(points[1]);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().mixed_object_owners(), Some([expected[0], expected[1]]));
            resize(resized);
            assert!(state.preview.borrow().pending_mixed_object_restore());
            let held = scratch.path().join(format!("held.{ext}"));
            std::fs::rename(&path, &held).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.mixed_restore_frame_scope(&state.preview.borrow()).is_none());
            window.draw_initial_frame().unwrap();
            assert!(!state.preview.borrow().has_read_only_direct_objects());
            extend_click(point_for_bounds(&window, bounds[2]).0);
            assert!(!state.preview.borrow().direct_object_triple_active());
            assert_eq!(state.preview.borrow().document_version(), version);
            assert_eq!(std::fs::read(held).unwrap(), bytes);
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn n015_equation_and_inline_picture_independent_owner_proofs_in_both_formats() {
    exercise_n015_equation_picture_owners::<false, false>("n015_equation_and_inline_picture_independent_owner_proofs_in_both_formats");
}

#[test]
fn n015_mixed_equation_picture_selection_keeps_click_order_in_both_formats() {
    exercise_n015_equation_picture_owners::<true, false>("n015_mixed_equation_picture_selection_keeps_click_order_in_both_formats");
}

#[test]
fn n015_mixed_equation_picture_rejects_same_bytes_source_replacement_in_both_formats() {
    exercise_n015_equation_picture_owners::<false, true>(
        "n015_mixed_equation_picture_rejects_same_bytes_source_replacement_in_both_formats",
    );
}

fn exercise_n015_equation_picture_owners<const MIXED: bool, const REPLACE_SOURCE: bool>(test: &'static str) {
    on_caption_desktop(test, || {
        use jueony_editor_native::view_preferences::ViewPreferencesStore;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use jueony_editor_native::TextPosition;
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 선택 업무" }).unwrap();
        let other_workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N015 합성 소유" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 255]).unwrap();
        }
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 };
        assert_eq!(editor.paragraph(seed, at.paragraph), Ok(""));
        let seed = editor.insert_inline_png(seed, at, PageLength(4800), PageLength(2800), &png).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("mixed-source.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let version = state.preview.borrow().document_version();
            let page = state.preview.borrow().page().unwrap().clone();
            let equation = page.equations.iter().find(|item| item.script == "1 over 2").unwrap();
            let [picture] = page.pictures.as_slice() else { panic!("expected one embedded PNG") };
            let picture_owner = picture.owner.unwrap();
            assert!(picture.inline && equation.owner != picture_owner);
            let (canonical, content) = state.preview.borrow().view_source().unwrap();
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &canonical).unwrap();
            let fingerprint = store.cell_fingerprint_for_content(content).unwrap();

            let point = point_for_bounds(&window, picture.bounds).0;
            let pixel = (i32::from(point.0 as u16), i32::from((point.0 >> 16) as u16));
            state.renderer.borrow_mut().sample_window_pixels(vec![pixel]);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.renderer.borrow().sampled_window_pixels(), [255]);
            click(hwnd, point_for_bounds(&window, equation.bounds).0);
            window.draw_initial_frame().unwrap();
            let equation_proof = state.preview.borrow().capture_equation_view(fingerprint).unwrap();
            assert!(state.preview.borrow().has_painted_inline_pictures(&[picture_owner]));
            assert_eq!(equation_proof.restore(fingerprint, &page), Some(equation.owner));
            click(hwnd, point);
            window.draw_initial_frame().unwrap();
            let picture_proof = state.preview.borrow().capture_picture_view(fingerprint).unwrap();
            assert!(state.preview.borrow().selected_equation().is_none());
            assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(picture.bounds));
            assert_eq!(state.preview.borrow().document_version(), version);
            state.change_view(hwnd, |_, _, _, _| {});
            assert!(!state.preview.borrow().has_painted_inline_pictures(&[picture_owner]));
            assert!(state.preview.borrow().capture_picture_view(fingerprint).is_none());
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().capture_picture_view(fingerprint), Some(picture_proof));

            let reopened = editor.open_document(&bytes).unwrap();
            let restored_picture = picture_proof.restore(fingerprint, &editor, reopened).unwrap();
            assert_eq!((restored_picture.section as usize, restored_picture.paragraph as usize, restored_picture.control as usize),
                (picture_owner.anchor.section, picture_owner.anchor.index, picture_owner.control));
            let reopened_page = editor.page_layout(reopened, page.index..page.index + 1).unwrap().pages.remove(0);
            assert_eq!(equation_proof.restore(fingerprint, &reopened_page), Some(equation.owner));
            let changed = store.cell_document_fingerprint(b"other synthetic source").unwrap();
            assert!(equation_proof.restore(changed, &reopened_page).is_none());
            assert!(picture_proof.restore(changed, &editor, reopened).is_err());
            let equation_point = point_for_bounds(&window, equation.bounds).0;
            let control_shift_click = |point| unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
            };
            if MIXED {
                use crate::preview::MixedObjectOwner::{Equation, InlinePicture};
                control_shift_click(equation_point);
                window.draw_initial_frame().unwrap();
                let reverse = [InlinePicture(picture_owner), Equation(equation.owner)];
                assert_eq!(state.preview.borrow().mixed_object_owners(), Some(reverse));
                assert_eq!(state.preview.borrow().mixed_object_highlights(), Some([picture.bounds, equation.bounds]));
                assert!(state.preview.borrow().picture_pair_owners().is_none());
                assert!(state.preview.borrow().picture_selection_bounds().is_none());
                assert!(state.preview.borrow().selected_equation().is_none());
                unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('x' as usize)), Some(LPARAM(1))); }
                assert_eq!(state.preview.borrow().document_version(), version);

                shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                assert!(state.preview.borrow().mixed_object_owners().is_none());
                click(hwnd, equation_point);
                window.draw_initial_frame().unwrap();
                let edge = point_for_bounds(&window, jueony_editor_native::PageRect {
                    width: 0.0, ..picture.bounds
                }).0;
                let x = i32::from(edge.0 as u16);
                let y = i32::from((edge.0 >> 16) as u16);
                state.renderer.borrow_mut().sample_window_pixels((-2..=2).map(|delta| (x + delta, y)).collect());
                window.draw_initial_frame().unwrap();
                let before = state.renderer.borrow().sampled_window_pixels().to_vec();
                control_shift_click(point);
                window.draw_initial_frame().unwrap();
                let forward = [Equation(equation.owner), InlinePicture(picture_owner)];
                assert_eq!(state.preview.borrow().mixed_object_owners(), Some(forward));
                assert_eq!(state.preview.borrow().mixed_object_highlights(), Some([equation.bounds, picture.bounds]));
                assert_ne!(state.renderer.borrow().sampled_window_pixels(), before.as_slice());
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
                window.draw_initial_frame().unwrap();
                assert!(state.preview.borrow().mixed_object_owners().is_none());
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                click(hwnd, equation_point);
                window.draw_initial_frame().unwrap();
                control_shift_click(point);
                assert_eq!(state.preview.borrow().mixed_object_owners(), Some(forward));
                state.change_view(hwnd, |_, _, _, _| {});
                assert!(state.preview.borrow().mixed_object_owners().is_none());
                assert_eq!(state.preview.borrow().document_version(), version);
            }
            if REPLACE_SOURCE {
                use crate::preview::MixedObjectOwner::{Equation, InlinePicture};
                click(hwnd, equation_point);
                window.draw_initial_frame().unwrap();
                control_shift_click(point);
                assert_eq!(state.preview.borrow().mixed_object_owners(),
                    Some([Equation(equation.owner), InlinePicture(picture_owner)]), "{format:?} unchanged source");
                shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                click(hwnd, equation_point);
                window.draw_initial_frame().unwrap();
                let tab = state.active_document_tab();
                {
                    let preview = state.preview.borrow();
                    assert!(preview.has_painted_equation(equation.owner));
                    assert!(preview.has_painted_inline_pictures(&[picture_owner]));
                    assert_eq!(preview.page().unwrap().index, page.index);
                }

                // Move the first file away and replace it with an independent
                // file containing identical bytes. No repaint or tab switch
                // occurs between the replacement and the modifier click.
                let original = scratch.path().join(format!("held-source.{ext}"));
                let replacement = scratch.path().join(format!("replacement.{ext}"));
                std::fs::write(&replacement, &bytes).unwrap();
                std::fs::rename(&path, &original).unwrap();
                std::fs::rename(&replacement, &path).unwrap();
                assert!(state.preview.borrow().view_source().is_err(), "{format:?} file identity");
                control_shift_click(point);
                let preview = state.preview.borrow();
                assert!(preview.mixed_object_owners().is_none(), "{format:?} stale source");
                assert_eq!(preview.document_version(), version);
                assert_eq!(preview.page().unwrap().index, page.index);
                assert_eq!(state.active_document_tab(), tab);
                assert!(!preview.has_unsaved_changes());
                drop(preview);
                assert_eq!(std::fs::read(original).unwrap(), bytes);
                assert!(store.load().unwrap().picture_pair().is_none());
                assert!(store.load().unwrap().equation_selection().is_none());
            }
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn n015_direct_equation_view_reopens_exact_painted_owner_in_both_formats() {
    on_caption_desktop("n015_direct_equation_view_reopens_exact_painted_owner_in_both_formats", || {
        use jueony_editor_native::view_preferences::{StoredEquationSelection, ViewPreferencesStore};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 수식 업무" }).unwrap();
        let other = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "수식 보기 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
        let blank = editor.create_document().unwrap();
        let create = || {
            let window = Window::create().unwrap();
            window.state.enable_document_tabs(window.hwnd).unwrap();
            window.state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
            window
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("equation.{ext}"));
            let sibling = scratch.path().join(format!("other.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(&sibling, &bytes).unwrap();
            let window = create();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let equation = state.preview.borrow().page().unwrap().equations.iter()
                .find(|equation| equation.script == "1 over 2").unwrap().clone();
            click(hwnd, point_for_bounds(&window, equation.bounds).0);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().selected_equation(), Some(&equation));
            let (canonical, content) = state.preview.borrow().view_source().unwrap();
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &canonical).unwrap();
            let fingerprint = store.cell_fingerprint_for_content(content).unwrap();
            let mut duplicate = state.preview.borrow().page().unwrap().clone();
            duplicate.equations.iter_mut().filter(|other| other.owner != equation.owner)
                .for_each(|other| other.script.clone_from(&equation.script));
            assert!(StoredEquationSelection::capture(fingerprint, &duplicate, equation.owner).is_none());
            state.persist_document_view();
            assert!(store.load().unwrap().equation_selection().is_some());
            assert!(state.create_document_tab(hwnd, Some(sibling.clone())));
            assert!(state.preview.borrow().selected_equation().is_none());
            drop(window);
            clear_quit();

            let fresh = create();
            let state = &fresh.state;
            state.open_document_path(fresh.hwnd, path.clone());
            fresh.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().selected_equation(), Some(&equation));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            state.open_document_path(fresh.hwnd, path.clone());
            assert!(state.preview.borrow().selected_equation().is_none());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            let replacement = editor.encode_document(blank, format).unwrap();
            std::fs::write(&path, &replacement).unwrap();
            state.open_document_path(fresh.hwnd, path.clone());
            assert!(state.preview.borrow().selected_equation().is_none());
            assert_eq!(std::fs::read(&path).unwrap(), replacement);
            assert_eq!(std::fs::read(&sibling).unwrap(), bytes);
            drop(fresh);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn n015_direct_equation_view_survives_forced_restart_in_both_formats() {
    let root = tempfile::Builder::new().prefix(EQUATION_RESTART_PREFIX).tempdir().unwrap();
    for ext in ["hwp", "hwpx"] {
        let writer = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", EQUATION_RESTART_WRITER, "--nocapture"])
            .env(EQUATION_RESTART_ROOT, root.path()).env(EQUATION_RESTART_FORMAT, ext)
            .env(DESKTOP_TEST_CHILD, "1").spawn().unwrap();
        interrupt_after_view_publication(writer, &root.path().join(ext).join("ready"), "equation view");
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", EQUATION_RESTART_PROBE, "--nocapture"])
        .env(EQUATION_RESTART_ROOT, root.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
}

const EQUATION_RESTART_PREFIX: &str = "jueony-n015-equation-";
const EQUATION_RESTART_ROOT: &str = "JUEONY_N015_EQUATION_RESTART_ROOT";
const EQUATION_RESTART_FORMAT: &str = "JUEONY_N015_EQUATION_RESTART_FORMAT";
const EQUATION_RESTART_WRITER: &str = "window::window_tabs_test::window_table_caption_test::n015_equation_view_restart_writer";
const EQUATION_RESTART_PROBE: &str = "window::window_tabs_test::window_table_caption_test::n015_equation_view_restart_probe";
const MIXED_RESTART_WRITER: &str = "window::window_tabs_test::window_table_caption_test::n015_mixed_object_restart_writer";
const MIXED_RESTART_PROBE: &str = "window::window_tabs_test::window_table_caption_test::n015_mixed_object_restart_probe";
const MIXED_EQUATION_FIRST: &str = "JUEONY_N015_MIXED_EQUATION_FIRST";
const MIXED_REPLACE_DURING_PAINT: &str = "JUEONY_N015_MIXED_REPLACE_DURING_PAINT";
const EQUATION_PAIR_RESTART: &str = "JUEONY_N015_EQUATION_PAIR_RESTART";
const DIRECT_TRIPLE_WRITER: &str = "window::window_tabs_test::window_table_caption_test::n015_direct_triple_restart_writer";
const DIRECT_TRIPLE_PROBE: &str = "window::window_tabs_test::window_table_caption_test::n015_direct_triple_restart_probe";
const DIRECT_TRIPLE_ORDER: &str = "JUEONY_N015_DIRECT_TRIPLE_ORDER";
const DIRECT_TRIPLE_EQUATIONS: &str = "JUEONY_N015_DIRECT_TRIPLE_EQUATIONS";
const DIRECT_TRIPLE_STOP_AT_MIXED_PAIR: &str = "JUEONY_N015_DIRECT_TRIPLE_STOP_AT_MIXED_PAIR";

fn direct_triple_has_two_equations() -> bool {
    std::env::var(DIRECT_TRIPLE_EQUATIONS).is_ok_and(|value| value == "1")
}

fn direct_restart_has_four_owners() -> bool {
    std::env::var(DIRECT_TRIPLE_EQUATIONS).is_ok_and(|value| value == "2")
}

#[test]
fn n015_four_direct_owners_survive_cold_restart_in_both_formats() {
    run_direct_object_restart_cases("2", "0", [("0", "0"), ("1", "0"), ("1", "1")]);
}

fn four_restart_bounds(window: &Window) -> [jueony_editor_native::PageRect; 4] {
    let preview = window.state.preview.borrow();
    let page = preview.page().unwrap();
    let [a, b] = page.pictures.as_slice() else { panic!("expected two direct PNGs") };
    let [c, d] = page.equations.as_slice() else { panic!("expected two direct equations") };
    match std::env::var(DIRECT_TRIPLE_ORDER).unwrap().as_str() {
        "0" => [a.bounds, b.bounds, c.bounds, d.bounds],
        "1" => [b.bounds, a.bounds, d.bounds, c.bounds],
        _ => panic!("unknown four-owner click order"),
    }
}

#[test]
fn n015_direct_triple_survives_cold_restart_in_both_formats() {
    exercise_direct_triple_restart("0");
}

#[test]
fn n015_equation_picture_triple_survives_cold_restart_in_both_formats() {
    exercise_direct_triple_restart("1");
}

#[test]
fn n015_each_mixed_pair_restarts_and_promotes_with_either_png_in_both_formats() {
    // The other two permutations start with a pair of PNGs and keep their v9 route.
    run_direct_object_restart_cases("0", "1", [("0", "0"), ("2", "0"), ("3", "0"), ("4", "0")]);
}

fn exercise_direct_triple_restart(two_equations: &str) {
    let mut cases = vec![("0", "0"), ("1", "0"), ("2", "0"), ("1", "1")];
    if two_equations == "1" {
        cases.extend([("3", "0"), ("4", "0"), ("5", "0")]);
    }
    run_direct_object_restart_cases(two_equations, "0", cases);
}

fn run_direct_object_restart_cases<'a>(
    two_equations: &str, stop_at_pair: &str, cases: impl IntoIterator<Item = (&'a str, &'a str)>,
) {
    for (order, replace) in cases {
        let root = tempfile::Builder::new().prefix(EQUATION_RESTART_PREFIX).tempdir().unwrap();
        for ext in ["hwp", "hwpx"] {
            let writer = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", DIRECT_TRIPLE_WRITER, "--nocapture"])
                .env(EQUATION_RESTART_ROOT, root.path()).env(EQUATION_RESTART_FORMAT, ext)
                .env(DIRECT_TRIPLE_ORDER, order).env(DIRECT_TRIPLE_EQUATIONS, two_equations)
                .env(DIRECT_TRIPLE_STOP_AT_MIXED_PAIR, stop_at_pair)
                .env(DESKTOP_TEST_CHILD, "1").spawn().unwrap();
            interrupt_after_view_publication(writer, &root.path().join(ext).join("ready"), "direct triple view");
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", DIRECT_TRIPLE_PROBE, "--nocapture"])
            .env(EQUATION_RESTART_ROOT, root.path()).env(DIRECT_TRIPLE_ORDER, order)
            .env(DIRECT_TRIPLE_STOP_AT_MIXED_PAIR, stop_at_pair)
            .env(DIRECT_TRIPLE_EQUATIONS, two_equations).env(MIXED_REPLACE_DURING_PAINT, replace).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
    }
}

fn direct_triple_stops_at_mixed_pair() -> bool {
    std::env::var(DIRECT_TRIPLE_STOP_AT_MIXED_PAIR).is_ok_and(|value| value == "1")
}

fn direct_triple_restart_order(window: &Window) -> ([crate::preview::MixedObjectOwner; 3], [LPARAM; 3]) {
    use crate::preview::MixedObjectOwner::{Equation, InlinePicture};
    let page = window.state.preview.borrow().page().unwrap().clone();
    let (owners, bounds) = match (page.equations.as_slice(), page.pictures.as_slice()) {
        ([first, last], [picture]) if direct_triple_has_two_equations() => (
            [Equation(first.owner), Equation(last.owner), InlinePicture(picture.owner.unwrap())],
            [first.bounds, last.bounds, picture.bounds],
        ),
        ([equation], [first, last]) if !direct_triple_has_two_equations() => (
            [Equation(equation.owner), InlinePicture(first.owner.unwrap()), InlinePicture(last.owner.unwrap())],
            [equation.bounds, first.bounds, last.bounds],
        ),
        _ => panic!("unexpected direct-object roster"),
    };
    let index = std::env::var(DIRECT_TRIPLE_ORDER).unwrap().parse::<usize>().unwrap();
    assert!(index < 6);
    let first = index % 3;
    let step = if index < 3 { 1 } else { 2 };
    let order = [first, (first + step) % 3, (first + 2 * step) % 3];
    (order.map(|i| owners[i]), order.map(|i| point_for_bounds(window, bounds[i]).0))
}

#[test]
fn n015_direct_triple_restart_writer() {
    if equation_restart_root().is_none() { return; }
    on_caption_desktop(DIRECT_TRIPLE_WRITER, || {
        let root = equation_restart_root().unwrap();
        use jueony_editor_native::view_preferences::{StoredDirectObjectView, ViewPreferencesStore};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let ext = std::env::var(EQUATION_RESTART_FORMAT).unwrap();
        let format = if ext == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
        let folder = root.join(&ext);
        std::fs::create_dir(&folder).unwrap();
        let (window, profile) = equation_restart_window(&folder);
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 세 개체 업무" }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "세 개체 저장 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        if direct_restart_has_four_owners() {
            let seed = four_direct_objects_fixture(&mut editor);
            let source = folder.join(format!("source.{ext}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            std::fs::write(folder.join("source-baseline"), &bytes).unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.open_document_path(hwnd, source.clone());
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            window.draw_initial_frame().unwrap();
            let bounds = four_restart_bounds(&window);
            let [first, second, third, fourth] = bounds.map(|rect| point_for_bounds(&window, rect).0);
            click(hwnd, first);
            for point in [second, third, fourth] {
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                    SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
                }
                window.draw_initial_frame().unwrap();
            }
            {
                let preview = state.preview.borrow();
                let (tab, workspace, source) = state.mixed_restore_frame_scope(&preview).unwrap();
                assert_eq!(preview.direct_object_highlight((tab, workspace, source.generation)).unwrap().bounds, bounds);
            }
            state.persist_document_view();
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &source).unwrap();
            assert!(matches!(store.load().unwrap().direct_object_view(), Some(StoredDirectObjectView::Ordered(_))));
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            hold_published_direct_object_view(&folder);
        }
        let two_equations = direct_triple_has_two_equations();
        let fixture = if two_equations { two_equation_picture_fixture } else { direct_triple_fixture };
        let pixel = if two_equations { DIRECT_TRIPLE_RED } else { DIRECT_TRIPLE_BLUE };
        let seed = fixture(&mut editor, "1 over 2", pixel);
        let changed = fixture(&mut editor, "1 over 3", pixel);
        let source = folder.join(format!("source.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        std::fs::write(folder.join("source-baseline"), &bytes).unwrap();
        let changed_script = editor.encode_document(changed, format).unwrap();
        std::fs::write(folder.join("changed-source"), &changed_script).unwrap();
        let changed_picture = two_equations.then(|| {
            let version = fixture(&mut editor, "1 over 2", DIRECT_TRIPLE_BLUE);
            let changed = editor.encode_document(version, format).unwrap();
            std::fs::write(folder.join("changed-picture"), &changed).unwrap();
            changed
        });
        let state = &window.state;
        let hwnd = window.hwnd;
        state.open_document_path(hwnd, source.clone());
        window.draw_initial_frame().unwrap();
        let (order, points) = direct_triple_restart_order(&window);
        click(hwnd, points[0]);
        window.draw_initial_frame().unwrap();
        let extend = |point| {
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
            }
            window.draw_initial_frame().unwrap();
        };
        let caret = || {
            let preview = state.preview.borrow();
            let snapshot = preview.tsf_text_snapshot().unwrap();
            (snapshot.version, snapshot.paragraph, snapshot.caret, snapshot.anchor)
        };
        let source_stamp = state.preview.borrow().verified_view_source().unwrap();
        extend(points[1]);
        if two_equations || direct_triple_stops_at_mixed_pair() {
            use crate::preview::MixedObjectOwner::Equation;
            let pair = [order[0], order[1]];
            assert_eq!(state.preview.borrow().mixed_object_owners(), Some(pair));
            assert!(!state.preview.borrow().direct_object_triple_active());
            state.persist_document_view();
            let saved = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &source_stamp.path)
                .unwrap().load().unwrap();
            let equation_pair = matches!(pair, [Equation(_), Equation(_)]);
            assert_eq!(saved.equation_pair().is_some(), equation_pair);
            assert_eq!(saved.mixed_object_selection().is_some(), !equation_pair);
            assert!(saved.direct_object_view().is_none());
        }
        if direct_triple_stops_at_mixed_pair() {
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            hold_published_direct_object_view(&folder);
        }
        let before_third = two_equations.then(caret);
        extend(points[2]);
        if let Some(before) = before_third {
            let after = caret();
            assert_eq!(after, before);
            assert!(state.preview.borrow().mixed_object_owners().is_none());
        }
        assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some(order));
        state.persist_document_view();
        let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &source_stamp.path).unwrap();
        match (two_equations, store.load().unwrap().direct_object_view().unwrap()) {
            (true, StoredDirectObjectView::TwoEquations(stored)) => {
                let fingerprint = store.cell_fingerprint_for_content(source_stamp.content).unwrap();
                let reopened = editor.open_document(&bytes).unwrap();
                let page = editor.page_layout(reopened, 0..1).unwrap().pages.pop().unwrap();
                assert!(stored.restore(fingerprint, &editor, reopened, &page, source_stamp.generation).is_some());
                // Reuse the original file identity intentionally here to test the
                // payload stamps independently of the real restart's file check.
                for replacement in [&changed_script, changed_picture.as_ref().unwrap()] {
                    let modified = editor.open_document(replacement).unwrap();
                    let page = editor.page_layout(modified, 0..1).unwrap().pages.pop().unwrap();
                    assert!(stored.restore(fingerprint, &editor, modified, &page, source_stamp.generation).is_none());
                }
            }
            (false, StoredDirectObjectView::TwoPictures(_)) => {}
            _ => panic!("saved the wrong direct-object layout"),
        }
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        hold_published_direct_object_view(&folder);
    });
}

fn hold_published_direct_object_view(folder: &std::path::Path) -> ! {
    std::fs::write(folder.join("ready"), std::process::id().to_le_bytes()).unwrap();
    loop { std::thread::park(); }
}

fn assert_typed_object_selection_preserves_body(window: &Window) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE};

    let (state, hwnd) = (&window.state, window.hwnd);
    let before = {
        let preview = state.preview.borrow();
        assert!(preview.has_read_only_direct_objects());
        let (version, page) = preview.page_with_version().unwrap();
        (version, page.clone(), preview.body_insertion().ok(),
            preview.mixed_object_owners(), preview.selected_direct_object_triple())
    };
    command(hwnd, MenuCommand::InsertPageBreak);
    command(hwnd, MenuCommand::Bold);
    shortcut(state, hwnd, VK_DELETE.0, false, false);
    shortcut(state, hwnd, VK_BACK.0, false, false);
    unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
    let mut preview = state.preview.borrow_mut();
    assert!(!preview.insert_character('x'));
    preview.insert_special_input('y');
    preview.delete();
    let (version, page) = preview.page_with_version().unwrap();
    assert_eq!((version, page.clone(), preview.body_insertion().ok(),
        preview.mixed_object_owners(), preview.selected_direct_object_triple()), before);
    assert!(!preview.has_unsaved_changes());
    assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
}

#[test]
fn n015_direct_triple_restart_probe() {
    if equation_restart_root().is_none() { return; }
    on_caption_desktop(DIRECT_TRIPLE_PROBE, || {
        let root = equation_restart_root().unwrap();
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let replace = std::env::var(MIXED_REPLACE_DURING_PAINT).is_ok_and(|value| value == "1");
        for ext in ["hwp", "hwpx"] {
            let folder = root.join(ext);
            let (window, profile) = equation_restart_window(&folder);
            let state = &window.state;
            let hwnd = window.hwnd;
            let source = folder.join(format!("source.{ext}"));
            let bytes = std::fs::read(folder.join("source-baseline")).unwrap();
            let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            let other = workspaces.state().workspaces().iter().find(|item| item.id() != workspace).unwrap().id();
            let displaced = folder.join("displaced-source");
            if replace {
                let replacement = folder.join("same-byte-source");
                std::fs::write(&replacement, &bytes).unwrap();
                let source = source.clone();
                let held = displaced.clone();
                crate::window::BEFORE_MIXED_RESTORE_PUBLICATION.replace(Some(Box::new(move || {
                    std::fs::rename(source, &held).unwrap();
                    let path = held.with_file_name(format!("source.{ext}"));
                    std::fs::rename(replacement, path).unwrap();
                })));
            }
            state.open_document_path(hwnd, source.clone());
            if direct_triple_stops_at_mixed_pair() {
                unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                assert_eq!(unsafe { GetFocus() }, hwnd);
            }
            window.draw_initial_frame().unwrap();
            if direct_restart_has_four_owners() {
                if replace {
                    assert_eq!(std::fs::read(displaced).unwrap(), bytes);
                    assert!(!state.preview.borrow().has_ordered_object_selection());
                } else {
                    let bounds = four_restart_bounds(&window);
                    {
                        let preview = state.preview.borrow();
                        let (tab, workspace, source) = state.mixed_restore_frame_scope(&preview).unwrap();
                        assert_eq!(preview.direct_object_highlight((tab, workspace, source.generation)).unwrap().bounds, bounds);
                        assert!(!preview.has_unsaved_changes());
                    }
                    assert_typed_object_selection_preserves_body(&window);
                    shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                    assert!(!state.preview.borrow().has_ordered_object_selection());
                }
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                drop(window);
                clear_quit();
                continue;
            }
            if direct_triple_stops_at_mixed_pair() {
                let (order, points) = direct_triple_restart_order(&window);
                let pair = [order[0], order[1]];
                let version = state.preview.borrow().document_version();
                let source_stamp = state.preview.borrow().verified_view_source().unwrap();
                let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &source_stamp.path).unwrap();
                let saved = store.load().unwrap();
                assert!(saved.mixed_object_selection().is_some() && saved.direct_object_view().is_none());
                assert_eq!(state.preview.borrow().mixed_object_owners(), Some(pair));
                assert!(!state.preview.borrow().direct_object_triple_active());
                assert_typed_object_selection_preserves_body(&window);
                let extend = |point| unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(point));
                    SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(point));
                };
                extend(points[1]);
                assert_eq!(state.preview.borrow().mixed_object_owners(), Some(pair));
                assert!(!state.preview.borrow().direct_object_triple_active());
                extend(points[2]);
                window.draw_initial_frame().unwrap();
                assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some(order));
                assert!(state.preview.borrow().mixed_object_owners().is_none());
                assert_typed_object_selection_preserves_body(&window);
                state.persist_document_view();
                let promoted = store.load().unwrap();
                assert!(promoted.direct_object_triple().is_some() && promoted.mixed_object_selection().is_none());
                shortcut(state, hwnd, VK_ESCAPE.0, false, false);
                assert!(!state.preview.borrow().has_read_only_direct_objects());
                assert!(!state.preview.borrow().direct_object_triple_active());
                assert_eq!(state.preview.borrow().document_version(), version);
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
            } else if replace {
                assert_eq!(std::fs::read(displaced).unwrap(), bytes);
                assert!(!state.preview.borrow().direct_object_triple_active());
                assert!(!state.preview.borrow().pending_direct_object_triple());
            } else {
                let (order, _) = direct_triple_restart_order(&window);
                assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some(order));
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                if direct_triple_has_two_equations() {
                    window.draw_initial_frame().unwrap();
                    assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some(order));
                    assert_typed_object_selection_preserves_body(&window);
                    let original_tab = state.active_document_tab();
                    let sibling = folder.join(format!("sibling.{ext}"));
                    std::fs::write(&sibling, &bytes).unwrap();
                    assert!(state.create_document_tab(hwnd, Some(sibling.clone())));
                    window.draw_initial_frame().unwrap();
                    assert_ne!(state.active_document_tab(), original_tab);
                    assert!(!state.preview.borrow().direct_object_triple_active());
                    assert_eq!(std::fs::read(sibling).unwrap(), bytes);
                    assert!(state.create_document_tab(hwnd, Some(source.clone())));
                    window.draw_initial_frame().unwrap();
                    assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some(order));
                }
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                state.open_document_path(hwnd, source.clone());
                window.draw_initial_frame().unwrap();
                assert!(!state.preview.borrow().direct_object_triple_active());
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                state.open_document_path(hwnd, source.clone());
                window.draw_initial_frame().unwrap();
                assert_eq!(state.preview.borrow().selected_direct_object_triple(), Some(order));
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                let mut replacements = vec!["changed-source"];
                if direct_triple_has_two_equations() { replacements.push("changed-picture"); }
                for replacement in replacements {
                    let changed = std::fs::read(folder.join(replacement)).unwrap();
                    assert_ne!(bytes, changed);
                    std::fs::write(&source, &changed).unwrap();
                    state.open_document_path(hwnd, source.clone());
                    window.draw_initial_frame().unwrap();
                    assert!(!state.preview.borrow().direct_object_triple_active());
                    assert_eq!(std::fs::read(&source).unwrap(), changed);
                }
            }
            assert!(!state.preview.borrow().has_unsaved_changes());
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn n015_mixed_object_view_survives_forced_restart_in_both_orders_and_formats() {
    exercise_mixed_object_view_restart(&["1", "0"], false, false);
}

#[test]
fn n015_mixed_restore_rejects_source_replacement_at_first_paint_in_both_formats() {
    exercise_mixed_object_view_restart(&["1"], true, false);
}

#[test]
fn n015_equation_pair_survives_restart_in_both_orders_and_formats() {
    exercise_mixed_object_view_restart(&["1", "0"], false, true);
}

#[test]
fn n015_equation_pair_rejects_same_bytes_replacement_at_first_paint_in_both_formats() {
    exercise_mixed_object_view_restart(&["1"], true, true);
}

fn exercise_mixed_object_view_restart(orders: &[&str], replace_during_paint: bool, equation_pair: bool) {
    let pair = if equation_pair { "1" } else { "0" };
    for &order in orders {
        let root = tempfile::Builder::new().prefix(EQUATION_RESTART_PREFIX).tempdir().unwrap();
        for ext in ["hwp", "hwpx"] {
            let writer = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", MIXED_RESTART_WRITER, "--nocapture"])
                .env(EQUATION_RESTART_ROOT, root.path()).env(EQUATION_RESTART_FORMAT, ext)
                .env(EQUATION_PAIR_RESTART, pair)
                .env(MIXED_EQUATION_FIRST, order).env(DESKTOP_TEST_CHILD, "1").spawn().unwrap();
            interrupt_after_view_publication(writer, &root.path().join(ext).join("ready"), "mixed view");
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", MIXED_RESTART_PROBE, "--nocapture"])
            .env(EQUATION_RESTART_ROOT, root.path()).env(MIXED_EQUATION_FIRST, order)
            .env(EQUATION_PAIR_RESTART, pair)
            .env(MIXED_REPLACE_DURING_PAINT, if replace_during_paint { "1" } else { "0" })
            .output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
    }
}

fn restarting_equation_pair() -> bool {
    std::env::var(EQUATION_PAIR_RESTART).is_ok_and(|value| value == "1")
}

#[test]
fn n015_mixed_object_restart_writer() {
    if equation_restart_root().is_none() { return; }
    on_caption_desktop(MIXED_RESTART_WRITER, || {
        use jueony_editor_native::view_preferences::ViewPreferencesStore;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use jueony_editor_native::TextPosition;
        let ext = std::env::var(EQUATION_RESTART_FORMAT).unwrap();
        let format = match ext.as_str() {
            "hwp" => DocumentFormat::Hwp,
            "hwpx" => DocumentFormat::Hwpx,
            _ => panic!("unexpected fixture format"),
        };
        let root = equation_restart_root().unwrap().join(&ext);
        std::fs::create_dir(&root).unwrap();
        let (window, profile) = equation_restart_window(&root);
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 혼합 업무" }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "혼합 저장 업무" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 255]).unwrap();
        }
        let fixture = include_bytes!("../tests/fixtures/equation-inspector.hwpx");
        let changed = rewrite_object_stories_section_from(fixture, |xml| {
            assert_eq!(xml.matches(">sqrt {3}</hp:script>").count(), 1);
            xml.replace(">sqrt {3}</hp:script>", ">sqrt {4}</hp:script>")
        });
        let mut editor = jueony_editor_native::open();
        let mut build = |bytes: &[u8]| {
            let version = editor.open_document(bytes).unwrap();
            let version = if restarting_equation_pair() {
                version
            } else {
                let at = TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 };
                editor.insert_inline_png(version, at, PageLength(4800), PageLength(2800), &png).unwrap()
            };
            editor.encode_document(version, format).unwrap()
        };
        let source = root.join(format!("source.{ext}"));
        let bytes = build(fixture);
        std::fs::write(&source, &bytes).unwrap();
        std::fs::write(root.join("source-baseline"), &bytes).unwrap();
        std::fs::write(root.join("changed-source"), build(&changed)).unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.open_document_path(hwnd, source.clone());
        window.draw_initial_frame().unwrap();
        let (owner_order, points) = mixed_restart_owners_and_points(&window);
        click(hwnd, points[0]);
        window.draw_initial_frame().unwrap();
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_CONTROL | MK_SHIFT | MK_LBUTTON)), Some(points[1]));
            SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(MK_CONTROL | MK_SHIFT)), Some(points[1]));
        }
        window.draw_initial_frame().unwrap();
        assert_eq!(state.preview.borrow().mixed_object_owners(), Some(owner_order));
        let (canonical, _) = state.preview.borrow().view_source().unwrap();
        state.persist_document_view();
        let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &canonical).unwrap();
        let snapshot = store.load().unwrap();
        assert_eq!(snapshot.equation_pair().is_some(), restarting_equation_pair());
        assert_eq!(snapshot.mixed_object_selection().is_some(), !restarting_equation_pair());
        assert!(snapshot.picture_pair().is_none() && snapshot.equation_selection().is_none());
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        std::fs::write(root.join("ready"), std::process::id().to_le_bytes()).unwrap();
        loop { std::thread::park(); }
    });
}

fn mixed_restart_owners_and_points(window: &Window) -> ([crate::preview::MixedObjectOwner; 2], [LPARAM; 2]) {
    use crate::preview::MixedObjectOwner::{Equation, InlinePicture};
    if restarting_equation_pair() {
        let page = window.state.preview.borrow().page().unwrap().clone();
        let [first, second] = page.equations.as_slice() else { panic!("exactly two direct equations") };
        let mut equations = [first, second];
        if std::env::var(MIXED_EQUATION_FIRST).unwrap() == "0" { equations.reverse(); }
        return (
            equations.map(|item| Equation(item.owner)),
            equations.map(|item| point_for_bounds(window, item.bounds).0),
        );
    }
    let (equation, picture) = {
        let preview = window.state.preview.borrow();
        let page = preview.page().unwrap();
        let equation = page.equations.iter().find(|item| item.script == "1 over 2").unwrap().clone();
        let [picture] = page.pictures.as_slice() else { panic!("one inline PNG") };
        (equation, picture.clone())
    };
    let mut owners = [Equation(equation.owner), InlinePicture(picture.owner.unwrap())];
    let mut points = [point_for_bounds(window, equation.bounds).0, point_for_bounds(window, picture.bounds).0];
    if std::env::var(MIXED_EQUATION_FIRST).unwrap() == "0" {
        owners.reverse();
        points.reverse();
    }
    (owners, points)
}

#[test]
fn n015_mixed_object_restart_probe() {
    if equation_restart_root().is_none() { return; }
    on_caption_desktop(MIXED_RESTART_PROBE, || {
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let root = equation_restart_root().unwrap();
        let replace_during_paint = std::env::var(MIXED_REPLACE_DURING_PAINT).is_ok_and(|value| value == "1");
        for ext in ["hwp", "hwpx"] {
            let folder = root.join(ext);
            let (window, profile) = equation_restart_window(&folder);
            let state = &window.state;
            let hwnd = window.hwnd;
            let source = folder.join(format!("source.{ext}"));
            let bytes = std::fs::read(folder.join("source-baseline")).unwrap();
            let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            let other = workspaces.state().workspaces().iter().find(|item| item.id() != workspace).unwrap().id();
            let displaced = folder.join("displaced-source");
            if replace_during_paint {
                let replacement = folder.join("replacement-source");
                std::fs::write(&replacement, &bytes).unwrap();
                let path = source.clone();
                let displaced = displaced.clone();
                crate::window::BEFORE_MIXED_RESTORE_PUBLICATION.replace(Some(Box::new(move || {
                    std::fs::rename(&path, displaced).unwrap();
                    std::fs::rename(replacement, path).unwrap();
                })));
            }
            state.open_document_path(hwnd, source.clone());
            window.draw_initial_frame().unwrap();
            if replace_during_paint {
                // The hook runs after a successful EndDraw and before the
                // pending pair is published to the current Preview.
                assert_eq!(std::fs::read(displaced).unwrap(), bytes);
                let preview = state.preview.borrow();
                assert!(!preview.pending_mixed_object_restore(), "{ext}: pending state");
                assert!(preview.mixed_object_owners().is_none(), "{ext}: stale pair");
                assert!(preview.view_source().is_err(), "{ext}: replacement file identity");
                assert!(!preview.has_unsaved_changes());
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                drop(preview);
                drop(window);
                clear_quit();
                continue;
            }
            let (order, _) = mixed_restart_owners_and_points(&window);
            assert_eq!(state.preview.borrow().mixed_object_owners(), Some(order));
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            if restarting_equation_pair() {
                let copy = folder.join(format!("other-document.{ext}"));
                std::fs::write(&copy, &bytes).unwrap();
                state.open_document_path(hwnd, copy);
                window.draw_initial_frame().unwrap();
                assert!(state.preview.borrow().mixed_object_owners().is_none());
                assert!(state.preview.borrow().selected_equation().is_none());
                state.open_document_path(hwnd, source.clone());
                window.draw_initial_frame().unwrap();
                assert_eq!(state.preview.borrow().mixed_object_owners(), Some(order));
            }
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            state.open_document_path(hwnd, source.clone());
            window.draw_initial_frame().unwrap();
            assert!(state.preview.borrow().mixed_object_owners().is_none());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            state.open_document_path(hwnd, source.clone());
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().mixed_object_owners(), Some(order));
            let changed = std::fs::read(folder.join("changed-source")).unwrap();
            assert_ne!(changed, bytes);
            std::fs::write(&source, &changed).unwrap();
            state.open_document_path(hwnd, source.clone());
            window.draw_initial_frame().unwrap();
            assert_eq!(mixed_restart_owners_and_points(&window).0, order);
            assert!(state.preview.borrow().mixed_object_owners().is_none());
            assert_eq!(std::fs::read(source).unwrap(), changed);
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

fn equation_restart_root() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os(EQUATION_RESTART_ROOT)?).canonicalize().unwrap();
    assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
    assert!(root.file_name().unwrap().to_string_lossy().starts_with(EQUATION_RESTART_PREFIX));
    Some(root)
}

fn equation_restart_window(root: &std::path::Path) -> (Window, ProfileDirectory) {
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let window = Window::create().unwrap();
    window.state.enable_document_tabs(window.hwnd).unwrap();
    window.state.load_view_profile(profile.clone());
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    (window, profile)
}

#[test]
fn n015_equation_view_restart_writer() {
    if equation_restart_root().is_none() { return; }
    on_caption_desktop(EQUATION_RESTART_WRITER, || {
        use jueony_editor_native::view_preferences::ViewPreferencesStore;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/equation-inspector.hwpx");
        let ext = std::env::var(EQUATION_RESTART_FORMAT).unwrap();
        let format = match ext.as_str() {
            "hwp" => DocumentFormat::Hwp,
            "hwpx" => DocumentFormat::Hwpx,
            _ => panic!("unexpected fixture format"),
        };
        let root = equation_restart_root().unwrap().join(&ext);
        std::fs::create_dir(&root).unwrap();
        let (window, profile) = equation_restart_window(&root);
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "수식 복원" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let mut editor = jueony_editor_native::open();
        let original = editor.open_document(FIXTURE).unwrap();
        let original = editor.encode_document(original, format).unwrap();
        std::fs::write(root.join("source-baseline"), &original).unwrap();
        for (name, formula) in [("duplicate", "1 over 2"), ("changed", "sqrt {4}")] {
            let edited = rewrite_object_stories_section_from(FIXTURE, |xml| {
                assert_eq!(xml.matches(">sqrt {3}</hp:script>").count(), 1);
                xml.replace(">sqrt {3}</hp:script>", &format!(">{formula}</hp:script>"))
            });
            let edited = editor.open_document(&edited).unwrap();
            std::fs::write(root.join(format!("{name}.{ext}")), editor.encode_document(edited, format).unwrap()).unwrap();
        }
        let state = &window.state;
        let select = |expect_duplicate: bool| {
            window.draw_initial_frame().unwrap();
            let equations: Vec<_> = state.preview.borrow().page().unwrap().equations.iter()
                .filter(|equation| equation.script == "1 over 2").cloned().collect();
            assert_eq!(equations.len(), if expect_duplicate { 2 } else { 1 });
            click(window.hwnd, point_for_bounds(&window, equations[0].bounds).0);
            window.draw_initial_frame().unwrap();
            assert_eq!(state.preview.borrow().selected_equation(), Some(&equations[0]));
            let (canonical, _) = state.preview.borrow().view_source().unwrap();
            state.persist_document_view();
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &canonical).unwrap();
            assert_eq!(store.load().unwrap().equation_selection().is_some(), !expect_duplicate);
        };
        state.open_document_path(window.hwnd, root.join(format!("duplicate.{ext}")));
        select(true);
        let source = root.join(format!("source.{ext}"));
        std::fs::write(&source, &original).unwrap();
        state.open_document_path(window.hwnd, source.clone());
        select(false);
        assert_eq!(std::fs::read(source).unwrap(), original);
        // Signal only after the actual checked view snapshot has been published.
        std::fs::write(root.join("ready"), std::process::id().to_le_bytes()).unwrap();
        loop { std::thread::park(); }
    });
}

#[test]
fn n015_equation_view_restart_probe() {
    if equation_restart_root().is_none() { return; }
    on_caption_desktop(EQUATION_RESTART_PROBE, || {
        use jueony_editor_native::view_preferences::ViewPreferencesStore;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let root = equation_restart_root().unwrap();
        for ext in ["hwp", "hwpx"] {
            let folder = root.join(ext);
            let (window, profile) = equation_restart_window(&folder);
            let state = &window.state;
            let hwnd = window.hwnd;
            let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            let other = workspaces.state().workspaces().iter().find(|item| item.id() != workspace).unwrap().id();
            let source = folder.join(format!("source.{ext}"));
            let original = std::fs::read(folder.join("source-baseline")).unwrap();
            assert_eq!(std::fs::read(&source).unwrap(), original);
            state.open_document_path(hwnd, source.clone());
            window.draw_initial_frame().unwrap();
            let restored = state.preview.borrow().selected_equation().unwrap().clone();
            assert_eq!(restored.script, "1 over 2");
            assert!(restored.svg_content.is_some());
            let (canonical, content) = state.preview.borrow().view_source().unwrap();
            let store = ViewPreferencesStore::open_document(&profile.ensure().unwrap(), workspace, &canonical).unwrap();
            let saved = store.load().unwrap().equation_selection().unwrap();
            let fingerprint = store.cell_fingerprint_for_content(content).unwrap();
            assert_eq!(saved.restore(fingerprint, state.preview.borrow().page().unwrap()), Some(restored.owner));

            let duplicate = folder.join(format!("duplicate.{ext}"));
            let duplicate_bytes = std::fs::read(&duplicate).unwrap();
            state.open_document_path(hwnd, duplicate.clone());
            assert!(state.preview.borrow().selected_equation().is_none());
            assert_eq!(state.preview.borrow().page().unwrap().equations.iter()
                .filter(|equation| equation.script == restored.script).count(), 2);
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            state.open_document_path(hwnd, source.clone());
            assert!(state.preview.borrow().selected_equation().is_none());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            state.open_document_path(hwnd, source.clone());
            assert_eq!(state.preview.borrow().selected_equation(), Some(&restored));
            assert_eq!(std::fs::read(&source).unwrap(), original);
            let changed = std::fs::read(folder.join(format!("changed.{ext}"))).unwrap();
            assert_ne!(changed, original);
            std::fs::write(&source, &changed).unwrap();
            state.open_document_path(hwnd, source.clone());
            assert!(state.preview.borrow().selected_equation().is_none());
            assert!(state.preview.borrow().page().unwrap().equations.contains(&restored));
            let (_, content) = state.preview.borrow().view_source().unwrap();
            let changed_fingerprint = store.cell_fingerprint_for_content(content).unwrap();
            assert_ne!(changed_fingerprint, fingerprint);
            assert!(saved.restore(changed_fingerprint, state.preview.borrow().page().unwrap()).is_none());
            assert_eq!(std::fs::read(source).unwrap(), changed);
            assert_eq!(std::fs::read(duplicate).unwrap(), duplicate_bytes);
            drop(window);
            clear_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats() {
    on_caption_desktop("native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats", || {
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            exercise_equation_inspector(format, ext);
            println!("{format:?}: equation HWND selection pixels, native context menu, stale target, nested rejection and reopen passed");
            clear_quit();
        }
    });
}

/// G022: the P key and the context menu show the selected body equation's script and bounds
/// read-only in both formats; the shared watchdog closes any dialog left unanswered.
#[test]
fn g022_equation_properties_show_script_and_bounds_read_only_in_both_formats() {
    on_caption_desktop("g022_equation_properties_show_script_and_bounds_read_only_in_both_formats", g022_equation_properties);
}

fn g022_equation_properties() {
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        exercise_equation_inspector(format, ext);
        clear_quit();
    }
}

fn exercise_equation_inspector(format: DocumentFormat, ext: &str) {
    use super::window_body_font::tests::{choose_popup_command, drive_single_item_popup};

    fn change_equation_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().clear_pointer_object_focus();
    }

    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
    let source = editor.encode_document(seed, format).unwrap();
    let baseline = editor.open_document(&source).unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "G022 equation properties steps".to_owned());
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("equation.{ext}"));
    std::fs::write(&input, &source).unwrap();
    state.open_document_path(hwnd, input.clone());
    let (version, primary, neighbor, table) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        assert_eq!(page.equations.len(), 2);
        assert!(!page.equations.iter().any(|equation| equation.script == "9 over 7"));
        let primary = page.equations.iter().find(|equation| equation.script == "1 over 2").unwrap().clone();
        let neighbor = page.equations.iter().find(|equation| equation.script == "sqrt {3}").unwrap().clone();
        (version, primary, neighbor, page.table_cells[0].table)
    };
    let point = point_for_bounds(&window, primary.bounds).0;
    let other = point_for_bounds(&window, neighbor.bounds).0;
    let extra = point_for_bounds(&window, jueony_editor_native::PageRect {
        x: primary.bounds.x + primary.bounds.width * 0.75,
        y: primary.bounds.y + primary.bounds.height * 0.25,
        width: 0.0, height: 0.0,
    }).0;
    let pixels = [point, extra, other].map(|point| (i32::from(point.0 as u16), i32::from((point.0 >> 16) as u16)));
    state.renderer.borrow_mut().sample_window_pixels(pixels.to_vec());
    window.draw_initial_frame().unwrap();
    let unselected = state.renderer.borrow().sampled_window_pixels().to_vec();
    assert_eq!(unselected.len(), 3);
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    click(hwnd, point);
    assert_eq!(state.preview.borrow().selected_equation(), Some(&primary));
    let caret = || {
        let preview = state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (snapshot.paragraph, snapshot.caret, snapshot.anchor, snapshot.text.to_owned())
    };
    let before = caret();
    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
    assert!(service.start().unwrap());
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    service.end().unwrap();
    assert!(state.drain_tsf(hwnd, false));
    assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | PREVIOUS_KEY_STATE)));
    window.draw_initial_frame().unwrap();
    let selected = state.renderer.borrow().sampled_window_pixels().to_vec();
    assert_ne!(&selected[..2], &unselected[..2]);
    assert_eq!(selected[2], unselected[2]);

    drive_object_modal(&window, Action::Inspect {
        script: primary.script.clone(),
        bounds: format!("너비 {:.2}  높이 {:.2}", primary.bounds.width, primary.bounds.height),
    }, None, || {
        assert!(!state.route_tsf_key(&properties_key(hwnd, 1)));
        assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    });
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caret(), before);
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.preview.borrow().has_unsaved_changes());
    assert_ne!(primary.owner, neighbor.owner);
    window.draw_initial_frame().unwrap();
    let context_position = |point: LPARAM| {
        let point = ClientPoint::from_mouse_parameter(point.0);
        let mut screen = POINT { x: point.x, y: point.y };
        assert!(unsafe { ClientToScreen(hwnd, &mut screen) }.as_bool());
        LPARAM(((screen.y as u16 as isize) << 16) | screen.x as u16 as isize)
    };
    let sender = WPARAM(hwnd.0 as usize);
    let show_context = || unsafe { SendMessageW(hwnd, WM_CONTEXTMENU, Some(sender), Some(context_position(other))) };
    let keyboard_context = || unsafe { SendMessageW(hwnd, WM_CONTEXTMENU, Some(sender), Some(LPARAM(-1))) };
    assert!(!state.equation_context_menu(hwnd, WPARAM(0), LPARAM(-1)));
    drive_single_item_popup(hwnd, false, None, || { keyboard_context(); });
    assert_eq!(state.preview.borrow().selected_equation(), Some(&primary));
    drive_object_modal(&window, Action::Inspect {
        script: primary.script.clone(),
        bounds: format!("너비 {:.2}  높이 {:.2}", primary.bounds.width, primary.bounds.height),
    }, None, || {
        choose_popup_command(hwnd, MenuCommand::InspectEquation, None, || { keyboard_context(); });
    });
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caret(), before);
    assert_eq!(state.preview.borrow().selected_equation(), Some(&primary));
    window.draw_initial_frame().unwrap();
    drive_single_item_popup(hwnd, false, None, || { show_context(); });
    assert_eq!(caret(), before);
    assert_eq!(state.preview.borrow().selected_equation(), Some(&primary));
    drive_object_modal(&window, Action::Inspect {
        script: neighbor.script.clone(),
        bounds: format!("너비 {:.2}  높이 {:.2}", neighbor.bounds.width, neighbor.bounds.height),
    }, None, || {
        choose_popup_command(hwnd, MenuCommand::InspectEquation, None, || { show_context(); });
    });
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caret(), before);
    assert!(state.preview.borrow().is_current_version(version));
    assert_eq!(state.preview.borrow().selected_equation(), Some(&primary));
    window.draw_initial_frame().unwrap();
    choose_popup_command(hwnd, MenuCommand::InspectEquation, Some(change_equation_selection), || { keyboard_context(); });
    assert_eq!(state.preview.borrow().notice(), Some("메뉴를 연 뒤 수식이나 문서 위치가 바뀌었습니다."));
    assert!(state.preview.borrow().selected_equation().is_none());
    assert_eq!(caret(), before);
    click(hwnd, other);
    assert_eq!(state.preview.borrow().selected_equation(), Some(&neighbor));
    window.draw_initial_frame().unwrap();
    assert!(!state.equation_context_menu(hwnd, sender, context_position(point_for(&window, table).0)));
    assert_eq!(state.preview.borrow().selected_equation(), Some(&neighbor));
    click(hwnd, point_for(&window, table).0);
    assert!(state.preview.borrow().selected_equation().is_none());
    assert!(!state.equation_context_menu(hwnd, sender, LPARAM(-1)));
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    command(hwnd, MenuCommand::InspectEquation);
    assert_eq!(state.preview.borrow().notice(), Some("본문 직속 수식을 선택하세요."));
    assert!(state.preview.borrow().is_current_version(version));
    command(hwnd, MenuCommand::Undo);
    assert!(state.preview.borrow().is_current_version(version));

    let copy = scratch.path().join(format!("copy.{ext}"));
    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
    let bytes = std::fs::read(copy).unwrap();
    assert_eq!(bytes, editor.encode_document(baseline, format).unwrap());
    let reopened = editor.open_document(&bytes).unwrap();
    let reopened_layout = editor.page_layout(reopened, 0..1).unwrap();
    assert!(reopened_layout.pages[0].equations.contains(&primary));
    assert!(reopened_layout.pages[0].equations.contains(&neighbor));
    let wrapper = rhwp_wrap::open_document(&bytes).unwrap();
    let raw = wrapper.layout(rhwp_wrap::PageRange(0..1)).unwrap();
    assert_eq!(raw.pages[0].equations.len(), 2);
    for selected in [&primary, &neighbor] {
        let projected = raw.pages[0].equations.iter().find(|equation| equation.script == selected.script).unwrap();
        assert_eq!((projected.owner.anchor.section, projected.owner.anchor.paragraph, projected.owner.control),
            (selected.owner.anchor.section, selected.owner.anchor.index, selected.owner.control));
        assert_eq!((projected.bounds.width, projected.bounds.height), (selected.bounds.width, selected.bounds.height));
        assert_eq!(projected.svg_content, selected.svg_content);
    }
    assert_eq!(std::fs::read(&input).unwrap(), source);

    // Ordinary body input resumes after the inspector closes and selection is cleared.
    click(hwnd, point);
    shortcut(state, hwnd, VK_RIGHT.0, false, false);
    assert!(state.preview.borrow().selected_equation().is_none());
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    command(hwnd, MenuCommand::New);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('p' as usize)), Some(LPARAM(1))) };
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "p");
    command(hwnd, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");

    // Carry the typed payload across the two real commands without using the OS clipboard.
    use crate::clipboard::SYNTHETIC_EQUATION_TRANSFER;
    state.open_document_path(hwnd, input.clone());
    window.draw_initial_frame().unwrap();
    click(hwnd, point_for_bounds(&window, primary.bounds).0);
    window.draw_initial_frame().unwrap();
    SYNTHETIC_EQUATION_TRANSFER.set(Some(Vec::new()));
    command(hwnd, MenuCommand::Copy);
    let packet = SYNTHETIC_EQUATION_TRANSFER.take().unwrap();
    assert_eq!(packet.split_first(), Some((&1, primary.script.as_bytes())));
    assert_eq!(std::fs::read(&input).unwrap(), source);

    let destination = scratch.path().join(format!("destination.{ext}"));
    let blank = editor.create_document().unwrap();
    let destination_bytes = editor.encode_document(blank, format).unwrap();
    std::fs::write(&destination, &destination_bytes).unwrap();
    state.open_document_path(hwnd, destination.clone());
    let before = state.preview.borrow().document_version();
    let mut unknown_version = packet.clone();
    unknown_version[0] = 2;
    SYNTHETIC_EQUATION_TRANSFER.set(Some(unknown_version));
    command(hwnd, MenuCommand::Paste);
    assert!(SYNTHETIC_EQUATION_TRANSFER.take().is_none());
    assert_eq!(state.preview.borrow().document_version(), before);
    assert!(state.preview.borrow().page().unwrap().equations.is_empty());

    SYNTHETIC_EQUATION_TRANSFER.set(Some(packet));
    command(hwnd, MenuCommand::Paste);
    assert!(SYNTHETIC_EQUATION_TRANSFER.take().is_none());
    {
        let preview = state.preview.borrow();
        assert_eq!(preview.document_version().revision, before.revision + 1, "{ext}: {:?}", preview.notice());
        assert!(matches!(preview.page().unwrap().equations.as_slice(), [item] if item.script == primary.script));
    }
    let saved = scratch.path().join(format!("pasted-equation.{ext}"));
    state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
    let reopened = editor.open_file(saved).unwrap();
    let layout = editor.page_layout(reopened, 0..1).unwrap();
    assert!(matches!(layout.pages[0].equations.as_slice(), [item]
        if item.script == primary.script && item.svg_content.is_some()));
    assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }), Ok(""));
    command(hwnd, MenuCommand::Undo);
    assert!(state.preview.borrow().page().unwrap().equations.is_empty());
    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&destination).unwrap(), destination_bytes);
    assert_eq!(std::fs::read(input).unwrap(), source);

    use crate::clipboard::SYNTHETIC_PNG_TRANSFER;
    let sample = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
    let png = editor.page_layout(sample, 0..1).unwrap().pages[0].pictures[0].png.clone();
    let paragraph = Paragraph { section: 0, index: 0 };
    let authored = editor.insert_inline_png(blank, TextPosition { paragraph, byte: 0 },
        PageLength(6000), PageLength(3500), &png).unwrap();
    let picture_source = scratch.path().join(format!("picture-source.{ext}"));
    let picture_bytes = editor.encode_document(authored, format).unwrap();
    std::fs::write(&picture_source, &picture_bytes).unwrap();
    state.open_document_path(hwnd, picture_source.clone());
    window.draw_initial_frame().unwrap();
    let bounds = state.preview.borrow().page().unwrap().pictures[0].bounds;
    click(hwnd, point_for_bounds(&window, bounds).0);
    window.draw_initial_frame().unwrap();
    SYNTHETIC_PNG_TRANSFER.set(Some(Vec::new()));
    shortcut(state, hwnd, VK_C.0, true, false);
    let copied = SYNTHETIC_PNG_TRANSFER.take().unwrap();
    assert_eq!(copied, png);

    state.open_document_path(hwnd, destination.clone());
    let before = state.preview.borrow().document_version();
    SYNTHETIC_PNG_TRANSFER.set(Some(copied));
    command(hwnd, MenuCommand::Paste);
    assert!(SYNTHETIC_PNG_TRANSFER.take().is_none());
    {
        let preview = state.preview.borrow();
        assert_eq!(preview.document_version().revision, before.revision + 1, "{ext}: {:?}", preview.notice());
        assert!(matches!(preview.page().unwrap().pictures.as_slice(), [item] if item.inline && item.png == png));
    }
    let saved = scratch.path().join(format!("pasted-picture.{ext}"));
    state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
    let reopened = editor.open_file(saved).unwrap();
    let layout = editor.page_layout(reopened, 0..1).unwrap();
    assert!(matches!(layout.pages[0].pictures.as_slice(), [item] if item.inline && item.png == png));
    assert_eq!(editor.paragraph(reopened, paragraph), Ok(""));
    command(hwnd, MenuCommand::Undo);
    assert!(state.preview.borrow().page().unwrap().pictures.is_empty());
    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(picture_source).unwrap(), picture_bytes);
    assert_eq!(std::fs::read(destination).unwrap(), destination_bytes);
}

#[test]
fn native_numeric_fraction_ink_matches_in_hwp_and_hwpx_hwnds() {
    on_caption_desktop("native_numeric_fraction_ink_matches_in_hwp_and_hwpx_hwnds", || {
        let hwp = fraction_pixels(DocumentFormat::Hwp, "hwp");
        clear_quit();
        let hwpx = fraction_pixels(DocumentFormat::Hwpx, "hwpx");
        assert_eq!(hwp, hwpx);
        clear_quit();
    });
}

#[test]
fn native_single_digit_radical_ink_matches_in_hwp_and_hwpx_hwnds() {
    on_caption_desktop("native_single_digit_radical_ink_matches_in_hwp_and_hwpx_hwnds", || {
        let hwp = radical_pixels(DocumentFormat::Hwp, "hwp");
        clear_quit();
        let hwpx = radical_pixels(DocumentFormat::Hwpx, "hwpx");
        assert_eq!(hwp, hwpx);
        clear_quit();
    });
}

fn radical_pixels(format: DocumentFormat, ext: &str) -> (jueony_editor_native::PageRect, Vec<bool>) {
    use jueony_editor_native::PageRect;
    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
    let source = editor.encode_document(seed, format).unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(format!("radical.{ext}"));
    std::fs::write(&path, &source).unwrap();
    state.open_document_path(hwnd, path.clone());
    let (version, radical) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        (version, page.equations.iter().find(|equation| equation.script == "sqrt {3}").unwrap().clone())
    };
    // Read the ink at 100%: the fitted zoom of the Hangul-style chrome (under 50% on the test
    // desktop) leaves the 14pt radicand about four pixels wide, too few to tell it from the sign.
    {
        let (width, height) = state.document_viewport(hwnd).unwrap();
        let mut view = state.view.get();
        let percent = jueony_editor_native::view_preferences::ZoomPercent::new(100).unwrap();
        view.set_zoom_percent(percent, width, height, state.preview.borrow().sheet());
        state.view.set(view);
    }
    let bounds = radical.bounds;
    let svg = format!("<equation>{}</equation>", radical.svg_content.as_deref().unwrap());
    let document = roxmltree::Document::parse(&svg).unwrap();
    let path_data = document.descendants().find(|node| node.has_tag_name("path")).unwrap().attribute("d").unwrap();
    let points: Vec<_> = path_data.split_ascii_whitespace().map(|command| {
        let (x, y) = command[1..].split_once(',').unwrap();
        (x.parse::<f64>().unwrap(), y.parse::<f64>().unwrap())
    }).collect();
    let [_, _, bend, top, end] = points.as_slice() else { panic!("expected the engine radical path") };
    let pixel = |x, y| {
        let point = point_for_bounds(&window, PageRect { x, y, width: 0.0, height: 0.0 }).0.0;
        (i32::from(point as u16), i32::from((point >> 16) as u16))
    };
    let (left, top_px) = pixel(bounds.x, bounds.y);
    let (right, bottom) = pixel(bounds.x + bounds.width, bounds.y + bounds.height);
    let sample_points: Vec<_> = (top_px..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).collect();
    state.renderer.borrow_mut().sample_window_pixels(sample_points.clone());
    window.draw_initial_frame().unwrap();
    let clean = state.renderer.borrow().sampled_window_pixels().to_vec();
    let mask: Vec<_> = clean.iter().map(|color| {
        [0, 8, 16].into_iter().all(|shift| ((color >> shift) & 255) < 150)
    }).collect();
    assert_eq!(mask.len(), sample_points.len());
    let diagonal = pixel(bounds.x + (bend.0 + top.0) / 2.0, bounds.y + (bend.1 + top.1) / 2.0);
    let bar = pixel(bounds.x + (top.0 + end.0) / 2.0, bounds.y + top.1);
    let has_ink_near = |(px, py): (i32, i32)| sample_points.iter().zip(&mask).any(|(&(x, y), &ink)| {
        ink && (x - px).abs() <= 2 && (y - py).abs() <= 2
    });
    assert!(has_ink_near(diagonal), "radical diagonal pixels");
    assert!(has_ink_near(bar), "radical overbar pixels");
    let digit_left = pixel(bounds.x + top.0, bounds.y).0;
    assert!(sample_points.iter().zip(&mask).any(|(&(x, y), &ink)| {
        ink && x > digit_left + 2 && y > top_px + 3 && y < bottom - 2
    }), "radicand pixels");

    click(hwnd, point_for_bounds(&window, bounds).0);
    assert_eq!(state.preview.borrow().selected_equation(), Some(&radical));
    window.draw_initial_frame().unwrap();
    assert_ne!(state.renderer.borrow().sampled_window_pixels(), clean);
    assert!(state.preview.borrow().is_current_version(version));
    let copy = scratch.path().join(format!("copy.{ext}"));
    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
    let baseline = editor.open_document(&source).unwrap();
    assert_eq!(std::fs::read(copy).unwrap(), editor.encode_document(baseline, format).unwrap());
    assert_eq!(std::fs::read(path).unwrap(), source);
    println!("{format:?}: radical diagonal, overbar and radicand pixels inside {bounds:?}");
    (bounds, mask)
}

fn fraction_pixels(format: DocumentFormat, ext: &str) -> (jueony_editor_native::PageRect, Vec<bool>) {
    use jueony_editor_native::PageRect;
    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/equation-inspector.hwpx")).unwrap();
    let source = editor.encode_document(seed, format).unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(format!("fraction.{ext}"));
    std::fs::write(&path, &source).unwrap();
    state.open_document_path(hwnd, path.clone());
    let (bounds, fraction_line) = {
        let preview = state.preview.borrow();
        let equation = preview.page().unwrap().equations.iter()
            .find(|equation| equation.script == "1 over 2").unwrap();
        let svg = format!("<equation>{}</equation>", equation.svg_content.as_deref().unwrap());
        let document = roxmltree::Document::parse(&svg).unwrap();
        let line = document.descendants().find(|node| node.has_tag_name("line")).unwrap();
        (equation.bounds, line.attribute("y1").unwrap().parse::<f64>().unwrap())
    };
    let pixel = |x, y| {
        let packed = point_for_bounds(&window, PageRect { x, y, width: 0.0, height: 0.0 }).0.0;
        (i32::from(packed as u16), i32::from((packed >> 16) as u16))
    };
    let (left, top) = pixel(bounds.x, bounds.y);
    let (right, bottom) = pixel(bounds.x + bounds.width, bounds.y + bounds.height);
    let (_, line_y) = pixel(bounds.x, bounds.y + fraction_line);
    let xs = left + 2..right - 1;
    let ys = top + 2..bottom - 1;
    assert!(xs.len() >= 4 && line_y - top >= 4 && bottom - line_y >= 4);
    state.renderer.borrow_mut().sample_window_pixels(ys.clone().flat_map(|y| {
        xs.clone().map(move |x| (x, y))
    }).collect());
    window.draw_initial_frame().unwrap();
    let mask: Vec<_> = state.renderer.borrow().sampled_window_pixels().iter().map(|color| {
        [0, 8, 16].into_iter().all(|shift| ((color >> shift) & 255) < 215)
    }).collect();
    assert_eq!(mask.len(), xs.len() * ys.len());
    let rows: Vec<_> = mask.chunks_exact(xs.len()).map(|row| row.iter().filter(|&&ink| ink).count()).collect();
    let near_line = |y: i32| (y - line_y).abs() <= 1;
    assert!(ys.clone().zip(&rows).any(|(y, &ink)| y < line_y - 1 && ink > 0), "numerator pixels");
    assert!(ys.clone().zip(&rows).any(|(y, &ink)| near_line(y) && ink >= xs.len() / 2), "fraction rule pixels");
    assert!(ys.zip(&rows).any(|(y, &ink)| y > line_y + 1 && ink > 0), "denominator pixels");
    assert_eq!(std::fs::read(path).unwrap(), source);
    println!("{format:?}: numerator, fraction rule and denominator pixels inside {bounds:?}");
    (bounds, mask)
}

#[test]
fn native_selected_png_resize_modal_recovers_both_formats() {
    on_caption_desktop("native_selected_png_resize_modal_recovers_both_formats", || {
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            exercise_png_resize(format, ext);
            println!("{format:?}: PNG selection, caret, cancel, approve, reopen and Undo passed");
            clear_quit();
        }
    });
}

#[test]
fn native_selected_png_placement_modal_recovers_both_formats() {
    on_caption_desktop("native_selected_png_placement_modal_recovers_both_formats", || {
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            exercise_png_placement(format, ext);
            println!("{format:?}: one property command, placement then resize, emoji anchor, PNG and two independent Undo steps passed");
            clear_quit();
        }
    });
}

fn exercise_png_placement(format: DocumentFormat, ext: &str) {
    use super::window_body_font::tests::drive_single_item_popup;
    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/floating-behind-text-png.hwpx")).unwrap();
    let source = editor.encode_document(seed, format).unwrap();
    let baseline = editor.open_document(&source).unwrap();
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("floating.{ext}"));
    std::fs::write(&input, &source).unwrap();
    state.open_document_path(hwnd, input.clone());
    let (version, picture) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        (version, page.pictures[0].clone())
    };
    assert!(!picture.inline);
    let owner = picture.owner.unwrap();
    let address = rhwp_wrap::PictureAddress {
        anchor: rhwp_wrap::BodyParagraph { section: owner.anchor.section, paragraph: owner.anchor.index },
        control: owner.control,
    };
    let source_engine = rhwp_wrap::open_document(&source).unwrap();
    let anchor = source_engine.body_picture_anchor(address).unwrap();
    assert_eq!(anchor.byte, "앞🙂".len());
    let point = point_for_bounds(&window, picture.bounds).0;
    let open_context = || {
        let point = ClientPoint::from_mouse_parameter(point.0);
        let mut screen = POINT { x: point.x, y: point.y };
        assert!(unsafe { ClientToScreen(hwnd, &mut screen) }.as_bool());
        let position = LPARAM(((screen.y as u16 as isize) << 16) | screen.x as u16 as isize);
        unsafe { let _ = SendMessageW(hwnd, WM_CONTEXTMENU, Some(WPARAM(hwnd.0 as usize)), Some(position)); }
    };
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    window.draw_initial_frame().unwrap();
    {
        let preview = state.preview.borrow();
        assert!(preview.has_painted_floating_picture(owner));
        assert!(!preview.has_painted_inline_pictures(&[owner]));
        assert!(preview.picture_placement_for_edit().is_none());
    }
    drive_single_item_popup(hwnd, false, None, open_context);
    assert!(state.preview.borrow().picture_placement_for_edit().is_none());
    window.draw_initial_frame().unwrap();
    drive_object_modal(&window, Action::Cancel, None, || {
        drive_single_item_popup(hwnd, true, None, open_context);
    });
    assert!(state.preview.borrow().picture_placement_for_edit().is_none());
    assert!(state.preview.borrow().is_current_version(version));

    let other_path = scratch.path().join(format!("other-floating.{ext}"));
    std::fs::write(&other_path, &source).unwrap();
    let tab = state.active_document_tab();
    window.draw_initial_frame().unwrap();
    drive_object_modal(&window, Action::SwitchTab(other_path), None, || {
        drive_single_item_popup(hwnd, true, None, open_context);
    });
    assert_ne!(state.active_document_tab(), tab);
    assert!(state.preview.borrow().page().unwrap().pictures.iter().all(|picture| !picture.inline));
    state.close_active_tab(hwnd);
    assert_eq!(state.active_document_tab(), tab);
    assert!(state.preview.borrow().is_current_version(version));
    assert_eq!(state.preview.borrow().page().unwrap().pictures, [picture.clone()]);
    unsafe { let _ = SetFocus(Some(hwnd)); }
    click(hwnd, point);
    assert!(state.preview.borrow().picture_placement_for_edit().is_some());

    modal_input(&window, MenuCommand::ResizePicture, Action::Cancel, None);
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.preview.borrow().has_unsaved_changes());
    assert!(state.preview.borrow().picture_placement_for_edit().is_some());
    window.draw_initial_frame().unwrap();
    drive_object_modal(&window, Action::Apply, None, || {
        drive_single_item_popup(hwnd, true, None, open_context);
    });
    let projected = {
        let preview = state.preview.borrow();
        let (updated, page) = preview.page_with_version().unwrap();
        assert_eq!(updated.revision, version.revision + 1);
        assert_eq!(preview.text_snapshot().unwrap().text, "앞🙂뒤");
        page.pictures[0].clone()
    };
    assert_eq!(projected.owner, Some(owner));
    assert!(projected.inline);
    assert_eq!(projected.png, picture.png);
    assert_eq!((projected.bounds.width, projected.bounds.height), (40.0, 20.0));
    assert_ne!((projected.bounds.x, projected.bounds.y), (picture.bounds.x, picture.bounds.y));
    click(hwnd, point_for_bounds(&window, projected.bounds).0);
    assert_eq!(state.preview.borrow().picture_resize_for_edit().unwrap().size,
        (PageLength(3_000), PageLength(1_500)));

    let output = scratch.path().join(format!("inline.{ext}"));
    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let bytes = std::fs::read(output).unwrap();
    let reopened = editor.open_document(&bytes).unwrap();
    let reopened_engine = rhwp_wrap::open_document(&bytes).unwrap();
    assert_eq!(reopened_engine.body_picture_anchor(address), Ok(anchor));
    assert_eq!(editor.paragraph(reopened, owner.anchor), Ok("앞🙂뒤"));
    assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].pictures, [projected]);

    // The same property command now opens size editing instead of placement confirmation.
    modal_text(&window, MenuCommand::ResizePicture, Action::Cancel, "3750, 2100");
    assert_eq!(state.preview.borrow().picture_resize_for_edit().unwrap().size, (PageLength(3_000), PageLength(1_500)));
    modal_text(&window, MenuCommand::ResizePicture, Action::Apply, "3750, 2100");
    let resized = scratch.path().join(format!("resized-after-inline.{ext}"));
    state.preview.borrow_mut().save_new_file(resized.clone()).unwrap();
    let resized_bytes = std::fs::read(resized).unwrap();
    let resized_engine = rhwp_wrap::open_document(&resized_bytes).unwrap();
    assert_eq!(resized_engine.body_picture_anchor(address), Ok(anchor));
    let original_png = source_engine.body_png_picture(address).unwrap();
    let resized_png = resized_engine.body_png_picture(address).unwrap();
    assert_eq!(resized_png.png, original_png.png);
    assert!(resized_png.inline);
    assert_eq!((resized_png.width.0, resized_png.height.0), (3_750, 2_100));
    let resized_doc = editor.open_document(&resized_bytes).unwrap();
    assert_eq!(editor.paragraph(resized_doc, owner.anchor), Ok("앞🙂뒤"));
    let resized_layout = editor.page_layout(resized_doc, 0..1).unwrap();
    let resized_picture = &resized_layout.pages[0].pictures[0];
    assert_eq!(resized_picture.owner, Some(owner));
    assert_eq!((resized_picture.bounds.width, resized_picture.bounds.height), (50.0, 28.0));

    command(hwnd, MenuCommand::Undo);
    assert!(state.preview.borrow().page().unwrap().pictures[0].inline);
    let undo_resize = scratch.path().join(format!("undo-resize.{ext}"));
    state.preview.borrow_mut().save_new_file(undo_resize.clone()).unwrap();
    assert_eq!(std::fs::read(undo_resize).unwrap(), bytes);
    command(hwnd, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().page().unwrap().pictures, [picture]);
    let undone = scratch.path().join(format!("undone.{ext}"));
    state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
    assert_eq!(std::fs::read(undone).unwrap(), editor.encode_document(baseline, format).unwrap());
    assert_eq!(std::fs::read(input).unwrap(), source);
}

#[test]
fn native_g114_plain_rectangle_cut_checks_publication_and_reopens() {
    use crate::clipboard::{ClipboardCommand, ClipboardError, TextClipboard, SYNTHETIC_RECTANGLE_PASTE, SYNTHETIC_RECTANGLE_WRITE};
    use jueony_editor_native::{DocumentError, PageRect, TextPosition};
    use sha2::{Digest, Sha256};
    use std::{collections::BTreeMap, io::{Cursor, Read}};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_V;

    struct Publication<F>(F);
    impl<F: FnMut()> TextClipboard for Publication<F> {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> { unreachable!() }
        fn write(&mut self, _: &str) -> std::result::Result<(), ClipboardError> { unreachable!() }
        fn write_rectangle_fragment(&mut self, _: &jueony_editor_native::PlainRectangleFragment)
            -> std::result::Result<(), ClipboardError>
        {
            (self.0)();
            Ok(())
        }
    }

    fn raw_parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..zip.len()).map(|index| {
            let mut entry = zip.by_index(index).unwrap();
            let mut contents = Vec::new();
            entry.read_to_end(&mut contents).unwrap();
            (entry.name().to_owned(), contents)
        }).collect()
    }

    on_test_desktop("G114RectangleCut", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let mut editor = jueony_editor_native::open();
        let hwp = include_bytes!("../tests/fixtures/g114-plain-rectangle.hwp").as_slice();
        let hwpx = include_bytes!("../tests/fixtures/g114-plain-rectangle-cut.hwpx").as_slice();
        assert_eq!(format!("{:x}", Sha256::digest(hwpx)), "9a24587c639b33b1c951b5cd41cdfa4de95f2a7fe3c55c7591fb7b4caf29831e");
        let mut hwp_destination = None;
        for (extension, bytes, menu) in [("hwp", hwp, false), ("hwp", hwp, true), ("hwpx", hwpx, false), ("hwpx", hwpx, true)] {
            let scratch = tempfile::tempdir().unwrap();
            let input = scratch.path().join(format!("source.{extension}"));
            let backup = scratch.path().join(format!("original.{extension}"));
            std::fs::write(&input, bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            window.draw_initial_frame().unwrap();
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let before = version();
            let tab = state.active_document_tab().unwrap();
            let rectangle = state.preview.borrow().page().unwrap().basic_rectangle.unwrap();
            let cut = || {
                if menu { command(hwnd, MenuCommand::Cut); }
                else { shortcut(state, hwnd, VK_X.0, true, false); }
            };
            click(hwnd, point_for_bounds(&window, rectangle.bounds).0);
            assert_eq!(state.preview.borrow().selected_rectangle().unwrap().0, rectangle);
            assert!(!state.preview.borrow().has_unsaved_changes(), "{extension}/{menu}: loaded source must be clean");
            let bound = editor.open_file(input.clone()).unwrap();
            let prepared = editor.prepare_plain_rectangle_cut(bound, rectangle.owner)
                .unwrap_or_else(|error| panic!("{extension}/{menu}: direct bound rectangle preparation: {error:?}"));
            if extension == "hwpx" {
                let wrong = BodyObjectAddress { control: rectangle.owner.control + 1, ..rectangle.owner };
                assert!(editor.prepare_plain_rectangle_cut(bound, wrong).is_err());
                assert!(editor.remove_plain_rectangle_for_cut(bound, wrong, &prepared).is_err());
                assert_eq!(editor.undo(bound), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                assert_eq!(editor.page_layout(bound, 0..1).unwrap().pages[0].basic_rectangle, Some(rectangle));
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
            }
            for failure in [ClipboardError::Busy, ClipboardError::TransferFailed] {
                SYNTHETIC_RECTANGLE_WRITE.set(Some(Err(failure)));
                cut();
                assert!(SYNTHETIC_RECTANGLE_WRITE.take().is_none(), "{extension}/{menu}: clipboard not reached, {:?}",
                    state.preview.borrow().notice());
                assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
                assert_eq!(version(), before);
            }
            let mut published = false;
            state.preview.borrow_mut().clipboard_with_tab_guard(
                ClipboardCommand::Cut, &mut Publication(|| published = true), || false,
            );
            assert!(published);
            assert_eq!(version(), before);
            state.preview.borrow_mut().clipboard(
                ClipboardCommand::Cut, &mut Publication(|| {
                    std::fs::rename(&input, &backup).unwrap();
                    std::fs::write(&input, bytes).unwrap();
                }),
            );
            assert!(backup.is_file());
            assert_eq!(version(), before);
            SYNTHETIC_RECTANGLE_WRITE.set(Some(Ok(())));
            cut();
            assert_eq!(SYNTHETIC_RECTANGLE_WRITE.take(), Some(Ok(())));
            assert_eq!(version(), before);
            std::fs::remove_file(&input).unwrap();
            std::fs::rename(&backup, &input).unwrap();
            state.preview.borrow_mut().clear_rectangle_focus();
            SYNTHETIC_RECTANGLE_WRITE.set(Some(Ok(())));
            cut();
            assert_eq!(SYNTHETIC_RECTANGLE_WRITE.take(), Some(Ok(())));
            assert_eq!(version(), before);
            click(hwnd, point_for_bounds(&window, rectangle.bounds).0);
            let fragment = editor.prepare_plain_rectangle_cut(bound, rectangle.owner).unwrap();
            assert_eq!(fragment, prepared);
            editor.bind_workspace_edit_policy(bound, None, input.clone());
            assert_eq!(editor.prepare_plain_rectangle_cut(bound, rectangle.owner), Err(DocumentError::ProtectedDocument));
            assert_eq!(editor.remove_plain_rectangle_for_cut(bound, rectangle.owner, &fragment), Err(DocumentError::ProtectedDocument));
            SYNTHETIC_RECTANGLE_WRITE.set(Some(Ok(())));
            cut();
            assert!(SYNTHETIC_RECTANGLE_WRITE.take().is_none());
            let wire = SYNTHETIC_RECTANGLE_PASTE.take().unwrap();
            assert_eq!(wire, fragment.encode_clipboard().unwrap());
            assert_eq!(version().revision, before.revision + 1);
            assert_eq!(state.active_document_tab(), Some(tab));
            {
                let preview = state.preview.borrow();
                let caret = preview.paragraph_snapshot().unwrap();
                assert_eq!((caret.paragraph, caret.caret), (rectangle.owner.anchor, 0));
            }
            SYNTHETIC_RECTANGLE_WRITE.set(Some(Ok(())));
            cut();
            assert_eq!(SYNTHETIC_RECTANGLE_WRITE.take(), Some(Ok(())));
            assert_eq!(version().revision, before.revision + 1);
            let mut cut_copy = None;
            for (label, visible) in [("cut", false), ("undo", true), ("redo", false)] {
                if label == "undo" { command(hwnd, MenuCommand::Undo); }
                if label == "redo" { command(hwnd, MenuCommand::Redo); }
                let path = scratch.path().join(format!("{label}.{extension}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let opened = editor.open_file(path.clone()).unwrap();
                let page = editor.page_layout(opened, 0..1).unwrap();
                assert_eq!(page.pages[0].basic_rectangle, visible.then_some(rectangle));
                assert_eq!(editor.paragraph(opened, Paragraph { section: 0, index: 2 }), Ok("원본 뒤"));
                if extension == "hwpx" && !visible {
                    let mut before = raw_parts(bytes);
                    let mut after = raw_parts(&std::fs::read(&path).unwrap());
                    const SECTION: &str = "Contents/section0.xml";
                    before.remove(SECTION).unwrap();
                    let actual_section = after.remove(SECTION).unwrap();
                    assert_eq!(after, before, "{label}: non-target ZIP parts changed");
                    assert_eq!(format!("{:x}", Sha256::digest(actual_section)),
                        "bf491b11dc59b0c28b1fb92214e5bc11f5f12dae04a7c16e9e6c723736bad1cb");
                }
                if label == "cut" { cut_copy = Some(path); }
            }
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            if extension == "hwp" {
                hwp_destination = Some(std::fs::read(cut_copy.unwrap()).unwrap());
            }
            let target = scratch.path().join("separate.hwp");
            let transfer = hwp_destination.as_deref().unwrap();
            std::fs::write(&target, transfer).unwrap();
            let opened = editor.open_file(target.clone()).unwrap();
            let at = TextPosition { paragraph: rectangle.owner.anchor, byte: 0 };
            let caret = editor.caret_rect(opened, at).unwrap();
            assert!(state.create_document_tab(hwnd, Some(target.clone())));
            window.draw_initial_frame().unwrap();
            assert_ne!(state.active_document_tab(), Some(tab));
            click(hwnd, point_for_bounds(&window, PageRect { x: caret.x, y: caret.y, width: 1.0, height: caret.height }).0);
            SYNTHETIC_RECTANGLE_PASTE.set(Some(wire));
            shortcut(state, hwnd, VK_V.0, true, false);
            assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
            assert_eq!(state.preview.borrow().page().unwrap().basic_rectangle, Some(rectangle));
            let pasted = scratch.path().join("pasted.hwp");
            state.preview.borrow_mut().save_new_file(pasted.clone()).unwrap();
            let opened = editor.open_file(pasted).unwrap();
            assert_eq!(editor.page_layout(opened, 0..1).unwrap().pages[0].basic_rectangle, Some(rectangle));
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            assert_eq!(std::fs::read(&target).unwrap(), transfer);
        }
    });
}

#[test]
fn native_g114_dirty_hwpx_rectangle_cut_preserves_resize_history() {
    use crate::clipboard::{SYNTHETIC_RECTANGLE_PASTE, SYNTHETIC_RECTANGLE_WRITE};
    use jueony_editor_native::RectangleAxis;

    on_test_desktop("G114DirtyHwpxRectangle", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("source.hwpx");
        let bytes = include_bytes!("../tests/fixtures/g114-plain-rectangle-cut.hwpx");
        std::fs::write(&source, bytes).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        state.open_document_path(hwnd, source.clone());
        window.draw_initial_frame().unwrap();
        let rectangle = || state.preview.borrow().page().unwrap().basic_rectangle.unwrap();
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let original = rectangle();
        let initial = version();
        click(hwnd, point_for_bounds(&window, original.bounds).0);
        {
            let mut preview = state.preview.borrow_mut();
            let target = preview.rectangle_selection(original).unwrap();
            assert!(preview.resize_rectangle_axis(target, RectangleAxis::Width, PageLength(10_000)).unwrap());
        }
        window.draw_initial_frame().unwrap();
        let resized = rectangle();
        let dirty_version = version();
        assert_ne!(resized.bounds, original.bounds);
        assert_ne!(dirty_version, initial);
        assert!(state.preview.borrow().has_unsaved_changes());
        click(hwnd, point_for_bounds(&window, resized.bounds).0);
        assert_eq!(state.preview.borrow().selected_rectangle().unwrap().0, resized);

        for menu in [false, true] {
            SYNTHETIC_RECTANGLE_WRITE.set(Some(Ok(())));
            if menu { command(hwnd, MenuCommand::Cut); }
            else { shortcut(state, hwnd, VK_X.0, true, false); }
            assert_eq!(SYNTHETIC_RECTANGLE_WRITE.take(), Some(Ok(())), "dirty HWPX reached clipboard publication");
            assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
            assert_eq!(version(), dirty_version);
            assert_eq!(rectangle(), resized);
            assert!(state.preview.borrow().has_unsaved_changes());
        }
        command(hwnd, MenuCommand::Undo);
        assert_eq!(rectangle(), original);
        command(hwnd, MenuCommand::Redo);
        assert_eq!(rectangle(), resized);

        let copy = scratch.path().join("resized.hwpx");
        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
        let mut editor = jueony_editor_native::open();
        let opened = editor.open_file(copy).unwrap();
        assert_eq!(editor.page_layout(opened, 0..1).unwrap().pages[0].basic_rectangle, Some(resized));
        assert_eq!(editor.paragraph(opened, Paragraph { section: 0, index: 2 }), Ok("원본 뒤"));
        assert_eq!(std::fs::read(source).unwrap(), bytes.as_slice());
    });
}

#[test]
fn native_g114_plain_rectangle_copies_and_pastes_only_into_hwp() {
    use crate::clipboard::{ClipboardError, SYNTHETIC_RECTANGLE_PASTE, SYNTHETIC_RECTANGLE_WRITE};
    use jueony_editor_native::{DocumentError, PageRect, RectangleAxis, ReplaceText, TextPosition, TextRange};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_C, VK_V};

    on_test_desktop("G114RectangleClipboard", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let mut editor = jueony_editor_native::open();
        let hwp = DocumentFormat::Hwp;
        let source_bytes = include_bytes!("../tests/fixtures/g114-plain-rectangle.hwp");
        let source = scratch.path().join("source.hwp");
        std::fs::write(&source, source_bytes).unwrap();
        state.open_document_path(hwnd, source.clone());
        window.draw_initial_frame().unwrap();
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let initial = version();
        let shape = state.preview.borrow().page().unwrap().basic_rectangle.unwrap();
        click(hwnd, point_for_bounds(&window, shape.bounds).0);
        assert_eq!(state.preview.borrow().selected_rectangle().unwrap().0, shape);
        let source_document = editor.open_file(source.clone()).unwrap();
        let fragment = editor.extract_plain_rectangle_fragment(source_document, shape.owner).unwrap();
        let wire = fragment.encode_clipboard().unwrap();

        let unavailable = Err(ClipboardError::TransferFailed);
        SYNTHETIC_RECTANGLE_WRITE.set(Some(unavailable));
        shortcut(state, hwnd, VK_C.0, true, false);
        assert!(SYNTHETIC_RECTANGLE_WRITE.take().is_none());
        assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
        for menu in [false, true] {
            SYNTHETIC_RECTANGLE_WRITE.set(Some(Ok(())));
            if menu { command(hwnd, MenuCommand::Copy); }
            else { shortcut(state, hwnd, VK_C.0, true, false); }
            assert!(SYNTHETIC_RECTANGLE_WRITE.take().is_none());
            assert_eq!(SYNTHETIC_RECTANGLE_PASTE.take(), Some(wire.clone()));
            assert_eq!(version(), initial);
        }
        let backup = scratch.path().join("source-original.hwp");
        std::fs::rename(&source, &backup).unwrap();
        std::fs::write(&source, source_bytes).unwrap();
        SYNTHETIC_RECTANGLE_WRITE.set(Some(unavailable));
        command(hwnd, MenuCommand::Copy);
        assert_eq!(SYNTHETIC_RECTANGLE_WRITE.take(), Some(unavailable));
        assert_eq!(version(), initial);
        std::fs::remove_file(&source).unwrap();
        std::fs::rename(&backup, &source).unwrap();

        let draft = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let draft = editor.replace_text(ReplaceText {
            version: draft, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "대상 앞",
        }).unwrap();
        let host = editor.split_paragraph(draft, TextPosition { paragraph: first, byte: "대상 앞".len() }).unwrap();
        let tail = editor.split_paragraph(host.version, host.caret).unwrap();
        let draft = editor.replace_text(ReplaceText {
            version: tail.version, range: TextRange { paragraph: tail.caret.paragraph, bytes: 0..0 }, replacement: "대상 뒤",
        }).unwrap();
        for (menu, format, extension) in [(false, hwp, "hwp"), (true, hwp, "hwp"), (true, DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(draft, format).unwrap();
            let target = scratch.path().join(format!("target-{menu}.{extension}"));
            std::fs::write(&target, &bytes).unwrap();
            let saved_target = editor.open_file(target.clone()).unwrap();
            let caret = editor.caret_rect(saved_target, host.caret).unwrap();
            editor.bind_workspace_edit_policy(saved_target, None, target.clone());
            assert_eq!(editor.insert_plain_rectangle_fragment(saved_target, host.caret, &fragment), Err(DocumentError::ProtectedDocument));
            state.open_document_path(hwnd, target.clone());
            window.draw_initial_frame().unwrap();
            let paste = || {
                if menu { command(hwnd, MenuCommand::Paste); }
                else { shortcut(state, hwnd, VK_V.0, true, false); }
            };
            let before = version();
            SYNTHETIC_RECTANGLE_PASTE.set(Some(wire.clone()));
            paste();
            assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
            assert_eq!(version(), before);
            click(hwnd, point_for_bounds(&window, PageRect { x: caret.x, y: caret.y, width: 1.0, height: caret.height }).0);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), (before, host.caret));
            let mut tampered = wire.clone();
            tampered.push(b' ');
            for invalid in [tampered, vec![b' '; jueony_editor_native::PlainRectangleFragment::MAX_WIRE_BYTES + 1]] {
                SYNTHETIC_RECTANGLE_PASTE.set(Some(invalid));
                paste();
                assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
                assert_eq!(version(), before);
            }
            SYNTHETIC_RECTANGLE_PASTE.set(Some(wire.clone()));
            paste();
            assert!(SYNTHETIC_RECTANGLE_PASTE.take().is_none());
            if format != hwp {
                assert_eq!(version(), before);
                continue;
            }
            assert_eq!(version().revision, before.revision + 1);
            for (name, visible) in [("paste", true), ("undo", false), ("redo", true)] {
                if name == "undo" { command(hwnd, MenuCommand::Undo); }
                if name == "redo" { command(hwnd, MenuCommand::Redo); }
                let path = scratch.path().join(format!("{name}-{menu}.hwp"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let saved = editor.open_file(path).unwrap();
                let document = rhwp_wrap::open_document(&editor.encode_document(saved, hwp).unwrap()).unwrap();
                let objects = document.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: host.caret.paragraph.index }).unwrap();
                assert_eq!(objects.len(), usize::from(visible));
                assert_eq!(editor.paragraph(saved, tail.caret.paragraph), Ok("대상 뒤"));
            }
            let actual = state.preview.borrow().page().unwrap().basic_rectangle.unwrap();
            assert_eq!(actual.bounds, shape.bounds);
            click(hwnd, point_for_bounds(&window, actual.bounds).0);
            let mut preview = state.preview.borrow_mut();
            let selection = preview.rectangle_selection(actual).unwrap();
            assert!(preview.resize_rectangle_axis(selection, RectangleAxis::Width, PageLength(10_000)).unwrap());
            let path = scratch.path().join(format!("resized-{menu}.hwp"));
            preview.save_new_file(path.clone()).unwrap();
            let resized = editor.open_file(path).unwrap();
            let document = rhwp_wrap::open_document(&editor.encode_document(resized, hwp).unwrap()).unwrap();
            assert_eq!(document.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: host.caret.paragraph.index }).unwrap()[0].width, rhwp_wrap::PageLength(10_000));
            assert_eq!(std::fs::read(&target).unwrap(), bytes);
        }
        assert_eq!(std::fs::read(&source).unwrap(), source_bytes);
    });
}

#[test]
fn native_g114_pure_rectangle_cut_preserves_the_object_and_history() {
    use crate::clipboard::{ClipboardError, SYNTHETIC_PNG_WRITE, SYNTHETIC_RECTANGLE_WRITE, SYNTHETIC_TEXT_CUT};

    on_test_desktop("G114RectangleCutBoundary", |_| {
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle.hwpx")).unwrap();
        let fixtures = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")]
            .map(|(format, extension)| (format, extension, editor.encode_document(seed, format).unwrap()));
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }

        for (format, extension, bytes) in fixtures {
            let input = scratch.path().join(format!("source.{extension}"));
            std::fs::write(&input, &bytes).unwrap();
            let baseline = editor.open_document(&bytes).unwrap();
            let canonical = editor.encode_document(baseline, format).unwrap();
            state.open_document_path(hwnd, input.clone());
            window.draw_initial_frame().unwrap();
            let (version, rectangle) = {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                (version, page.basic_rectangle.unwrap())
            };
            click(hwnd, point_for_bounds(&window, rectangle.bounds).0);
            assert_eq!(state.preview.borrow().selected_rectangle().map(|(shape, _)| shape), Some(rectangle));

            // A format fallback is detected without opening the system clipboard.
            for publication in [Ok(()), Err(ClipboardError::TransferFailed)] {
                SYNTHETIC_PNG_WRITE.set(Some(publication));
                SYNTHETIC_RECTANGLE_WRITE.set(Some(publication));
                SYNTHETIC_TEXT_CUT.set(Some(publication));
                shortcut(state, hwnd, VK_X.0, true, false);
                assert_eq!(SYNTHETIC_PNG_WRITE.take(), Some(publication));
                assert_eq!(SYNTHETIC_RECTANGLE_WRITE.take(), Some(publication));
                assert_eq!(SYNTHETIC_TEXT_CUT.take(), Some(publication));
                let preview = state.preview.borrow();
                assert!(preview.is_current_version(version));
                assert_eq!(preview.selected_rectangle().map(|(shape, _)| shape), Some(rectangle));
                assert_eq!(preview.page().unwrap().basic_rectangle, Some(rectangle));
                assert_eq!(preview.notice(), Some("현재 선택은 이 클립보드 명령을 지원하지 않습니다."));
            }
            command(hwnd, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(version));
            command(hwnd, MenuCommand::Redo);
            assert!(state.preview.borrow().is_current_version(version));

            let output = scratch.path().join(format!("preserved.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            assert_eq!(std::fs::read(&output).unwrap(), canonical);
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].basic_rectangle, Some(rectangle));
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            println!("{extension}: pure rectangle selected, no publication or edit, history empty and same-format rectangle preserved");
        }
    });
}
#[test]
fn native_inline_png_cut_requires_confirmed_publication_in_both_formats() {
    use crate::clipboard::{ClipboardCommand, ClipboardError, SYNTHETIC_PNG_WRITE, TextClipboard};
    use crate::profile_directory::{ProfileArea, ProfileDirectory, MACRO_TEST_PROFILE};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
    use jueony_editor_native::{ReplaceText, TextRange};

    struct Publication<F>(F);
    impl<F: FnMut(&[u8])> TextClipboard for Publication<F> {
        fn read(&mut self) -> std::result::Result<Option<String>, ClipboardError> { unreachable!() }
        fn write(&mut self, _: &str) -> std::result::Result<(), ClipboardError> { unreachable!() }
        fn write_png(&mut self, png: &[u8]) -> std::result::Result<(), ClipboardError> {
            (self.0)(png);
            Ok(())
        }
    }

    on_test_desktop("InlinePngCut", |_| {
        let mut editor = jueony_editor_native::open();
        let sample = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
        let png = editor.page_layout(sample, 0..1).unwrap().pages[0].pictures[0].png.clone();
        let anchor = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: "앞🙂",
        }).unwrap();
        let end = TextPosition { paragraph: anchor, byte: "앞🙂".len() };
        let split = editor.split_paragraph(text, end).unwrap();
        let neighbor = editor.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: split.caret.paragraph, bytes: 0..0 },
            replacement: "이웃",
        }).unwrap();
        let neighbor = editor.insert_inline_png(neighbor, split.caret, PageLength(2500), PageLength(1600), &png).unwrap();
        let authored = editor.insert_inline_png(neighbor, end, PageLength(6000), PageLength(3500), &png).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "G114 합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        let work_root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(work_root, &directory, workspace).unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let cut = || shortcut(state, hwnd, VK_X.0, true, false);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let name = format!("input.{ext}");
            let input = root.join(&name);
            let bytes = editor.encode_document(authored, format).unwrap();
            let baseline = editor.open_document(&bytes).unwrap();
            let canonical = editor.encode_document(baseline, format).unwrap();
            let hash = |bytes: &[u8]| {
                use sha2::{Digest, Sha256};
                Sha256::digest(bytes)
            };
            let source_hash = hash(&bytes);
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            window.draw_initial_frame().unwrap();
            let (version, pictures) = {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                (version, page.pictures.clone())
            };
            assert_eq!(pictures.len(), 2);
            let picture = pictures.iter().find(|item| item.owner.unwrap().anchor == anchor).unwrap();
            let other = pictures.iter().find(|item| item.owner.unwrap().anchor != anchor).unwrap();
            let select = |picture: &jueony_editor_native::PagePicture| click(hwnd, point_for_bounds(&window, picture.bounds).0);
            select(picture);
            let before = state.preview.borrow().picture_selection_bounds();
            assert_eq!(before, Some(picture.bounds));
            window.draw_initial_frame().unwrap();
            let copied = std::cell::Cell::new(false);
            state.preview.borrow_mut().clipboard(ClipboardCommand::Copy, &mut Publication(|wire: &[u8]| {
                assert_eq!(wire, png.as_slice());
                copied.set(true);
            }));
            assert!(copied.get(), "{ext}: selected PNG was not copied");
            for menu in [false, true] {
                SYNTHETIC_PNG_WRITE.set(Some(Ok(())));
                if menu { command(hwnd, MenuCommand::Copy); } else { shortcut(state, hwnd, VK_C.0, true, false); }
                assert!(SYNTHETIC_PNG_WRITE.take().is_none(), "{ext}: copy did not publish");
                assert!(state.preview.borrow().is_current_version(version));
                assert_eq!(state.preview.borrow().picture_selection_bounds(), before);
            }
            for error in [ClipboardError::Busy, ClipboardError::TransferFailed] {
                SYNTHETIC_PNG_WRITE.set(Some(Err(error)));
                cut();
                assert!(SYNTHETIC_PNG_WRITE.take().is_none());
                let preview = state.preview.borrow();
                assert!(preview.is_current_version(version));
                assert_eq!(preview.page().unwrap().pictures, pictures);
                assert_eq!(preview.picture_selection_bounds(), before);
                assert_eq!(hash(&std::fs::read(&input).unwrap()), source_hash);
            }
            let assert_preserved = || {
                command(hwnd, MenuCommand::Undo);
                let preview = state.preview.borrow();
                assert!(preview.is_current_version(version), "{ext}");
                assert_eq!(preview.page().unwrap().pictures, pictures, "{ext}");
                assert_eq!(preview.picture_selection_bounds(), before, "{ext}");
                assert_eq!(hash(&std::fs::read(&input).unwrap()), source_hash, "{ext}");
            };
            assert_preserved();

            let relative = FolderRelativePath::parse(std::path::Path::new(&name)).unwrap();
            policy.protect_file(&relative, true).unwrap();
            for menu in [false, true] {
                SYNTHETIC_PNG_WRITE.set(Some(Ok(())));
                if menu { command(hwnd, MenuCommand::Cut); } else { cut(); }
                assert_eq!(SYNTHETIC_PNG_WRITE.take(), Some(Ok(())),
                    "{ext}: a protected PNG was published (menu={menu})");
            }
            policy.protect_file(&relative, false).unwrap();
            assert_preserved();

            let published = std::cell::Cell::new(false);
            state.preview.borrow_mut().clipboard_with_tab_guard(
                ClipboardCommand::Cut,
                &mut Publication(|wire: &[u8]| {
                    assert_eq!(wire, png.as_slice());
                    published.set(true);
                }),
                || !published.get(),
            );
            assert!(published.get());
            assert_preserved();

            let backup = scratch.path().join(format!("original.{ext}"));
            state.preview.borrow_mut().clipboard(
                ClipboardCommand::Cut,
                &mut Publication(|wire: &[u8]| {
                    assert_eq!(wire, png.as_slice());
                    std::fs::rename(&input, &backup).unwrap();
                    std::fs::write(&input, &bytes).unwrap();
                }),
            );
            assert!(backup.is_file());
            assert_preserved();
            std::fs::remove_file(&input).unwrap();
            std::fs::rename(&backup, &input).unwrap();

            select(other);
            assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(other.bounds));
            SYNTHETIC_PNG_WRITE.set(Some(Ok(())));
            cut();
            assert_eq!(SYNTHETIC_PNG_WRITE.take(), Some(Ok(())), "unsupported picture must not publish");
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(other.bounds));

            select(picture);
            SYNTHETIC_PNG_WRITE.set(Some(Ok(())));
            cut();
            assert!(SYNTHETIC_PNG_WRITE.take().is_none());
            let edited = {
                let preview = state.preview.borrow();
                let (edited, page) = preview.page_with_version().unwrap();
                assert_eq!(edited.revision, version.revision + 1, "{ext}: {:?}", preview.notice());
                assert_eq!(page.pictures.len(), 1);
                assert_eq!(page.pictures[0].owner, other.owner);
                assert_eq!(preview.picture_selection_bounds(), None);
                assert_eq!(preview.paragraph_snapshot().unwrap().caret, end.byte);
                edited
            };
            SYNTHETIC_PNG_WRITE.set(Some(Ok(())));
            cut();
            assert_eq!(SYNTHETIC_PNG_WRITE.take(), Some(Ok(())));
            assert!(state.preview.borrow().is_current_version(edited));
            let result = scratch.path().join(format!("cut.{ext}"));
            state.preview.borrow_mut().save_new_file(result.clone()).unwrap();
            let reopened = editor.open_document(&std::fs::read(result).unwrap()).unwrap();
            assert_eq!(editor.paragraph(reopened, anchor), Ok("앞🙂"));
            assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].pictures[0].png, png);
            command(hwnd, MenuCommand::Undo);
            let restored = scratch.path().join(format!("undo.{ext}"));
            state.preview.borrow_mut().save_new_file(restored.clone()).unwrap();
            assert_eq!(std::fs::read(restored).unwrap(), canonical);
            command(hwnd, MenuCommand::Redo);
            assert_eq!(state.preview.borrow().page().unwrap().pictures.len(), 1);
            assert_eq!(hash(&std::fs::read(input).unwrap()), source_hash);
        }
        MACRO_TEST_PROFILE.set(None);
    });
}

#[test]
fn native_inline_png_cut_in_untitled_document_has_one_undo() {
    use crate::clipboard::SYNTHETIC_PNG_WRITE;

    on_test_desktop("UntitledInlinePngCut", |_| {
        let mut editor = jueony_editor_native::open();
        let sample = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
        let png = editor.page_layout(sample, 0..1).unwrap().pages[0].pictures[0].png.clone();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        {
            let mut preview = state.preview.borrow_mut();
            assert!(preview.file_path().is_none());
            let (version, at) = preview.body_insertion().unwrap();
            preview.insert_picture(version, at, (PageLength(6000), PageLength(3500)), &png).unwrap();
        }
        window.draw_initial_frame().unwrap();
        let (before, picture) = {
            let preview = state.preview.borrow();
            let (version, page) = preview.page_with_version().unwrap();
            assert_eq!(page.pictures.len(), 1);
            (version, page.pictures[0].clone())
        };
        click(hwnd, point_for_bounds(&window, picture.bounds).0);
        assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(picture.bounds));

        SYNTHETIC_PNG_WRITE.set(Some(Ok(())));
        command(hwnd, MenuCommand::Cut);
        assert!(SYNTHETIC_PNG_WRITE.take().is_none());
        {
            let preview = state.preview.borrow();
            let (after, page) = preview.page_with_version().unwrap();
            assert_eq!(after.revision, before.revision + 1, "{:?}", preview.notice());
            assert!(page.pictures.is_empty());
            assert!(preview.file_path().is_none());
        }
        command(hwnd, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().page().unwrap().pictures.as_slice(), &[picture]);
        command(hwnd, MenuCommand::Redo);
        assert!(state.preview.borrow().page().unwrap().pictures.is_empty());
    });
}

fn exercise_png_resize(format: DocumentFormat, ext: &str) {
    use super::window_body_font::tests::{choose_popup_command, drive_single_item_popup};
    use jueony_editor_native::{DocumentSourceLocation, ReplaceText, TextRange};

    fn clear_picture_selection(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().clear_pointer_object_focus();
    }

    let mut editor = jueony_editor_native::open();
    let sample = editor.open_document(include_bytes!("../tests/fixtures/picture-caption.hwpx")).unwrap();
    let png = editor.page_layout(sample, 0..1).unwrap().pages[0].pictures[0].png.clone();
    let anchor = Paragraph { section: 0, index: 0 };
    let blank = editor.create_document().unwrap();
    let text = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: "앞🙂뒤",
    }).unwrap();
    let initial = (PageLength(6_000), PageLength(3_500));
    let split = editor.split_paragraph(text, TextPosition { paragraph: anchor, byte: "앞🙂뒤".len() }).unwrap();
    let neighbor = editor.insert_inline_png(split.version, split.caret, PageLength(1500), PageLength(900), &png).unwrap();
    let authored = editor.insert_inline_png(neighbor, TextPosition { paragraph: anchor, byte: "앞🙂".len() },
        initial.0, initial.1, &png).unwrap();
    let source = editor.encode_document(authored, format).unwrap();
    let baseline = editor.open_document(&source).unwrap();

    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("png.{ext}"));
    std::fs::write(&input, &source).unwrap();
    state.open_document_path(hwnd, input.clone());
    let (owner, bounds, version) = {
        let preview = state.preview.borrow();
        let (version, page) = preview.page_with_version().unwrap();
        let picture = page.pictures.iter().find(|item| item.owner.is_some_and(|owner| owner.anchor == anchor)).unwrap();
        (picture.owner.unwrap(), picture.bounds, version)
    };
    let check_caret = || {
        let preview = state.preview.borrow();
        let caret = preview.text_snapshot().unwrap();
        assert_eq!((caret.paragraph, caret.caret, caret.anchor, caret.text),
            (DocumentSourceLocation::Body(anchor), 0, None, "앞🙂뒤"));
    };
    let size = || state.preview.borrow().picture_resize_for_edit().unwrap().size;
    let old_point = point_for_bounds(&window, bounds).0;
    let show_size_context = || {
        let point = ClientPoint::from_mouse_parameter(old_point.0);
        let mut screen = POINT { x: point.x, y: point.y };
        assert!(unsafe { ClientToScreen(hwnd, &mut screen) }.as_bool());
        let position = LPARAM(((screen.y as u16 as isize) << 16) | screen.x as u16 as isize);
        unsafe { SendMessageW(hwnd, WM_CONTEXTMENU, Some(WPARAM(hwnd.0 as usize)), Some(position)) };
    };
    let show_keyboard_context = || {
        unsafe { SendMessageW(hwnd, WM_CONTEXTMENU, Some(WPARAM(hwnd.0 as usize)), Some(LPARAM(-1))) };
    };
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    assert!(!state.picture_context_menu(hwnd, WPARAM(hwnd.0 as usize), LPARAM(-1)));
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    click(hwnd, old_point);
    check_caret();
    assert_eq!(size(), initial);
    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
    assert!(service.start().unwrap());
    assert!(state.tsf_is_composing());
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    service.end().unwrap();
    assert!(state.drain_tsf(hwnd, false));
    assert!(state.preview.borrow().is_current_version(version));
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | (1 << 29))));
    assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1 | PREVIOUS_KEY_STATE)));
    drive_object_modal(&window, Action::Cancel, Some("4500, 2250"), || {
        assert!(!state.route_tsf_key(&properties_key(hwnd, 1)));
        assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    });
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(size(), initial);
    assert!(state.preview.borrow().is_current_version(version));
    let other = {
        let preview = state.preview.borrow();
        let picture = preview.page().unwrap().pictures.iter().find(|picture| picture.owner != Some(owner)).unwrap();
        (picture.owner.unwrap(), picture.bounds)
    };
    click(hwnd, point_for_bounds(&window, other.1).0);
    drive_object_modal(&window, Action::PictureSize { initial: "1500, 900", switch_to: None }, None, || {
        assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    });
    assert!(state.preview.borrow().is_current_version(version));
    let other_bounds = state.preview.borrow().picture_selection_bounds().unwrap();
    window.draw_initial_frame().unwrap();
    assert!(!state.picture_context_menu(hwnd, WPARAM(0), LPARAM(-1)));
    drive_single_item_popup(hwnd, false, None, show_keyboard_context);
    assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(other_bounds));
    drive_object_modal(&window, Action::InspectEditableText { initial: "1500, 900" }, None, || {
        choose_popup_command(hwnd, MenuCommand::ResizePicture, None, show_keyboard_context);
    });
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(other_bounds));
    assert!(state.preview.borrow().is_current_version(version));
    window.draw_initial_frame().unwrap();
    choose_popup_command(hwnd, MenuCommand::ResizePicture, Some(clear_picture_selection), show_keyboard_context);
    assert_eq!(state.preview.borrow().notice(), Some("메뉴를 연 뒤 그림이나 문서 위치가 바뀌었습니다."));
    assert!(state.preview.borrow().picture_selection_bounds().is_none());
    click(hwnd, point_for_bounds(&window, other.1).0);
    window.draw_initial_frame().unwrap();
    drive_single_item_popup(hwnd, false, None, show_size_context);
    assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(other_bounds));
    window.draw_initial_frame().unwrap();
    drive_object_modal(&window, Action::InspectEditableText { initial: "6000, 3500" }, None, || {
        choose_popup_command(hwnd, MenuCommand::ResizePicture, None, show_size_context);
    });
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(state.preview.borrow().picture_selection_bounds(), Some(other_bounds));
    assert_eq!(size(), (PageLength(1500), PageLength(900)));
    assert!(state.preview.borrow().is_current_version(version));
    click(hwnd, old_point);
    window.draw_initial_frame().unwrap();
    drive_object_modal(&window, Action::PictureSize {
        initial: "6000, 3500", switch_to: Some((other.0, other.1.x + 1.0, other.1.y + 1.0)),
    }, Some("4500, 2250"), || {
        choose_popup_command(hwnd, MenuCommand::ResizePicture, None, show_size_context);
    });
    assert!(state.preview.borrow().is_current_version(version));
    assert_eq!(size(), (PageLength(1500), PageLength(900)));
    click(hwnd, old_point);
    assert_eq!(size(), initial);
    modal_text(&window, MenuCommand::ResizePicture, Action::Apply, "0, 2250");
    assert!(state.preview.borrow().is_current_version(version));
    window.draw_initial_frame().unwrap();
    drive_object_modal(&window, Action::Apply, Some("4500, 2250"), || {
        choose_popup_command(hwnd, MenuCommand::ResizePicture, None, show_keyboard_context);
    });
    let expected = (PageLength(4_500), PageLength(2_250));
    assert_eq!(size(), expected);
    check_caret();
    let new_bounds = {
        let preview = state.preview.borrow();
        let (updated, page) = preview.page_with_version().unwrap();
        assert_eq!(updated.revision, version.revision + 1);
        let picture = page.pictures.iter().find(|item| item.owner == Some(owner)).unwrap();
        assert_eq!(picture.owner, Some(owner));
        assert_eq!((picture.bounds.width, picture.bounds.height), (60.0, 30.0));
        assert_eq!(picture.png, png);
        picture.bounds
    };
    // The old right edge is no longer selectable as a picture after shrinking.
    let edge = jueony_editor_native::PageRect {
        x: new_bounds.x + new_bounds.width + 2.0, y: new_bounds.y, width: 1.0, height: 1.0,
    };
    click(hwnd, point_for_bounds(&window, edge).0);
    assert!(state.preview.borrow().picture_resize_for_edit().is_err());
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    click(hwnd, point_for_bounds(&window, new_bounds).0);
    assert_eq!(size(), expected);
    check_caret();

    let output = scratch.path().join(format!("resized.{ext}"));
    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
    assert_eq!(editor.inline_png_size(reopened, owner), Ok(expected));
    assert_eq!(editor.paragraph(reopened, anchor), Ok("앞🙂뒤"));
    let layout = editor.page_layout(reopened, 0..1).unwrap();
    let edited = layout.pages[0].pictures.iter().find(|item| item.owner == Some(owner)).unwrap();
    assert_eq!(edited.png, png);
    assert_eq!(edited.bounds, new_bounds);
    let other = layout.pages[0].pictures.iter().find(|item| item.owner != Some(owner)).unwrap();
    assert_eq!(editor.inline_png_size(reopened, other.owner.unwrap()), Ok((PageLength(1500), PageLength(900))));

    command(hwnd, MenuCommand::Undo);
    click(hwnd, old_point);
    assert_eq!(size(), initial);
    let undone = scratch.path().join(format!("undone.{ext}"));
    state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
    assert_eq!(std::fs::read(undone).unwrap(), editor.encode_document(baseline, format).unwrap());
    assert_eq!(std::fs::read(input).unwrap(), source);
}

pub(in crate::window) fn on_current_worker_desktop(exercise: fn()) {
    run_caption_desktop(None, exercise, false);
}

pub(in crate::window) fn on_caption_desktop(test: &'static str, exercise: fn()) {
    run_caption_desktop(Some(test), exercise, false);
}

pub(in crate::window) fn on_ignored_caption_desktop(test: &'static str, exercise: fn()) {
    run_caption_desktop(Some(test), exercise, true);
}

// A current-test request must match the full libtest thread name in the inventory.
// An explicit probe may also be addressed by its unique leaf.
fn desktop_test_name(binary: &std::path::Path, probe: Option<&str>) -> String {
    let thread = std::thread::current();
    let requested = probe.or_else(|| thread.name()).expect("current desktop test needs a named libtest thread");
    let matches = |name: &str| name == requested
        || (probe.is_some() && name.rsplit("::").next() == Some(requested));
    if let Some(name) = thread.name().filter(|name| probe.is_some() && matches(name)) {
        return name.to_owned();
    }

    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let output = std::process::Command::new(binary).arg("--list").output().unwrap();
        assert!(output.status.success(), "listing desktop tests: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().lines()
            .filter_map(|line| line.strip_suffix(": test").map(str::to_owned)).collect()
    });
    let mut candidates = names.iter().filter(|name| matches(name));
    let name = candidates.next().unwrap_or_else(|| panic!("unknown desktop test {requested}"));
    assert!(candidates.next().is_none(), "ambiguous desktop test {requested}; pass its full name");
    name.to_owned()
}

fn run_caption_desktop(test: Option<&'static str>, exercise: fn(), ignored: bool) {
    if std::env::var_os(DESKTOP_TEST_CHILD).is_none() {
        let binary = std::env::current_exe().unwrap();
        let name = desktop_test_name(&binary, test);
        let mut child = std::process::Command::new(binary);
        child.args(["--exact", &name, "--test-threads=1", "--nocapture"]).env(DESKTOP_TEST_CHILD, "1");
        if ignored {
            let output = child.arg("--ignored").output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let mut lines = stdout.lines().filter(|line| !line.trim().is_empty());
            let label = format!("test {name} ...");
            let passed = lines.next() == Some("running 1 test")
                && lines.next().is_some_and(|line| line.starts_with(&label))
                && lines.next_back().is_some_and(|line| {
                    line.starts_with("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; ")
                });
            assert!(output.status.success() && passed, "{stdout}\n{stderr}");
            print!("{stdout}");
            eprint!("{stderr}");
        } else {
            let status = child.arg("--include-ignored").status().unwrap();
            assert!(status.success(), "isolated caption test process: {status}");
        }
        return;
    }
    let _window_class = TEST_WINDOWS.lock().unwrap_or_else(|error| error.into_inner());
    configure_dpi().unwrap();
    std::thread::spawn(move || {
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(
            name: PCWSTR, device: PCWSTR, mode: *const c_void, flags: u32,
            access: u32, attributes: *const c_void,
        ) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> windows::core::BOOL);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        let previous = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        assert!(!previous.is_invalid());
        let name: Vec<_> = format!("Jueony-TableCaption-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null()) };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        let result = std::panic::catch_unwind(|| {
            assert!(unsafe { SetThreadDesktop(desktop) }.as_bool(), "{}", Error::from_thread());
            crate::file_dialog::modal_test::take_hook_failure();
            exercise();
            super::fail_on_modal_hook_failure();
        });
        let detached = unsafe { SetThreadDesktop(previous) }.ok();
        let closed = unsafe { CloseDesktop(desktop) }.ok();
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        detached.expect("restore original test thread desktop");
        if let Err(error) = closed {
            // Win32 may retain the desktop in an auxiliary thread through process exit.
            // The dedicated child contains the handle lifetime in that case.
            assert_eq!(error.code(), windows::Win32::Foundation::ERROR_BUSY.to_hresult());
            println!("isolated desktop handle retained until the dedicated child exits");
        }
    }).join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

fn exercise_picture(format: DocumentFormat, ext: &str, source: &[u8]) {
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("picture.{ext}"));
    std::fs::write(&input, source).unwrap();
    state.open_document_path(hwnd, input.clone());

    let (owner, bounds, png) = {
        let preview = state.preview.borrow();
        let [picture] = preview.page().unwrap().pictures.as_slice() else { panic!("one visible PNG") };
        (picture.owner.unwrap(), picture.bounds, picture.png.clone())
    };
    let (point, _, _) = point_for_bounds(&window, bounds);
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    click(hwnd, point);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    let caption = || state.preview.borrow().selected_caption_for_edit().unwrap().original;
    let version = state.preview.borrow().page_with_version().unwrap().0;
    assert_eq!(caption(), "가😀다");
    if state.preview.borrow().picture_resize_for_edit().is_ok() {
        drive_object_modal(&window, Action::Apply, Some("4500, 2250"), || {
            assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
        });
    } else {
        assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    }
    assert!(state.preview.borrow().is_current_version(version));
    assert_eq!(caption(), "가😀다");
    modal(&window, Action::Cancel);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caption(), "가😀다");
    assert!(state.preview.borrow().is_current_version(version));
    modal(&window, Action::Apply);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    assert_eq!(caption(), REPLACEMENT);
    assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, version.revision + 1);

    let edited = scratch.path().join(format!("edited.{ext}"));
    state.preview.borrow_mut().save_new_file(edited.clone()).unwrap();
    let mut editor = jueony_editor_native::open();
    let baseline = editor.open_document(source).unwrap();
    let reopened = editor.open_document(&std::fs::read(edited).unwrap()).unwrap();
    assert_eq!(editor.body_object_owners(reopened, owner.anchor, BodyObjectStory::Caption).unwrap(), [owner]);
    assert_eq!(editor.body_object_text(reopened, owner, BodyObjectStory::Caption, 1), Ok(REPLACEMENT));
    assert_eq!(editor.body_object_text(reopened, owner, BodyObjectStory::Caption, 0),
        editor.body_object_text(baseline, owner, BodyObjectStory::Caption, 0));
    assert_eq!(editor.paragraph(reopened, owner.anchor), editor.paragraph(baseline, owner.anchor));
    let layout = editor.page_layout(reopened, 0..1).unwrap();
    let picture = &layout.pages[0].pictures[0];
    assert_eq!(picture.owner, Some(owner));
    assert_eq!(picture.png, png);
    assert_eq!((picture.bounds.width, picture.bounds.height), (bounds.width, bounds.height));

    command(hwnd, MenuCommand::Undo);
    click(hwnd, point);
    assert_eq!(caption(), "가😀다");
    let undone = scratch.path().join(format!("undone.{ext}"));
    state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
    assert_eq!(std::fs::read(undone).unwrap(), editor.encode_document(baseline, format).unwrap());
    assert_eq!(std::fs::read(input).unwrap(), source);
}

fn exercise(format: DocumentFormat, ext: &str, fixture: &[u8]) {
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join(format!("input.{ext}"));
    let another = scratch.path().join(format!("another.{ext}"));
    let mut editor = jueony_editor_native::open();
    let source = editor.open_document(fixture).unwrap();
    let first = editor.tables(source, Paragraph { section: 0, index: 1 }).unwrap()[0];
    let second = editor.insert_table_with_width(source, TextPosition {
        paragraph: Paragraph { section: 0, index: 2 }, byte: 0,
    }, 1, 1, PageLength(6_000)).unwrap();
    let original = editor.encode_document(second.version, format).unwrap();
    std::fs::write(&input, &original).unwrap();
    std::fs::write(&another, &original).unwrap();
    state.open_document_path(hwnd, input.clone());

    let first_tab = state.active_document_tab().unwrap();
    let version = state.preview.borrow().page_with_version().unwrap().0;
    let (first_point, _, _) = point_for(&window, first);
    click(hwnd, first_point);
    assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
    let caption = || state.preview.borrow().selected_caption_for_edit().unwrap().original;
    assert_eq!(caption(), "가😀다");

    modal(&window, Action::Cancel);
    assert_eq!(caption(), "가😀다");
    assert!(state.preview.borrow().is_current_version(version));

    let (point, page_x, page_y) = point_for(&window, second.table);
    modal(&window, Action::SwitchSelection { point, page_x, page_y });
    assert!(state.preview.borrow().is_current_version(version));
    assert_eq!(state.preview.borrow().notice(), Some("선택한 개체가 바뀌어 캡션 편집을 적용하지 않았습니다."));
    click(hwnd, first_point);
    assert_eq!(caption(), "가😀다");

    assert!(state.create_document_tab(hwnd, Some(another.clone())));
    let second_tab = state.active_document_tab().unwrap();
    click(hwnd, first_point);
    assert_eq!(caption(), "가😀다");
    state.cycle_document_tab(hwnd, false);
    assert_eq!(state.active_document_tab(), Some(first_tab));
    assert_eq!(caption(), "가😀다");
    modal(&window, Action::SwitchTab(another.clone()));
    assert_ne!(state.active_document_tab(), Some(first_tab));
    assert_ne!(state.active_document_tab(), Some(second_tab));
    assert_eq!(state.preview.borrow().notice(), Some("선택한 문서 탭이 바뀌어 캡션 편집을 적용하지 않았습니다."));
    click(hwnd, first_point);
    assert_eq!(caption(), "가😀다");
    assert!(!state.preview.borrow().has_unsaved_changes());
    state.cycle_document_tab(hwnd, false);
    assert_eq!(state.active_document_tab(), Some(first_tab));
    assert!(state.preview.borrow().is_current_version(version));

    click(hwnd, first_point);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    let selection = {
        let preview = state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (snapshot.paragraph, snapshot.caret, snapshot.anchor)
    };
    modal(&window, Action::Apply);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    {
        let preview = state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor), selection);
    }
    assert_eq!(caption(), REPLACEMENT);
    assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, version.revision + 1);
    let edited = scratch.path().join(format!("edited.{ext}"));
    state.preview.borrow_mut().save_new_file(edited.clone()).unwrap();
    let output = editor.open_document(&std::fs::read(edited).unwrap()).unwrap();
    let owner = BodyObjectAddress { anchor: first.anchor, control: first.control };
    assert!(editor.body_object_owners(output, first.anchor, BodyObjectStory::Caption).unwrap().contains(&owner));
    assert_eq!(editor.body_object_text(output, owner, BodyObjectStory::Caption, 1), Ok(REPLACEMENT));
    assert_eq!(editor.tables(output, second.table.anchor).unwrap(), [second.table]);
    command(hwnd, MenuCommand::Undo);
    assert_eq!(unsafe { GetFocus() }, hwnd);
    click(hwnd, first_point);
    assert_eq!(caption(), "가😀다");
    let undone = scratch.path().join(format!("undone.{ext}"));
    state.preview.borrow_mut().save_new_file(undone.clone()).unwrap();
    let baseline = editor.open_document(&original).unwrap();
    assert_eq!(std::fs::read(undone).unwrap(), editor.encode_document(baseline, format).unwrap());
    assert_eq!(std::fs::read(input).unwrap(), original);
    assert_eq!(std::fs::read(another).unwrap(), original);
}

fn point_for(window: &Window, table: TableAddress) -> (LPARAM, f64, f64) {
    let bounds = window.state.preview.borrow().page().unwrap().table_cells.iter()
        .find(|cell| cell.table == table).unwrap().bounds;
    point_for_bounds(window, bounds)
}

pub(super) fn point_for_bounds(window: &Window, bounds: jueony_editor_native::PageRect) -> (LPARAM, f64, f64) {
    let state = &window.state;
    let (width, height) = state.document_viewport(window.hwnd).unwrap();
    let preview = state.preview.borrow();
    let page_x = bounds.x + bounds.width / 2.0;
    let page_y = bounds.y + bounds.height / 2.0;
    let view = state.view.get().page(width, height, preview.sheet());
    let pixels = f64::from(dpi(window.hwnd)) / 96.0;
    // The document area starts right of the vertical ruler (and any left pane), as page_point reads it.
    let x = ((f64::from(view.left) + page_x * f64::from(view.zoom)) * pixels).round() as u16
        + state.document_client_left(window.hwnd) as u16;
    let y = ((f64::from(view.top) + page_y * f64::from(view.zoom)) * pixels).round() as u16
        + state.tab_height.get() as u16;
    (LPARAM(((y as isize) << 16) | x as isize), page_x, page_y)
}

fn click(hwnd: HWND, point: LPARAM) {
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

fn modal(window: &Window, action: Action) {
    modal_command(window, MenuCommand::EditObjectCaption, action);
}

fn modal_command(window: &Window, menu: MenuCommand, action: Action) {
    modal_text(window, menu, action, REPLACEMENT);
}

fn modal_text(window: &Window, menu: MenuCommand, action: Action, text: &'static str) {
    modal_input(window, menu, action, Some(text));
}

fn modal_input(window: &Window, menu: MenuCommand, action: Action, text: Option<&'static str>) {
    drive_object_modal(window, action, text, || command(window.hwnd, menu));
}

fn properties_key(hwnd: HWND, flags: isize) -> MSG {
    MSG { hwnd, message: WM_KEYDOWN, wParam: WPARAM(VK_P.0.into()), lParam: LPARAM(flags), ..MSG::default() }
}

fn drive_object_modal(window: &Window, action: Action, text: Option<&'static str>, open: impl FnOnce()) {
    DRIVER.set(Some(Driver { state: &*window.state, action, text, attempts: 0 }));
    DELIVERED.set(false);
    UNDELIVERED.set(None);
    let timer = unsafe { SetTimer(Some(window.hwnd), TIMER, 25, Some(drive)) };
    assert_ne!(timer, 0);
    open();
    let _ = unsafe { KillTimer(Some(window.hwnd), timer) };
    let waiting = DRIVER.take().is_some();
    if !DELIVERED.get() {
        // A check that fails inside the dialog is caught there, so say which one it was.
        let reason = UNDELIVERED.take().unwrap_or_else(|| if waiting {
            format!("the command returned before any owned dialog with the driver's control appeared; notice {:?}",
                window.state.preview.borrow().notice())
        } else {
            "the driver ran but recorded no reason".to_owned()
        });
        panic!("object modal did not process the driver action: {reason}");
    }
}

/// The visible, enabled window owned (directly or through owned windows) by `owner` that has
/// `control`. `GW_ENABLEDPOPUP` names only the first enabled owned popup in z-order, so another
/// owned popup above the dialog would hide it. On failure, describes the owned windows seen.
fn owned_dialog_with(owner: HWND, control: i32) -> std::result::Result<HWND, String> {
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetClassNameW, IsWindowVisible};
    let owned_by = |window: HWND| {
        let mut next = unsafe { GetWindow(window, GW_OWNER) }.ok();
        for _ in 0..8 {
            match next {
                Some(candidate) if candidate == owner => return true,
                Some(candidate) => next = unsafe { GetWindow(candidate, GW_OWNER) }.ok(),
                None => return false,
            }
        }
        false
    };
    let mut seen = Vec::new();
    let mut after = None;
    while let Ok(window) = unsafe { FindWindowExW(None, after, PCWSTR::null(), PCWSTR::null()) } {
        after = Some(window);
        if window == owner || !unsafe { IsWindowVisible(window) }.as_bool() || !owned_by(window) {
            continue;
        }
        let enabled = unsafe { IsWindowEnabled(window) }.as_bool();
        if enabled && unsafe { GetDlgItem(Some(window), control) }.is_ok() {
            return Ok(window);
        }
        let mut class = [0u16; 64];
        let class_length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
        let mut title = [0u16; 128];
        let title_length = unsafe { GetWindowTextW(window, &mut title) }.max(0) as usize;
        seen.push(format!("{} {:?} enabled={enabled}",
            String::from_utf16_lossy(&class[..class_length]), String::from_utf16_lossy(&title[..title_length])));
    }
    Err(if seen.is_empty() {
        "no visible window owned by the editor".to_owned()
    } else {
        format!("owned windows without an enabled control {control}: {seen:?}")
    })
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(mut driver) = DRIVER.take() else { return };
    let control = if driver.text.is_some() || matches!(&driver.action, Action::Inspect { .. } | Action::PictureSize { .. } | Action::InspectEditableText { .. }) {
        CAPTION_EDIT
    } else {
        IDOK.0
    };
    let dialog = match owned_dialog_with(owner, control) {
        Ok(dialog) => dialog,
        Err(seen) => {
            driver.attempts += 1;
            if driver.attempts < 120 {
                DRIVER.set(Some(driver));
            } else {
                UNDELIVERED.set(Some(format!("no dialog after 3 s: {seen}")));
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    PostQuitMessage(1);
                }
            }
            return;
        }
    };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert!(!unsafe { IsWindowEnabled(owner) }.as_bool());
        let state = unsafe { &*driver.state };
        if let Action::PictureSize { initial, .. } | Action::InspectEditableText { initial } = &driver.action {
            let field = unsafe { GetDlgItem(Some(dialog), CAPTION_EDIT).unwrap() };
            let mut buffer = vec![0; unsafe { GetWindowTextLengthW(field) } as usize + 1];
            let count = unsafe { GetWindowTextW(field, &mut buffer) } as usize;
            assert_eq!(String::from_utf16_lossy(&buffer[..count]), *initial);
        }
        if let Some(text) = driver.text {
            let value: Vec<_> = text.encode_utf16().chain([0]).collect();
            unsafe { SetDlgItemTextW(dialog, CAPTION_EDIT, PCWSTR(value.as_ptr())).unwrap() };
        }
        match driver.action {
            Action::Cancel | Action::InspectEditableText { .. } => return IDCANCEL,
            Action::Apply => {}
            Action::ReplaceSourceAndApply { source, displaced } => {
                let bytes = std::fs::read(&source).unwrap();
                std::fs::rename(&source, displaced).unwrap();
                std::fs::write(source, bytes).unwrap();
            }
            Action::Inspect { script, bounds } => {
                use windows::Win32::UI::WindowsAndMessaging::{ES_READONLY, GWL_STYLE, GetWindowLongPtrW};
                let field = unsafe { GetDlgItem(Some(dialog), CAPTION_EDIT).unwrap() };
                assert_ne!(unsafe { GetWindowLongPtrW(field, GWL_STYLE) } & ES_READONLY as isize, 0);
                let mut units = vec![0; unsafe { GetWindowTextLengthW(field) } as usize + 1];
                unsafe { SendMessageW(field, WM_CHAR, Some(WPARAM('x' as usize)), None) };
                let count = unsafe { GetWindowTextW(field, &mut units) } as usize;
                assert_eq!(String::from_utf16_lossy(&units[..count]), script);
                let mut child = None;
                let mut found = false;
                while let Ok(label) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
                    let length = unsafe { GetWindowTextLengthW(label) } as usize;
                    let mut buffer = vec![0; length + 1];
                    let count = unsafe { GetWindowTextW(label, &mut buffer) } as usize;
                    let text = String::from_utf16_lossy(&buffer[..count]);
                    if text.contains("조판 경계 (DIP)") && text.contains(&bounds) {
                        found = true;
                        break;
                    }
                    child = Some(label);
                }
                assert!(found, "read-only dialog did not show the selected equation and bounds");
                return IDCANCEL;
            }
            Action::PictureSize { switch_to, .. } => {
                let Some((owner, x, y)) = switch_to else { return IDCANCEL; };
                let mut preview = state.preview.borrow_mut();
                assert!(preview.begin_text_drag(x, y).is_some());
                let selected = preview.picture_selection_bounds().unwrap();
                assert_eq!(preview.page().unwrap().pictures.iter().find(|picture| picture.bounds == selected).unwrap().owner, Some(owner));
            }
            Action::SwitchSelection { point, page_x, page_y } => {
                click(owner, point);
                assert!(state.preview.borrow().selected_caption_for_edit().is_ok());
                // The modal blocks ordinary input. Inject a selection state change before approval.
                let mut preview = state.preview.borrow_mut();
                assert!(preview.begin_text_drag(page_x, page_y).is_some());
                assert!(preview.selected_caption_for_edit().is_err());
            }
            Action::SwitchTab(path) => {
                let tab = state.active_document_tab();
                state.cycle_document_tab(owner, false);
                assert_eq!(state.active_document_tab(), tab);
                // Exercise the commit guard even if another window operation changes the active tab.
                assert!(state.create_document_tab(owner, Some(path)));
                assert_ne!(state.active_document_tab(), tab);
            }
        }
        IDOK
    }));
    DELIVERED.set(result.is_ok());
    let button = result.unwrap_or_else(|panic| {
        let message = panic.downcast_ref::<String>().map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("non-text panic");
        UNDELIVERED.set(Some(format!("a check inside the dialog failed: {message}")));
        IDCANCEL
    });
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

const TEXTBOX_RESTART_ROOT: &str = "JUEONY_N014_SYNTHETIC_ROOT";
const TEXTBOX_RESTART_TEST: &str = "window::window_tabs_test::window_table_caption_test::textbox_view_restart_probe";
const TWIN_TEXTBOX_ROOT: &str = "JUEONY_N014_SYNTHETIC_TWIN_BOX_ROOT";
const TWIN_TEXTBOX_PREFIX: &str = "jueony-n014-twin-box-";
const TWIN_TEXTBOX_PROBE: &str = "window::window_tabs_test::window_table_caption_test::twin_textbox_view_restart_probe";

fn text_box_fixtures() -> [(DocumentFormat, &'static str, &'static [u8]); 2] {
    [
        (DocumentFormat::Hwp, "hwp", include_bytes!("../tests/fixtures/object-stories.hwp")),
        (DocumentFormat::Hwpx, "hwpx", include_bytes!("../tests/fixtures/object-stories.hwpx")),
    ]
}

fn select_text_box_for_view(window: &Window) -> BodyObjectAddress {
    let item = {
        let preview = window.state.preview.borrow();
        let [text_box] = preview.page().unwrap().text_boxes.as_slice() else { panic!("one direct text box") };
        assert!(text_box.restorable_selection, "{text_box:?}");
        *text_box
    };
    select_text_box_item(window, item)
}

fn select_text_box_item(window: &Window, item: jueony_editor_native::PageTextBox) -> BodyObjectAddress {
    unsafe {
        let _ = SetActiveWindow(window.hwnd);
        let _ = SetFocus(Some(window.hwnd));
    }
    click(window.hwnd, point_for_bounds(window, item.bounds).0);
    assert_eq!(window.state.preview.borrow().selected_text_box_for_edit().unwrap().owner(), item.owner);
    item.owner
}

fn textbox_p_range(window: &Window, input: Option<(usize, usize)>, accept: bool) -> (usize, usize) {
    crate::window::window_footnote_test::drive_story_modal_selection(window, input, accept, || {
        assert!(window.state.route_object_properties_key(window.hwnd, &properties_key(window.hwnd, 1)));
    })
}

#[test]
fn textbox_view_restores_in_a_new_process_in_both_formats() {
    on_caption_desktop("textbox_view_restores_in_a_new_process_in_both_formats", || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        let root = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "글상자 보기 검사" }).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.enable_document_tabs(window.hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, ext, bytes) in text_box_fixtures() {
            let path = root.path().join(format!("source.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            if format == DocumentFormat::Hwp {
                state.open_document_path(window.hwnd, path.clone());
            } else {
                assert!(state.create_document_tab(window.hwnd, Some(path.clone())));
            }
            let owner = select_text_box_for_view(&window);
            let before = state.preview.borrow().page_with_version().unwrap().0;
            let range = if format == DocumentFormat::Hwp { (3, 0) } else { (1, 1) };
            assert_eq!(textbox_p_range(&window, Some(range), true), range);
            assert_eq!(unsafe { GetFocus() }, window.hwnd);
            assert_eq!(textbox_p_range(&window, Some((0, 0)), false), (0, 0));
            assert_eq!(textbox_p_range(&window, None, false), range);
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().owner(), owner);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEXTBOX_RESTART_TEST, "--nocapture"])
            .env(TEXTBOX_RESTART_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"),
            "{stdout} {}", String::from_utf8_lossy(&result.stderr));
    });
}

#[test]
fn n014_empty_last_text_box_paragraph_restores_for_the_exact_saved_document() {
    on_caption_desktop("n014_empty_last_text_box_paragraph_restores_for_the_exact_saved_document", || {
        exercise_saved_second_text_box_paragraph("", (0, 0), (0, 0));
    });
}

#[test]
fn n014_reverse_selection_in_the_saved_second_text_box_paragraph() {
    on_caption_desktop("n014_reverse_selection_in_the_saved_second_text_box_paragraph", || {
        exercise_saved_second_text_box_paragraph("나😀끝", (3, 0), (7, 0));
    });
}

#[test]
fn n014_middle_text_box_selection_reopens_only_for_its_owner() {
    on_caption_desktop("n014_middle_text_box_selection_reopens_only_for_its_owner", || {
        exercise_three_paragraph_text_box_selection(false);
    });
}

#[test]
fn n014_first_text_box_selection_reopens_only_for_its_owner() {
    on_caption_desktop("n014_first_text_box_selection_reopens_only_for_its_owner", || {
        exercise_three_paragraph_text_box_selection(true);
    });
}

const THREE_PARAGRAPH_TEXT_BOX_ROOT: &str = "JUEONY_N014_THREE_PARAGRAPH_RESTART_ROOT";
const THREE_PARAGRAPH_TEXT_BOX_PREFIX: &str = "n014-three-paragraph-";
const THREE_PARAGRAPH_TEXT_BOX_TEST: &str = "window::window_tabs_test::window_table_caption_test::n014_three_paragraph_selection_cold_restarts_in_both_directions_and_formats";

#[test]
fn n014_three_paragraph_selection_cold_restarts_in_both_directions_and_formats() {
    on_caption_desktop(THREE_PARAGRAPH_TEXT_BOX_TEST, || {
        if let Some(root) = std::env::var_os(THREE_PARAGRAPH_TEXT_BOX_ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(THREE_PARAGRAPH_TEXT_BOX_PREFIX));
            exercise_cross_paragraph_text_box_selection(&root, true);
            return;
        }
        let root = tempfile::Builder::new().prefix(THREE_PARAGRAPH_TEXT_BOX_PREFIX).tempdir().unwrap();
        exercise_cross_paragraph_text_box_selection(root.path(), false);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", THREE_PARAGRAPH_TEXT_BOX_TEST, "--nocapture", "--test-threads=1"])
            .env(THREE_PARAGRAPH_TEXT_BOX_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && stdout.contains("1 passed"), "{stdout} {}", String::from_utf8_lossy(&child.stderr));
        print!("{stdout}");
    });
}

fn exercise_cross_paragraph_text_box_selection(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::workspaces::WorkspaceCommand;

    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "글상자 세 문단 선택" }).unwrap();
    }
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let mut writer = jueony_editor_native::open();
    let source = (!restarted).then(|| writer.open_document(&three_paragraph_text_box_fixture("나😀끝")).unwrap());
    let blank_source = (!restarted).then(|| writer.open_document(&three_paragraph_text_box_fixture("")).unwrap());
    let mixed_source = (!restarted).then(|| {
        let source = three_paragraph_text_box_fixture_with_middle_runs(
            r#"<hp:run charPrIDRef="0"><hp:t>나</hp:t></hp:run><hp:run charPrIDRef="5"><hp:t>😀끝</hp:t></hp:run>"#,
            true,
        );
        writer.open_document(&source).unwrap()
    });
    let text = "가😀다\r\n나😀끝\r\n마지막";
    let blank_middle = "가😀다\r\n\r\n마지막";
    let last_prefix = "가😀다\r\n나😀끝\r\n마";
    let mixed_focus = "가😀다\r\n나😀";
    let forward = (1, last_prefix.encode_utf16().count());
    let forward_bytes = ("가".len(), last_prefix.len());
    for (format, extension, _) in text_box_fixtures() {
        let encoded = source.map(|source| writer.encode_document(source, format).unwrap());
        let blank_encoded = blank_source.map(|source| writer.encode_document(source, format).unwrap());
        let mixed_encoded = mixed_source.map(|source| writer.encode_document(source, format).unwrap());
        for (case, bytes_on_create, displayed, range, bytes_range) in [
            ("forward", encoded.as_deref(), text, forward, forward_bytes),
            ("reverse", encoded.as_deref(), text, (forward.1, forward.0), (forward_bytes.1, forward_bytes.0)),
            ("empty-middle", blank_encoded.as_deref(), blank_middle, (6, 6), (12, 12)),
            ("mixed-middle", mixed_encoded.as_deref(), text, (forward.1, mixed_focus.encode_utf16().count()),
                (last_prefix.len(), mixed_focus.len())),
        ] {
            let path = root.join(format!("{case}.{extension}"));
            if let Some(bytes) = bytes_on_create {
                std::fs::write(&path, bytes).unwrap();
            }
            let bytes = std::fs::read(&path).unwrap();
            state.open_document_path(hwnd, path.clone());
            window.draw_initial_frame().unwrap();
            let (version, page) = {
                let preview = state.preview.borrow();
                (preview.document_version(), preview.page().unwrap().clone())
            };
            let [target, sibling] = page.text_boxes.as_slice() else { panic!("{case}.{extension}: two distinct text boxes") };
            assert!(target.restorable_middle_paragraph && sibling.restorable_middle_paragraph);
            let saved = |owner| state.open_text_box_selection(true, owner, displayed).unwrap().range;
            let sibling = select_text_box_item(&window, *sibling);
            assert_eq!(saved(sibling), None);
            let owner = select_text_box_item(&window, *target);
            assert_ne!(owner, sibling);
            assert_eq!(saved(owner), restarted.then_some(bytes_range));
            let caret_before = state.preview.borrow().body_insertion().unwrap();
            if case == "mixed-middle" {
                assert!(!target.restorable_selection && !target.restorable_second_paragraph && target.story_runs.is_none());
                assert!(state.rectangle_caret_target(hwnd).is_none());
                let bounds = target.bounds;
                for (glyph, height) in [('나', 1000.0), ('끝', 1600.0)] {
                    let run = page.text.iter().find(|run| run.text.contains(glyph)
                        && run.bounds.x >= bounds.x && run.bounds.x < bounds.x + bounds.width
                        && run.bounds.y >= bounds.y && run.bounds.y < bounds.y + bounds.height)
                        .unwrap_or_else(|| panic!("{case}.{extension}: {glyph} did not render inside the target {bounds:?}"));
                    assert!((run.font_size - height / 75.0).abs() < 0.01, "{case}.{extension}: {run:?}");
                }
            }
            let before_confirm = (case == "empty-middle").then_some(assert_empty_middle_text_box_caret_line as fn(HWND));
            assert_eq!(drive_two_paragraph_modal(&window, (!restarted).then_some(range), !restarted, before_confirm),
                Some(range), "{case}.{extension}");
            assert_eq!(saved(owner), Some(bytes_range));
            assert_eq!(saved(sibling), None);
            let mut preview = state.preview.borrow_mut();
            assert_eq!(preview.document_version(), version);
            assert_eq!(preview.page(), Some(&page));
            assert_eq!(preview.body_insertion(), Ok(caret_before));
            assert!(!preview.has_unsaved_changes());
            assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            println!("{case}.{extension}: {} three-paragraph range {range:?}", if restarted { "restored" } else { "saved" });
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
}

fn assert_empty_middle_text_box_caret_line(owner: HWND) {
    use windows::Win32::UI::Controls::{EM_GETLINECOUNT, EM_LINEFROMCHAR, EM_LINEINDEX};
    let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.unwrap();
    let edit = unsafe { GetDlgItem(Some(dialog), CAPTION_EDIT) }.unwrap();
    let line = unsafe { SendMessageW(edit, EM_LINEFROMCHAR, Some(WPARAM(usize::MAX)), None) }.0;
    let count = unsafe { SendMessageW(edit, EM_GETLINECOUNT, None, None) }.0;
    let middle = unsafe { SendMessageW(edit, EM_LINEINDEX, Some(WPARAM(1)), None) }.0;
    let last = unsafe { SendMessageW(edit, EM_LINEINDEX, Some(WPARAM(2)), None) }.0;
    assert_eq!((line, count, middle, last), (1, 3, 6, 8));
}

fn three_paragraph_text_box_fixture(middle: &str) -> Vec<u8> {
    let middle = format!(r#"<hp:run charPrIDRef="0"><hp:t>{middle}</hp:t></hp:run>"#);
    three_paragraph_text_box_fixture_with_middle_runs(&middle, false)
}

fn three_paragraph_text_box_fixture_with_middle_runs(middle: &str, tall: bool) -> Vec<u8> {
    rewrite_object_stories_section_from(&twin_text_box_fixture(), |mut xml| {
        let document = roxmltree::Document::parse(&xml).unwrap();
        let rectangles: Vec<_> = document.descendants().filter(|node| node.has_tag_name("drawText")).map(|drawing| {
            let rectangle = drawing.parent().filter(|node| node.has_tag_name("rect")).unwrap().range();
            let first_paragraph_end = drawing.descendants().find(|node| node.has_tag_name("p")).unwrap().range().end;
            (rectangle, first_paragraph_end)
        }).collect();
        assert_eq!(rectangles.len(), 2);
        let paragraph = |runs| format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0">{runs}</hp:p>"#);
        let last = r#"<hp:run charPrIDRef="0"><hp:t>마지막</hp:t></hp:run>"#;
        let added = paragraph(middle) + &paragraph(last);
        for (rectangle, end) in rectangles.into_iter().rev() {
            if !tall {
                xml.insert_str(end, &added);
                continue;
            }
            let mut expanded = xml[rectangle.clone()].to_owned();
            expanded.insert_str(end - rectangle.start, &added);
            // The two source boxes are inline, so both can expand without overlap.
            let expanded = expanded.replace(r#"height="2500""#, r#"height="5400""#)
                .replace(r#"y="2500""#, r#"y="5400""#)
                .replace(r#"centerY="1250""#, r#"centerY="2700""#);
            xml.replace_range(rectangle, &expanded);
        }
        xml
    })
}

fn exercise_three_paragraph_text_box_selection(first: bool) {
        use jueony_editor_native::{BodyObjectStory, workspaces::WorkspaceCommand};
        use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, WM_QUIT};
        let root = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "글상자 가운데 문단" }).unwrap();
        let fixture = three_paragraph_text_box_fixture("나😀끝");
        let open = |path: &std::path::Path| {
            let mut quit = MSG::default();
            let _ = unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) };
            let window = Window::create().unwrap();
            window.state.enable_document_tabs(window.hwnd).unwrap();
            window.state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
            window.state.open_document_path(window.hwnd, path.to_owned());
            window.draw_initial_frame().unwrap();
            window
        };
        let mut writer = jueony_editor_native::open();
        let source = writer.open_document(&fixture).unwrap();
        let before_middle = "가😀다\r\n";
        let acp = before_middle.encode_utf16().count();
        let (reverse, byte_reverse) = if first {
            (("가😀".encode_utf16().count(), 0), ("가😀".len(), 0))
        } else {
            ((acp + "나😀".encode_utf16().count(), acp),
                (before_middle.len() + "나😀".len(), before_middle.len()))
        };
        let joined = format!("{before_middle}나😀끝\r\n마지막");

        for (format, extension, _) in text_box_fixtures() {
            let bytes = writer.encode_document(source, format).unwrap();
            let path = root.path().join(format!("middle.{extension}"));
            std::fs::write(&path, &bytes).unwrap();
            let window = open(&path);
            let (page, boxes) = {
                let preview = window.state.preview.borrow();
                let page = preview.page().unwrap();
                (page.index, page.text_boxes.clone())
            };
            let [target, sibling] = boxes.as_slice() else { panic!("expected exactly two boxes") };
            assert!(target.restorable_middle_paragraph && sibling.restorable_middle_paragraph);
            let owner = select_text_box_item(&window, *target);
            let saved = |window: &Window, address| window.state.open_text_box_selection(true, address, &joined).unwrap().range;
            assert_eq!(two_paragraph_modal(&window, Some(reverse), false), Some(reverse));
            assert_eq!(saved(&window, owner), None);
            assert_eq!(two_paragraph_modal(&window, Some(reverse), true), Some(reverse));
            assert_eq!(saved(&window, owner), Some(byte_reverse));
            drop(window);

            let window = open(&path);
            let sibling_owner = select_text_box_item(&window, *sibling);
            assert_eq!(saved(&window, sibling_owner), None);
            assert_eq!(select_text_box_item(&window, *target), owner);
            assert_eq!(two_paragraph_modal(&window, None, false), Some(reverse));
            let window = if first {
                window
            } else {
                // A caret after the surrogate pair in the middle paragraph
                // must stay with the same owner across another reopen.
                let caret = (reverse.0, reverse.0);
                let byte_caret = (byte_reverse.0, byte_reverse.0);
                assert_eq!(two_paragraph_modal(&window, Some(caret), true), Some(caret));
                assert_eq!(saved(&window, owner), Some(byte_caret));
                drop(window);

                let window = open(&path);
                assert_eq!(select_text_box_item(&window, *sibling), sibling_owner);
                assert_eq!(saved(&window, sibling_owner), None);
                assert_eq!(select_text_box_item(&window, *target), owner);
                assert_eq!(two_paragraph_modal(&window, Some(reverse), false), Some(reverse));
                assert_eq!(saved(&window, owner), Some(byte_caret));
                assert_eq!(two_paragraph_modal(&window, None, false), Some(caret));
                window
            };
            let before_undo = window.state.preview.borrow().text_snapshot().unwrap().version;
            command(window.hwnd, MenuCommand::Undo);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.page().unwrap().index, page);
            assert_eq!(preview.text_snapshot().unwrap().version, before_undo);
            let reopened = writer.open_document(&std::fs::read(&path).unwrap()).unwrap();
            for address in [owner, sibling_owner] {
                for (paragraph, text) in ["가😀다", "나😀끝", "마지막"].into_iter().enumerate() {
                    assert_eq!(writer.body_object_text(reopened, address, BodyObjectStory::TextBox, paragraph), Ok(text));
                }
            }
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
}

fn two_paragraph_modal(window: &Window, input: Option<(usize, usize)>, accept: bool) -> Option<(usize, usize)> {
    drive_two_paragraph_modal(window, input, accept, None)
}

fn drive_two_paragraph_modal(
    window: &Window, input: Option<(usize, usize)>, accept: bool, before_confirm: Option<fn(HWND)>,
) -> Option<(usize, usize)> {
    use windows::Win32::UI::Controls::EM_GETSEL;
    use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GW_OWNER, ES_READONLY, ES_MULTILINE};
    thread_local! {
        static INPUT: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
        static CONFIRM: Cell<bool> = const { Cell::new(false) };
        static BEFORE_CONFIRM: Cell<Option<fn(HWND)>> = const { Cell::new(None) };
        static OBSERVED: Cell<Option<Option<(usize, usize)>>> = const { Cell::new(None) };
    }
    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return }
        let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), CAPTION_EDIT) }) else { return };
        unsafe { let _ = KillTimer(Some(owner), timer); }
        let style = unsafe { GetWindowLongPtrW(edit, GWL_STYLE) };
        if style & (ES_READONLY | ES_MULTILINE) as isize != (ES_READONLY | ES_MULTILINE) as isize {
            let cancel = windows::Win32::UI::WindowsAndMessaging::IDCANCEL;
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(cancel.0 as usize)), None); }
            return;
        }
        unsafe { let _ = SetFocus(Some(edit)); }
        if let Some((anchor, focus)) = INPUT.take() {
            if anchor > focus {
                crate::story_dialog::restore_reverse_directed_selection(edit, anchor, focus);
            } else {
                crate::story_dialog::set_edit_selection(edit, anchor, focus);
            }
        }
        let (mut start, mut end) = (0u32, 0u32);
        unsafe {
            SendMessageW(edit, EM_GETSEL, Some(WPARAM((&raw mut start) as usize)), Some(LPARAM((&raw mut end) as isize)));
        }
        use windows::Win32::UI::Controls::EM_GETLINECOUNT;
        let lines = unsafe { SendMessageW(edit, EM_GETLINECOUNT, None, None) }.0;
        OBSERVED.set(Some(crate::story_dialog::paragraph_selection_direction(
            edit, start as usize, end as usize, u8::try_from(lines).unwrap(),
        )));
        if let Some(change) = BEFORE_CONFIRM.take() { change(owner); }
        let decision = if CONFIRM.get() { IDOK } else { windows::Win32::UI::WindowsAndMessaging::IDCANCEL };
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(decision.0 as usize)), None); }
    }
    INPUT.set(input);
    CONFIRM.set(accept);
    BEFORE_CONFIRM.set(before_confirm);
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), 0x386, 50, Some(drive)) }, 0);
    command(window.hwnd, MenuCommand::ViewTextBoxParagraphs);
    unsafe { let _ = KillTimer(Some(window.hwnd), 0x386); }
    OBSERVED.take().expect("read-only text-box dialog did not open")
}

#[test]
fn n019_text_box_paragraph_menu_tracks_supported_owner_and_active_tab() {
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations};

    on_caption_desktop("n019_text_box_paragraph_menu_tracks_supported_owner_and_active_tab", || {
        let scratch = tempfile::tempdir().unwrap();
        let work = scratch.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let policies = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&policies).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "합성 글상자 메뉴" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        workspaces.set_work_root(workspace, Some(&work)).unwrap();
        let root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
        let protection = WorkspaceMutations::for_workspace(root, &policies, workspace).unwrap();
        let fixture = add_second_text_box_paragraph(&twin_text_box_fixture(), "나😀끝");
        let window = Window::create().unwrap();
        let (state, hwnd) = (&window.state, window.hwnd);
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let enabled = || super::edit_menu_enabled(hwnd, MenuCommand::ViewTextBoxParagraphs);
        let mut editor = jueony_editor_native::open();
        let source = editor.open_document(&fixture).unwrap();
        for (format, ext, _) in text_box_fixtures() {
            let bytes = editor.encode_document(source, format).unwrap();
            let path = work.join(format!("textbox-menu.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab().unwrap();
            window.draw_initial_frame().unwrap();
            let (version, boxes) = {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                (version, page.text_boxes.clone())
            };
            let [two, one] = boxes.as_slice() else { panic!("{ext}: expected two directly drawn text boxes"); };
            assert!(two.restorable_second_paragraph && one.restorable_selection);
            assert!(!enabled(), "{ext}: no selection");
            select_text_box_item(&window, *one);
            assert!(!enabled(), "{ext}: single-paragraph owner");
            select_text_box_item(&window, *two);
            assert!(enabled(), "{ext}: supported two-paragraph owner");

            protection.protect_directory(&FolderRelativePath::root(), true).unwrap();
            assert!(!state.active_document_allows_cell_edit());
            assert!(enabled(), "{ext}: the paragraph view is read-only");
            protection.protect_directory(&FolderRelativePath::root(), false).unwrap();
            state.file_prompt.set(true);
            assert!(!enabled(), "{ext}: an existing modal owns input");
            state.file_prompt.set(false);
            assert!(state.create_document_tab(hwnd, None));
            assert!(!enabled(), "{ext}: switched to an unselected tab");
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), Some(tab));
            select_text_box_item(&window, *two);
            assert!(enabled(), "{ext}: reselected the supported owner");
            assert!(state.preview.borrow().is_current_version(version));
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

fn add_second_text_box_paragraph(seed: &[u8], text: &str) -> Vec<u8> {
    rewrite_object_stories_section_from(seed, |mut xml| {
        let second = format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run></hp:p>"#);
        let document = roxmltree::Document::parse(&xml).unwrap();
        let drawing = document.descendants().find(|node| node.tag_name().name() == "drawText").unwrap();
        let paragraph = drawing.descendants().find(|node| node.tag_name().name() == "p").unwrap();
        let end = paragraph.range().end;
        xml.insert_str(end, &second);
        xml
    })
}

fn exercise_saved_second_text_box_paragraph(
    text: &str, utf16: (usize, usize), bytes_range: (usize, usize),
) {
    use jueony_editor_native::{BodyObjectStory, ReplaceBodyObjectText, workspaces::WorkspaceCommand};
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, WM_QUIT};
    let root = tempfile::tempdir().unwrap();
    let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
    WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "빈 글상자 문단 보기" }).unwrap();
    let seed = if text.is_empty() { text_box_fixtures()[1].2.to_vec() } else { twin_text_box_fixture() };
    let fixture = add_second_text_box_paragraph(&seed, text);
    let open = |path: &std::path::Path| {
        // Dropping the previous test window quits its pump. Each new HWND
        // opens a modal loop on this same isolated test thread.
        let mut quit = MSG::default();
        let _ = unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) };
        let window = Window::create().unwrap();
        let state = &window.state;
        state.enable_document_tabs(window.hwnd).unwrap();
        state.load_view_profile(profile.clone());
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        state.open_document_path(window.hwnd, path.to_owned());
        window.draw_initial_frame().unwrap();
        window
    };
    let mut editor = jueony_editor_native::open();
    for (format, ext, _) in text_box_fixtures() {
        let version = editor.open_document(&fixture).unwrap();
        let bytes = editor.encode_document(version, format).unwrap();
        let path = root.path().join(format!("empty-last.{ext}"));
        std::fs::write(&path, &bytes).unwrap();
        let select = |window: &Window| {
            let item = window.state.preview.borrow().page().unwrap().text_boxes[0];
            assert!(item.restorable_second_paragraph && !item.restorable_selection, "{item:?}");
            let owner = select_text_box_item(window, item);
            let preview = window.state.preview.borrow();
            let capture = preview.selected_text_box_for_edit().unwrap();
            assert_eq!(capture.original, text);
            assert!(preview.saved_text_box_view_matches(&capture));
            assert!(!preview.text_box_view_matches(&capture));
            owner
        };
        let window = open(&path);
        let owner = select(&window);
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.body_object_text(reopened, owner, BodyObjectStory::TextBox, 0), Ok("가😀다"));
        assert_eq!(editor.body_object_text(reopened, owner, BodyObjectStory::TextBox, 1), Ok(text));
        let current = window.state.preview.borrow().page_with_version().unwrap().0;
        let saved_range = |window: &Window| window.state.open_text_box_view(owner, text).unwrap().range;
        let joined = format!("가😀다\r\n{text}");
        let saved_two = |window: &Window| window.state.open_text_box_selection(true, owner, &joined).unwrap().range;
        if !text.is_empty() {
            assert_eq!(two_paragraph_modal(&window, Some((7, 7)), false), Some((7, 7)));
            assert_eq!(saved_two(&window), None);
            assert_eq!(two_paragraph_modal(&window, Some((1, 7)), false), Some((1, 7)));
            assert_eq!(saved_two(&window), None);
            assert_eq!(two_paragraph_modal(&window, Some((1, 7)), true), Some((1, 7)));
            assert_eq!(saved_two(&window), Some((3, 15)));
        }
        assert_eq!(saved_range(&window), None);
        assert_eq!(textbox_p_range(&window, Some(utf16), false), utf16);
        assert_eq!(saved_range(&window), None);
        assert_eq!(textbox_p_range(&window, Some(utf16), true), utf16);
        assert_eq!(saved_range(&window), Some(bytes_range));
        let other_owner = BodyObjectAddress { control: owner.control + 1, ..owner };
        assert_eq!(window.state.open_text_box_view(other_owner, text).unwrap().range, None);
        assert_eq!(window.state.preview.borrow().page_with_version().unwrap().0, current);
        drop(window);

        let window = open(&path);
        assert!(window.state.preview.borrow().selected_text_box_for_edit().is_err());
        if !text.is_empty() {
            let sibling = window.state.preview.borrow().page().unwrap().text_boxes.iter()
                .find(|item| item.owner != owner).copied().unwrap();
            select_text_box_item(&window, sibling);
            assert_eq!(textbox_p_range(&window, None, false), (0, 0));
            assert!(window.state.preview.borrow().selected_text_box_paragraphs().is_none());
            assert_eq!(window.state.open_text_box_selection(true, sibling.owner, &joined).unwrap().range, None);
        }
        assert_eq!(select(&window), owner);
        if !text.is_empty() {
            assert_eq!(two_paragraph_modal(&window, None, false), Some((1, 7)));
            assert_eq!(two_paragraph_modal(&window, Some((7, 1)), true), Some((7, 1)));
            assert_eq!(saved_two(&window), Some((15, 3)));
            drop(window);
            let reverse = open(&path);
            assert_eq!(select(&reverse), owner);
            assert_eq!(two_paragraph_modal(&reverse, None, false), Some((7, 1)));
            assert_eq!(textbox_p_range(&reverse, None, false), utf16);
            let original_tab = reverse.state.active_document_tab();
            let other_path = root.path().join(format!("tab-other.{ext}"));
            std::fs::write(&other_path, &bytes).unwrap();
            assert!(reverse.state.create_document_tab(reverse.hwnd, Some(other_path)));
            reverse.state.cycle_document_tab(reverse.hwnd, true);
            assert_eq!(reverse.state.active_document_tab(), original_tab);
            assert_eq!(select(&reverse), owner);
            let change_tab = |hwnd| {
                let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref().unwrap() };
                state.change_tab_during_test_prompt(hwnd);
            };
            assert_eq!(drive_two_paragraph_modal(&reverse, Some((1, 7)), true, Some(change_tab)), Some((1, 7)));
            assert_ne!(reverse.state.active_document_tab(), original_tab);
            assert_eq!(saved_two(&reverse), None);
            reverse.state.cycle_document_tab(reverse.hwnd, true);
            assert_eq!(reverse.state.active_document_tab(), original_tab);
            assert_eq!(saved_two(&reverse), Some((15, 3)));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        } else {
            assert_eq!(saved_range(&window), Some(bytes_range));
            assert_eq!(textbox_p_range(&window, None, false), utf16);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            drop(window);
        }

        let other = root.path().join(format!("different-document.{ext}"));
        std::fs::write(&other, &bytes).unwrap();
        let window = open(&other);
        assert_eq!(select(&window), owner);
        assert_eq!(saved_range(&window), None);
        assert_eq!(saved_two(&window), None);
        drop(window);

        let version = editor.open_document(&bytes).unwrap();
        let version = editor.replace_body_object_text(ReplaceBodyObjectText {
            version, owner, story: BodyObjectStory::TextBox, paragraph: 0, bytes: 0..0, replacement: "새",
        }).unwrap();
        let changed = editor.encode_document(version, format).unwrap();
        std::fs::write(&path, &changed).unwrap();
        let window = open(&path);
        assert_eq!(select(&window), owner);
        assert_eq!(saved_range(&window), None);
        assert_eq!(saved_two(&window), None);
        assert_eq!(textbox_p_range(&window, None, false), (0, 0));
        assert_eq!(textbox_p_range(&window, Some(utf16), true), utf16);
        assert_eq!(saved_range(&window), Some(bytes_range));
        assert_eq!(std::fs::read(&path).unwrap(), changed);
        drop(window);
        if !text.is_empty() {
            let locked_fixture = rewrite_object_stories_section_from(&fixture, |xml| {
                let document = roxmltree::Document::parse(&xml).unwrap();
                let rectangle = document.descendants().find(|node| node.tag_name().name() == "rect").unwrap();
                let lock = rectangle.attribute_node("lock").unwrap().range_value();
                let mut xml = xml;
                xml.replace_range(lock, "1");
                xml
            });
            let version = editor.open_document(&locked_fixture).unwrap();
            let locked = editor.encode_document(version, format).unwrap();
            std::fs::write(&path, &locked).unwrap();
            let window = open(&path);
            let item = window.state.preview.borrow().page().unwrap().text_boxes.iter()
                .find(|item| item.owner == owner).copied().unwrap();
            assert!(!item.restorable_second_paragraph);
            assert_eq!(select_text_box_item(&window, item), owner);
            assert_eq!(textbox_p_range(&window, Some(utf16), true), utf16);
            assert_eq!(saved_range(&window), None);
            assert_eq!(std::fs::read(&path).unwrap(), locked);
        }
        println!("{ext}: UTF-16 {utf16:?}, cancel, owner, window recreation and new fingerprint");
    }
}

#[test]
fn textbox_view_restart_probe() {
    if std::env::var_os(TEXTBOX_RESTART_ROOT).is_none() { return; }
    on_caption_desktop(TEXTBOX_RESTART_TEST, || {
        use jueony_editor_native::ReplaceBodyObjectText;
        let root = PathBuf::from(std::env::var_os(TEXTBOX_RESTART_ROOT).unwrap());
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mut editor = jueony_editor_native::open();
        for (format, ext, bytes) in text_box_fixtures() {
            let path = root.join(format!("source.{ext}"));
            state.open_document_path(hwnd, path.clone());
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            let table = state.preview.borrow().page().unwrap().table_cells[0].table;
            click(hwnd, point_for(&window, table).0);
            assert!(!state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
            let owner = select_text_box_for_view(&window);
            let range = if format == DocumentFormat::Hwp { (3, 0) } else { (1, 1) };
            assert_eq!(textbox_p_range(&window, None, false), range);
            assert_eq!(unsafe { GetFocus() }, hwnd);

            let sibling = root.join(format!("sibling.{ext}"));
            std::fs::write(&sibling, bytes).unwrap();
            let original_tab = state.active_document_tab().unwrap();
            assert!(state.create_document_tab(hwnd, Some(sibling.clone())));
            assert_ne!(state.active_document_tab(), Some(original_tab));
            assert_eq!(select_text_box_for_view(&window), owner);
            assert_eq!(textbox_p_range(&window, None, false), (0, 0));
            command(hwnd, MenuCommand::CloseTab);
            assert_eq!(state.active_document_tab(), Some(original_tab));
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert_eq!(std::fs::read(sibling).unwrap(), bytes);

            let version = editor.open_document(bytes).unwrap();
            let changed = editor.replace_body_object_text(ReplaceBodyObjectText {
                version, owner, story: BodyObjectStory::TextBox, paragraph: 0, bytes: 0..0, replacement: "새",
            }).unwrap();
            let changed = editor.encode_document(changed, format).unwrap();
            std::fs::write(&path, &changed).unwrap();
            state.open_document_path(hwnd, path.clone());
            assert_eq!(select_text_box_for_view(&window), owner);
            assert_eq!(textbox_p_range(&window, None, false), (0, 0));
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(std::fs::read(path).unwrap(), changed);
        }
    });
}

#[test]
fn twin_textbox_selection_restores_only_for_the_selected_owner() {
    on_caption_desktop("twin_textbox_selection_restores_only_for_the_selected_owner", || {
        let root = tempfile::Builder::new().prefix(TWIN_TEXTBOX_PREFIX).tempdir().unwrap();
        exercise_twin_textbox_view(root.path(), false);
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TWIN_TEXTBOX_PROBE, "--nocapture"])
            .env(TWIN_TEXTBOX_ROOT, root.path()).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
        eprint!("{stderr}");
    });
}

#[test]
fn twin_textbox_view_restart_probe() {
    if std::env::var_os(TWIN_TEXTBOX_ROOT).is_none() { return; }
    on_caption_desktop(TWIN_TEXTBOX_PROBE, || {
        let root = PathBuf::from(std::env::var_os(TWIN_TEXTBOX_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with(TWIN_TEXTBOX_PREFIX));
        exercise_twin_textbox_view(&root, true);
    });
}

fn exercise_twin_textbox_view(root: &std::path::Path, restarted: bool) {
    use jueony_editor_native::{ReplaceBodyObjectText, workspaces::WorkspaceCommand};
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let mut editor = jueony_editor_native::open();
    if !restarted {
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "같은 글상자 보기 검사" }).unwrap();
        let hwpx = twin_text_box_fixture();
        let version = editor.open_document(&hwpx).unwrap();
        std::fs::write(root.join("twin.hwp"), editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
        std::fs::write(root.join("twin.hwpx"), hwpx).unwrap();
    }
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let path = root.join(format!("twin.{ext}"));
        let bytes = std::fs::read(&path).unwrap();
        state.open_document_path(hwnd, path.clone());
        assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
        let [first, second] = {
            let preview = state.preview.borrow();
            let page = preview.page().unwrap();
            assert_eq!(page.index, 0);
            let [first, second] = page.text_boxes.as_slice() else { panic!("{ext}: expected two direct text boxes: {:?}", page.text_boxes) };
            [*first, *second]
        };
        assert_ne!(first.owner, second.owner);
        assert!(first.restorable_selection && second.restorable_selection);
        assert_ne!(first.bounds, second.bounds);
        let select = |item: jueony_editor_native::PageTextBox, text: &str| {
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            click(hwnd, point_for_bounds(&window, item.bounds).0);
            let preview = state.preview.borrow();
            assert_eq!(preview.page().unwrap().index, 0);
            let captured = preview.selected_text_box_for_edit().unwrap();
            assert_eq!((captured.owner(), captured.original.as_str()), (item.owner, text));
            assert!(preview.text_box_view_matches(&captured));
        };
        let before = state.preview.borrow().page_with_version().unwrap().0;
        select(second, "가😀다");
        assert_eq!(textbox_p_range(&window, (!restarted).then_some((3, 0)), !restarted), (3, 0));
        select(first, "가😀다");
        assert_eq!(textbox_p_range(&window, None, false), (0, 0));
        select(second, "가😀다");
        assert_eq!(textbox_p_range(&window, None, false), (3, 0));
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        if restarted {
            let copy = root.join(format!("copy.{ext}"));
            std::fs::write(&copy, &bytes).unwrap();
            state.open_document_path(hwnd, copy.clone());
            select(second, "가😀다");
            assert_eq!(textbox_p_range(&window, None, false), (0, 0));
            assert_eq!(std::fs::read(copy).unwrap(), bytes);

            let version = editor.open_document(&bytes).unwrap();
            let changed_version = editor.replace_body_object_text(ReplaceBodyObjectText {
                version, owner: first.owner, story: BodyObjectStory::TextBox, paragraph: 0,
                bytes: 0.."가".len(), replacement: "나",
            }).unwrap();
            assert_eq!(editor.body_object_text(changed_version, second.owner, BodyObjectStory::TextBox, 0), Ok("가😀다"));
            let changed = editor.encode_document(changed_version, format).unwrap();
            assert_ne!(changed, bytes);
            std::fs::write(&path, &changed).unwrap();
            state.open_document_path(hwnd, path.clone());
            select(second, "가😀다");
            assert_eq!(textbox_p_range(&window, None, false), (0, 0));
            assert_eq!(std::fs::read(&path).unwrap(), changed);
            eprintln!("{ext}: second direct text box restored; equal-text owner, file copy, and changed disk fingerprint rejected the range");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

fn twin_text_box_fixture() -> Vec<u8> {
    rewrite_object_stories_section(|mut xml| {
        let document = roxmltree::Document::parse(&xml).unwrap();
        let rectangle = document.descendants().find(|node| node.tag_name().name() == "rect").unwrap();
        let paragraph = rectangle.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
        let rectangle = xml[rectangle.range()].replace("2112105172", "2112105173")
            .replace("1038363349", "1038363350");
        let duplicate = format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0">{rectangle}<hp:t></hp:t></hp:run></hp:p>"#);
        xml.insert_str(paragraph.range().end, &duplicate);
        xml
    })
}

const DRAFT_BOX_ROOT: &str = "JUEONY_G091_SYNTHETIC_ROOT";
const DRAFT_BOX_PROBE: &str = "window::window_tabs_test::window_table_caption_test::draft_text_box_restart_probe";
const DRAFT_BOX_TEXT: &str = "새😀글";
const DRAFT_BOX_BODY: &str = "미저장 본문 ";
const DRAFT_BOX_TWIN: &str = "JUEONY_G091_TWIN";

#[path = "window_draft_chat_focus_test.rs"]
mod draft_chat_focus_test;

#[path = "window_story_draft_restart_test.rs"]
mod story_draft_restart_test;

#[test]
fn draft_text_box_roundtrips_only_the_verified_dirty_selection() {
    exercise_draft_text_box_process("0");
}

#[test]
fn g091_directly_formatted_rectangle_restores_edit_caret_after_restart() {
    exercise_draft_text_box_process("5");
}

#[test]
fn g091_rectangle_canvas_selection_returns_after_forced_restart() {
    exercise_draft_text_box_process("6");
}

#[test]
fn g091_rectangle_recovery_keeps_native_chat_transcript_focus_in_both_formats() {
    exercise_draft_text_box_process("7");
}

#[test]
fn g091_selected_rectangle_outline_is_scoped_to_focused_canvas_and_tab() {
    on_caption_desktop("g091_selected_rectangle_outline_is_scoped_to_focused_canvas_and_tab", || {
        use crate::render::rectangle_story_probe::take_selected_box;

        for (_, extension, fixture) in text_box_fixtures() {
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join(format!("selected.{extension}"));
            std::fs::write(&path, fixture).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            state.open_document_path(hwnd, path.clone());
            let tab = state.active_document_tab();
            let owner = select_text_box_for_view(&window);
            window.draw_initial_frame().unwrap();
            assert_eq!(take_selected_box(), Some(owner));

            unsafe { let _ = SetFocus(None); }
            assert_ne!(unsafe { GetFocus() }, hwnd);
            window.draw_initial_frame().unwrap();
            assert_eq!(take_selected_box(), None);

            assert_eq!(select_text_box_for_view(&window), owner);
            window.draw_initial_frame().unwrap();
            assert_eq!(take_selected_box(), Some(owner));
            let prior = state.preview.borrow().document_version();
            state.preview.borrow_mut().replace_all_search_matches("지", "합성 본문");
            assert_ne!(state.preview.borrow().document_version(), prior);
            window.draw_initial_frame().unwrap();
            assert_eq!(take_selected_box(), None);
            assert_eq!(select_text_box_for_view(&window), owner);
            assert!(state.create_document_tab(hwnd, None));
            assert_ne!(state.active_document_tab(), tab);
            unsafe { let _ = SetFocus(Some(hwnd)); }
            window.draw_initial_frame().unwrap();
            assert_eq!(take_selected_box(), None);
            assert_eq!(std::fs::read(path).unwrap(), fixture);
            drop(window);
            clear_quit();
        }
    });
}

#[test]
fn g091_drawn_rectangle_story_run_utf16_caret_roundtrip() {
    exercise_g091_drawn_rectangle_character::<'X', false, true>("g091_drawn_rectangle_story_run_utf16_caret_roundtrip");
}

#[path = "window_rectangle_f2_delete_test.rs"]
mod rectangle_f2_delete_test;

#[test]
fn g091_f2_caret_moves_across_emoji_before_korean_insertion_in_both_formats() {
    use crate::render::rectangle_story_probe::canvas_caret_bounds;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_F2;

    on_caption_desktop("g091_f2_caret_moves_across_emoji_before_korean_insertion_in_both_formats", || {
        for (format, ext, fixture) in text_box_fixtures() {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&source, fixture).unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            state.open_document_path(hwnd, source.clone());
            let owner = select_text_box_for_view(&window);
            let before = state.preview.borrow().document_version();
            let key = |key: u16| shortcut(state, hwnd, key, false, false);
            let character = |value: char| unsafe {
                SendMessageW(hwnd, WM_CHAR, Some(WPARAM(value as usize)), Some(LPARAM(1)));
            };
            let draw = |acp| {
                window.draw_initial_frame().unwrap();
                assert_eq!(state.rectangle_caret_acp.get(), acp, "{ext}: F2 caret ACP");
                let caret = canvas_caret_bounds().unwrap_or_else(|| panic!("{ext}: no drawn caret at ACP {acp}"));
                assert!(caret.left < caret.right && caret.top < caret.bottom);
                assert!(state.rectangle_caret_painted.get());
                caret
            };
            key(VK_F2.0);
            let first = draw(0);
            key(VK_LEFT.0);
            assert_eq!(state.rectangle_caret_acp.get(), 0);
            key(VK_RIGHT.0);
            let leading = draw(1);
            key(VK_RIGHT.0);
            let trailing = draw(3);
            key(VK_RIGHT.0);
            let end = draw(4);
            assert!(first.left < leading.left && leading.left < trailing.left && trailing.left < end.left);
            assert!((leading.top - trailing.top).abs() < 1.0);
            key(VK_RIGHT.0);
            assert_eq!(state.rectangle_caret_acp.get(), 4);
            key(VK_LEFT.0);
            assert_eq!(state.rectangle_caret_acp.get(), 3);
            assert!(!state.rectangle_caret_painted.get());
            character('한');
            assert_eq!(state.preview.borrow().document_version(), before, "{ext}: unpainted moved caret may not edit");
            let returned = draw(3);
            assert_eq!((returned.left, returned.top), (trailing.left, trailing.top));
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            if let Some(tsf) = state.tsf.borrow().as_ref() {
                let (viewport, carets) = tsf.geometry_snapshot();
                assert!(viewport.is_none() && carets.is_empty());
            }

            let original_file = scratch.path().join(format!("original.{ext}"));
            std::fs::rename(&source, &original_file).unwrap();
            std::fs::write(&source, fixture).unwrap();
            character('한');
            assert_eq!(state.preview.borrow().document_version(), before, "{ext}: replaced source accepted WM_CHAR");
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            assert_eq!(std::fs::read(&source).unwrap(), fixture);
            std::fs::remove_file(&source).unwrap();
            std::fs::rename(&original_file, &source).unwrap();
            draw(3);

            // Since cc4ffdee2 a second character would continue at the updated caret, so this
            // inserts exactly one syllable.
            character('한');
            let after = state.preview.borrow().document_version();
            assert_eq!(after.revision, before.revision + 1);
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀한다");
            key(VK_ESCAPE.0);
            assert!(state.rectangle_caret.get().is_none());
            let copy = scratch.path().join(format!("inserted.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut inspector = jueony_editor_native::open();
            let original = inspector.open_document(fixture).unwrap();
            let reopened = inspector.open_file(copy).unwrap();
            assert_eq!(state.preview.borrow().preferred_format(), format);
            assert_eq!(inspector.body_object_text(reopened, owner, BodyObjectStory::TextBox, 0), Ok("가😀한다"));
            assert_eq!(inspector.paragraph(reopened, owner.anchor), inspector.paragraph(original, owner.anchor));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(select_text_box_for_view(&window), owner);
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(source).unwrap(), fixture);
            println!("{ext}: F2 moved across the emoji and inserted one Korean syllable at the restored caret");
            drop(window);
            clear_quit();
        }
    });
}

#[test]
fn g091_drawn_rectangle_committed_hangul_wm_char_roundtrip() {
    exercise_g091_drawn_rectangle_character::<'한', false, false>("g091_drawn_rectangle_committed_hangul_wm_char_roundtrip");
}

#[test]
fn g091_rectangle_typed_utf16_commit_scope_roundtrip() {
    exercise_g091_drawn_rectangle_character::<'한', true, false>("g091_rectangle_typed_utf16_commit_scope_roundtrip");
}

/// Isolated proof for a future Rectangle-owned TSF store. The live TSF store
/// still publishes body and cell targets only.
struct RectangleCommitSnapshot {
    scope: crate::render::SelectedTextBoxFrame,
    workspace: Option<jueony_editor_native::workspaces::WorkspaceId>,
    workspace_revision: u64,
    paint: u64,
    caret_acp: usize,
    text: Vec<u16>,
}

impl RectangleCommitSnapshot {
    fn capture(state: &WindowState, hwnd: HWND, profile: &std::path::Path) -> Option<Self> {
        use crate::render::rectangle_story_probe;
        use jueony_editor_native::workspaces::WorkspaceStore;
        let scope = state.rectangle_caret_target(hwnd)?;
        if state.rectangle_caret.get() != Some(scope) || !state.rectangle_caret_painted.get() {
            return None;
        }
        let preview = state.preview.borrow();
        let capture = preview.selected_text_box_for_edit().ok()?;
        if capture.owner() != scope.owner || capture.paragraph_index() != 0 {
            return None;
        }
        let page = preview.page()?;
        let [item] = page.text_boxes.as_slice() else { return None; };
        let runs = item.story_runs?;
        let painted = page.text.get(runs.first..runs.first.checked_add(runs.count)?)?;
        let text: Vec<u16> = capture.original.encode_utf16().collect();
        if item.owner != scope.owner || text.len() != runs.utf16_len as usize
            || !painted.iter().flat_map(|run| run.text.encode_utf16()).eq(text.iter().copied())
        {
            return None;
        }
        let workspace = WorkspaceStore::open(profile).ok()?;
        Some(Self {
            scope,
            workspace: workspace.state().active_workspace(),
            workspace_revision: workspace.state().revision(),
            paint: rectangle_story_probe::frame(),
            caret_acp: 0,
            text,
        })
    }

    fn commit(
        &self, state: &WindowState, hwnd: HWND, profile: &std::path::Path, staged: &[u16],
    ) -> std::result::Result<bool, jueony_editor_native::DocumentError> {
        use jueony_editor_native::DocumentError;
        let current = Self::capture(state, hwnd, profile).ok_or(DocumentError::StaleVersion)?;
        if current.scope != self.scope || current.workspace != self.workspace
            || current.workspace_revision != self.workspace_revision || current.paint != self.paint
            || self.workspace.is_none() || current.caret_acp != self.caret_acp
            || self.caret_acp != 0 || current.text != self.text
        {
            return Err(DocumentError::StaleVersion);
        }
        let (unit, original) = staged.split_first().ok_or(DocumentError::InvalidRange)?;
        if original != self.text.as_slice() || !(0xac00..=0xd7a3).contains(unit) {
            return Err(DocumentError::InvalidRange);
        }
        let syllable = char::from_u32(u32::from(*unit)).ok_or(DocumentError::InvalidRange)?;
        state.preview.borrow_mut().insert_at_selected_text_box_start(self.scope.owner, syllable)
    }
}

fn exercise_g091_drawn_rectangle_character<const INPUT: char, const TYPED: bool, const CHECK_PAGE_BREAK: bool>(test: &'static str) {
    on_caption_desktop(test, || {
        use crate::render::{SelectedTextBoxFrame, rectangle_story_probe};
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

        for (_, extension, fixture) in text_box_fixtures() {
            let scratch = tempfile::tempdir().unwrap();
            let local = scratch.path().join("profile");
            let root = scratch.path().join("work");
            std::fs::create_dir(&local).unwrap();
            std::fs::create_dir(&root).unwrap();
            let profile = ProfileDirectory::from_local_app_data(&local, ProfileArea::Workspaces)
                .unwrap().ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&profile).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "G091 합성 업무" }).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let policy = WorkspaceMutations::for_workspace(
                workspaces.state().workspace(workspace).unwrap().work_root().unwrap(), &profile, workspace,
            ).unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(local));
            assert_eq!(ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap(), profile);
            let source = root.join(format!("rectangle.{extension}"));
            std::fs::write(&source, fixture).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            state.open_document_path(hwnd, source.clone());
            let owner = select_text_box_for_view(&window);
            let (run, prefix, local, end, version) = {
                let preview = window.state.preview.borrow();
                let capture = preview.selected_text_box_for_edit().unwrap();
                assert_eq!(capture.owner(), owner);
                assert_eq!(capture.original, "가😀다");
                let page = preview.page().unwrap();
                let [textbox] = page.text_boxes.as_slice() else { panic!("expected one Rectangle") };
                assert_eq!(textbox.owner, owner);
                let proof = textbox.story_runs.expect("typed direct Rectangle run projection");
                let mut text = String::new();
                let mut emoji = None;
                for (index, run) in page.text[proof.first..proof.first + proof.count].iter().enumerate() {
                    if let Some(byte) = run.text.find('😀') {
                        let local = u32::try_from(run.text[..byte].encode_utf16().count()).unwrap();
                        assert!(emoji.replace((proof.first + index, text.encode_utf16().count() as u32, local)).is_none());
                    }
                    text.push_str(&run.text);
                }
                assert_eq!(text, capture.original);
                assert_eq!(proof.utf16_len as usize, text.encode_utf16().count());
                let (run, prefix, local) = emoji.expect("visible emoji run");
                (run, prefix, local, local + 2, preview.document_version())
            };
            assert_eq!(unsafe { GetFocus() }, hwnd);
            let scope = SelectedTextBoxFrame { owner, version, tab: state.active_document_tab() };
            rectangle_story_probe::request(scope, rectangle_story_probe::frame() + 1, run, local..end);
            window.draw_initial_frame().unwrap();
            let [leading, trailing] = rectangle_story_probe::take().expect("painted emoji caret roundtrip");
            assert_eq!((prefix + leading.utf16, prefix + trailing.utf16), (1, 3));
            assert!(leading.client_pixel.0 < trailing.client_pixel.0);
            assert!(leading.caret.left < trailing.caret.left && leading.caret.top == trailing.caret.top);
            let preview = window.state.preview.borrow();
            assert_eq!(preview.document_version(), version);
            assert_eq!(preview.selected_text_box_for_edit().unwrap().owner(), owner);
            drop(preview);

            use windows::Win32::UI::Input::KeyboardAndMouse::VK_F2;
            let key = |key: u16| unsafe {
                SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(key.into())), Some(LPARAM(1)))
            };
            let draw_caret = |expected| {
                window.draw_initial_frame().unwrap();
                assert_eq!(rectangle_story_probe::canvas_caret_drawn(), expected);
            };
            key(VK_F2.0);
            draw_caret(true);
            if TYPED {
                let rectangle = RectangleCommitSnapshot::capture(state, hwnd, &profile).expect("painted F2 target");
                let preview = state.preview.borrow();
                let body = preview.tsf_text_snapshot().unwrap();
                assert!(matches!(body.paragraph, jueony_editor_native::DocumentSourceLocation::Body(_)));
                assert_eq!(body.version, rectangle.scope.version);
                assert_eq!(rectangle.caret_acp, 0);
                assert_eq!(rectangle.text, "가😀다".encode_utf16().collect::<Vec<_>>());
                assert!(!body.text.encode_utf16().eq(rectangle.text.iter().copied()));
                let tsf = state.tsf.borrow();
                let tsf = tsf.as_ref().unwrap();
                assert!(tsf.matches_published_text(body), "live TSF still owns the body projection");
                let (viewport, carets) = tsf.geometry_snapshot();
                assert!(viewport.is_none() && carets.is_empty(), "F2 must not publish body geometry");
                let service = tsf.scripted_composition().unwrap();
                assert!(!service.start().unwrap(), "F2 does not own a TSF composition target");
                for _ in 0..2 {
                    // The test service grants itself a lock to exercise the COM write gate.
                    let error = service.set_text(0, 0, "한").unwrap_err();
                    assert_eq!(error.code(), windows::Win32::UI::TextServices::TS_E_NOLOCK);
                }
                service.end().unwrap();
                assert!(tsf.document_change_ready(), "a late end must not arm a commit");
                assert!(tsf.matches_published_text(body));
                drop(preview);
                assert!(state.drain_tsf(hwnd, false));
                assert_eq!(state.preview.borrow().document_version(), version);
                assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            }
            let code_unit = |value: usize| unsafe {
                SendMessageW(hwnd, WM_CHAR, Some(WPARAM(value)), Some(LPARAM(1)))
            };
            let character = |value: char| code_unit(value as usize);
            for invalid in [0xd83d, 0xde00, 0x1_0000, 0x1100, 0xd7a4] {
                code_unit(invalid);
                assert_eq!(state.preview.borrow().document_version(), version);
            }
            character('!');
            assert_eq!(state.preview.borrow().document_version(), version);
            if TYPED {
                let borrowed_session = state.tsf.borrow_mut();
                key(VK_ESCAPE.0);
                assert!(state.rectangle_caret.get().is_none());
                let service = borrowed_session.as_ref().unwrap().scripted_composition().unwrap();
                assert!(service.start().unwrap(), "Escape must release the fence while the session is borrowed");
                service.end().unwrap();
                drop(borrowed_session);
                assert!(state.drain_tsf(hwnd, false));
                assert_eq!(state.preview.borrow().document_version(), version);
            } else {
                key(VK_ESCAPE.0);
            }
            draw_caret(false);
            let wrong_owner = BodyObjectAddress { control: owner.control + 1, ..owner };
            state.rectangle_caret.set(Some(SelectedTextBoxFrame { owner: wrong_owner, ..scope }));
            draw_caret(false);
            character(INPUT);
            assert_eq!(state.preview.borrow().document_version(), version);
            key(VK_ESCAPE.0);
            key(VK_F2.0);
            draw_caret(true);

            let assert_rejected = |scope, frame| {
                rectangle_story_probe::request(scope, frame, run, local..end);
                window.draw_initial_frame().unwrap();
                assert!(rectangle_story_probe::take().is_none());
            };
            assert_rejected(scope, rectangle_story_probe::frame());
            state.preview.borrow_mut().replace_all_search_matches("지", "합성 본문");
            assert_ne!(state.preview.borrow().document_version(), scope.version);
            assert_eq!(select_text_box_for_view(&window), owner);
            assert_rejected(scope, rectangle_story_probe::frame() + 1);
            assert!(!rectangle_story_probe::canvas_caret_drawn());
            let revised = state.preview.borrow().document_version();
            character(INPUT);
            assert_eq!(state.preview.borrow().document_version(), revised);
            key(VK_ESCAPE.0);
            key(VK_F2.0);
            draw_caret(true);
            assert!(state.create_document_tab(hwnd, Some(source.clone())));
            assert_ne!(state.active_document_tab(), scope.tab);
            assert_eq!(select_text_box_for_view(&window), owner);
            let wrong_tab = SelectedTextBoxFrame { version: state.preview.borrow().document_version(), ..scope };
            assert_rejected(wrong_tab, rectangle_story_probe::frame() + 1);
            let current = SelectedTextBoxFrame { tab: state.active_document_tab(), ..wrong_tab };
            rectangle_story_probe::request(current, rectangle_story_probe::frame() + 1, run, local..end);
            window.draw_initial_frame().unwrap();
            assert!(rectangle_story_probe::take().is_some());
            assert!(!rectangle_story_probe::canvas_caret_drawn());

            state.rectangle_caret.set(Some(wrong_tab));
            character(INPUT);
            assert_eq!(state.preview.borrow().document_version(), current.version);
            key(VK_ESCAPE.0);
            key(VK_F2.0);
            draw_caret(true);
            policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
            character(INPUT);
            {
                let preview = state.preview.borrow();
                assert_eq!(preview.document_version(), current.version);
                assert_eq!(preview.selected_text_box_for_edit().unwrap().original, "가😀다");
                // c7a544343 shares one refusal notice between typing and deleting at the caret.
                assert_eq!(preview.notice(), Some("글상자 문구를 변경할 수 없습니다."));
                assert!(!preview.has_unsaved_changes());
            }
            assert_eq!(std::fs::read(&source).unwrap(), fixture);
            key(VK_ESCAPE.0);
            policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().document_version(), current.version);
            assert_eq!(select_text_box_for_view(&window), owner);
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap(), "body composition starts before F2");
            key(VK_F2.0);
            assert!(state.rectangle_caret.get().is_none(), "composition prevents entering F2");
            draw_caret(false);
            assert_eq!(state.preview.borrow().document_version(), current.version);
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            service.end().unwrap();
            assert!(state.drain_tsf(hwnd, false));
            key(VK_F2.0);
            character(INPUT); // F2 has invalidated the canvas, but this mode has not painted yet.
            assert_eq!(state.preview.borrow().document_version(), current.version);
            draw_caret(true);
            assert!(!service.start().unwrap(), "F2 rejects the body composition callback");
            for _ in 0..2 {
                assert_eq!(service.set_text(0, 0, "한").unwrap_err().code(),
                    windows::Win32::UI::TextServices::TS_E_NOLOCK);
            }
            service.end().unwrap();
            assert!(state.tsf.borrow().as_ref().unwrap().document_change_ready());
            assert!(state.drain_tsf(hwnd, false));
            assert_eq!(state.preview.borrow().document_version(), current.version);
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            draw_caret(true);
            if TYPED {
                use jueony_editor_native::DocumentError;
                let snapshot = RectangleCommitSnapshot::capture(state, hwnd, &profile).unwrap();
                assert_eq!(snapshot.caret_acp, 0);
                assert_eq!(snapshot.scope.owner, owner);
                let staged: Vec<_> = format!("{INPUT}가😀다").encode_utf16().collect();
                let mut invalid = staged.clone();
                invalid[0] = 0xd800;
                assert_eq!(snapshot.commit(state, hwnd, &profile, &invalid), Err(DocumentError::InvalidRange));

                let mut wrong = RectangleCommitSnapshot::capture(state, hwnd, &profile).unwrap();
                wrong.scope.tab = scope.tab;
                assert_eq!(wrong.commit(state, hwnd, &profile, &staged), Err(DocumentError::StaleVersion));
                wrong.scope.tab = snapshot.scope.tab;
                wrong.scope.version = version;
                assert_ne!(wrong.scope.version, snapshot.scope.version);
                assert_eq!(wrong.commit(state, hwnd, &profile, &staged), Err(DocumentError::StaleVersion));
                wrong.scope.version = snapshot.scope.version;
                wrong.workspace_revision = wrong.workspace_revision.wrapping_add(1);
                assert_eq!(wrong.commit(state, hwnd, &profile, &staged), Err(DocumentError::StaleVersion));
                wrong.workspace_revision = snapshot.workspace_revision;
                wrong.workspace = None;
                assert_eq!(wrong.commit(state, hwnd, &profile, &staged), Err(DocumentError::StaleVersion));

                policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
                assert!(snapshot.commit(state, hwnd, &profile, &staged).is_err());
                assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
                policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
                draw_caret(true);
                assert_eq!(snapshot.commit(state, hwnd, &profile, &staged), Err(DocumentError::StaleVersion));
                assert_eq!(state.preview.borrow().document_version(), current.version);

                let snapshot = RectangleCommitSnapshot::capture(state, hwnd, &profile).unwrap();
                assert_eq!(snapshot.commit(state, hwnd, &profile, &staged), Ok(true));
                assert_eq!(snapshot.commit(state, hwnd, &profile, &staged), Err(DocumentError::StaleVersion));
            } else {
                if CHECK_PAGE_BREAK {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_RETURN};
                    let body_snapshot = || {
                        let preview = state.preview.borrow();
                        let body = preview.tsf_text_snapshot().unwrap();
                        assert!(matches!(body.paragraph, jueony_editor_native::DocumentSourceLocation::Body(_)));
                        (body.paragraph, body.text.to_owned(), body.caret, body.anchor)
                    };
                    let body = body_snapshot();
                    let page_count = state.preview.borrow().page_count().unwrap();
                    assert!(state.rectangle_caret.get() == Some(current));
                    assert_eq!(unsafe { GetFocus() }, hwnd);

                    let mut saved = [0; 256];
                    unsafe { GetKeyboardState(&mut saved).unwrap() };
                    let mut keys = saved;
                    keys[VK_CONTROL.0 as usize] = 0x80;
                    keys[VK_SHIFT.0 as usize] = 0;
                    keys[VK_MENU.0 as usize] = 0;
                    unsafe { SetKeyboardState(&keys).unwrap() };
                    let recognized = page_break_shortcut(VK_RETURN.0);
                    window.dispatch_message(&MSG {
                        hwnd, message: WM_KEYDOWN, wParam: WPARAM(VK_RETURN.0.into()),
                        lParam: LPARAM(1), ..MSG::default()
                    });
                    unsafe { SetKeyboardState(&saved).unwrap() };
                    assert!(recognized, "keyboard state must present Ctrl+Enter");

                    draw_caret(true);
                    assert!(state.rectangle_caret.get() == Some(current));
                    assert_eq!(state.active_document_tab(), current.tab);
                    assert_eq!(body_snapshot(), body);
                    {
                        let preview = state.preview.borrow();
                        assert_eq!(preview.document_version(), current.version);
                        assert_eq!(preview.page_count().unwrap(), page_count);
                        let textbox = preview.selected_text_box_for_edit().unwrap();
                        assert_eq!(textbox.owner(), owner);
                        assert_eq!(textbox.original, "가😀다");
                    }
                    assert_eq!(std::fs::read(&source).unwrap(), fixture);
                }
                // Since cc4ffdee2 a second character continues at the updated caret by design, so
                // only one is sent.
                character(INPUT);
            }
            assert_eq!(state.preview.borrow().document_version().revision, current.version.revision + 1);
            let expected = format!("{INPUT}가😀다");
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, expected);
            key(VK_ESCAPE.0);
            window.draw_initial_frame().unwrap();
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let textbox = page.text_boxes.iter().find(|item| item.owner == owner).unwrap();
                let proof = textbox.story_runs.expect("repainted owned UTF-16 runs");
                assert_eq!(proof.utf16_len as usize, expected.encode_utf16().count());
                let displayed = page.text[proof.first..proof.first + proof.count]
                    .iter().map(|run| run.text.as_str()).collect::<String>();
                assert_eq!(displayed, expected);
            }

            let output = scratch.path().join(format!("inserted.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut editor = jueony_editor_native::open();
            let baseline = editor.open_document(fixture).unwrap();
            let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
            assert_eq!(editor.body_object_text(reopened, owner, BodyObjectStory::TextBox, 0), Ok(expected.as_str()));
            assert_eq!(editor.paragraph(reopened, owner.anchor), editor.paragraph(baseline, owner.anchor));
            if CHECK_PAGE_BREAK {
                assert_eq!(editor.page_layout(reopened, 0..1).unwrap().total_pages,
                    editor.page_layout(baseline, 0..1).unwrap().total_pages);
            }
            let table = editor.page_layout(baseline, 0..1).unwrap().pages[0].table_cells[0].table;
            let caption = editor.body_object_owners(baseline, table.anchor, BodyObjectStory::Caption).unwrap()[0];
            assert_eq!(editor.body_object_text(reopened, caption, BodyObjectStory::Caption, 1),
                editor.body_object_text(baseline, caption, BodyObjectStory::Caption, 1));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(select_text_box_for_view(&window), owner);
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, "가😀다");
            if CHECK_PAGE_BREAK {
                // The tab had no earlier edits. Only the character may add an Undo step.
                let restored = state.preview.borrow().document_version();
                command(hwnd, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().document_version(), restored);
            }
            assert_eq!(std::fs::read(source).unwrap(), fixture);
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
            clear_quit();
        }
    });
}

fn directly_formatted_draft_rectangle_fixture() -> Vec<u8> {
    rewrite_object_stories_section(|mut xml| {
        let start = xml.find("<hp:drawText ").unwrap();
        let end = start + xml[start..].find("</hp:drawText>").unwrap();
        let attribute = r#"charPrIDRef="0""#;
        let at = start + xml[start..end].find(attribute).unwrap();
        // Existing shape 5 is 16 pt and differs from the paragraph's default.
        xml.replace_range(at..at + attribute.len(), r#"charPrIDRef="5""#);
        xml
    })
}

#[test]
fn draft_twin_text_boxes_restore_only_the_verifiable_selected_owner() {
    exercise_draft_text_box_process("1");
}

#[test]
fn draft_second_page_text_box_survives_forced_restart() {
    exercise_draft_text_box_process("2");
}

#[test]
fn explicit_v4_third_page_text_box_survives_forced_restart() {
    exercise_draft_text_box_process("3");
}

#[test]
fn workspace_round_trip_between_v3_and_companion_preserves_only_fresh_selection() {
    exercise_draft_text_box_process("4");
}

fn exercise_draft_text_box_process(mode: &str) {
    let root = tempfile::tempdir().unwrap();
    for (_, ext, _) in text_box_fixtures() {
        let writer = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", DRAFT_BOX_WRITER, "--nocapture"])
            .env(DRAFT_BOX_ROOT, root.path()).env("JUEONY_G091_FORMAT", ext)
            .env(DRAFT_BOX_TWIN, mode)
            .env(DESKTOP_TEST_CHILD, "1")
            .spawn().unwrap();
        interrupt_after_view_publication(writer, &root.path().join(ext).join("ready"), "Rectangle view");
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", DRAFT_BOX_PROBE, "--nocapture"])
        .env(DRAFT_BOX_ROOT, root.path()).env(DRAFT_BOX_TWIN, mode).output().unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
    eprint!("{stderr}");
}

fn interrupt_after_view_publication(mut writer: std::process::Child, ready: &std::path::Path, label: &str) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(35);
    let published = loop {
        if let Some(status) = writer.try_wait().unwrap() {
            panic!("{label} writer exited before interruption: {status}");
        }
        if std::fs::read(ready).ok().as_deref() == Some(&writer.id().to_le_bytes()) {
            break true;
        }
        if std::time::Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    writer.kill().unwrap();
    assert!(!writer.wait().unwrap().success());
    assert!(published, "{label} writer did not finish publication");
}

const DRAFT_BOX_WRITER: &str = "window::window_tabs_test::window_table_caption_test::draft_text_box_crash_writer";

#[test]
fn draft_text_box_crash_writer() {
    if std::env::var_os(DRAFT_BOX_ROOT).is_none() { return; }
    on_caption_desktop(DRAFT_BOX_WRITER, || {
        use jueony_editor_native::DraftRecovery;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use sha2::{Digest, Sha256};
        let root = PathBuf::from(std::env::var_os(DRAFT_BOX_ROOT).unwrap());
        let requested = std::env::var("JUEONY_G091_FORMAT").unwrap();
        let (format, ext, original) = text_box_fixtures().into_iter()
            .find(|(_, ext, _)| *ext == requested).unwrap();
        let mode = std::env::var(DRAFT_BOX_TWIN).unwrap();
        let twin = mode == "1";
        let formatted = mode == "5";
        let changes_workspace = mode == "4";
        let v4 = mode == "3" || changes_workspace;
        let later = mode == "2" || v4;
        let page = if v4 { 2 } else { 1 };
        let bytes = if twin || later || formatted {
            let mut editor = jueony_editor_native::open();
            let fixture = if formatted { directly_formatted_draft_rectangle_fixture() }
                else if v4 { third_page_text_box_fixture() } else if later { second_page_text_box_fixture() } else { twin_text_box_fixture() };
            let version = editor.open_document(&fixture).unwrap();
            editor.encode_document(version, format).unwrap()
        } else {
            original.to_vec()
        };
        let profile_root = root.join(ext);
        std::fs::create_dir(&profile_root).unwrap();
        let profile = ProfileDirectory::from_local_app_data(&profile_root, ProfileArea::Recovery).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "글상자 복구 업무" }).unwrap();
        let location = profile.clone().scope_recovery().unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mut source = profile_root.join(format!("{}.{ext}", if changes_workspace { "earlier" } else { "source" }));
        std::fs::write(&source, &bytes).unwrap();
        window.state.open_document_path(hwnd, source.clone());
        {
            let mut preview = window.state.preview.borrow_mut();
            preview.replace_all_search_matches("지", "미저장 본문");
            assert!(preview.has_unsaved_changes());
        }
        let edit = |range| crate::window::window_footnote_test::drive_edited_story_selection(&window, DRAFT_BOX_TEXT, range, || {
            assert!(window.state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
        });
        let owner = if later {
            for _ in 0..page { command(hwnd, MenuCommand::NextPage); }
            assert_eq!(window.state.preview.borrow().page().unwrap().index, page);
            select_text_box_for_view(&window)
        } else if twin {
            let [first, second] = {
                let preview = window.state.preview.borrow();
                let [first, second] = preview.page().unwrap().text_boxes.as_slice() else { panic!("two draft text boxes") };
                [*first, *second]
            };
            assert_ne!(first.owner, second.owner);
            assert!(first.restorable_selection && second.restorable_selection);
            select_text_box_item(&window, first);
            assert_eq!(edit((0, 3)), (0, 3));
            let second_owner = select_text_box_item(&window, second);
            let preview = window.state.preview.borrow();
            assert!(preview.recovery_snapshot(preview.dirty_version().unwrap()).unwrap().text_box_selection().is_none());
            second_owner
        } else {
            select_text_box_for_view(&window)
        };
        let range = if formatted { (3, 3) } else if ext == "hwp" { (3, 0) } else { (0, 3) };
        assert_eq!(edit(range), range);
        if twin {
            let [first, second] = {
                let preview = window.state.preview.borrow();
                let [first, second] = preview.page().unwrap().text_boxes.as_slice() else { panic!("two edited draft text boxes") };
                [*first, *second]
            };
            select_text_box_item(&window, first);
            {
                let preview = window.state.preview.borrow();
                let sibling = preview.selected_text_box_for_edit().unwrap();
                assert_eq!(sibling.original, DRAFT_BOX_TEXT);
                assert!(preview.draft_text_box_range(&sibling).is_none());
                assert!(preview.recovery_snapshot(preview.dirty_version().unwrap()).unwrap().text_box_selection().is_none());
            }
            assert_eq!(select_text_box_item(&window, second), owner);
        }
        let preview = window.state.preview.borrow();
        let selection = preview.selected_text_box_for_edit().unwrap();
        assert_eq!(selection.owner(), owner);
        assert_eq!(selection.original, DRAFT_BOX_TEXT);
        let dirty = preview.dirty_version().unwrap();
        let snapshot = preview.recovery_snapshot(dirty).unwrap();
        if v4 {
            assert!(snapshot.text_box_selection().is_none());
        } else {
            assert_eq!(snapshot.text_box_selection().unwrap().owner(), owner);
        }
        drop(preview);
        let location_path = location.ensure().unwrap();
        let store = DraftRecovery::open(&location_path).unwrap();
        window.state.start_recovery_timer(hwnd, location.clone());
        if changes_workspace {
            let original_workspace = workspaces.state().active_workspace().unwrap();
            let other = workspaces.state().workspaces().iter()
                .find(|workspace| workspace.id() != original_workspace).unwrap().id();
            let workspace_dir = workspaces.directory().to_owned();
            window.state.recovery.borrow_mut().as_mut().unwrap().after_v3 = Some(Box::new(move || {
                let mut workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: original_workspace }).unwrap();
            }));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
            while !window.state.recovery.borrow().as_ref().unwrap().has_published(dirty) {
                unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(RECOVERY_TIMER)), None) };
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            let [old_id] = store.drafts().unwrap().try_into().unwrap();
            let old = store.read(&old_id).unwrap().unwrap();
            assert!(old.has_verified_integrity_envelope());
            assert!(old.captured_text_box_selection().is_none());
            assert_eq!(std::fs::read(&source).unwrap(), bytes);
            source = profile_root.join(format!("source.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            window.state.open_document_path(hwnd, source.clone());
            window.state.preview.borrow_mut().replace_all_search_matches("지", "미저장 본문");
            for _ in 0..page { command(hwnd, MenuCommand::NextPage); }
            assert_eq!(select_text_box_for_view(&window), owner);
            assert_eq!(edit(range), range);
            window.state.start_recovery_timer(hwnd, profile.clone().scope_recovery().unwrap());
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        let id = loop {
            unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(RECOVERY_TIMER)), None) };
            if let Some(id) = store.drafts().unwrap().into_iter().find(|id|
                !v4 || store.read(id).unwrap().unwrap().captured_text_box_selection().is_some())
            {
                break id;
            }
            assert!(std::time::Instant::now() < deadline, "dirty textbox was not published");
            std::thread::sleep(std::time::Duration::from_millis(25));
        };
        let stored = store.read(&id).unwrap().unwrap();
        assert_eq!(stored.text_box_selection(), snapshot.text_box_selection());
        let origin = stored.source_origin().expect("the published draft has a verified bound source");
        let initial_origin = snapshot.source_origin().expect("the original bound source was verified");
        if changes_workspace {
            assert_ne!(origin, initial_origin, "a different source entry cannot inherit the earlier draft origin");
        } else {
            assert_eq!(origin, initial_origin);
        }
        let metadata = stored.metadata().unwrap();
        assert_eq!(metadata.workspace_id, Some(workspaces.state().active_workspace().unwrap().get()));
        assert_eq!(metadata.display_name, format!("source.{ext}"));
        assert!(metadata.dirty && metadata.captured_at_ms > 0);
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        if twin || later || formatted {
            std::fs::write(profile_root.join("source.sha256"), Sha256::digest(&bytes)).unwrap();
        }
        let entry = std::fs::read_dir(location_path).unwrap().map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "snapshot")).unwrap();
        // A draft of a saved document records its verified origin and the original's identity.
        assert_eq!(&std::fs::read(entry).unwrap()[8..10], &jueony_editor_native::SCOPED_DRAFT_SCHEMA.to_le_bytes());
        std::fs::write(profile_root.join("ready"), std::process::id().to_le_bytes()).unwrap();
        loop { std::thread::park(); }
    });
}

#[test]
fn draft_text_box_restart_probe() {
    if std::env::var_os(DRAFT_BOX_ROOT).is_none() { return; }
    on_caption_desktop(DRAFT_BOX_PROBE, || {
        use jueony_editor_native::{DraftRecovery, DraftSnapshot, DraftTextBoxSelection};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use sha2::{Digest, Sha256};
        unsafe extern "system" fn accept(owner: HWND, _: u32, timer: usize, _: u32) {
            if let Some((dialog, button)) = crate::window::recovery_process_test::find_recovery_yes(owner, std::process::id()) {
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), Some(LPARAM(button.0 as isize)));
                }
            }
        }
        let root = PathBuf::from(std::env::var_os(DRAFT_BOX_ROOT).unwrap());
        let mode = std::env::var(DRAFT_BOX_TWIN).unwrap();
        let canvas_only = mode == "6";
        let chat_focused = mode == "7";
        let twin = mode == "1";
        let formatted = mode == "5";
        let changes_workspace = mode == "4";
        let v4 = mode == "3" || changes_workspace;
        let later = mode == "2" || v4;
        let page = if v4 { 2 } else { 1 };
        for (format, ext, bytes) in text_box_fixtures() {
            let profile_root = root.join(ext);
            let profile = ProfileDirectory::from_local_app_data(&profile_root, ProfileArea::Recovery).unwrap();
            let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            if chat_focused {
                // Chat commands resolve their workspace through the current-user profile.
                crate::profile_directory::MACRO_TEST_PROFILE.set(Some(profile_root.clone()));
                assert_eq!(ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap(), workspace_dir);
            }
            let mut workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
            let selection_workspace = workspaces.state().active_workspace().unwrap();
            let location = profile.clone().scope_recovery().unwrap();
            let store = DraftRecovery::open(&location.ensure().unwrap()).unwrap();
            let ids = store.drafts().unwrap();
            assert_eq!(ids.len(), if changes_workspace { 2 } else { 1 });
            let id = ids[0].clone();
            let snapshot = store.read(&id).unwrap().unwrap();
            assert!(snapshot.has_verified_integrity_envelope());
            let owner = if v4 {
                let (recorded, selection) = snapshot.captured_text_box_selection().unwrap();
                assert_eq!(recorded, page);
                selection.owner()
            } else {
                snapshot.text_box_selection().unwrap().owner()
            };
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let chat = chat_focused.then(|| draft_chat_focus_test::RecoveryChatFocus::focus(&window, &profile));
            if canvas_only {
                unsafe {
                    let _ = SetActiveWindow(hwnd);
                    let _ = SetFocus(Some(hwnd));
                }
                assert_eq!(unsafe { GetFocus() }, hwnd);
            }
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x391, 25, Some(accept)) }, 0);
            state.restore_on_startup_with(hwnd, Ok(location));
            let _ = unsafe { KillTimer(Some(hwnd), 0x391) };
            assert!(state.preview.borrow().has_unsaved_changes());
            assert!(state.preview.borrow().file_path().is_none());
            assert_eq!(state.preview.borrow().preferred_format(), format);
            let selection = state.preview.borrow().selected_text_box_for_edit().unwrap();
            assert_eq!(selection.owner(), owner);
            assert_eq!(selection.original, DRAFT_BOX_TEXT);
            if let Some(chat) = chat {
                let snapshot = || {
                    let preview = state.preview.borrow();
                    (preview.document_version(), preview.body_insertion().ok(), preview.page().unwrap().clone())
                };
                let before = snapshot();
                chat.assert_preserved_then_return_to_canvas(&window, owner);
                assert_eq!(snapshot(), before);
                println!("{ext}: recovery retained transcript focus and selection before returning to the Rectangle");
            }
            if canvas_only {
                // The recovery prompt has closed; no story EDIT dialog has been opened
                // in this process. Check the restored object and actual canvas input.
                assert_eq!(unsafe { GetFocus() }, hwnd);
                let (item, body_bounds, version) = {
                    let preview = state.preview.borrow();
                    let page = preview.page().unwrap();
                    assert_eq!(page.index, 0);
                    let [item] = page.text_boxes.as_slice() else { panic!("expected one recovered Rectangle") };
                    assert!(item.restorable_selection && item.owner == owner);
                    let body_bounds = page.text.iter().find(|run| run.text.contains(DRAFT_BOX_BODY.trim()))
                        .expect("recovered body text on canvas").bounds;
                    (*item, body_bounds, preview.document_version())
                };
                click(hwnd, point_for_bounds(&window, body_bounds).0);
                assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
                assert_eq!(select_text_box_item(&window, item), owner);
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert_eq!(state.preview.borrow().document_version(), version);
                assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().original, DRAFT_BOX_TEXT);
                let source = profile_root.join(format!("source.{ext}"));
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                assert_eq!(store.drafts().unwrap(), [id]);
                eprintln!("{ext}: recovered Rectangle selection, canvas focus and pointer reselection; no story dialog reopened");
                drop(window);
                clear_quit();
                continue;
            }
            if later {
                let preview = state.preview.borrow();
                assert_eq!(preview.page().unwrap().index, page);
                let caret = preview.paragraph_snapshot().unwrap();
                assert_eq!((caret.paragraph, caret.caret, caret.text),
                    (Paragraph { index: owner.anchor.index + 1, ..owner.anchor }, 0, "다음 쪽 본문"));
            }
            let range = if formatted { (3, 3) } else if ext == "hwp" { (3, 0) } else { (0, 3) };
            unsafe { let _ = SetFocus(Some(hwnd)); }
            if formatted {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let [text_box] = page.text_boxes.as_slice() else { panic!("expected one direct root Rectangle"); };
                assert_eq!(text_box.owner, owner);
                let run = page.text.iter().find(|run| run.text.contains('새')
                    && run.bounds.x >= text_box.bounds.x && run.bounds.y >= text_box.bounds.y
                    && run.bounds.x < text_box.bounds.x + text_box.bounds.width
                    && run.bounds.y < text_box.bounds.y + text_box.bounds.height).expect("edited Rectangle run");
                assert!((run.font_size - 1600.0 / 75.0).abs() < 0.01, "direct size changed: {run:?}");
                drop(preview);
                crate::window::window_footnote_test::check_restored_story_caret_rect(&window, range.1, || {
                    assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
                });
            } else {
                assert_eq!(textbox_p_range(&window, None, false), range);
            }
            if changes_workspace {
                let previous = store.read(&ids[1]).unwrap().unwrap();
                assert_eq!(previous.metadata().unwrap().display_name, format!("earlier.{ext}"));
                assert!(previous.captured_text_box_selection().is_none());
                let mut editor = jueony_editor_native::open();
                let version = previous.restore(&mut editor).unwrap();
                assert_eq!(editor.find_body_text(version, DRAFT_BOX_BODY.trim()).unwrap().ranges.len(), 1);
                state.preview.borrow_mut().restore_untitled(&previous).unwrap();
                assert_eq!(state.preview.borrow().page().unwrap().index, 0);
                assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
                assert_eq!(Sha256::digest(std::fs::read(profile_root.join(format!("earlier.{ext}"))).unwrap()).as_slice(),
                    std::fs::read(profile_root.join("source.sha256")).unwrap());
                state.preview.borrow_mut().restore_untitled(&snapshot).unwrap();
            }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
            assert_eq!(textbox_p_range(&window, None, false), range);

            let source = profile_root.join(format!("source.{ext}"));
            if chat_focused {
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                assert_eq!(store.drafts().unwrap(), [id]);
                drop(window);
                clear_quit();
                crate::profile_directory::MACRO_TEST_PROFILE.set(None);
                continue;
            }
            if later {
                assert_eq!(Sha256::digest(std::fs::read(&source).unwrap()).as_slice(),
                    std::fs::read(profile_root.join("source.sha256")).unwrap());
                let mut editor = jueony_editor_native::open();
                let version = snapshot.restore(&mut editor).unwrap();
                assert_eq!(editor.find_body_text(version, DRAFT_BOX_BODY.trim()).unwrap().ranges.len(), 1);
                state.open_document_path(hwnd, source);
                for _ in 0..page { command(hwnd, MenuCommand::NextPage); }
                assert_eq!(select_text_box_for_view(&window), owner);
                assert_eq!(textbox_p_range(&window, None, false), (0, 0));
                if v4 {
                    let original_dir = profile.clone().scope_recovery().unwrap().ensure().unwrap();
                    let foreign_id = workspaces.state().workspaces().iter()
                        .find(|workspace| workspace.id() != selection_workspace).unwrap().id();
                    workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign_id }).unwrap();
                    let foreign_dir = profile.clone().scope_recovery().unwrap().ensure().unwrap();
                    let primary = std::fs::read_dir(&original_dir).unwrap().map(|entry| entry.unwrap().path())
                        .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")
                            && path.with_extension("selection-v4").is_file()).unwrap();
                    let companion = primary.with_extension("selection-v4");
                    let copied = foreign_dir.join(primary.file_name().unwrap());
                    std::fs::copy(&primary, &copied).unwrap();
                    std::fs::copy(&companion, foreign_dir.join(companion.file_name().unwrap())).unwrap();
                    let foreign = DraftRecovery::open(&foreign_dir).unwrap();
                    let foreign_snapshot = foreign.read(&id).unwrap().unwrap();
                    assert!(foreign_snapshot.captured_text_box_selection().is_none());
                    state.preview.borrow_mut().restore_untitled(&foreign_snapshot).unwrap();
                    assert_eq!(state.preview.borrow().page().unwrap().index, 0);
                    assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
                    std::fs::remove_file(copied).unwrap();
                    assert!(foreign.drafts().unwrap().is_empty());
                }
                eprintln!("{ext}: {} recovered owner, caret, and modal range on page {}; original SHA-256 unchanged",
                    if v4 { "v4" } else { "v3" }, page + 1);
                drop(window);
                clear_quit();
                continue;
            }
            state.open_document_path(hwnd, source.clone());
            if twin {
                let [first, second] = {
                    let preview = state.preview.borrow();
                    let [first, second] = preview.page().unwrap().text_boxes.as_slice() else { panic!("two source text boxes") };
                    [*first, *second]
                };
                assert_eq!(select_text_box_item(&window, second), owner);
                let location_path = profile.clone().scope_recovery().unwrap().ensure().unwrap();
                assert_recovery_rejects_swapped_owner(&store, &id, &location_path, first.owner);
                assert_eq!(Sha256::digest(std::fs::read(&source).unwrap()).as_slice(),
                    std::fs::read(profile_root.join("source.sha256")).unwrap());
            } else {
                assert_eq!(select_text_box_for_view(&window), owner);
                if formatted {
                    assert_eq!(Sha256::digest(std::fs::read(source).unwrap()).as_slice(),
                        std::fs::read(profile_root.join("source.sha256")).unwrap());
                } else {
                    assert_eq!(std::fs::read(source).unwrap(), bytes);
                }
            }
            assert_eq!(textbox_p_range(&window, None, false), (0, 0));

            let mut editor = jueony_editor_native::open();
            let version = snapshot.restore(&mut editor).unwrap();
            assert!(editor.find_body_text(version, DRAFT_BOX_BODY.trim()).unwrap().ranges.len() == 1);
            let wrong = BodyObjectAddress { control: owner.control + 1, ..owner };
            let wrong_range = DraftTextBoxSelection::capture(wrong, DRAFT_BOX_TEXT, (0, 0)).unwrap();
            let other = DraftSnapshot::capture(&editor, version, format).unwrap().with_text_box_selection(Some(wrong_range));
            let foreign_id = workspaces.state().workspaces().iter().find(|workspace| workspace.id() != selection_workspace).unwrap().id();
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign_id }).unwrap();
            let foreign = profile.scope_recovery().unwrap();
            let foreign_store = DraftRecovery::open(&foreign.ensure().unwrap()).unwrap();
            assert!(foreign_store.read(&id).unwrap().is_none());
            if twin {
                let mut metadata = snapshot.metadata().unwrap().clone();
                metadata.workspace_id = Some(foreign_id.get());
                assert_eq!(metadata.display_name, format!("source.{ext}"));
                let same_name = DraftSnapshot::capture(&editor, version, format).unwrap().with_metadata(metadata);
                let foreign_entry = foreign_store.publish(None, &same_name).unwrap();
                let foreign_snapshot = foreign_store.read(&foreign_entry).unwrap().unwrap();
                assert_eq!(foreign_snapshot.metadata().unwrap().display_name, snapshot.metadata().unwrap().display_name);
                state.preview.borrow_mut().restore_untitled(&foreign_snapshot).unwrap();
                assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
                assert!(state.preview.borrow().has_unsaved_changes());
                let range = snapshot.text_box_selection();
                let rewritten = snapshot.with_text_box_selection(range);
                assert!(!rewritten.has_verified_integrity_envelope());
                state.preview.borrow_mut().restore_untitled(&rewritten).unwrap();
                assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            }
            let other_id = foreign_store.publish(None, &other).unwrap();
            state.preview.borrow_mut().restore_untitled(&foreign_store.read(&other_id).unwrap().unwrap()).unwrap();
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            assert!(state.preview.borrow().selected_rectangle().is_none());
            let rectangle = editor.open_document(include_bytes!("../tests/fixtures/basic-rectangle.hwpx")).unwrap();
            let encoded = editor.encode_document(rectangle, format).unwrap();
            let parsed = rhwp_wrap::open_document(&encoded).unwrap();
            let shape = parsed.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap()
                .into_iter().find(|item| item.kind == rhwp_wrap::BodyObjectKind::Shape).unwrap();
            let shape_owner = BodyObjectAddress {
                anchor: Paragraph { section: shape.address.anchor.section, index: shape.address.anchor.paragraph },
                control: shape.address.control,
            };
            let invalid_kind = DraftTextBoxSelection::capture(shape_owner, DRAFT_BOX_TEXT, (0, 0)).unwrap();
            let rectangle = editor.open_document(&encoded).unwrap();
            let draft = DraftSnapshot::capture(&editor, rectangle, format).unwrap().with_text_box_selection(Some(invalid_kind));
            state.preview.borrow_mut().restore_untitled(&draft).unwrap();
            assert!(state.preview.borrow().page().unwrap().basic_rectangle.is_some());
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            assert!(state.preview.borrow().selected_rectangle().is_none());
            assert_eq!(store.drafts().unwrap(), [id]);
            let rotated_bytes = if twin { rotate_second_draft_text_box() } else { rotated_text_box_fixture() };
            let rotated = editor.open_document(&rotated_bytes).unwrap();
            let draft = DraftSnapshot::capture(&editor, rotated, format).unwrap()
                .with_text_box_selection(DraftTextBoxSelection::capture(owner, "가😀다", (0, 3)));
            let rotated_id = foreign_store.publish(None, &draft).unwrap();
            let rotated = foreign_store.read(&rotated_id).unwrap().unwrap();
            assert!(rotated.text_box_selection().is_some());
            state.preview.borrow_mut().restore_untitled(&rotated).unwrap();
            assert!(state.preview.borrow().has_unsaved_changes());
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            assert!(state.preview.borrow().selected_rectangle().is_none());
            if twin {
                eprintln!("{ext}: second matching Rectangle recovered from verified v3; swapped owner bytes, foreign same name, unverified capture, and rotation rejected");
            }
            drop(window);
            clear_quit();
        }
    });
}

fn assert_recovery_rejects_swapped_owner(
    store: &jueony_editor_native::DraftRecovery, id: &jueony_editor_native::DraftId,
    directory: &std::path::Path, owner: BodyObjectAddress,
) {
    let entry = std::fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|extension| extension == "snapshot")).unwrap();
    let original = std::fs::read(&entry).unwrap();
    // The text box selection still follows the payload; the origin and identity come after it.
    assert_eq!(&original[8..10], &jueony_editor_native::SCOPED_DRAFT_SCHEMA.to_le_bytes());
    let payload_length = u64::from_le_bytes(original[52..60].try_into().unwrap()) as usize;
    let selection_offset = 60 + 32 + payload_length;
    let mut swapped = original.clone();
    for (index, value) in [owner.anchor.section, owner.anchor.index, owner.control].into_iter().enumerate() {
        let start = selection_offset + 4 * index;
        swapped[start..start + 4].copy_from_slice(&u32::try_from(value).unwrap().to_le_bytes());
    }
    assert_ne!(swapped, original);
    std::fs::write(&entry, &swapped).unwrap();
    let rejected = store.read(id).is_err();
    std::fs::write(&entry, original).unwrap();
    assert!(rejected);
    assert!(store.read(id).unwrap().unwrap().has_verified_integrity_envelope());
}

fn rotate_second_draft_text_box() -> Vec<u8> {
    rewrite_object_stories_section_from(&twin_text_box_fixture(), |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let second = tree.descendants().find(|node| node.tag_name().name() == "rect"
            && node.attribute("id") == Some("2112105173")).unwrap();
        let span = second.range();
        let rotated = xml[span.clone()].replace("<hp:rotationInfo angle=\"0\"", "<hp:rotationInfo angle=\"15\"");
        xml.replace_range(span, &rotated);
        xml
    })
}

#[test]
fn draft_text_box_rejects_ambiguous_second_page_and_non_direct_owners() {
    on_caption_desktop("draft_text_box_rejects_ambiguous_second_page_and_non_direct_owners", || {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            exercise_draft_text_box_page_boundary(format);
            clear_quit();
        }
    });
}

#[test]
fn draft_text_box_rejects_repaginated_third_page_with_same_owner() {
    on_caption_desktop("draft_text_box_rejects_repaginated_third_page_with_same_owner", || {
        use jueony_editor_native::{DraftRecovery, DraftSnapshot, DraftTextBoxSelection};
        let with_spacer = |page_break: u8| {
            rewrite_object_stories_section_from(&second_page_text_box_fixture(), |mut xml| {
                let tree = roxmltree::Document::parse(&xml).unwrap();
                let target = tree.descendants().find(|node| node.tag_name().name() == "rect"
                    && node.attribute("id") == Some("2112105173")).unwrap();
                let paragraph = target.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
                let spacer = format!(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="{page_break}" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>앞쪽 본문</hp:t></hp:run></hp:p>"#);
                xml.insert_str(paragraph.range().start, &spacer);
                xml
            })
        };
        let original = with_spacer(0);
        let moved = with_spacer(1);
        let root = tempfile::tempdir().unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = jueony_editor_native::open();
            let mut capture = None;
            for (fixture, page) in [(&original, 1), (&moved, 2)] {
                use sha2::{Digest, Sha256};
                let dir = tempfile::tempdir_in(root.path()).unwrap();
                let store = DraftRecovery::open(dir.path()).unwrap();
                let version = editor.open_document(fixture).unwrap();
                let bytes = editor.encode_document(version, format).unwrap();
                let version = editor.open_document(&bytes).unwrap();
                let layout = editor.page_layout(version, page..page + 1).unwrap();
                assert_eq!(layout.total_pages, page + 1);
                let [target] = layout.pages[0].text_boxes.as_slice() else { panic!("{format:?}: unique direct box on page {page}") };
                assert!(target.restorable_selection);
                let value = editor.body_object_text(version, target.owner, BodyObjectStory::TextBox, 0).unwrap();
                assert_eq!(value, "가😀다");
                let selection = DraftTextBoxSelection::capture(target.owner, value, (0, 7)).unwrap();
                if page == 1 {
                    capture = Some(selection);
                } else {
                    assert_eq!(capture, Some(selection));
                    let mut alternate = jueony_editor_native::open();
                    let earlier = alternate.open_document(&original).unwrap();
                    let earlier = DraftSnapshot::capture(&alternate, earlier, format).unwrap();
                    assert!(!Preview::check_later_text_box_evidence(&earlier, page, selection));
                }
                let snapshot = DraftSnapshot::capture(&editor, version, format).unwrap()
                    .with_text_box_selection(capture);
                let id = store.publish(None, &snapshot).unwrap();
                let record = std::fs::read_dir(dir.path()).unwrap().map(|entry| entry.unwrap().path())
                    .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
                let mut v4 = std::fs::read(&record).unwrap();
                let checked = store.read(&id).unwrap().unwrap();
                assert!(checked.has_verified_integrity_envelope());
                assert_eq!(checked.text_box_selection(), capture);
                let window = Window::create().unwrap();
                let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
                window.draw_initial_frame().unwrap();
                window.state.preview.borrow_mut().restore_untitled(&checked).unwrap();
                let preview = window.state.preview.borrow();
                assert!(preview.has_unsaved_changes());
                if page == 1 {
                    assert_eq!(preview.page().unwrap().index, 1);
                    assert_eq!(preview.selected_text_box_for_edit().unwrap().owner(), target.owner);
                    drop(preview);
                    unsafe {
                        let _ = SetActiveWindow(window.hwnd);
                        let _ = SetFocus(Some(window.hwnd));
                    }
                    assert_eq!(textbox_p_range(&window, None, false), (0, 3));
                } else {
                    assert_eq!(preview.page().unwrap().index, 0);
                    assert!(preview.selected_text_box_for_edit().is_err());
                    drop(preview);
                    let first = select_text_box_for_view(&window);
                    assert_ne!(first, target.owner);
                    let wrong = window.state.preview.borrow().selected_text_box_for_edit().unwrap();
                    command(window.hwnd, MenuCommand::NextPage);
                    command(window.hwnd, MenuCommand::NextPage);
                    assert_eq!(window.state.preview.borrow().page().unwrap().index, 2);
                    assert_eq!(select_text_box_for_view(&window), target.owner);
                    let preview = window.state.preview.borrow();
                    assert!(preview.capture_later_text_box_evidence(&wrong, (0, 7)).is_none());
                    let current = preview.selected_text_box_for_edit().unwrap();
                    let (_, captured_page, captured_selection) =
                        preview.capture_later_text_box_evidence(&current, (0, 7)).unwrap();
                    assert_eq!((captured_page, captured_selection), (2, selection));
                    drop(preview);
                    assert_eq!(textbox_p_range(&window, None, false), (0, 0));
                }
                let input = dir.path().join("original");
                std::fs::write(&input, &bytes).unwrap();
                let payload_len = u64::from_le_bytes(v4[52..60].try_into().unwrap()) as usize;
                let selection_offset = 92 + payload_len;
                let page_offset = selection_offset + 52;
                v4[8..10].copy_from_slice(&4_u16.to_le_bytes());
                v4.splice(page_offset..page_offset, 2_u32.to_le_bytes());
                let rehash = |record: &mut [u8]| {
                    let hash = Sha256::digest([&record[..60], &record[92..]].concat());
                    record[60..92].copy_from_slice(&hash);
                };
                rehash(&mut v4);
                std::fs::write(&record, &v4).unwrap();
                let checked = store.read(&id).unwrap().unwrap();
                window.state.preview.borrow_mut().restore_untitled(&checked).unwrap();
                assert_eq!(window.state.preview.borrow().page().unwrap().index, if page == 2 { 2 } else { 0 });
                if page == 2 {
                    assert_eq!(window.state.preview.borrow().selected_text_box_for_edit().unwrap().owner(), target.owner);
                    assert_eq!(textbox_p_range(&window, None, false), (0, 3));
                } else {
                    assert!(window.state.preview.borrow().selected_text_box_for_edit().is_err());
                }
                v4[selection_offset + 4..selection_offset + 8].copy_from_slice(&0_u32.to_le_bytes());
                rehash(&mut v4);
                std::fs::write(&record, &v4).unwrap();
                window.state.preview.borrow_mut().restore_untitled(&store.read(&id).unwrap().unwrap()).unwrap();
                assert_eq!(window.state.preview.borrow().page().unwrap().index, 0);
                assert!(window.state.preview.borrow().selected_text_box_for_edit().is_err());
                v4[page_offset] ^= 1;
                std::fs::write(&record, &v4).unwrap();
                assert!(store.read(&id).is_err());
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                drop(window);
                clear_quit();
            }
            eprintln!("{format:?}: same owner/text/range remained valid after pagination, but selection was refused on the third page");
        }
    });
}

fn second_page_text_box_fixture() -> Vec<u8> {
    rewrite_object_stories_section_from(&twin_text_box_fixture(), |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let second = tree.descendants().find(|node| node.tag_name().name() == "rect"
            && node.attribute("id") == Some("2112105173")).unwrap();
        let paragraph = second.ancestors().find(|node| node.tag_name().name() == "p").unwrap();
        let span = paragraph.range();
        let paragraph_xml = &xml[span.clone()];
        let mut moved = paragraph_xml.replace("pageBreak=\"0\"", "pageBreak=\"1\"");
        moved.push_str(r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>다음 쪽 본문</hp:t></hp:run></hp:p>"#);
        xml.replace_range(span, &moved);
        xml
    })
}

fn third_page_text_box_fixture() -> Vec<u8> {
    rewrite_object_stories_section_from(&second_page_text_box_fixture(), |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let target = tree.descendants().find(|node| node.tag_name().name() == "rect"
            && node.attribute("id") == Some("2112105173")).unwrap();
        let start = target.ancestors().find(|node| node.tag_name().name() == "p").unwrap().range().start;
        xml.insert_str(start, r#"<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="1" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>앞쪽 본문</hp:t></hp:run></hp:p>"#);
        xml
    })
}



fn exercise_draft_text_box_page_boundary(format: DocumentFormat) {
    use jueony_editor_native::{DraftRecovery, DraftSnapshot, DraftTextBoxSelection, ReplaceBodyObjectText};
    let next_page = rewrite_object_stories_section_from(&second_page_text_box_fixture(), |mut xml| {
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let second = tree.descendants().find(|node| node.tag_name().name() == "rect"
            && node.attribute("id") == Some("2112105173")).unwrap();
        let paragraph = second.ancestors().find(|node| node.tag_name().name() == "p").unwrap().range();
        let third = xml[paragraph.clone()].replace("2112105173", "2112105174")
            .replace("1038363350", "1038363351").replace("pageBreak=\"1\"", "pageBreak=\"0\"");
        xml.insert_str(paragraph.end, &third);
        xml
    });
    let mut editor = jueony_editor_native::open();
    let baseline = editor.open_document(&next_page).unwrap();
    let bytes = editor.encode_document(baseline, format).unwrap();
    let baseline = editor.open_document(&bytes).unwrap();
    let layout = editor.page_layout(baseline, 0..2).unwrap();
    let [first] = layout.pages[0].text_boxes.as_slice() else { panic!("{format:?}: one first-page rectangle") };
    let [second, _] = layout.pages[1].text_boxes.as_slice() else { panic!("{format:?}: two second-page rectangles") };
    let (first, second) = (*first, *second);
    assert!(first.restorable_selection && second.restorable_selection);
    assert_ne!(first.owner, second.owner);
    let source_text = |editor: &jueony_editor_native::Jueony, version, owner| {
        editor.body_object_text(version, owner, BodyObjectStory::TextBox, 0).unwrap().to_owned()
    };
    assert_eq!(source_text(&editor, baseline, first.owner), source_text(&editor, baseline, second.owner));

    let scratch = tempfile::tempdir().unwrap();
    let store = DraftRecovery::open(scratch.path()).unwrap();
    let earlier = DraftSnapshot::capture(&editor, baseline, format).unwrap();
    let id = store.publish(None, &earlier).unwrap();
    let latest = editor.replace_body_object_text(ReplaceBodyObjectText {
        version: baseline, owner: second.owner, story: BodyObjectStory::TextBox, paragraph: 0,
        bytes: 0.."가".len(), replacement: "나",
    }).unwrap();
    assert_eq!(latest.document, baseline.document);
    assert!(latest.revision > baseline.revision);
    let later_text = source_text(&editor, latest, second.owner);
    let selection = DraftTextBoxSelection::capture(second.owner, &later_text, (0, 3)).unwrap();
    let latest = DraftSnapshot::capture(&editor, latest, format).unwrap().with_text_box_selection(Some(selection));
    assert_eq!(store.publish(Some(&id), &latest).unwrap(), id);
    let checked = store.read(&id).unwrap().unwrap();
    assert!(checked.has_verified_integrity_envelope());
    assert_eq!(checked.text_box_selection(), Some(selection));
    let verified_version = checked.restore(&mut editor).unwrap();
    assert_eq!(source_text(&editor, verified_version, second.owner), later_text);
    assert!(editor.page_layout(verified_version, 1..2).unwrap().pages[0].text_boxes.iter()
        .any(|item| item.owner == second.owner && item.restorable_selection));

    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    let verify_unselected = || {
        let preview = state.preview.borrow();
        assert!(preview.has_unsaved_changes());
        assert!(preview.file_path().is_none());
        assert_eq!(preview.page().unwrap().index, 0);
        assert!(preview.selected_text_box_for_edit().is_err());
        assert!(preview.selected_rectangle().is_none());
    };
    state.preview.borrow_mut().restore_untitled(&checked).unwrap();
    verify_unselected();
    assert_eq!(select_text_box_item(&window, first), first.owner);
    assert_eq!(textbox_p_range(&window, None, false), (0, 0));
    command(hwnd, MenuCommand::NextPage);
    let on_second_page = {
        let preview = state.preview.borrow();
        let page = preview.page().unwrap();
        assert_eq!(page.index, 1);
        assert!(preview.selected_text_box_for_edit().is_err());
        *page.text_boxes.iter().find(|item| item.owner == second.owner).unwrap()
    };
    assert_eq!(select_text_box_item(&window, on_second_page), second.owner);
    assert_eq!(textbox_p_range(&window, None, false), (0, 0));

    let rotated = editor.open_document(&rotated_text_box_fixture()).unwrap();
    let rotated_selection = DraftTextBoxSelection::capture(first.owner, "가😀다", (0, 3)).unwrap();
    let rotated = DraftSnapshot::capture(&editor, rotated, format).unwrap().with_text_box_selection(Some(rotated_selection));
    let checked = store.read(&store.publish(None, &rotated).unwrap()).unwrap().unwrap();
    assert!(checked.has_verified_integrity_envelope());
    let version = checked.restore(&mut editor).unwrap();
    assert_eq!(source_text(&editor, version, first.owner), "가😀다");
    state.preview.borrow_mut().restore_untitled(&checked).unwrap();
    verify_unselected();

    let grouped = editor.open_document(include_bytes!("../tests/fixtures/grouped-textbox.hwpx")).unwrap();
    let grouped_bytes = editor.encode_document(grouped, format).unwrap();
    let model = rhwp_wrap::open_document(&grouped_bytes).unwrap();
    let group = model.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap()
        .into_iter().find(|object| object.kind == rhwp_wrap::BodyObjectKind::Group).unwrap();
    let group_owner = BodyObjectAddress {
        anchor: Paragraph { section: group.address.anchor.section, index: group.address.anchor.paragraph },
        control: group.address.control,
    };
    let grouped = DraftSnapshot::capture(&editor, grouped, format).unwrap()
        .with_text_box_selection(DraftTextBoxSelection::capture(group_owner, "그룹 표시", (0, 3)));
    let checked = store.read(&store.publish(None, &grouped).unwrap()).unwrap().unwrap();
    assert!(checked.has_verified_integrity_envelope());
    assert_eq!(checked.text_box_selection().unwrap().owner(), group_owner);
    state.preview.borrow_mut().restore_untitled(&checked).unwrap();
    verify_unselected();
    let preview = state.preview.borrow();
    assert!(preview.page().unwrap().text.iter().any(|run| run.text.contains("그룹 표시")));
    assert!(preview.page().unwrap().text_boxes.is_empty());
    eprintln!("{format:?}: latest v3 rejected a second page with two rectangles; rotated and grouped owners remained unselected");
}

fn rotated_text_box_fixture() -> Vec<u8> {
    rewrite_object_stories_section(|xml| {
        assert_eq!(xml.matches("<hp:rotationInfo angle=\"0\"").count(), 1);
        xml.replace("<hp:rotationInfo angle=\"0\"", "<hp:rotationInfo angle=\"15\"")
    })
}

fn rewrite_object_stories_section(rewrite: impl FnOnce(String) -> String) -> Vec<u8> {
    rewrite_object_stories_section_from(include_bytes!("../tests/fixtures/object-stories.hwpx"), rewrite)
}

fn rewrite_object_stories_section_from(fixture: &[u8], rewrite: impl FnOnce(String) -> String) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewrite = Some(rewrite);
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        if entry.name() == "Contents/section0.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let xml = rewrite.take().unwrap()(xml);
            output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    assert!(rewrite.is_none());
    output.finish().unwrap().into_inner()
}

#[test]
fn same_workspace_dirty_tabs_restore_only_their_own_text_box_selection() {
    on_caption_desktop("same_workspace_dirty_tabs_restore_only_their_own_text_box_selection", || {
        use jueony_editor_native::{DraftRecovery, workspaces::{WorkspaceCommand, WorkspaceStore}};
        use std::time::{Duration, Instant};

        for (format, ext, _) in text_box_fixtures() {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
            let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "같은 복구 업무" }).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            let location = profile.scope_recovery().unwrap();
            let directory = location.ensure().unwrap();
            let store = DraftRecovery::open(&directory).unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.start_recovery_timer(hwnd, location);
            let mut encoder = jueony_editor_native::open();
            let paths = ["first", "second"].map(|name| scratch.path().join(format!("{name}.{ext}")));
            let sources = [twin_text_box_fixture(), rotate_second_draft_text_box()].map(|fixture| {
                let version = encoder.open_document(&fixture).unwrap();
                encoder.encode_document(version, format).unwrap()
            });
            for (path, bytes) in paths.iter().zip(&sources) { std::fs::write(path, bytes).unwrap(); }

            state.open_document_path(hwnd, paths[0].clone());
            let first_tab = state.active_document_tab().unwrap();
            state.preview.borrow_mut().replace_all_search_matches("지", "첫 탭 전용 본문");
            let first_box = state.preview.borrow().page().unwrap().text_boxes[1];
            let owner = select_text_box_item(&window, first_box);
            assert_eq!(crate::window::window_footnote_test::drive_edited_story_selection(
                &window, DRAFT_BOX_TEXT, (3, 0), || {
                    assert!(state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
                }), (3, 0));

            assert!(state.create_document_tab(hwnd, Some(paths[1].clone())));
            let second_tab = state.active_document_tab().unwrap();
            assert_ne!(first_tab, second_tab);
            state.preview.borrow_mut().replace_all_search_matches("지", "둘째 탭 전용 본문");
            let second_box = state.preview.borrow().page().unwrap().text_boxes[0];
            assert_ne!(select_text_box_item(&window, second_box), owner);

            // Let the actual timer publish the parked first tab and the active second tab.
            let deadline = Instant::now() + Duration::from_secs(12);
            let (first, second) = loop {
                unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(RECOVERY_TIMER)), None) };
                let mut found = [None, None];
                for id in store.drafts().unwrap() {
                    let draft = store.read(&id).unwrap().unwrap();
                    let Some(metadata) = draft.metadata() else { continue };
                    assert_eq!(metadata.workspace_id, Some(workspace.get()));
                    for (index, path) in paths.iter().enumerate() {
                        if metadata.display_name == path.file_name().unwrap().to_string_lossy()
                            && (index == 1 || draft.text_box_selection().is_some())
                        {
                            found[index] = Some(id.clone());
                        }
                    }
                }
                if let [Some(first), Some(second)] = found {
                    break (store.read(&first).unwrap().unwrap(), store.read(&second).unwrap().unwrap());
                }
                assert!(Instant::now() < deadline, "both tab drafts must publish");
                std::thread::sleep(Duration::from_millis(25));
            };
            assert_eq!(first.text_box_selection().unwrap().owner(), owner);
            assert!(second.text_box_selection().is_none());
            assert!(first.has_verified_integrity_envelope() && second.has_verified_integrity_envelope());
            for (draft, own, foreign) in [
                (&first, "첫 탭 전용 본문", "둘째 탭 전용 본문"),
                (&second, "둘째 탭 전용 본문", "첫 탭 전용 본문"),
            ] {
                let recovered = draft.restore(&mut encoder).unwrap();
                assert_eq!(encoder.find_body_text(recovered, own).unwrap().ranges.len(), 1);
                assert!(encoder.find_body_text(recovered, foreign).unwrap().ranges.is_empty());
            }

            state.preview.borrow_mut().restore_untitled(&second).unwrap();
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            state.cycle_document_tab(hwnd, false);
            assert_eq!(state.active_document_tab(), Some(first_tab));
            state.preview.borrow_mut().restore_untitled(&first).unwrap();
            assert_eq!(state.preview.borrow().selected_text_box_for_edit().unwrap().owner(), owner);
            assert_eq!(textbox_p_range(&window, None, false), (3, 0));
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), Some(second_tab));
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err());
            for (path, bytes) in paths.iter().zip(&sources) {
                assert_eq!(std::fs::read(path).unwrap(), *bytes);
            }
            drop(window);
            clear_g091_tab_quit();
        }
    });
}

fn clear_g091_tab_quit() {
    use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, PM_REMOVE, WM_QUIT};
    let mut message = MSG::default();
    unsafe { while PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE).as_bool() {} }
}
