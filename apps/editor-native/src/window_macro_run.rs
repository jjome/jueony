//! Running a macro step by step, so 일시 중지 and 중지 work while it runs, and the code view of a
//! slot and of the scripts in the open document.
//!
//! A timer does one step at a time, after Windows has delivered everything the step before it
//! caused. Keys go only to this program's own windows: when another program comes to the front the
//! run pauses instead of typing there.
use super::*;
use crate::find_dialog::FindScope;
use crate::keyboard_macro::{self, MacroSlot};
use crate::macro_script::{self, Step, actions};
use crate::security_level::Act;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, SetTimer};

pub(super) const MACRO_TIMER: usize = 0x4D52;
const STEP_MS: u32 = 10;

/// A macro being run.
pub(super) struct MacroRun {
    name: String,
    steps: Vec<Step>,
    next: usize,
    /// Times still to go, the current one included.
    times: u32,
    paused: bool,
    /// Whether the last step was a command, whose dialog the run waits for.
    command: bool,
}

impl WindowState {
    /// What the slot does: its edited script, or the keys that were recorded.
    fn slot_steps(slot: &MacroSlot) -> std::result::Result<Vec<Step>, String> {
        match &slot.script {
            Some(script) => macro_script::slot_steps(script).map_err(|error| error.to_string()),
            None => Ok(slot.keys.iter().copied().map(Step::Key).collect()),
        }
    }

    /// Runs the macro in slot `slot` `times` times.
    pub(super) fn play_key_macro(&self, hwnd: HWND, slot: usize, times: u32) {
        let slots = keyboard_macro::load();
        let Some(chosen) = slots.get(slot).filter(|chosen| !chosen.is_empty()) else {
            return self.set_notice(hwnd, format!("{}에 정의된 매크로가 없습니다.", keyboard_macro::slot_shortcut(slot)));
        };
        if !self.macro_may_start(hwnd) || !self.security_allows(hwnd, Act::OwnMacro, &chosen.name) {
            return;
        }
        match Self::slot_steps(chosen) {
            Ok(steps) => self.start_macro(hwnd, chosen.name.clone(), steps, times),
            Err(reason) => self.set_notice(hwnd, format!("매크로를 실행할 수 없습니다. {reason}")),
        }
    }

    fn macro_may_start(&self, hwnd: HWND) -> bool {
        if self.key_macro.borrow().is_some() {
            self.set_notice(hwnd, "매크로를 정의하는 동안에는 다른 매크로를 실행할 수 없습니다.");
            return false;
        }
        if self.macro_run.borrow().is_some() {
            self.set_notice(hwnd, "매크로를 실행하는 중입니다. 멈추려면 Alt+Shift+X를 누르세요.");
            return false;
        }
        true
    }

    fn start_macro(&self, hwnd: HWND, name: String, steps: Vec<Step>, times: u32) {
        if steps.is_empty() {
            return self.set_notice(hwnd, "매크로가 하는 일이 없습니다.");
        }
        let times = times.clamp(1, keyboard_macro::MAX_REPEAT);
        *self.macro_run.borrow_mut() = Some(MacroRun { name, steps, next: 0, times, paused: false, command: false });
        if unsafe { SetTimer(Some(hwnd), MACRO_TIMER, STEP_MS, None) } == 0 {
            self.macro_run.borrow_mut().take();
            self.set_notice(hwnd, "매크로를 실행하지 못했습니다.");
        }
    }

    /// The timer's turn: the next step of the running macro, if it may go on.
    pub(super) fn macro_tick(&self, hwnd: HWND) {
        // A key the user still holds would join the macro's keys.
        if [VK_CONTROL.0, VK_SHIFT.0, windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0].into_iter().any(pressed) {
            return;
        }
        let step = {
            let Ok(mut running) = self.macro_run.try_borrow_mut() else { return };
            let Some(run) = running.as_mut() else {
                let _ = unsafe { KillTimer(Some(hwnd), MACRO_TIMER) };
                return;
            };
            // A dialog a command opened is the user's to answer; the steps after it are not for it.
            if run.paused || (run.command && self.file_prompt.get()) {
                return;
            }
            if !own_window_in_front() {
                run.paused = true;
                drop(running);
                return self.set_notice(hwnd, "다른 프로그램으로 넘어가 매크로를 일시 중지했습니다. 도구 › 스크립트 매크로 › 일시 중지로 이어 갑니다.");
            }
            if run.next == run.steps.len() {
                run.times -= 1;
                run.next = 0;
                if run.times == 0 {
                    *running = None;
                    let _ = unsafe { KillTimer(Some(hwnd), MACRO_TIMER) };
                    return;
                }
            }
            let step = run.steps[run.next].clone();
            run.next += 1;
            run.command = matches!(step, Step::Command(_));
            step
        };
        let done = match step {
            Step::Key(key) => {
                let events = keyboard_macro::playback(&[key], 1, [false; 3]);
                keyboard_macro::send(&events) == events.len()
            }
            Step::Text(text) => {
                let focus = unsafe { GetFocus() };
                let target = if focus.is_invalid() { hwnd } else { focus };
                text.encode_utf16().all(|unit| unsafe { PostMessageW(Some(target), WM_CHAR, WPARAM(usize::from(unit)), LPARAM(1)) }.is_ok())
            }
            Step::Command(command) => unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(command as usize), LPARAM(0)) }.is_ok(),
            edit => self.macro_edit(hwnd, edit),
        };
        if !done {
            self.macro_run.borrow_mut().take();
            let _ = unsafe { KillTimer(Some(hwnd), MACRO_TIMER) };
            self.set_notice(hwnd, "매크로를 끝까지 실행하지 못했습니다.");
        }
    }

    /// A step that changes the document itself, with no key or menu command; false when it could not.
    fn macro_edit(&self, hwnd: HWND, step: Step) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.active_document_allows_cell_edit() {
            return false;
        }
        let done = Cell::new(false);
        match step {
            Step::CharacterShape(items) => self.run_edit_key(hwnd, |preview| {
                // A font the document does not have yet joins it on the block first.
                let declared = preview.character_shape_target().map(|target| target.fonts).unwrap_or_default();
                for (slot, name) in actions::face_names(&items).into_iter().enumerate() {
                    if let Some(name) = name && !declared.get(slot).is_some_and(|fonts| fonts.iter().any(|(_, known)| known == name)) {
                        let _ = preview.apply_installed_font(slot + 1, name);
                    }
                }
                if let Ok(target) = preview.character_shape_target() {
                    let after = actions::character_shape(&items, &target.shape, &target.fonts);
                    if after != target.shape {
                        preview.apply_character_shape(&target, &after);
                    }
                    done.set(true);
                }
            }),
            Step::ParagraphShape(items) => self.run_edit_key(hwnd, |preview| {
                if let Ok(target) = preview.paragraph_shape_target() {
                    let after = actions::paragraph_shape(&items, &target.shape);
                    if after != target.shape {
                        preview.apply_paragraph_shape(&target, &after);
                    }
                    done.set(true);
                }
            }),
            Step::PageSetup(items) => {
                let captured = self.preview.borrow().current_page_setup();
                let Ok((version, section, now)) = captured else { return false };
                let applied = self.preview.borrow_mut().apply_page_setup(version, section, actions::page_setup(&items, now));
                if matches!(applied, Ok(true)) {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                done.set(applied.is_ok());
            }
            Step::Table(table) => {
                let base = self.preview.borrow().body_insertion();
                let Ok(base) = base else { return false };
                let dimensions = jueony_editor_native::TableDimensions { rows: table.rows, columns: table.columns };
                let length = |units: Option<u32>| units.map(jueony_editor_native::PageLength);
                let placement = jueony_editor_native::TablePlacement { treat_as_char: table.treat_as_char, position: None, text_flow: None };
                let made = self.preview.borrow_mut().insert_table_with_layout(base, dimensions, length(table.width), length(table.height), placement);
                if made.is_ok() {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(hwnd);
                }
                done.set(made.is_ok());
            }
            Step::Search(search) => {
                if !self.drain_tsf(hwnd, false) {
                    return false;
                }
                jueony_editor_native::search::install_hanja_reader(crate::hanja::reading);
                let Ok(mut preview) = self.preview.try_borrow_mut() else { return false };
                let direction = if search.backward { FindDirection::Backward } else { FindDirection::Forward };
                let scope = if search.replace.is_some() { FindScope::Everywhere } else { FindScope::Body };
                // 다시 찾기 goes on from what the script looked for.
                let document = preview.document_version().document;
                *self.find_inputs.borrow_mut() = FindInputs {
                    query: search.find.clone(), replacement: search.replace.as_ref().map(|(text, _)| text.clone()).unwrap_or_default(), scope,
                    last_search: Some((document, direction)),
                };
                let bounds = jueony_editor_native::search::with_search_options(search.options, || match &search.replace {
                    Some((text, true)) => {
                        preview.replace_all_in_scope(scope, &search.find, text);
                        None
                    }
                    Some((text, false)) => preview.replace_in_scope(scope, &search.find, text),
                    None => preview.find_in_scope(scope, &search.find, direction),
                });
                self.finish_find(hwnd, preview, bounds);
                // Nothing found is no failure: the macro goes on, as Hangul's does.
                done.set(true);
            }
            Step::Key(_) | Step::Text(_) | Step::Command(_) => {}
        }
        done.get()
    }

    /// Ends the running macro; false when none runs.
    pub(super) fn stop_running_macro(&self, hwnd: HWND) -> bool {
        let Some(run) = self.macro_run.borrow_mut().take() else { return false };
        let _ = unsafe { KillTimer(Some(hwnd), MACRO_TIMER) };
        self.set_notice(hwnd, format!("매크로 ‘{}’의 실행을 중지했습니다.", run.name));
        true
    }

    /// 스크립트 매크로 일시 중지: holds the running macro or the definition, or lets it go on.
    pub(super) fn pause_key_macro(&self, hwnd: HWND) {
        let running = self.macro_run.borrow_mut().as_mut().map(|run| {
            run.paused = !run.paused;
            run.paused
        });
        if let Some(paused) = running {
            return self.set_notice(hwnd, if paused { "매크로 실행을 일시 중지했습니다. 다시 고르면 이어 갑니다." } else { "매크로를 이어서 실행합니다." });
        }
        if self.key_macro.borrow().is_none() {
            return self.set_notice(hwnd, "정의하거나 실행하는 매크로가 없습니다.");
        }
        let paused = !self.key_macro_paused.get();
        self.key_macro_paused.set(paused);
        self.set_notice(hwnd, if paused {
            "매크로 정의를 일시 중지했습니다. 지금 누르는 키는 기록하지 않습니다."
        } else {
            "매크로 정의를 이어 갑니다."
        });
    }

    /// 코드 편집 of slot `index`: shows its macro as a script and keeps what was changed.
    pub(super) fn edit_macro_code(&self, hwnd: HWND, index: usize) {
        let mut slots = keyboard_macro::load();
        let Some(slot) = slots.get_mut(index) else { return };
        let recorded = macro_script::render(&slot.name, &slot.keys);
        let code = slot.script.clone().unwrap_or_else(|| recorded.clone());
        self.file_prompt.set(true);
        let changed = crate::macro_code_dialog::edit(hwnd, &slot.name, &code);
        self.file_prompt.set(false);
        let Some(changed) = changed.filter(|changed| *changed != code) else { return };
        // A script that says what was recorded needs no copy of its own.
        slot.script = (changed != recorded).then_some(changed);
        let name = slot.name.clone();
        self.set_notice(hwnd, match keyboard_macro::save(&slots) {
            Ok(()) => format!("매크로 ‘{name}’의 코드를 저장했습니다."),
            Err(_) => "매크로를 저장하지 못했습니다.".to_owned(),
        });
    }

    /// 문서에 든 매크로: shows the scripts of the open document and runs the chosen one when it uses
    /// only supported calls and the security levels allow it.
    pub(super) fn open_document_macros(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let scripts = self.preview.borrow().document_scripts();
        if scripts.is_empty() {
            return self.set_notice(hwnd, "이 문서에는 매크로가 없습니다.");
        }
        self.file_prompt.set(true);
        let chosen = crate::macro_code_dialog::view(hwnd, &scripts);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((name, steps)) = chosen else { return };
        if self.macro_may_start(hwnd) && self.security_allows(hwnd, Act::DocumentScript, &name) {
            self.start_macro(hwnd, name, steps, 1);
        }
    }
}

fn own_window_in_front() -> bool {
    let front = unsafe { GetForegroundWindow() };
    let mut process = 0;
    !front.is_invalid() && unsafe { GetWindowThreadProcessId(front, Some(&mut process)) } != 0 && process == std::process::id()
}
