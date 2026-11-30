use std::{cell::Cell, fmt};

use jueony_editor_native::workspaces::{ActivityEditOutcome, ActivityEnd, ActivityRecord, ActivityUsage,
    ChatMessage, ChatThread, MessageRole, ThreadId, Workspace};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::EM_SETLIMITTEXT,
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT,
                DialogBoxIndirectParamW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY,
                EndDialog, GetDlgItem, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
                IDCANCEL, PostMessageW, SB_BOTTOM, SendMessageW, SetDlgItemTextW, WM_CLOSE, WM_COMMAND,
                WM_INITDIALOG, WM_VSCROLL,
                WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
                WS_VSCROLL,
            },
        },
    },
    core::{Error, PCWSTR},
};

const CLOSE: u16 = IDCANCEL.0 as u16;
const WORKSPACE: u16 = 100;
const THREAD: u16 = 101;
const TRANSCRIPT: u16 = 102;
const STATUS: u16 = 103;
const FAILED: isize = 3;
const MAX_VISIBLE_MESSAGES: usize = 32;
const MAX_TRANSCRIPT_UNITS: usize = 384 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WorkspaceChatViewError {
    InvalidOwner,
    ThreadNotInWorkspace,
    TextUnavailable,
    Windows(i32),
}

impl fmt::Display for WorkspaceChatViewError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner => "현재 편집기 창에서 채팅 기록을 열 수 없습니다.",
            Self::ThreadNotInWorkspace => "선택한 업무에서 해당 채팅을 찾을 수 없습니다.",
            Self::TextUnavailable => "채팅 기록을 화면에 표시할 수 없습니다.",
            Self::Windows(_) => "Windows에서 채팅 기록 창을 열 수 없습니다.",
        })
    }
}

impl std::error::Error for WorkspaceChatViewError {}

pub(crate) fn show_workspace_chat(
    owner: HWND, workspace: &Workspace, thread_id: ThreadId,
) -> Result<(), WorkspaceChatViewError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(WorkspaceChatViewError::InvalidOwner);
    }

    let chat = workspace.threads().iter().find(|chat| chat.id() == thread_id)
        .ok_or(WorkspaceChatViewError::ThreadNotInWorkspace)?;
    let (transcript, shown) = recent_transcript(chat);
    let count = chat.messages().len();
    let status = if shown < count {
        format!("최근 {shown}개 표시 · 전체 {count}개")
    } else {
        String::new()
    };
    let state = ViewState {
        fields: [
            (WORKSPACE, terminated(workspace.name())?),
            (THREAD, terminated(chat.title())?),
            (TRANSCRIPT, transcript),
            (STATUS, terminated(&status)?),
        ],
        failure: Cell::new(None),
    };
    let template = native_template();
    let instance = unsafe { GetModuleHandleW(None) }.map_err(windows_error)?;
    // The synchronous dialog keeps both the aligned template and view data alive.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const ViewState) as isize),
        )
    };
    if let Some(error) = state.failure.get() {
        return Err(error);
    }
    if result == CLOSE as isize { Ok(()) } else { Err(windows_error(Error::from_thread())) }
}

struct ViewState {
    fields: [(u16, Vec<u16>); 4],
    failure: Cell<Option<WorkspaceChatViewError>>,
}

unsafe extern "system" fn dialog_proc(
    window: HWND, message: u32, word: WPARAM, parameter: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const ViewState) };
        if let Err(error) = initialize(window, state) {
            state.failure.set(Some(error));
            let _ = unsafe { EndDialog(window, FAILED) };
        }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && word.0 as u16 == CLOSE) {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    0
}

fn initialize(window: HWND, state: &ViewState) -> Result<(), WorkspaceChatViewError> {
    for (id, expected) in &state.fields {
        let field = unsafe { GetDlgItem(Some(window), i32::from(*id)) }.map_err(windows_error)?;
        let length = expected.len() - 1;
        if *id != STATUS {
            unsafe { SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(length)), None) };
        }
        unsafe { SetDlgItemTextW(window, i32::from(*id), PCWSTR(expected.as_ptr())) }
            .map_err(windows_error)?;
        let mut actual = vec![0; expected.len()];
        if unsafe { GetWindowTextLengthW(field) } != length as i32
            || unsafe { GetWindowTextW(field, &mut actual) } != length as i32
            || actual.as_slice() != expected.as_slice()
        {
            return Err(WorkspaceChatViewError::TextUnavailable);
        }
        if *id == TRANSCRIPT {
            // The edit control scrolls after the dialog manager has laid out and shown it.
            unsafe { PostMessageW(Some(field), WM_VSCROLL, WPARAM(SB_BOTTOM.0 as usize), LPARAM(0)) }
                .map_err(windows_error)?;
        }
    }
    Ok(())
}

pub(crate) fn recent_transcript(chat: &ChatThread) -> (Vec<u16>, usize) {
    let mut activity = Vec::new();
    if !chat.activity().is_empty() {
        activity.extend("\r\n\r\n저장된 AI 실행 요약\r\n".encode_utf16());
        for (index, record) in chat.activity().iter().enumerate() {
            let block = format!("\r\n{}번째 실행\r\n{}\r\n", index + 1, describe_activity_record(record));
            let length = block.encode_utf16().count();
            if length > MAX_TRANSCRIPT_UNITS - activity.len() { break; }
            activity.extend(block.encode_utf16());
        }
    }
    if !chat.agent_runs().is_empty() {
        let heading = "\r\n\r\n저장된 AI 단계 실행 기록\r\n";
        if heading.encode_utf16().count() <= MAX_TRANSCRIPT_UNITS - activity.len() {
            activity.extend(heading.encode_utf16());
            for (index, entry) in chat.agent_runs().iter().enumerate() {
                let block = format!("\r\n{}번째 실행\r\n{}\r\n", index + 1, entry.record.summary());
                let length = block.encode_utf16().count();
                if length > MAX_TRANSCRIPT_UNITS - activity.len() { break; }
                activity.extend(block.encode_utf16());
            }
        }
    }
    let (mut transcript, shown) = recent_messages(chat.messages(), MAX_TRANSCRIPT_UNITS - activity.len());
    transcript.extend(activity);
    transcript.push(0);
    (transcript, shown)
}

fn recent_messages(messages: &[ChatMessage], limit: usize) -> (Vec<u16>, usize) {
    if messages.is_empty() {
        return ("저장된 메시지가 없습니다.".encode_utf16().take(limit).collect(), 0);
    }
    let mut recent = Vec::with_capacity(messages.len().min(MAX_VISIBLE_MESSAGES));
    let mut units = 0;
    for message in messages.iter().rev().take(MAX_VISIBLE_MESSAGES) {
        let block = message_block(message);
        let length = block.encode_utf16().count();
        if length > limit - units {
            break;
        }
        recent.push(block);
        units += length;
    }
    let mut transcript = Vec::with_capacity(units);
    transcript.extend(recent.iter().rev().flat_map(|block| block.encode_utf16()));
    (transcript, recent.len())
}

pub(crate) fn describe_activity_record(record: &ActivityRecord) -> String {
    use fmt::Write;
    let end = match record.end {
        ActivityEnd::Completed => "후보 생성 완료",
        ActivityEnd::Converged => "후보 생성 수렴",
        ActivityEnd::Cancelled => "요청 취소",
        ActivityEnd::InputLimit => "입력 한도",
        ActivityEnd::TimeLimit => "시간 한도",
        ActivityEnd::InvalidResponse => "응답 검증 실패",
        ActivityEnd::RequestFailed => "요청 실패",
        ActivityEnd::Stale => "검토 대상 변경",
    };
    let edit = match record.edit {
        ActivityEditOutcome::NotApplied => "편집 미적용",
        ActivityEditOutcome::Applied => "편집 적용 완료",
        ActivityEditOutcome::Failed => "편집 적용 실패",
    };
    let mut message = format!("{end} · {edit}\r\n시작한 요청 {}/{}회", record.calls.len(), record.limit);
    for (index, usage) in record.calls.iter().enumerate() {
        let usage = match usage {
            ActivityUsage::Unconfirmed => "사용량 미확인".into(),
            ActivityUsage::Missing => "사용량 미보고".into(),
            ActivityUsage::Malformed => "사용량 형식 오류".into(),
            ActivityUsage::Reported { input_tokens, output_tokens } =>
                format!("공급자 보고 입력 {input_tokens} · 출력 {output_tokens} 토큰"),
        };
        let _ = write!(message, "\r\n{}회 · {usage}", index + 1);
    }
    message
}

fn message_block(message: &ChatMessage) -> String {
    use fmt::Write;

    let header = match message.role() {
        MessageRole::User => "사용자\r\n│ ",
        MessageRole::Assistant => "AI\r\n│ ",
    };
    let mut block = String::with_capacity(header.len() + message.text().len());
    block.push_str(header);
    let mut characters = message.text().chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                block.push_str("\r\n│ ");
            }
            '\n' | '\u{2028}' | '\u{2029}' => block.push_str("\r\n│ "),
            '\t' => block.push('\t'),
            '\u{0000}'..='\u{001f}' => {
                if let Some(symbol) = char::from_u32(0x2400 + character as u32) {
                    block.push(symbol);
                }
            }
            '\u{007f}' => block.push('␡'),
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{206f}' => {
                let _ = write!(block, "〈U+{:04X}〉", character as u32);
            }
            character if character.is_control() => {
                let _ = write!(block, "〈U+{:04X}〉", character as u32);
            }
            character => block.push(character),
        }
    }
    block.push_str("\r\n\r\n");
    block
}

fn terminated(text: &str) -> Result<Vec<u16>, WorkspaceChatViewError> {
    if text.contains('\0') {
        return Err(WorkspaceChatViewError::TextUnavailable);
    }
    Ok(text.encode_utf16().chain([0]).collect())
}

fn windows_error(error: Error) -> WorkspaceChatViewError {
    WorkspaceChatViewError::Windows(error.code().0)
}

type Control = (u16, u16, [u16; 4], u32, &'static str);
const BUTTON: u16 = 0x0080;
const EDIT: u16 = 0x0081;
const STATIC: u16 = 0x0082;
const LABEL: u16 = u16::MAX;
const TABS: u32 = WS_TABSTOP.0;
const FIELD: u32 = TABS | WS_BORDER.0 | (ES_AUTOHSCROLL | ES_READONLY) as u32;
const BODY: u32 = TABS | WS_BORDER.0 | WS_VSCROLL.0 | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32;

const CONTROLS: [Control; 8] = [
    (CLOSE, BUTTON, [334, 267, 74, 16], TABS | BS_DEFPUSHBUTTON as u32, "닫기"),
    (LABEL, STATIC, [12, 11, 194, 10], 0, "업무"),
    (WORKSPACE, EDIT, [12, 24, 194, 14], FIELD, ""),
    (LABEL, STATIC, [214, 11, 194, 10], 0, "채팅"),
    (THREAD, EDIT, [214, 24, 194, 14], FIELD, ""),
    (LABEL, STATIC, [12, 48, 396, 10], 0, "대화 기록"),
    (TRANSCRIPT, EDIT, [12, 61, 396, 196], BODY, ""),
    (STATUS, STATIC, [12, 270, 310, 11], 0, ""),
];

fn native_template() -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_SETFONT | DS_MODALFRAME | DS_CENTER) as u32;
    let mut units = Vec::new();
    append_dword(&mut units, style);
    append_dword(&mut units, 0);
    units.extend([CONTROLS.len() as u16, 0, 0, 420, 293, 0, 0]);
    append_string(&mut units, "업무 채팅 기록");
    units.push(9);
    append_string(&mut units, "Segoe UI");
    for (id, class, geometry, style, label) in CONTROLS {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        append_dword(&mut units, WS_CHILD.0 | WS_VISIBLE.0 | style);
        append_dword(&mut units, 0);
        units.extend(geometry);
        units.extend([id, 0xffff, class]);
        append_string(&mut units, label);
        units.push(0);
    }
    // The template and each control begin on a DWORD boundary.
    units.chunks(2).map(|pair| {
        u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)
    }).collect()
}

fn append_dword(units: &mut Vec<u16>, value: u32) {
    units.extend([value as u16, (value >> 16) as u16]);
}

fn append_string(units: &mut Vec<u16>, text: &str) {
    units.extend(text.encode_utf16());
    units.push(0);
}
