//! 글자 바꾸기 in the 머리말/꼬리말, 글상자 and 각주/미주 edit boxes. Hangul 2024 converts a block while a
//! header or a text box is being edited (measured 12-14 and 12-15); Jueony edits those in a box
//! over the page, where the menus cannot be reached, so the box's own context menu (right button,
//! Shift+F10 or the menu key) offers 한자로, 한글로, 대문자/소문자, 전각/반각, 일어 and 간체/번체
//! 바꾸기 on the box's block, in the order of Hangul's 편집 > 글자 바꾸기, and F9, Alt+F9 and
//! Alt+Shift+F9 work in the box as in the body. Hangul 2024 runs all of them on a block in a 머리말
//! or a 각주 being edited (measured 12-16; F9 12-17). Except for 한글로 바꾸기 with 漢字(한글), the characters change one for one,
//! so a header or a note keeps each one's shape when the box applies. The block a box holds when
//! it applies stays for the 편집 menu's 글자 바꾸기 afterwards (`preview::story_conversion`).

use jueony_editor_native::CharacterConversion;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Controls::{EM_CANUNDO, EM_GETSEL, EM_REPLACESEL, EM_SETSEL};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCaretPos, GetWindowTextLengthW, GetWindowTextW, MF_GRAYED, MF_SEPARATOR,
    IDOK, MF_STRING, PostMessageW, SendMessageW, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_CLEAR, WM_COMMAND, WM_COPY, WM_CUT,
    WM_PASTE, WM_UNDO,
};
use windows::core::PCWSTR;

use crate::character_conversion_dialog::Dialog;

/// What a 머리말/꼬리말 or 각주/미주 box holding marks says when its text cannot go in.
pub(crate) const MARKED_BOX_REFUSED: &str = "글자 겹치기 표시(￼)와 숨은 설명 표시(ⓘ)는 새로 칠 수 없고, 문단을 나누거나 이으면서 표시를 지울 수는 없습니다. \
    표시를 지우면 그 글자 겹치기나 숨은 설명이 지워집니다. 다른 조판 부호와 필드 끝 표시(▣)는 칠 수도 지울 수도 없고, 필드 안에서는 문단을 나누지 못합니다.";

#[derive(Clone, Copy)]
enum Item {
    Undo,
    Cut,
    Copy,
    Paste,
    Clear,
    SelectAll,
    Convert(Dialog),
    Hanja,
    Hangul,
    Chinese,
    Overlap,
    HiddenComment,
    Equation,
}

thread_local! {
    /// Whether the box being shown may offer 글자 겹치기 (a 머리말/꼬리말 or 각주/미주 box), and the
    /// block (UTF-16 offsets) it was asked for.
    static OVERLAP_ENTRY: std::cell::Cell<(bool, Option<(usize, usize)>)> = const { std::cell::Cell::new((false, None)) };
    /// The block (UTF-16 offsets, start first) 숨은 설명 was asked for from such a box.
    static COMMENT_REQUEST: std::cell::Cell<Option<(usize, usize)>> = const { std::cell::Cell::new(None) };
    /// Whether that request is for 수식 instead.
    static EQUATION_REQUEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `show` (a 머리말/꼬리말 or 각주/미주 box) with 글자 겹치기 and 숨은 설명 in the box's context
/// menu. Hangul 2024 puts 글자 겹치기 (12-16) and 숨은 설명 (12-17) in a header or a note being
/// edited; Jueony's box holds plain text, so choosing one closes the box with what was typed, and
/// the caller then opens the 글자 겹치기 dialog for the returned block (UTF-16 offsets in the box's
/// text, start before end) or, for 숨은 설명, takes [`take_comment_request`].
pub(crate) fn with_overlap_entry<T>(show: impl FnOnce() -> T) -> (T, Option<(usize, usize)>) {
    COMMENT_REQUEST.with(|request| request.set(None));
    EQUATION_REQUEST.with(|request| request.set(false));
    let outer = OVERLAP_ENTRY.with(|entry| entry.replace((true, None)));
    let shown = show();
    let (_, asked) = OVERLAP_ENTRY.with(|entry| entry.replace(outer));
    (shown, asked)
}

/// The block (UTF-16 offsets in the box's text, start first; the caret when they are equal) the
/// last box shown through [`with_overlap_entry`] asked 숨은 설명 for, taken once.
pub(crate) fn take_equation_request() -> bool {
    EQUATION_REQUEST.with(|request| request.take())
}

pub(crate) fn take_comment_request() -> Option<(usize, usize)> {
    COMMENT_REQUEST.with(|request| request.take())
}

/// What 숨은 설명 from a 머리말/꼬리말 or 각주/미주 box means, its text showing
/// [`jueony_editor_native::HIDDEN_COMMENT_MARK`] for each comment (and
/// [`jueony_editor_native::OVERLAP_MARK`] for each 글자 겹치기).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BoxComment {
    /// A new 숨은 설명 at this byte of the paragraph's text (the box's text without marks), as
    /// Hangul 2024's 입력 > 주석 > 숨은 설명 puts one at the caret.
    Insert(usize),
    /// The comment with this index (in order) is the block: its editing screen opens, as 고치기 on
    /// it does.
    Open(usize),
}

/// What the box's block `units` (UTF-16 offsets in `marked`) asks 숨은 설명 for; `None` for any
/// other block (the body takes no new comment over a block either).
pub(crate) fn box_comment_target(marked: &str, units: (usize, usize)) -> Option<BoxComment> {
    use jueony_editor_native::{HIDDEN_COMMENT_MARK as COMMENT, OVERLAP_MARK as OVERLAP};
    let byte = |unit: usize| marked.char_indices().map(|(index, _)| index).chain([marked.len()])
        .find(|&index| marked[..index].encode_utf16().count() == unit);
    let (first, second) = (byte(units.0)?, byte(units.1)?);
    let (start, end) = (first.min(second), first.max(second));
    let block = &marked[start..end];
    if block.chars().eq([COMMENT]) {
        return Some(BoxComment::Open(marked[..start].matches(COMMENT).count()));
    }
    if !block.is_empty() {
        return None;
    }
    let marks = marked[..start].chars().filter(|&ch| ch == COMMENT || ch == OVERLAP).map(char::len_utf8).sum::<usize>();
    Some(BoxComment::Insert(start - marks))
}

/// The line of a box's text `marked` (paragraphs joined by `\n`, shown joined by CRLF) that the
/// block `units` (UTF-16 offsets in the shown text) lies in: its index (the story paragraph),
/// its text and the block within it. `None` when the block spans lines.
pub(crate) fn box_line(marked: &str, units: (usize, usize)) -> Option<(usize, &str, (usize, usize))> {
    let mut start = 0;
    for (index, line) in marked.split('\n').enumerate() {
        let end = start + line.encode_utf16().count();
        let inside = |unit: usize| (start..=end).contains(&unit);
        if inside(units.0) && inside(units.1) {
            return Some((index, line, (units.0 - start, units.1 - start)));
        }
        // The CRLF between two lines.
        start = end + 2;
    }
    None
}

/// Where a box's caret comes back after a 숨은 설명's editing screen closes (Hangul 2024's caret
/// stands right after the comment in the header or note being edited, 12-18): a byte of `marked`
/// (paragraphs joined by `\n`). Right after the comment's mark when it is the `comment`th of the
/// `line`th paragraph, else (a comment taken away) at byte `plain` of that paragraph's letters.
pub(crate) fn box_caret_after_comment(marked: &str, line: usize, comment: Option<usize>, plain: usize) -> Option<usize> {
    use jueony_editor_native::{HIDDEN_COMMENT_MARK as COMMENT, OVERLAP_MARK as OVERLAP};
    let start: usize = marked.split('\n').take(line).map(|text| text.len() + 1).sum();
    let text = marked.split('\n').nth(line)?;
    if let Some(comment) = comment {
        let (at, mark) = text.char_indices().filter(|&(_, ch)| ch == COMMENT).nth(comment)?;
        return Some(start + at + mark.len_utf8());
    }
    let mut letters = 0;
    for (at, ch) in text.char_indices() {
        if letters == plain {
            return Some(start + at);
        }
        if ch != COMMENT && ch != OVERLAP {
            letters += ch.len_utf8();
        }
    }
    (letters == plain).then_some(start + text.len())
}

/// What 글자 겹치기 from the box of a 머리말/꼬리말 holding some means, its text showing
/// [`jueony_editor_native::OVERLAP_MARK`] for each.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MarkedTarget {
    /// 고치기 of the overlap with this index (in order) — its mark is the block, or the caret
    /// stands right after it.
    Mark(usize),
    /// 넣기 over this block of the text without marks (its letters, and the block's bytes).
    Text(String, usize, usize),
}

/// What the box's block `units` (UTF-16 offsets in `marked`) asks 글자 겹치기 for; `None` for a
/// block that holds a mark among other text.
pub(crate) fn marked_overlap_target(marked: &str, units: (usize, usize)) -> Option<MarkedTarget> {
    let mark = jueony_editor_native::OVERLAP_MARK;
    let byte = |unit: usize| marked.char_indices().map(|(index, _)| index).chain([marked.len()])
        .find(|&index| marked[..index].encode_utf16().count() == unit);
    let (first, second) = (byte(units.0)?, byte(units.1)?);
    let (start, end) = (first.min(second), first.max(second));
    let marks_before = |at: usize| marked[..at].matches(mark).count();
    let block = &marked[start..end];
    if block.chars().eq([mark]) {
        return Some(MarkedTarget::Mark(marks_before(start)));
    }
    if block.is_empty() && marked[..start].ends_with(mark) {
        return Some(MarkedTarget::Mark(marks_before(start) - 1));
    }
    let comment = jueony_editor_native::HIDDEN_COMMENT_MARK;
    if block.contains([mark, comment]) {
        return None;
    }
    // A 숨은 설명's mark is no letter either.
    let plain: String = marked.chars().filter(|&ch| ch != mark && ch != comment).collect();
    let shift = |at: usize| at - marks_before(at) * mark.len_utf8() - marked[..at].matches(comment).count() * comment.len_utf8();
    Some(MarkedTarget::Text(plain, shift(start), shift(end)))
}

/// The block's replacement after `conversion`, or None when no character in it changes. `start`
/// and `end` are UTF-16 offsets into `text` (either order); a surrogate pair cut by them, or text
/// that is not UTF-16, is left alone.
pub(crate) fn converted_selection(text: &[u16], start: usize, end: usize, conversion: CharacterConversion) -> Option<Vec<u16>> {
    let selected = String::from_utf16(text.get(start.min(end)..start.max(end))?).ok()?;
    let old: Vec<char> = selected.chars().collect();
    let new = jueony_editor_native::convert_characters(&old, conversion);
    (new != old).then(|| new.iter().collect::<String>().encode_utf16().collect())
}

/// The block's replacement after the changes `plan` makes in it (byte ranges of the block's
/// text, in order), or None when nothing changes.
fn planned_selection(
    text: &[u16], start: usize, end: usize, plan: impl FnOnce(&str) -> Vec<(std::ops::Range<usize>, String)>,
) -> Option<Vec<u16>> {
    let selected = String::from_utf16(text.get(start.min(end)..start.max(end))?).ok()?;
    let mut result = selected.clone();
    for (range, new) in plan(&selected).into_iter().rev() {
        result.replace_range(range, &new);
    }
    (result != selected).then(|| result.encode_utf16().collect())
}

/// 간체/번체 바꾸기 on the block: 간체를 번체로 (`traditional`) or 번체를 간체로.
pub(crate) fn chinese_selection(text: &[u16], start: usize, end: usize, traditional: bool) -> Option<Vec<u16>> {
    planned_selection(text, start, end, |block| crate::chinese_conversion::plan(block, 0..block.len(), traditional))
}

/// 한글로 바꾸기 on the block; `choose` answers 한글 선택하여 바꾸기 for each Hanja with several
/// readings. The box holds plain text, so only a non-Hanja character ends a 漢字(한글) run.
pub(crate) fn hangul_selection(
    text: &[u16], start: usize, end: usize, options: crate::hangul_conversion::Options,
    choose: &mut dyn FnMut(char, &[char]) -> Option<char>,
) -> Option<Vec<u16>> {
    planned_selection(text, start, end, |block| crate::hangul_conversion::plan(block, 0..block.len(), &[], options, choose))
}

/// What 한자로 바꾸기 (F9) converts in a story's text: a registered or dictionary word, or one
/// Hangul syllable, with its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HanjaTarget {
    Word { bytes: std::ops::Range<usize>, hangul: String, written: Vec<String> },
    Syllable { bytes: std::ops::Range<usize>, syllable: char },
}

impl HanjaTarget {
    pub(crate) fn bytes(&self) -> std::ops::Range<usize> {
        match self {
            Self::Word { bytes, .. } | Self::Syllable { bytes, .. } => bytes.clone(),
        }
    }
}

/// F9 in `text` with the block `selected` (bytes; empty for the caret), as in the body
/// (`Preview::hanja_word_target`, `hanja_dictionary_target` and `hanja_target`): a registered word
/// ending at the caret or making up the block, then a dictionary word ending at the caret or making
/// up the block, then a block of one Hangul syllable or the syllable before the caret, when it has
/// Hanja. None when there is nothing to convert, which Hangul reports in an error box.
pub(crate) fn hanja_target(text: &str, selected: std::ops::Range<usize>, words: &crate::hanja_words::HanjaWords) -> Option<HanjaTarget> {
    let block = !selected.is_empty();
    let before = text.get(..selected.end)?;
    let end = selected.end;
    let user = words.word_ending(before).map(|(length, hangul, written)| (end - length..end, hangul, written))
        .filter(|(bytes, _, _)| !block || bytes.start == selected.start);
    let reach = if block { text.get(selected.clone())? } else { before };
    let dictionary = crate::hanja_dictionary::word_ending(reach).filter(|(length, _, _)| !block || *length == reach.len())
        .map(|(length, hangul, written)| {
            (end - length..end, hangul.to_owned(), written.iter().map(|word| (*word).to_owned()).collect())
        });
    if let Some((bytes, hangul, written)) = crate::hanja_dialog::merged_word_target(user, dictionary) {
        return Some(HanjaTarget::Word { bytes, hangul, written });
    }
    let bytes = if block { selected } else { before.char_indices().last()?.0..end };
    let mut chars = text.get(bytes.clone())?.chars();
    let syllable = chars.next().filter(|ch| crate::hanja::is_syllable(*ch) && chars.next().is_none())?;
    (!crate::hanja::candidates(syllable).is_empty()).then_some(HanjaTarget::Syllable { bytes, syllable })
}

/// Shows 한자로 바꾸기 for `target` and gives what goes in its place in the chosen 입력 형식, or
/// None when it was cancelled; `None` for no target shows Hangul's error box.
pub(crate) fn choose_hanja_replacement(owner: HWND, target: Option<HanjaTarget>) -> Option<String> {
    match target? {
        HanjaTarget::Word { hangul, written, .. } => {
            let (hanja, form) = crate::hanja_dialog::choose_hanja_word(owner, &hangul, written)?;
            Some(crate::hanja_words::formatted_word(&hanja, &hangul, form))
        }
        HanjaTarget::Syllable { syllable, .. } => {
            let (hanja, form) = crate::hanja_dialog::choose_hanja(owner, syllable)?;
            Some(crate::hanja::formatted(hanja, syllable, form))
        }
    }
}

/// 한자로 바꾸기 (F9) in the box, as in the body: the word or syllable at the box's caret or block
/// becomes the chosen Hanja (one EDIT undo step, so one undo step in the story when the box
/// applies), with the caret after it; with nothing to convert Hangul's error box says so.
fn convert_to_hanja(edit: HWND, owner: HWND) {
    let units = text(edit);
    let (start, end) = selection(edit);
    let Ok(content) = String::from_utf16(&units) else { return };
    let byte = |unit: usize| content.char_indices().map(|(index, _)| index).chain([content.len()])
        .find(|&index| content[..index].encode_utf16().count() == unit);
    let (Some(first), Some(second)) = (byte(start.min(end)), byte(start.max(end))) else { return };
    let target = hanja_target(&content, first..second, &crate::hanja_words::load());
    let Some(bytes) = target.as_ref().map(HanjaTarget::bytes) else {
        crate::hanja_dialog::report_nothing_to_convert(owner);
        return;
    };
    let Some(replacement) = choose_hanja_replacement(owner, target) else { return };
    let from = content[..bytes.start].encode_utf16().count();
    let to = from + content[bytes].encode_utf16().count();
    let mut wide: Vec<u16> = replacement.encode_utf16().collect();
    let after = from + wide.len();
    wide.push(0);
    unsafe {
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(from)), Some(LPARAM(to as isize)));
        SendMessageW(edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(wide.as_ptr() as isize)));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(after)), Some(LPARAM(after as isize)));
    }
}

/// Puts `replacement` in place of the block (one EDIT undo step) and selects it.
fn replace_block(edit: HWND, start: usize, mut replacement: Vec<u16>) {
    let length = replacement.len();
    replacement.push(0);
    unsafe {
        SendMessageW(edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(replacement.as_ptr() as isize)));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM((start + length) as isize)));
    }
}

fn selection(edit: HWND) -> (usize, usize) {
    let (mut start, mut end) = (0u32, 0u32);
    unsafe {
        SendMessageW(edit, EM_GETSEL, Some(WPARAM((&mut start as *mut u32) as usize)), Some(LPARAM((&mut end as *mut u32) as isize)))
    };
    (start as usize, end as usize)
}

fn text(edit: HWND) -> Vec<u16> {
    let length = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
    let mut units = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(edit, &mut units) }.max(0) as usize;
    units.truncate(read);
    units
}

thread_local! {
    /// The text and the block (UTF-16 ends, start first) of the box that applied last.
    static APPLIED_BLOCK: std::cell::RefCell<Option<(String, (usize, usize))>> = const { std::cell::RefCell::new(None) };
}

/// Forgets the block of the box that applied last; called as a box opens.
pub(crate) fn clear_block() {
    APPLIED_BLOCK.with(|block| block.borrow_mut().take());
}

/// The box's text as it holds it and its block (UTF-16 ends).
pub(crate) fn text_and_block(edit: HWND) -> (String, (usize, usize)) {
    (String::from_utf16_lossy(&text(edit)), selection(edit))
}

/// Keeps the text and block of `edit` as its box applies, so that 편집 > 글자 바꾸기 can work on
/// that block in the story afterwards (see `preview::story_conversion`).
pub(crate) fn remember_block(edit: HWND) {
    let (start, end) = selection(edit);
    let applied = String::from_utf16(&text(edit)).ok().map(|text| (text, (start.min(end), start.max(end))));
    APPLIED_BLOCK.with(|block| *block.borrow_mut() = applied);
}

/// The text and block of the box that applied last (taken once), if a box applied since the
/// last [`clear_block`].
pub(crate) fn take_block() -> Option<(String, (usize, usize))> {
    APPLIED_BLOCK.with(|block| block.borrow_mut().take())
}

/// Converts the block of `edit` in place (one EDIT undo step) and keeps it selected. False when
/// there is no block or nothing in it changes.
pub(crate) fn convert_block(edit: HWND, conversion: CharacterConversion) -> bool {
    let (start, end) = selection(edit);
    if start == end {
        return false;
    }
    let Some(replacement) = converted_selection(&text(edit), start, end, conversion) else { return false };
    replace_block(edit, start.min(end), replacement);
    true
}

/// 간체/번체 바꾸기 on the box's block after its dialog; nothing without a block, as in Hangul.
fn convert_chinese(edit: HWND, owner: HWND) {
    let (start, end) = selection(edit);
    if start == end {
        return;
    }
    let Some(traditional) = crate::character_conversion_dialog::choose_chinese(owner) else { return };
    if let Some(replacement) = chinese_selection(&text(edit), start, end, traditional) {
        replace_block(edit, start.min(end), replacement);
    }
}

/// 한글로 바꾸기 on the box's block after its dialog, asking for each Hanja with several readings.
fn convert_to_hangul(edit: HWND, owner: HWND) {
    let (start, end) = selection(edit);
    if start == end {
        return;
    }
    let Some(options) = crate::hangul_conversion_dialog::choose_options(owner) else { return };
    let mut choose = |hanja: char, readings: &[char]| crate::hangul_conversion_dialog::choose_reading(owner, hanja, readings);
    if let Some(replacement) = hangul_selection(&text(edit), start, end, options, &mut choose) {
        replace_block(edit, start.min(end), replacement);
    }
}

/// Runs a 글자 바꾸기 item on the box, then gives the box its focus back.
fn run(edit: HWND, owner: HWND, item: Item) {
    match item {
        Item::Convert(dialog) => {
            if let Some(conversion) = crate::character_conversion_dialog::choose(owner, dialog) {
                convert_block(edit, conversion);
            }
        }
        Item::Hanja => convert_to_hanja(edit, owner),
        Item::Hangul => convert_to_hangul(edit, owner),
        Item::Chinese => convert_chinese(edit, owner),
        _ => return,
    }
    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(edit)) };
}

/// The 서식 command a key gives in a story box holding a block: 진하게 (Ctrl+B), 기울임 (Ctrl+I), 밑줄
/// (Ctrl+U), 글자 모양 (Alt+L), 문단 모양 (Alt+T) and the Ctrl+Shift 정렬 keys, as in the body.
pub(crate) fn format_command(edit: HWND, word: WPARAM) -> Option<crate::document_menu::MenuCommand> {
    use crate::document_menu::MenuCommand as M;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    let command = match (down(VK_CONTROL.0), down(VK_MENU.0), down(VK_SHIFT.0), word.0 as u8) {
        (true, false, false, b'B') => M::Bold,
        (true, false, false, b'I') => M::Italic,
        (true, false, false, b'U') => M::Underline,
        (false, true, false, b'L') => M::CharacterShapeDialog,
        (false, true, false, b'T') => M::ParagraphShapeDialog,
        (true, false, true, b'L') => M::ParagraphLeft,
        (true, false, true, b'C') => M::ParagraphCenter,
        (true, false, true, b'R') => M::ParagraphRight,
        (true, false, true, b'M') => M::ParagraphJustify,
        (true, false, true, b'T') => M::ParagraphDistribute,
        // Ctrl+], Ctrl+[, Alt+Shift+E and Alt+Shift+R: 글자 크게 and 작게.
        (true, false, false, 0xDD) | (false, true, true, b'E') => M::BodySizeLarger,
        (true, false, false, 0xDB) | (false, true, true, b'R') => M::BodySizeSmaller,
        _ => return None,
    };
    // An open 머리말 or note box also takes character changes at its caret, for what is typed next.
    if crate::window::window_box_format::formats_open_box()
        && matches!(command, M::Bold | M::Italic | M::Underline | M::BodySizeLarger | M::BodySizeSmaller)
    {
        return Some(command);
    }
    let (mut start, mut end) = (0_u32, 0_u32);
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            edit, windows::Win32::UI::Controls::EM_GETSEL,
            Some(WPARAM(&mut start as *mut u32 as usize)), Some(LPARAM(&mut end as *mut u32 as isize)),
        )
    };
    (start != end).then_some(command)
}

/// Posts `command` to the window the box `window` belongs to; it runs once the box has closed.
pub(crate) fn run_on_owner(window: HWND, command: crate::document_menu::MenuCommand) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow, PostMessageW, WM_COMMAND};
    if let Ok(owner) = unsafe { GetWindow(window, GW_OWNER) } {
        let _ = unsafe { PostMessageW(Some(owner), WM_COMMAND, WPARAM(command as usize), LPARAM(0)) };
    }
}

/// WM_KEYDOWN or WM_SYSKEYDOWN of a box's edit control: F9 runs 한자로 바꾸기, Alt+F9 한글로 바꾸기
/// and Alt+Shift+F9 간체/번체 바꾸기 on the box, as those keys do in the body. True when the key
/// was one of them.
pub(crate) fn shortcut(edit: HWND, owner: HWND, key: WPARAM, busy: &std::cell::Cell<bool>) -> bool {
    if let Some(command) = format_command(edit, key) {
        if crate::window::window_box_format::formats_open_box() {
            busy.set(true);
            crate::window::window_box_format::format_in_box(owner, edit, command);
            busy.set(false);
            return true;
        }
        // The box applies and leaves its block; 서식's command then runs on that block.
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(owner), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND,
                WPARAM(windows::Win32::UI::WindowsAndMessaging::IDOK.0 as usize), LPARAM(0),
            );
        }
        run_on_owner(owner, command);
        return true;
    }
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_F9, VK_MENU, VK_SHIFT};
    let down = |key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    if key.0 != usize::from(VK_F9.0) || down(VK_CONTROL) {
        return false;
    }
    let item = match (down(VK_MENU), down(VK_SHIFT)) {
        (true, true) => Item::Chinese,
        (true, false) => Item::Hangul,
        (false, false) => Item::Hanja,
        // Shift+F9 is 한자 사전, which the box leaves alone.
        (false, true) => return false,
    };
    busy.set(true);
    run(edit, owner, item);
    busy.set(false);
    true
}

/// WM_CONTEXTMENU of a box's edit control: the edit commands and the three 글자 바꾸기, run on
/// the box. `busy` is set while the menu or a 바꾸기 dialog is open, so a box that closes when it
/// loses the mouse or the activation can wait. Returns after the chosen command has run.
pub(crate) fn context_menu(edit: HWND, owner: HWND, position: LPARAM, busy: &std::cell::Cell<bool>) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
    let (start, end) = selection(edit);
    let block = start != end;
    let can_undo = unsafe { SendMessageW(edit, EM_CANUNDO, None, None) }.0 != 0;
    let mut items = Vec::new();
    let mut add = |item: Item, label: &str, enabled: bool| {
        items.push(item);
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let flags = if enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
        let _ = unsafe { AppendMenuW(menu, flags, items.len(), PCWSTR(wide.as_ptr())) };
    };
    let separator = || {
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    };
    add(Item::Undo, "되돌리기(&U)", can_undo);
    separator();
    add(Item::Cut, "오려 두기(&T)", block);
    add(Item::Copy, "복사하기(&C)", block);
    add(Item::Paste, "붙이기(&P)", true);
    add(Item::Clear, "지우기(&D)", block);
    separator();
    add(Item::SelectAll, "모두 선택(&A)", true);
    separator();
    add(Item::Hanja, "한자로 바꾸기(&H)...\tF9", true);
    add(Item::Hangul, "한글로 바꾸기(&K)...\tAlt+F9", block);
    add(Item::Convert(Dialog::Case), "대문자/소문자 바꾸기(&L)...", block);
    add(Item::Convert(Dialog::Width), "전각/반각 바꾸기(&W)...", block);
    add(Item::Convert(Dialog::Kana), "일어 바꾸기(&J)...", block);
    // 복사하기 has C here, so 간체/번체 바꾸기 takes S.
    add(Item::Chinese, "간체/번체 바꾸기(&S)...\tAlt+Shift+F9", block);
    if OVERLAP_ENTRY.with(|entry| entry.get().0) {
        separator();
        add(Item::Overlap, "글자 겹치기(&O)...", true);
        // 입력 > 주석 > 숨은 설명, which Hangul 2024 runs in a header or a note being edited (12-17).
        add(Item::HiddenComment, "숨은 설명(&M)", true);
        add(Item::Equation, "수식(&Q)...", true);
    }
    // From the keyboard (-1, -1) the menu opens at the caret.
    let (mut x, mut y) = ((position.0 & 0xFFFF) as i16 as i32, ((position.0 >> 16) & 0xFFFF) as i16 as i32);
    if x == -1 && y == -1 {
        let mut caret = POINT::default();
        if unsafe { GetCaretPos(&mut caret) }.is_ok() && unsafe { ClientToScreen(edit, &mut caret) }.as_bool() {
            (x, y) = (caret.x, caret.y);
        }
    }
    busy.set(true);
    let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, owner, None) };
    let _ = unsafe { DestroyMenu(menu) };
    let item = usize::try_from(chosen.0).ok().and_then(|chosen| items.get(chosen.checked_sub(1)?)).copied();
    match item {
        Some(Item::Undo) => { unsafe { SendMessageW(edit, WM_UNDO, None, None) }; }
        Some(Item::Cut) => { unsafe { SendMessageW(edit, WM_CUT, None, None) }; }
        Some(Item::Copy) => { unsafe { SendMessageW(edit, WM_COPY, None, None) }; }
        Some(Item::Paste) => { unsafe { SendMessageW(edit, WM_PASTE, None, None) }; }
        Some(Item::Clear) => { unsafe { SendMessageW(edit, WM_CLEAR, None, None) }; }
        Some(Item::SelectAll) => { unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) }; }
        Some(item @ (Item::Convert(_) | Item::Hanja | Item::Hangul | Item::Chinese)) => run(edit, owner, item),
        Some(Item::Overlap) => {
            // The box applies what was typed; the 글자 겹치기 goes in at its block after it closed.
            OVERLAP_ENTRY.with(|entry| entry.set((true, Some((start.min(end), start.max(end))))));
            let _ = unsafe { PostMessageW(Some(owner), WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(0)) };
        }
        Some(item @ (Item::HiddenComment | Item::Equation)) => {
            EQUATION_REQUEST.with(|request| request.set(matches!(item, Item::Equation)));
            // The box applies what was typed; the comment goes in at its caret after it closed.
            COMMENT_REQUEST.with(|request| request.set(Some((start.min(end), start.max(end)))));
            let _ = unsafe { PostMessageW(Some(owner), WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(0)) };
        }
        None => {}
    }
    busy.set(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// A box of a line a paragraph (12-18) shows them joined by CRLF: a block within one line names
    /// that paragraph and its place there; one over the CRLF names none.
    #[test]
    fn a_block_in_a_box_of_lines_names_its_paragraph() {
        let mark = jueony_editor_native::HIDDEN_COMMENT_MARK;
        let marked = format!("첫째\n둘{mark}끝\n🙂셋");
        assert_eq!(box_line(&marked, (1, 2)), Some((0, "첫째", (1, 2))));
        assert_eq!(box_line(&marked, (2, 2)), Some((0, "첫째", (2, 2))));
        assert_eq!(box_line(&marked, (4, 4)), Some((1, format!("둘{mark}끝").as_str(), (0, 0))));
        assert_eq!(box_line(&marked, (6, 5)), Some((1, format!("둘{mark}끝").as_str(), (2, 1))));
        assert_eq!(box_line(&marked, (9, 11)), Some((2, "🙂셋", (0, 2))));
        assert_eq!(box_line(&marked, (2, 4)), None);
        assert_eq!(box_line(&marked, (3, 3)), None, "between CR and LF");
        assert_eq!(box_line("한 줄", (0, 3)), Some((0, "한 줄", (0, 3))));
    }

    /// After a comment's screen closes the box's caret stands right after the comment's mark
    /// (Hangul 2024's caret after `CloseEx`, 12-18), or where its letters put it.
    #[test]
    fn the_box_caret_comes_back_right_after_the_comment() {
        use jueony_editor_native::{HIDDEN_COMMENT_MARK as COMMENT, OVERLAP_MARK as OVERLAP};
        let marked = format!("첫째\n{COMMENT}둘{OVERLAP}{COMMENT}끝");
        let line_two = "첫째\n".len();
        assert_eq!(box_caret_after_comment(&marked, 1, Some(0), 0), Some(line_two + COMMENT.len_utf8()));
        assert_eq!(box_caret_after_comment(&marked, 1, Some(1), 0), Some(format!("첫째\n{COMMENT}둘{OVERLAP}{COMMENT}").len()));
        assert_eq!(box_caret_after_comment(&marked, 1, Some(2), 0), None);
        assert_eq!(box_caret_after_comment(&marked, 0, None, "첫".len()), Some("첫".len()));
        assert_eq!(box_caret_after_comment(&marked, 1, None, "둘끝".len()), Some(marked.len()));
        assert_eq!(box_caret_after_comment(&marked, 1, None, 99), None);
        assert_eq!(box_caret_after_comment("머리", 0, None, "머리".len()), Some("머리".len()));
    }

    /// F9 in a box finds what the body's F9 finds (12-17: Hangul 2024 opens 한자로 바꾸기 for the
    /// syllable before the caret in a 머리말 being edited): a registered word ending at the caret
    /// or making up the block, a dictionary word ending at the caret, then one syllable.
    #[test]
    fn f9_in_a_box_finds_the_word_or_syllable_the_body_would() {
        let mut words = crate::hanja_words::HanjaWords::default();
        let none = words.clone();
        let text = "머리 대한민국 한 abc";
        let end_of = |part: &str| text.find(part).unwrap() + part.len();
        let caret = |at: usize| at..at;
        // A dictionary word before the caret, two syllables or more.
        let Some(HanjaTarget::Word { bytes, hangul, written }) = hanja_target(text, caret(end_of("대한민국")), &none) else { panic!() };
        assert_eq!((bytes, hangul.as_str()), (text.find("대한민국").unwrap()..end_of("대한민국"), "대한민국"));
        assert!(written.iter().any(|word| word == "大韓民國"));
        // One syllable before the caret or as the block.
        let han = text.find("한 ").unwrap();
        assert_eq!(hanja_target(text, caret(han + "한".len()), &none), Some(HanjaTarget::Syllable { bytes: han..han + "한".len(), syllable: '한' }));
        assert_eq!(hanja_target(text, han..han + "한".len(), &none), Some(HanjaTarget::Syllable { bytes: han..han + "한".len(), syllable: '한' }));
        // A block of a dictionary word is that word, one of more than it is none.
        assert!(matches!(hanja_target(text, text.find("대한민국").unwrap()..end_of("대한민국"), &none), Some(HanjaTarget::Word { .. })));
        assert_eq!(hanja_target(text, 0..end_of("대한민국"), &none), None);
        // Nothing to convert after Latin letters or a blank.
        assert_eq!(hanja_target(text, caret(text.len()), &none), None);
        assert_eq!(hanja_target(text, caret(end_of("머리 ")), &none), None);
        assert_eq!(hanja_target(text, caret(0), &none), None);
        // A registered word goes first, at the caret or as the whole block.
        assert!(words.add("민국", "民國"));
        let registered = Some(HanjaTarget::Word { bytes: end_of("대한")..end_of("대한민국"), hangul: "민국".into(), written: vec!["民國".into()] });
        assert_eq!(hanja_target(text, end_of("대한")..end_of("대한민국"), &words), registered);
        assert_eq!(hanja_target(text, caret(end_of("대한민국")), &words), registered, "the user's word before the dictionary's, as in the body");
        let Some(HanjaTarget::Word { written, .. }) = hanja_target(text, text.find("대한민국").unwrap()..end_of("대한민국"), &words) else { panic!() };
        assert!(written.iter().any(|word| word == "大韓民國"), "the block is the dictionary's word, not the registered one");
        // A cut character is no target.
        assert_eq!(hanja_target(text, caret(1), &none), None);
    }

    /// Only the boxes shown through `with_overlap_entry` offer 글자 겹치기, and each gets back only
    /// what was asked in it.
    #[test]
    fn only_header_and_note_boxes_take_an_overlap_request() {
        assert!(!OVERLAP_ENTRY.with(|entry| entry.get().0));
        let (inner, asked) = with_overlap_entry(|| {
            assert!(OVERLAP_ENTRY.with(|entry| entry.get().0));
            OVERLAP_ENTRY.with(|entry| entry.set((true, Some((1, 3)))));
            with_overlap_entry(|| 7)
        });
        assert_eq!((inner, asked), ((7, None), Some((1, 3))));
        assert_eq!(OVERLAP_ENTRY.with(|entry| entry.get()), (false, None));
    }

    /// In the box of a 머리말 holding 글자 겹치기 (머리￼뒤￼, 12-17): a mark chosen, or the caret
    /// right after one, asks for that one's 고치기; a block of letters for a new one over them in
    /// the text without marks; a block holding a mark among letters for nothing.
    #[test]
    fn a_marked_header_box_asks_for_a_change_or_a_new_overlap() {
        let mark = jueony_editor_native::OVERLAP_MARK;
        let marked = format!("머리{mark}뒤{mark}");
        assert_eq!(marked_overlap_target(&marked, (2, 3)), Some(MarkedTarget::Mark(0)));
        assert_eq!(marked_overlap_target(&marked, (3, 3)), Some(MarkedTarget::Mark(0)));
        assert_eq!(marked_overlap_target(&marked, (5, 4)), Some(MarkedTarget::Mark(1)));
        assert_eq!(marked_overlap_target(&marked, (5, 5)), Some(MarkedTarget::Mark(1)));
        assert_eq!(marked_overlap_target(&marked, (3, 4)), Some(MarkedTarget::Text("머리뒤".into(), "머리".len(), "머리뒤".len())));
        assert_eq!(marked_overlap_target(&marked, (0, 0)), Some(MarkedTarget::Text("머리뒤".into(), 0, 0)));
        assert_eq!(marked_overlap_target(&marked, (1, 4)), None);
        assert_eq!(marked_overlap_target(&marked, (9, 9)), None);
    }

    /// 숨은 설명 from a 머리말 or 각주 box (12-17: Hangul 2024 puts one at the caret in a header or
    /// a note being edited): at the caret a new one goes in at that byte of the text without
    /// marks; a comment's mark chosen opens that comment; any other block asks for nothing. The
    /// box asks it only through `with_overlap_entry`, once.
    #[test]
    fn a_box_asks_for_a_new_comment_at_its_caret_or_opens_a_chosen_one() {
        let (comment, overlap) = (jueony_editor_native::HIDDEN_COMMENT_MARK, jueony_editor_native::OVERLAP_MARK);
        assert_eq!(box_comment_target("머리말", (2, 2)), Some(BoxComment::Insert("머리".len())));
        assert_eq!(box_comment_target("머리말", (0, 0)), Some(BoxComment::Insert(0)));
        assert_eq!(box_comment_target("머리말", (3, 3)), Some(BoxComment::Insert("머리말".len())));
        assert_eq!(box_comment_target("머리말", (1, 2)), None);
        let marked = format!("머{comment}리{overlap}말{comment}");
        assert_eq!(box_comment_target(&marked, (5, 5)), Some(BoxComment::Insert("머리말".len())));
        assert_eq!(box_comment_target(&marked, (4, 4)), Some(BoxComment::Insert("머리".len())));
        assert_eq!(box_comment_target(&marked, (1, 2)), Some(BoxComment::Open(0)));
        assert_eq!(box_comment_target(&marked, (6, 5)), Some(BoxComment::Open(1)));
        assert_eq!(box_comment_target(&marked, (3, 4)), None, "a 글자 겹치기 mark is no comment");
        assert_eq!(box_comment_target(&marked, (9, 9)), None);
        // 글자 겹치기 over a box holding a comment's mark counts only its own marks.
        assert_eq!(marked_overlap_target(&marked, (3, 4)), Some(MarkedTarget::Mark(0)));
        assert_eq!(marked_overlap_target(&marked, (4, 5)), Some(MarkedTarget::Text("머리말".into(), "머리".len(), "머리말".len())));
        assert_eq!(marked_overlap_target(&marked, (1, 2)), None);
        COMMENT_REQUEST.with(|request| request.set(Some((1, 1))));
        let ((), _) = with_overlap_entry(|| COMMENT_REQUEST.with(|request| request.set(Some((2, 2)))));
        assert_eq!(take_comment_request(), Some((2, 2)));
        assert_eq!(take_comment_request(), None);
    }

    #[test]
    fn a_box_block_converts_its_characters_one_for_one() {
        // "head abc" with "abc" selected, as in the header Hangul converted (12-15).
        let text = units("head abc");
        assert_eq!(converted_selection(&text, 5, 8, CharacterConversion::Case(0)), Some(units("ABC")));
        // Either direction, and each kind of 글자 바꾸기.
        assert_eq!(converted_selection(&text, 8, 0, CharacterConversion::Case(3)), Some(units("Head Abc")));
        assert_eq!(converted_selection(&text, 0, 4, CharacterConversion::Width { full: true, targets: 0b10 }), Some(units("ｈｅａｄ")));
        let kana = units("ひらがな");
        assert_eq!(converted_selection(&kana, 0, 4, CharacterConversion::Kana { katakana: true }), Some(units("ヒラガナ")));
        // Nothing to change, a block outside the text and half a surrogate pair.
        assert_eq!(converted_selection(&text, 0, 4, CharacterConversion::Case(0)).map(|_| ()), Some(()));
        assert_eq!(converted_selection(&units("ABC"), 0, 3, CharacterConversion::Case(0)), None);
        assert_eq!(converted_selection(&text, 5, 20, CharacterConversion::Case(0)), None);
        let emoji = units("a\u{1F600}b");
        assert_eq!(converted_selection(&emoji, 0, 2, CharacterConversion::Case(0)), None);
        assert_eq!(converted_selection(&emoji, 0, 4, CharacterConversion::Case(0)), Some(units("A\u{1F600}B")));
    }

    /// Measured in Hangul 2024 while editing a 머리말 and a 각주 (12-16): each 글자 바꾸기 of the
    /// 편집 menu changes the block there, Hangul's own width pairs included.
    #[test]
    fn every_conversion_hangul_runs_in_a_header_or_note_changes_the_box_block() {
        let full = CharacterConversion::Width { full: true, targets: 31 };
        let half = CharacterConversion::Width { full: false, targets: 31 };
        let line = units("x ‘x“ 『y』 汉语 韓國 ひら");
        let range = |needle: &str| {
            let text = String::from_utf16(&line).unwrap();
            let start = text[..text.find(needle).unwrap()].encode_utf16().count();
            (start, start + needle.encode_utf16().count())
        };
        let (start, end) = range("‘x“");
        assert_eq!(converted_selection(&line, start, end, full), Some(units("\u{A850}ｘ\u{A852}")));
        let (start, end) = range("『y』");
        assert_eq!(converted_selection(&line, start, end, half), Some(units("\u{A854}y\u{A855}")));
        let (start, end) = range("汉语");
        assert_eq!(chinese_selection(&line, start, end, true), Some(units("漢語")));
        assert_eq!(chinese_selection(&line, end, start, false), None);
        let (start, end) = range("韓國");
        let mut never = |_: char, _: &[char]| -> Option<char> { panic!("one reading each") };
        let options = crate::hangul_conversion::Options::DEFAULT;
        assert_eq!(hangul_selection(&line, start, end, options, &mut never), Some(units("한국")));
        let bracket = crate::hangul_conversion::Options { bracket: true, ..options };
        assert_eq!(hangul_selection(&line, start, end, bracket, &mut never), Some(units("韓國(한국)")));
        let (start, end) = range("ひら");
        assert_eq!(converted_selection(&line, start, end, CharacterConversion::Kana { katakana: true }), Some(units("ヒラ")));
        // A Hanja with several readings asks; 취소 leaves it.
        let lee = units("李金");
        let mut asked = Vec::new();
        let mut choose = |hanja: char, readings: &[char]| {
            asked.push((hanja, readings.to_vec()));
            (hanja == '金').then_some('김')
        };
        assert_eq!(hangul_selection(&lee, 0, 2, options, &mut choose), Some(units("李김")));
        assert_eq!(asked, [('李', vec!['리', '이']), ('金', vec!['금', '김'])]);
        assert_eq!(hangul_selection(&units("abc"), 0, 3, options, &mut never), None);
    }

    /// What the 각주 box gives back after 글자 바꾸기 replaces the note's characters one for one,
    /// each keeping its shape, as one undo step.
    #[test]
    fn a_note_box_conversion_applies_as_one_undo_step() {
        use jueony_editor_native::note_editing::BodyNoteKind;
        let mut preview = crate::preview::Preview::new().unwrap();
        for unit in "본문".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        // A new note's text starts after its number; typing goes after what it holds.
        let (version, address, prefix) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
        let typed = format!("{prefix}note ‘abc’");
        assert_eq!(preview.apply_body_note_text(version, address, &prefix, &typed), Ok(true));
        let (version, address, original) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
        assert_eq!(original, typed);
        let text = units(&original);
        let start = prefix.encode_utf16().count();
        let block = converted_selection(&text, start, text.len(), CharacterConversion::Width { full: true, targets: 31 }).unwrap();
        assert_eq!(String::from_utf16(&block).unwrap(), "ｎｏｔｅ　\u{A850}ａｂｃ\u{A851}");
        let edited = format!("{prefix}{}", String::from_utf16(&block).unwrap());
        assert_eq!(preview.apply_body_note_text(version, address, &original, &edited), Ok(true));
        let (converted, _, text) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
        assert_eq!(text, edited);
        assert_eq!(converted.revision, version.revision + 1);
        preview.restore_history(false);
        assert_eq!(preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap().2, typed);
    }

    /// What the 머리말 box gives back after 글자 바꾸기 applies as one undo step (Hangul 2024
    /// converts a block in a header as one, 12-14).
    #[test]
    fn a_header_box_conversion_applies_as_one_undo_step() {
        use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate};
        let mut preview = crate::preview::Preview::new().unwrap();
        let target = preview.header_footer_target();
        preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(preview.apply_header_footer_text(version, address, &original, "head abc"), Ok(true));
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(original, "head abc");
        let block = converted_selection(&units(&original), 5, 8, CharacterConversion::Case(0)).unwrap();
        let edited = format!("head {}", String::from_utf16(&block).unwrap());
        assert_eq!(preview.apply_header_footer_text(version, address, &original, &edited), Ok(true));
        let (converted, address, text) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(text, "head ABC");
        assert_eq!(converted.revision, version.revision + 1);
        // Wider characters keep the count and change too.
        let wide = String::from_utf16(&converted_selection(&units(&text), 0, 8, CharacterConversion::Width { full: true, targets: 0b11111 }).unwrap()).unwrap();
        assert_eq!(preview.apply_header_footer_text(converted, address, &text, &wide), Ok(true));
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "ｈｅａｄ　ＡＢＣ");
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2, "head abc");
    }
}
