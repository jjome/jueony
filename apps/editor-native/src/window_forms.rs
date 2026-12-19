//! 양식 개체 under the mouse and the keys: using them as a filled-in form does, and choosing and
//! changing them in 양식 편집 상태. A press on a memo box is taken here too.

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, MF_CHECKED, MF_STRING, TPM_RETURNCMD, TrackPopupMenu,
};
use windows::core::PCWSTR;

use super::window_annotations::{Typed, pixels, wide, window_point};
use super::*;
use crate::memo_boxes::{self, WindowBox};
use crate::preview::annotations as marks;
use jueony_editor_native::annotations::{ControlPlace, FormData, FormView};

thread_local! {
    /// The form object last pressed in 양식 편집 상태, and when.
    static LAST_PRESS: std::cell::RefCell<Option<(std::time::Instant, ControlPlace)>> = const { std::cell::RefCell::new(None) };
}

/// The form object at `place` with `text` typed in it, within its own limits.
pub(super) fn typed_form(preview: &crate::preview::Preview, place: &ControlPlace, text: &str) -> Option<jueony_editor_native::annotations::FormView> {
    let mut form = preview.form_at(place)?;
    let limit = usize::try_from(form.data.number("MaxLength", i32::MAX)).unwrap_or(usize::MAX);
    let numbers = form.data.number("Number", 0) != 0;
    form.data.text = text.chars().filter(|ch| !numbers || ch.is_ascii_digit() || matches!(ch, '-' | '.')).take(limit).collect();
    Some(form)
}

impl WindowState {
    /// 양식 편집 상태 on or off.
    pub(super) fn toggle_form_design(&self, hwnd: HWND) {
        self.finish_box_editor(hwnd);
        let on = !marks::form_design();
        marks::set_form_design(on);
        self.set_notice(hwnd, if on {
            "양식 편집 상태: 양식 개체를 누르면 골라서 고칠 수 있습니다."
        } else {
            "양식 편집 상태를 끝냈습니다. 양식 개체를 누르면 그대로 동작합니다."
        });
        self.refresh_chrome();
        invalidate(hwnd);
    }

    fn forms_to_edit(&self, hwnd: HWND) -> Option<Vec<FormView>> {
        if !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "보호된 문서의 양식 개체는 고칠 수 없습니다.");
            return None;
        }
        let forms = self.preview.borrow().forms_to_edit();
        if forms.is_empty() {
            self.set_notice(hwnd, "양식 편집 상태에서 양식 개체를 고르거나 양식 개체 앞에 커서를 놓으세요.");
            return None;
        }
        Some(forms)
    }

    pub(super) fn form_properties(&self, hwnd: HWND) {
        let Some(forms) = self.forms_to_edit(hwnd) else { return };
        let before = &forms[0].data;
        self.file_prompt.set(true);
        let after = crate::form_property_dialog::edit(hwnd, before);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(after) = after.filter(|after| after != before) else { return };
        let changed = forms.iter().enumerate().map(|(index, form)| (form.place.clone(), if index == 0 {
            after.clone()
        } else {
            crate::form_property_dialog::with_same_changes(&form.data, before, &after)
        })).collect();
        let result = self.preview.borrow_mut().set_forms(changed);
        self.after_annotation(hwnd, result, "양식 개체 속성을 바꿀 수 없습니다.");
    }

    pub(super) fn form_character_shape(&self, hwnd: HWND) {
        let Some(forms) = self.forms_to_edit(hwnd) else { return };
        let font = self.preview.borrow().form_font(&forms[0].place).unwrap_or_else(|| ("함초롬바탕".to_owned(), 1000, false, false));
        self.file_prompt.set(true);
        let chosen = crate::form_property_dialog::choose_font(hwnd, &font, forms[0].data.fore);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some((font, colour)) = chosen else { return };
        let places = forms.into_iter().map(|form| form.place).collect();
        let result = self.preview.borrow_mut().set_form_font(places, font, colour);
        self.after_annotation(hwnd, result, "양식 글자 모양을 바꿀 수 없습니다.");
    }

    /// 라디오 그룹 묶기: the chosen 라디오 단추 share one group, so choosing one clears the others.
    pub(super) fn group_radios(&self, hwnd: HWND) {
        let Some(forms) = self.forms_to_edit(hwnd) else { return };
        let mut radios: Vec<FormView> = forms.into_iter().filter(|form| form.data.kind == 3).collect();
        if radios.len() < 2 {
            return self.set_notice(hwnd, "양식 편집 상태에서 라디오 단추를 Ctrl을 누른 채 둘 이상 고르세요.");
        }
        let all = self.preview.borrow().annotations();
        let name = (1..).map(|number| format!("RadioGroup{number}"))
            .find(|name| all.forms.iter().all(|form| form.data.property("RadioGroupName") != Some(name.as_str()))).unwrap_or_default();
        let mut chosen = false;
        for radio in &mut radios {
            radio.data.set_property("RadioGroupName", &name);
            if radio.data.value != 0 && std::mem::replace(&mut chosen, true) {
                radio.data.value = 0;
            }
        }
        let result = self.preview.borrow_mut().set_forms(radios.into_iter().map(|form| (form.place, form.data)).collect());
        let done = result.is_ok();
        self.after_annotation(hwnd, result, "라디오 단추를 묶을 수 없습니다.");
        if done {
            self.set_notice(hwnd, format!("라디오 단추를 {name}(으)로 묶었습니다."));
        }
    }

    /// What was typed in a 입력 상자 or 콤보 상자, within what the object allows.
    pub(super) fn type_form_text(&self, place: &ControlPlace, text: &str) -> std::result::Result<(), DocumentError> {
        let mut preview = self.preview.borrow_mut();
        let Some(form) = typed_form(&preview, place, text) else { return Err(DocumentError::InvalidRange) };
        preview.set_forms(vec![(form.place, form.data)])
    }

    /// A press on a memo box or a form object. False leaves the click to the text.
    pub(super) fn annotation_click(&self, hwnd: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        self.finish_box_editor(hwnd);
        if self.file_prompt.get() || self.tsf_is_composing() || !self.chrome_attached() {
            return false;
        }
        let (x, y) = window_point(hwnd, parameter);
        let memo = memo_boxes::memo_at(x, y).and_then(|field| self.preview.borrow().memo_of(field));
        if let Some(memo) = memo {
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let moved = self.preview.borrow_mut().go_to_memo(memo.field_id);
            if moved {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
            }
            self.type_memo(hwnd, &memo);
            return true;
        }
        let form = self.preview.borrow().form_under(x, y);
        let Some((form, bounds)) = form else {
            let preview = self.preview.borrow();
            if !preview.chosen_forms().is_empty() {
                preview.choose_forms(Vec::new());
                invalidate(hwnd);
            }
            return false;
        };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if marks::form_design() {
            // A second press soon after on the same object opens its properties.
            let now = std::time::Instant::now();
            let again = LAST_PRESS.replace(Some((now, form.place.clone())))
                .is_some_and(|(then, place)| place == form.place && now.duration_since(then).as_millis() < 500);
            if again && word.0 & (MK_CONTROL | MK_SHIFT) == 0 {
                self.preview.borrow().choose_forms(vec![form.place]);
                self.form_properties(hwnd);
                return true;
            }
            let preview = self.preview.borrow();
            let mut chosen = preview.chosen_forms();
            if word.0 & (MK_CONTROL | MK_SHIFT) == 0 {
                chosen = vec![form.place];
            } else if let Some(index) = chosen.iter().position(|place| *place == form.place) {
                chosen.remove(index);
            } else {
                chosen.push(form.place);
            }
            preview.choose_forms(chosen);
            invalidate(hwnd);
            return true;
        }
        self.use_form(hwnd, form, memo_boxes::window_box(bounds), (x, y));
        true
    }

    /// Enter, Delete and Esc on chosen form objects.
    pub(super) fn annotation_key(&self, hwnd: HWND, key: WPARAM) -> bool {
        let chosen = if marks::form_design() { self.preview.borrow().chosen_forms() } else { Vec::new() };
        if chosen.is_empty() {
            return false;
        }
        if key.0 == usize::from(VK_RETURN.0) {
            self.form_properties(hwnd);
        } else if key.0 == usize::from(VK_DELETE.0) {
            if !self.active_document_allows_cell_edit() {
                self.set_notice(hwnd, "보호된 문서의 양식 개체는 지울 수 없습니다.");
                return true;
            }
            let result = self.preview.borrow_mut().remove_forms(chosen);
            self.preview.borrow().choose_forms(Vec::new());
            self.after_annotation(hwnd, result, "양식 개체를 지울 수 없습니다.");
        } else if key.0 == usize::from(VK_ESCAPE.0) {
            self.preview.borrow().choose_forms(Vec::new());
            invalidate(hwnd);
        } else {
            return false;
        }
        true
    }

    /// Uses a form object as a filled-in form does: a check turns, a radio is taken, a list opens,
    /// an edit box takes typing and a scroll bar moves.
    fn use_form(&self, hwnd: HWND, form: FormView, bounds: WindowBox, (x, y): (f32, f32)) {
        let FormView { place, mut data, .. } = form;
        if !data.enabled || data.number("Editable", 1) == 0 {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 양식 개체에는 입력할 수 없습니다.");
        }
        let [left, top, right, bottom] = bounds;
        let before = data.clone();
        match data.kind {
            1 => data.value = if data.number("TriState", 0) != 0 { (data.value + 1) % 3 } else { i32::from(data.value == 0) },
            3 => return self.take_radio(hwnd, &place, &data),
            2 => {
                // The arrow is at the right end; the rest types when 직접 입력 is allowed.
                let arrow = x >= right - 20.0 * memo_boxes::painted_zoom();
                let empty = data.items.iter().all(|(value, shown)| value.is_empty() && shown.is_empty());
                if data.number("EditEnable", 1) != 0 && (!arrow || empty) {
                    return self.open_box_editor(hwnd, Typed::Form(place), &data.text, bounds);
                }
                let Some(index) = self.pick_item(hwnd, &data, bounds) else { return };
                let (value, shown) = &data.items[index];
                let text = if shown.is_empty() { value.clone() } else { shown.clone() };
                data.text = text;
            }
            4 => {
                if data.number("ReadOnly", 0) == 0 {
                    self.open_box_editor(hwnd, Typed::Form(place), &data.text, bounds);
                }
                return;
            }
            5 => {
                let row = ((y - top - 1.0) / (crate::form_list_draw::LIST_ROW * memo_boxes::painted_zoom())).max(0.0) as usize;
                let text = data.items.iter().filter(|(value, _)| !value.is_empty()).nth(row)
                    .map(|(value, shown)| if shown.is_empty() { value.clone() } else { shown.clone() });
                let Some(text) = text else { return };
                data.text = text;
            }
            6 => {
                let sideways = data.number("Type", 0) == 1;
                let (length, across, at) = if sideways { (right - left, bottom - top, x - left) } else { (bottom - top, right - left, y - top) };
                let (min, max) = (data.number("Min", 0), data.number("Max", 100));
                let (arrow, thumb_at, thumb) = crate::form_list_draw::scroll_parts(length, across, [min, max, data.number("Page", 0), data.value]);
                let step = if at < arrow {
                    -data.number("SmallChange", 1)
                } else if at >= length - arrow {
                    data.number("SmallChange", 1)
                } else if at < thumb_at {
                    -data.number("LargeChange", 10)
                } else if at >= thumb_at + thumb {
                    data.number("LargeChange", 10)
                } else {
                    0
                };
                data.value = data.value.saturating_add(step).clamp(min.min(max), max.max(min));
            }
            // 명령 단추 runs a document script in Hangul; a press changes nothing in the document.
            _ => return,
        }
        if data != before {
            let result = self.preview.borrow_mut().set_forms(vec![(place, data)]);
            self.after_annotation(hwnd, result, "이 양식 개체에는 입력할 수 없습니다.");
        }
    }

    fn take_radio(&self, hwnd: HWND, place: &ControlPlace, data: &FormData) {
        let all = self.preview.borrow().annotations();
        let group = data.property("RadioGroupName").unwrap_or_default();
        let changed: Vec<(ControlPlace, FormData)> = all.forms.iter().filter_map(|form| {
            let mine = form.place == *place;
            if form.data.kind != 3 || form.data.property("RadioGroupName").unwrap_or_default() != group || form.data.value == i32::from(mine) {
                return None;
            }
            Some((form.place.clone(), FormData { value: i32::from(mine), ..form.data.clone() }))
        }).collect();
        if !changed.is_empty() {
            let result = self.preview.borrow_mut().set_forms(changed);
            self.after_annotation(hwnd, result, "이 양식 개체에는 입력할 수 없습니다.");
        }
    }

    /// The list of a 콤보 상자 under it; the place of the item chosen.
    fn pick_item(&self, hwnd: HWND, data: &FormData, bounds: WindowBox) -> Option<usize> {
        let menu = unsafe { CreatePopupMenu() }.ok()?;
        for (index, (value, shown)) in data.items.iter().enumerate().filter(|(_, (value, shown))| !value.is_empty() || !shown.is_empty()) {
            let label = if shown.is_empty() { value } else { shown };
            let text = wide(&label.replace('&', "&&"));
            let flags = if *label == data.text { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(text.as_ptr())) };
        }
        let area = pixels(hwnd, bounds);
        let mut at = windows::Win32::Foundation::POINT { x: area.left, y: area.bottom };
        let chosen = unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut at);
            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD, at.x, at.y, None, hwnd, None);
            let _ = DestroyMenu(menu);
            chosen.0
        };
        usize::try_from(chosen).ok()?.checked_sub(1).filter(|index| *index < data.items.len())
    }
}
