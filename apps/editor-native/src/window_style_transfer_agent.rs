//! N011 and N013 Agent menus. N011: the model picks one paragraph style of a source document the
//! user chose, and the name it takes in this document. N013: the model picks one entry of an
//! institution style gallery profile the user chose (and optionally one of its styles to apply
//! right after), one paragraph style to move one place up or down in this document's style list,
//! or one user style number key to reassign. The source file, profile, style list or keys are read
//! locally, the regular review shows the change, it is preflighted on a same-format copy (the
//! number keys on a copy of the keys), and one approval applies it once: one undo step per edit,
//! and for number keys, which are not document edits, a reverse menu.
//!
//! Only the source's paragraph style names, or the profile's importable entry IDs and labels, and
//! the user's reviewed request are sent. The turn runs as one strict tool call through the port
//! router, on the existing model worker slot. The tab, revision, workspace scope and institutional
//! policy are checked again when the reply arrives, and the tab, revision and scope once more when
//! the approved import is applied.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;

use jueony_editor_native::{
    DocumentVersion,
    agent_ports::{ApprovedModel, OwnedStrictTool},
    model_runtime::{ModelFailure, OPENAI_BOOKMARK_MODEL, ProviderId, institutional_policy::check_configured_request},
};
use serde_json::{Value, json};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::super::{WindowState, load_window_model_key, read_range_policy_snapshot};
use super::PolicySnapshot;
use crate::agent_review::gallery_import::{GalleryImportCall, GalleryImportSource};
use crate::agent_review::next_paragraph_style::NextStyleScope;
use crate::agent_review::style_import::{StyleImportCall, StyleImportSource};
use crate::agent_review::style_order::StyleOrderCall;
use crate::agent_review::style_shortcut::{StyleShortcutCall, StyleShortcutReview, StyleShortcutState};
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request};
use crate::model_job::ModelOutput;
use crate::profile_directory::ProfileArea;
use crate::workspace_session::WorkspaceSession;

/// The model runtime's registration of the N011 tool: one strict call per request.
pub(super) const STYLE_IMPORT_TOOL: &str = "import_paragraph_style";
const STYLE_IMPORT_TOOL_DESCRIPTION: &str = "Pick the one paragraph style of the user's source document that fits \
the request, and the name it takes in the current document. The style is imported after the local user approves.";

/// The model runtime's registration of the N013 tool: one strict call per request.
pub(super) const GALLERY_IMPORT_TOOL: &str = "import_style_gallery_entry";
const GALLERY_IMPORT_TOOL_DESCRIPTION: &str = "Pick the one entry of the user's institution style gallery profile \
that fits the request, and optionally one paragraph style of that entry to apply to the current paragraph right after \
the import (null to import only). Its styles are imported after the local user approves.";

/// The model runtime's registration of the N013 style order tool: one strict call per request.
pub(super) const STYLE_ORDER_TOOL: &str = "move_paragraph_style";
const STYLE_ORDER_TOOL_DESCRIPTION: &str = "Pick the one paragraph style of the current document to move one place \
up or down in its style list, as the request asks. The move is applied after the local user approves.";

/// The model runtime's registration of the N013 number key tool: one strict call per request.
pub(super) const STYLE_SHORTCUT_TOOL: &str = "assign_style_number_key";
const STYLE_SHORTCUT_TOOL_DESCRIPTION: &str = "Pick the one number key (digit 0 to 9, for Ctrl+0 to Ctrl+9) and \
the paragraph style of the current document it should apply, or null to clear the key, as the request asks. The \
assignment changes after the local user approves.";

/// The request names the menus use in their notices, such as "{label} 요청을 취소했습니다.".
pub(super) const STYLE_IMPORT_LABEL: &str = "문단 스타일 가져오기 제안";
pub(super) const GALLERY_IMPORT_LABEL: &str = "기관 스타일마당 가져오기 제안";
pub(super) const STYLE_ORDER_LABEL: &str = "문단 스타일 순서 이동 제안";
pub(super) const STYLE_SHORTCUT_LABEL: &str = "스타일 번호키 재할당 제안";

/// The notice of a request the user cancelled, at the local choice or at the consent.
pub(super) fn cancelled_notice(label: &str) -> String {
    format!("{label} 요청을 취소했습니다.")
}

/// What a request in flight was sent for, with what was read locally to send it.
pub(super) enum TransferRequest {
    Import(StyleImportSource),
    Gallery(GalleryImportSource),
    /// The movable paragraph style names sent, in list order.
    Order(Vec<String>),
    /// The number keys and the styles they may name, as sent.
    Shortcut(StyleShortcutState),
}

/// The request in flight for the style transfer menus.
pub(super) struct PendingTransferRequest {
    turn: usize,
    /// The window that sent it (its state's address); a window has one request at a time.
    owner: usize,
    tab: u64,
    version: DocumentVersion,
    scope: NextStyleScope,
    policy: PolicySnapshot,
    request: TransferRequest,
}

thread_local! {
    /// The style transfer requests in flight on this UI thread. Model request IDs are unique in
    /// the process, so a finished reply finds its request here without borrowing the window's
    /// agent loop slot: a nested message loop may hold that borrow while the reply arrives, and a
    /// reply routed past its request would leave the request behind.
    static IN_FLIGHT: RefCell<Vec<PendingTransferRequest>> = const { RefCell::new(Vec::new()) };
}

/// Records a sent request. An earlier one of the same window can no longer be answered, since a
/// window runs one model request at a time, so it is dropped.
fn register_transfer(pending: PendingTransferRequest) {
    IN_FLIGHT.with_borrow_mut(|requests| {
        requests.retain(|other| other.owner != pending.owner);
        requests.push(pending);
    });
}

/// Whether model request `turn` is a style transfer request still waiting for its reply.
fn transfer_in_flight(turn: usize) -> bool {
    IN_FLIGHT.with_borrow(|requests| requests.iter().any(|pending| pending.turn == turn))
}

/// Takes the request that model request `turn` carries, once.
fn take_transfer(turn: usize) -> Option<PendingTransferRequest> {
    IN_FLIGHT.with_borrow_mut(|requests| {
        let index = requests.iter().position(|pending| pending.turn == turn)?;
        Some(requests.swap_remove(index))
    })
}

/// The N011 tool in the form strict function calling accepts: the style is one of the source's
/// names, and both properties are required.
pub(super) fn import_parameters(names: &[String]) -> Value {
    json!({
        "type": "object",
        "properties": {
            "style": { "type": "string", "enum": names },
            "name": { "type": "string" }
        },
        "required": ["style", "name"],
        "additionalProperties": false
    })
}

/// Reads the strict tool arguments. A style outside the source list read locally is refused, and
/// the remaining checks are the shared N011 call parser's.
pub(super) fn parse_import_call(reply: &str, names: &[String]) -> Result<StyleImportCall, &'static str> {
    let Ok(value) = serde_json::from_str::<Value>(reply) else {
        return Err("모델 응답을 해석할 수 없습니다.");
    };
    let call = StyleImportCall::parse(&value).map_err(|_| "모델이 제안한 스타일 가져오기를 확인할 수 없습니다.")?;
    if !names.iter().any(|name| name == call.style()) {
        return Err("모델이 고른 스타일이 원본 목록에 없어 제안을 버렸습니다.");
    }
    Ok(call)
}

/// The N013 tool in the form strict function calling accepts: the entry is one of the profile's
/// importable entry IDs, and `apply` one of the paragraph style names those entries bring, or
/// null to import only. Both properties are required.
pub(super) fn gallery_parameters(ids: &[String], styles: &[String]) -> Value {
    let mut choices: Vec<Value> = styles.iter().map(|name| json!(name)).collect();
    choices.push(Value::Null);
    json!({
        "type": "object",
        "properties": {
            "entry": { "type": "string", "enum": ids },
            "apply": { "type": ["string", "null"], "enum": choices }
        },
        "required": ["entry", "apply"],
        "additionalProperties": false
    })
}

/// Reads the strict tool arguments. An entry or a style outside the lists read locally is
/// refused, and the remaining checks are the shared N013 call parser's. Whether the style belongs
/// to the chosen entry is checked by the review.
pub(super) fn parse_gallery_call(reply: &str, ids: &[String], styles: &[String]) -> Result<GalleryImportCall, &'static str> {
    let Ok(value) = serde_json::from_str::<Value>(reply) else {
        return Err("모델 응답을 해석할 수 없습니다.");
    };
    let call = GalleryImportCall::parse(&value).map_err(|_| "모델이 제안한 기관 스타일 항목을 확인할 수 없습니다.")?;
    if !ids.iter().any(|id| id == call.entry()) {
        return Err("모델이 고른 항목이 기관 프로필 목록에 없어 제안을 버렸습니다.");
    }
    if call.apply().is_some_and(|name| !styles.iter().any(|style| style == name)) {
        return Err("모델이 적용하려는 스타일이 기관 프로필 목록에 없어 제안을 버렸습니다.");
    }
    Ok(call)
}

/// The N013 style order tool in the form strict function calling accepts: the style is one of
/// the movable names read locally and the direction is up or down. Both are required.
pub(super) fn order_parameters(names: &[String]) -> Value {
    json!({
        "type": "object",
        "properties": {
            "style": { "type": "string", "enum": names },
            "direction": { "type": "string", "enum": ["up", "down"] }
        },
        "required": ["style", "direction"],
        "additionalProperties": false
    })
}

/// Reads the strict tool arguments. A style outside the list read locally is refused; whether it
/// has a neighbor in that direction is the review's check.
pub(super) fn parse_order_call(reply: &str, names: &[String]) -> Result<StyleOrderCall, &'static str> {
    let Ok(value) = serde_json::from_str::<Value>(reply) else {
        return Err("모델 응답을 해석할 수 없습니다.");
    };
    let call = StyleOrderCall::parse(&value).map_err(|_| "모델이 제안한 스타일 순서 이동을 확인할 수 없습니다.")?;
    if !names.iter().any(|name| name == call.style()) {
        return Err("모델이 고른 스타일이 이 문서의 목록에 없어 제안을 버렸습니다.");
    }
    Ok(call)
}

/// The N013 number key tool in the form strict function calling accepts: the digit is 0–9 and
/// the style one of the numberable names read locally, or null to clear the key.
pub(super) fn shortcut_parameters(names: &[String]) -> Value {
    let mut choices: Vec<Value> = names.iter().map(|name| json!(name)).collect();
    choices.push(Value::Null);
    json!({
        "type": "object",
        "properties": {
            "digit": { "type": "integer", "enum": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] },
            "style": { "type": ["string", "null"], "enum": choices }
        },
        "required": ["digit", "style"],
        "additionalProperties": false
    })
}

/// Reads the strict tool arguments. A style outside the list read locally is refused, and the
/// remaining checks are the shared call parser's.
pub(super) fn parse_shortcut_call(reply: &str, names: &[String]) -> Result<StyleShortcutCall, &'static str> {
    let Ok(value) = serde_json::from_str::<Value>(reply) else {
        return Err("모델 응답을 해석할 수 없습니다.");
    };
    let call = StyleShortcutCall::parse(&value).map_err(|_| "모델이 제안한 번호 배정을 확인할 수 없습니다.")?;
    if call.style().is_some_and(|style| !names.iter().any(|name| name == style)) {
        return Err("모델이 고른 스타일은 이 문서에서 번호를 배정할 수 없어 제안을 버렸습니다.");
    }
    Ok(call)
}

/// What one menu sends: its consent text, its tool and what it read locally.
struct TransferSend {
    label: &'static str,
    purpose: &'static str,
    initial: String,
    disclosure: String,
    tool: OwnedStrictTool,
    request: TransferRequest,
}

impl WindowState {
    /// Menu entry for N011.
    pub(in crate::window) fn run_style_import_agent_command(&self, hwnd: HWND) {
        self.run_transfer_command(hwnd, Self::start_style_import_request);
    }

    /// Menu entry for N013.
    pub(in crate::window) fn run_gallery_import_agent_command(&self, hwnd: HWND) {
        self.run_transfer_command(hwnd, Self::start_gallery_import_request);
    }

    /// Menu entry for the N013 style order move.
    pub(in crate::window) fn run_style_order_agent_command(&self, hwnd: HWND) {
        self.run_transfer_command(hwnd, Self::start_style_order_request);
    }

    /// Menu entry for the N013 number key reassignment.
    pub(in crate::window) fn run_style_shortcut_agent_command(&self, hwnd: HWND) {
        self.run_transfer_command(hwnd, Self::start_style_shortcut_request);
    }

    fn run_transfer_command(&self, hwnd: HWND, start: fn(&Self, HWND)) {
        if self.file_prompt.get() {
            return;
        }
        let busy = self.agent_loop_busy() || self.model_session.has_request() || self.model_session.has_review();
        if busy {
            return self.set_notice(hwnd, "진행 중인 AI 요청을 마치거나 Ctrl+Shift+M으로 취소한 뒤 다시 실행하세요.");
        }
        if !self.document_read_input_ready() {
            return self.set_notice(hwnd, "한글 입력 반영을 마친 뒤 다시 요청하세요.");
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        if self.close_find_dialog() {
            start(self, hwnd);
        } else {
            self.set_notice(hwnd, "열린 대화상자를 닫은 뒤 AI 요청을 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    /// The tab, revision and workspace scope a request is sent for.
    fn transfer_target(&self, hwnd: HWND) -> Option<(u64, DocumentVersion, NextStyleScope)> {
        let Some(tab) = self.active_document_tab().map(|tab| tab.get()) else {
            self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다.");
            return None;
        };
        let scope = match self.next_style_scope() {
            Ok(scope) => scope,
            Err(message) => {
                self.set_notice(hwnd, message);
                return None;
            }
        };
        Some((tab, self.preview.borrow().document_version(), scope))
    }

    fn start_style_import_request(&self, hwnd: HWND) {
        let Some((tab, version, scope)) = self.transfer_target(hwnd) else { return };
        // 1. The source file and its style list are read here, not by the model.
        let path = match crate::story_dialog::edit_single_line(
            hwnd, "AI 스타일 가져오기 원본", "HWP 또는 HWPX 원본 파일의 전체 경로", "",
        ) {
            Ok(Some(path)) => PathBuf::from(path.trim()),
            Ok(None) => return self.set_notice(hwnd, cancelled_notice(STYLE_IMPORT_LABEL)),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let source = match StyleImportSource::read(&path) {
            Ok(source) => source,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let names = source.names();
        if names.is_empty() {
            return self.set_notice(hwnd, "원본에 가져올 수 있는 문단 스타일이 없습니다.");
        }
        let send = TransferSend {
            label: STYLE_IMPORT_LABEL,
            purpose: "N011",
            initial: format!(
                "원본 문서의 문단 스타일 중 요청에 맞는 하나를 골라, 이 문서에서 쓸 이름과 함께 제안해 주세요.\r\n원본 문단 스타일: {}",
                names.join(", "),
            ),
            disclosure: format!(
                "원본 「{}」의 문단 스타일 이름과 요청 문구만 전송합니다. 두 문서의 본문과 파일 경로는 보내지 않습니다.\r\n\
                 모델은 가져올 스타일 하나와 이 문서에서 쓸 이름만 제안합니다. 적용 전에 같은 형식의 임시 사본에서 가져오기를 확인하고 따로 승인받습니다.",
                source.file_name(),
            ),
            tool: OwnedStrictTool {
                name: STYLE_IMPORT_TOOL.to_owned(), description: STYLE_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: import_parameters(&names),
            },
            request: TransferRequest::Import(source),
        };
        self.send_transfer_request(hwnd, tab, version, scope, send);
    }

    fn start_gallery_import_request(&self, hwnd: HWND) {
        let Some((tab, version, scope)) = self.transfer_target(hwnd) else { return };
        // As for the gallery import menu: a saved document unchanged since its save, or a
        // never-saved one, with the caret in a plain body paragraph.
        let ready = {
            let preview = self.preview.borrow();
            (preview.gallery_import_before_first_save() || !preview.has_unsaved_changes())
                && preview.gallery_paragraph_style().is_ok()
        };
        if !ready {
            return self.set_notice(hwnd, "변경 사항을 저장한 뒤 일반 본문 문단에서 기관 스타일을 가져오세요.");
        }
        let workspace = self.view_profile.borrow().as_ref().and_then(|profile| {
            let directory = profile.with_area(ProfileArea::Workspaces).existing().ok().flatten()?;
            Some((directory, WorkspaceSession::existing_active_workspace(profile)?))
        });
        let Some((directory, active)) = workspace else {
            return self.set_notice(hwnd, "기관 스타일을 가져올 활성 업무를 확인하세요.");
        };
        // 1. The profile is chosen and previewed here, not by the model.
        let path = match crate::file_dialog::open_style_gallery(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return self.set_notice(hwnd, cancelled_notice(GALLERY_IMPORT_LABEL)),
            Err(_) => return self.set_notice(hwnd, "기관 스타일 JSON 선택 창을 열 수 없습니다."),
        };
        let source = match GalleryImportSource::read(&directory, active.get(), &path) {
            Ok(source) => source,
            Err(_) => return self.set_notice(hwnd, "기관 스타일 JSON 또는 업무 범위를 확인할 수 없습니다."),
        };
        let entries = source.entries();
        if entries.is_empty() {
            return self.set_notice(hwnd, "가져올 수 있는 스타일 항목이 기관 프로필에 없습니다.");
        }
        let ids: Vec<_> = entries.iter().map(|(id, _)| id.clone()).collect();
        let listed: Vec<_> = entries.iter()
            .map(|(id, label)| format!("{id} ({label}: {})", source.entry_styles(id).join(" → ")))
            .collect();
        let send = TransferSend {
            label: GALLERY_IMPORT_LABEL,
            purpose: "N013",
            initial: format!(
                "기관 프로필의 스타일 항목 중 요청에 맞는 하나를 골라 주세요. 연결된 묶음은 함께 가져옵니다. \
                 가져온 뒤 현재 문단에 바로 적용할 문단 스타일이 있으면 그 항목의 스타일 이름 하나를, 없으면 null을 apply로 주세요.\r\n\
                 항목: {}",
                listed.join(", "),
            ),
            disclosure: format!(
                "기관 프로필 「{}」에서 가져올 수 있는 항목의 ID와 이름, 그 문단 스타일 이름, 요청 문구만 전송합니다. 문서 본문과 파일 경로는 보내지 않습니다.\r\n\
                 모델은 가져올 항목 하나와, 원하면 현재 문단에 바로 적용할 그 항목의 문단 스타일 하나를 제안합니다. 적용 전에 같은 형식의 임시 사본에서 \
                 가져오기와 적용을 확인하고 따로 승인받습니다. 바로 적용은 가져오기와 별도로 되돌릴 수 있습니다. 번호 선언은 이 제안에서 배정하지 않습니다.",
                source.profile_label(),
            ),
            tool: OwnedStrictTool {
                name: GALLERY_IMPORT_TOOL.to_owned(), description: GALLERY_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: gallery_parameters(&ids, &source.applicable_styles()),
            },
            request: TransferRequest::Gallery(source),
        };
        self.send_transfer_request(hwnd, tab, version, scope, send);
    }

    fn start_style_order_request(&self, hwnd: HWND) {
        let Some((tab, version, scope)) = self.transfer_target(hwnd) else { return };
        // 1. This document's movable style names are read here, not by the model.
        // Read before any notice: a notice may borrow the preview again.
        let names = self.preview.borrow().movable_paragraph_styles();
        let names = match names {
            Ok(names) => names,
            Err(_) => return self.set_notice(hwnd, "문서의 문단 스타일을 확인할 수 없습니다."),
        };
        if names.is_empty() {
            return self.set_notice(hwnd, "순서를 바꿀 수 있는 문단 스타일이 없습니다.");
        }
        let send = TransferSend {
            label: STYLE_ORDER_LABEL,
            purpose: "N013",
            initial: format!(
                "이 문서의 문단 스타일 중 요청에 맞게 한 칸 옮길 스타일 하나와 방향(up 또는 down)을 골라 주세요.\r\n\
                 옮길 수 있는 문단 스타일(현재 순서): {}",
                names.join(", "),
            ),
            disclosure: "이 문서에서 옮길 수 있는 문단 스타일 이름과 요청 문구만 전송합니다. 문서 본문과 파일 경로는 보내지 않습니다.\r\n\
                 모델은 한 칸 옮길 스타일 하나와 방향만 제안합니다. 적용 전에 같은 형식의 임시 사본에서 이동을 확인하고 따로 승인받으며, \
                 한 번의 승인은 한 칸만 옮기고 실행 취소 한 번으로 되돌립니다.".to_owned(),
            tool: OwnedStrictTool {
                name: STYLE_ORDER_TOOL.to_owned(), description: STYLE_ORDER_TOOL_DESCRIPTION.to_owned(),
                parameters: order_parameters(&names),
            },
            request: TransferRequest::Order(names),
        };
        self.send_transfer_request(hwnd, tab, version, scope, send);
    }

    fn start_style_shortcut_request(&self, hwnd: HWND) {
        let Some((tab, version, scope)) = self.transfer_target(hwnd) else { return };
        // 1. The keys and the styles they may name are read here, as the number dialog reads them.
        let state = match self.agent_style_shortcut_state() {
            Ok(state) => state,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let names = state.names();
        if names.is_empty() {
            return self.set_notice(hwnd, "번호를 배정할 수 있는 사용자 문단 스타일이 없습니다.");
        }
        let send = TransferSend {
            label: STYLE_SHORTCUT_LABEL,
            purpose: "N013",
            initial: format!(
                "요청에 맞게 사용자 스타일 번호키(Ctrl+1~Ctrl+0) 하나를 다시 배정해 주세요. digit은 0~9, style은 아래 스타일 이름 하나 또는 배정 해제면 null입니다.\r\n\
                 현재 배정: {}\r\n번호를 배정할 수 있는 문단 스타일: {}",
                state.listed(), names.join(", "),
            ),
            disclosure: "현재 번호 배정과 번호를 배정할 수 있는 문단 스타일 이름, 요청 문구만 전송합니다. 문서 본문과 파일 경로는 보내지 않습니다.\r\n\
                 모델은 번호 하나와 스타일 하나(또는 해제)만 제안합니다. 번호 배정의 사본에서 변경을 확인한 뒤 따로 승인받으며, 문서 본문은 바꾸지 않습니다. \
                 승인한 배정은 'AI 스타일 번호키 재할당 되돌리기'로 되돌릴 수 있습니다.".to_owned(),
            tool: OwnedStrictTool {
                name: STYLE_SHORTCUT_TOOL.to_owned(), description: STYLE_SHORTCUT_TOOL_DESCRIPTION.to_owned(),
                parameters: shortcut_parameters(&names),
            },
            request: TransferRequest::Shortcut(state),
        };
        self.send_transfer_request(hwnd, tab, version, scope, send);
    }

    /// 2. One transmission consent, the rechecks, and 3. one strict tool call on the existing
    /// model worker slot.
    fn send_transfer_request(
        &self, hwnd: HWND, tab: u64, version: DocumentVersion, scope: NextStyleScope, send: TransferSend,
    ) {
        let TransferSend { label, purpose, initial, disclosure, tool, request } = send;
        let provider = ProviderId::OpenAiResponses;
        let existing_key = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
            .map(|saved| Arc::clone(&saved.key))
            .filter(|key| !key.is_account_access())
            .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new));
        let approved = confirm_scoped_model_request(
            hwnd, provider, Some(OPENAI_BOOKMARK_MODEL), existing_key.as_deref().into(), Some(&initial), Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, cancelled_notice(label)),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if selection.provider() != provider || selection.name() != OPENAI_BOOKMARK_MODEL {
            return self.set_notice(hwnd, format!("{label}에는 OpenAI gpt-4.1-mini 설정이 필요합니다."));
        }
        let Some(key) = replacement_key.map(Arc::new).or(existing_key) else {
            return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
        };
        if self.active_document_tab().map(|current| current.get()) != Some(tab)
            || !self.preview.borrow().is_current_version(version)
            || self.next_style_scope().as_ref().ok() != Some(&scope)
        {
            return self.set_notice(hwnd, "확인한 문서나 탭, 업무가 바뀌어 전송하지 않았습니다.");
        }
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "기관 전송 정책을 확인할 수 없습니다.");
        };
        let model = match ApprovedModel::new(selection, consent, Some(key))
            .map(|model| model.with_transmission_policy(policy.clone(), false))
        {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let policy_path = policy.as_ref().map(|(path, _)| path.as_path());
        if let Err(error) = check_configured_request(policy_path, &model.request(&prompt), false, false) {
            return self.set_notice(hwnd, error.to_string());
        }
        let Ok(turn_port) = crate::model_launch::strict_turn_port(purpose, model, tool) else {
            return self.set_notice(hwnd, "OpenAI 연결을 준비할 수 없습니다.");
        };

        let mut turn = None;
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            turn = Some(id);
            crate::model_launch::agent_turn(turn_port, prompt, Some(tab)).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "AI 제안을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                if let Some(turn) = turn {
                    let owner = self as *const Self as usize;
                    register_transfer(PendingTransferRequest { turn, owner, tab, version, scope, policy, request });
                }
                self.set_notice(hwnd, "OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    /// Whether `id` carries a style transfer request. It reads no window state that a nested
    /// message loop could hold, so the reply always reaches [`Self::finish_style_transfer_request`].
    pub(super) fn is_style_transfer_turn(&self, id: usize) -> bool {
        transfer_in_flight(id)
    }

    /// Consumes the reply and hands a valid proposal to the regular review and apply path.
    pub(super) fn finish_style_transfer_request(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        // Taken first, so every path below ends the request.
        let Some(pending) = take_transfer(id) else { return };
        if cancelled {
            return self.set_notice(hwnd, "AI 요청을 취소했습니다.");
        }
        if invalidated || self.active_document_tab().map(|tab| tab.get()) != Some(pending.tab)
            || !self.preview.borrow().is_current_version(pending.version)
            || self.next_style_scope().as_ref().ok() != Some(&pending.scope)
        {
            return self.set_notice(hwnd, "응답을 기다리는 동안 문서나 탭, 업무가 바뀌어 제안을 버렸습니다.");
        }
        if read_range_policy_snapshot().as_ref() != Some(&pending.policy) {
            return self.set_notice(hwnd, "응답을 기다리는 동안 기관 전송 정책이 바뀌어 제안을 버렸습니다.");
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(Ok(reply)))) => reply,
            Ok(Ok(ModelOutput::AgentTurn(Err(error)))) | Ok(Err(error)) => return self.set_notice(hwnd, error.to_string()),
            Ok(Ok(_)) | Err(_) => return self.set_notice(hwnd, "모델 응답을 해석할 수 없습니다."),
        };
        let PendingTransferRequest { tab, version, scope, request, .. } = pending;
        let staged = match request {
            TransferRequest::Import(source) => {
                let call = match parse_import_call(&reply, &source.names()) {
                    Ok(call) => call,
                    Err(message) => return self.set_notice(hwnd, message),
                };
                self.model_session.prepare_style_import(&self.preview.borrow(), scope, source, &call)
            }
            TransferRequest::Gallery(source) => {
                let ids: Vec<_> = source.entries().into_iter().map(|(id, _)| id).collect();
                let call = match parse_gallery_call(&reply, &ids, &source.applicable_styles()) {
                    Ok(call) => call,
                    Err(message) => return self.set_notice(hwnd, message),
                };
                self.model_session.prepare_gallery_import(&self.preview.borrow(), scope, source, &call)
            }
            TransferRequest::Order(names) => {
                let call = match parse_order_call(&reply, &names) {
                    Ok(call) => call,
                    Err(message) => return self.set_notice(hwnd, message),
                };
                self.model_session.prepare_style_order(&self.preview.borrow(), scope, &call)
            }
            TransferRequest::Shortcut(sent) => {
                let call = match parse_shortcut_call(&reply, &sent.names()) {
                    Ok(call) => call,
                    Err(message) => return self.set_notice(hwnd, message),
                };
                // The keys are read again: the review is of the keys as they are now, which must
                // still be the ones sent.
                match self.agent_style_shortcut_state() {
                    Ok(current) if current == sent => {}
                    Ok(_) => return self.set_notice(hwnd, "응답을 기다리는 동안 번호 배정이나 스타일 목록이 바뀌어 제안을 버렸습니다."),
                    Err(message) => return self.set_notice(hwnd, message),
                }
                let (review, comparison) = match StyleShortcutReview::capture(tab, version, &sent, &call) {
                    Ok(review) => review,
                    Err(message) => return self.set_notice(hwnd, message),
                };
                // The review copy: the changes must hold on a copy of the keys before they are shown.
                if let Err(message) = self.preflight_agent_style_shortcut(&review) {
                    return self.set_notice(hwnd, message);
                }
                self.model_session.prepare_style_shortcut(review, comparison)
            }
        };
        self.confirm_staged_agent_review(hwnd, staged);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;
    use crate::agent_review::style_import::{StyleImportReview, tests::{SOURCE_STYLE, open_target, scope, write_source}};
    use jueony_editor_native::agent_ports::{AgentModelPort, StrictTurnPort};
    use jueony_editor_native::model_runtime::{
        ApiKey, Cancellation, GenerationRequest, ModelReferenceData, ModelSelection, NetworkConsent, StrictTool, StrictToolPort,
    };
    use jueony_editor_native::DocumentFormat;

    type Calls = Arc<Mutex<Vec<(String, String, Value)>>>;

    /// A strict tool port that records each call and answers with one scripted reply.
    struct ScriptedStrictPort {
        calls: Calls,
        reply: String,
    }

    impl StrictToolPort for ScriptedStrictPort {
        fn call_strict_tool(
            &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
            _: &ApiKey, _: &Cancellation, _: Duration,
        ) -> Result<String, ModelFailure> {
            assert!(references.is_none());
            assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
            self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
            Ok(self.reply.clone())
        }

        /// The script stands in for a tool-capable model.
        fn supports_strict_tool(&self, _selection: &ModelSelection) -> bool {
            true
        }
    }

    fn approved_model() -> Arc<ApprovedModel> {
        let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
        let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
        Arc::new(ApprovedModel::new(selection.clone(), NetworkConsent::from_user_approval(&selection), Some(key)).unwrap())
    }

    /// The reply of a style transfer request finds its request by its model request ID alone,
    /// while the window's agent loop slot may be borrowed, and is taken exactly once.
    #[test]
    fn n011_n013_agent_transfer_replies_route_without_the_agent_loop_slot() {
        let scratch = tempfile::tempdir().unwrap();
        let path = write_source(scratch.path(), DocumentFormat::Hwpx);
        let (_editor, version) = open_target(scratch.path(), DocumentFormat::Hwpx);
        let pending = |turn, owner| PendingTransferRequest {
            turn, owner, tab: 1, version, scope: scope(1), policy: None,
            request: TransferRequest::Import(StyleImportSource::read(&path).unwrap()),
        };
        // Two windows each wait for one reply.
        register_transfer(pending(0x7_0001, 1));
        register_transfer(pending(0x7_0002, 2));
        assert!(transfer_in_flight(0x7_0001) && transfer_in_flight(0x7_0002));
        assert!(!transfer_in_flight(0x7_0003), "another request is not a style transfer");
        // A window's new request replaces its earlier one, which can no longer be answered.
        register_transfer(pending(0x7_0004, 1));
        assert!(!transfer_in_flight(0x7_0001) && transfer_in_flight(0x7_0004));
        // Each reply takes its request once; nothing is left to keep a menu busy.
        let taken = take_transfer(0x7_0004).expect("the reply's request");
        assert_eq!((taken.turn, taken.owner), (0x7_0004, 1));
        assert!(take_transfer(0x7_0004).is_none() && !transfer_in_flight(0x7_0004));
        assert!(take_transfer(0x7_0002).is_some());
        assert!(IN_FLIGHT.with_borrow(Vec::is_empty));
    }

    #[test]
    fn n011_agent_strict_reply_is_bound_to_the_source_style_list() {
        let names = vec![SOURCE_STYLE.to_owned(), "원본 본문".to_owned()];
        let schema = import_parameters(&names);
        assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["properties"]["style"]["enum"], json!(names));

        let call = parse_import_call(&json!({"style": SOURCE_STYLE, "name": "가져온 제목"}).to_string(), &names).unwrap();
        assert_eq!(call.style(), SOURCE_STYLE);
        for refused in [
            json!({"style": "목록에 없는 스타일", "name": "가져온 제목"}).to_string(),
            json!({"style": SOURCE_STYLE, "name": "가져온 제목", "next": "본문"}).to_string(),
            json!({"style": SOURCE_STYLE, "name": null}).to_string(),
            json!([SOURCE_STYLE]).to_string(),
            "원본 제목을 가져왔습니다.".to_owned(),
        ] {
            assert!(parse_import_call(&refused, &names).is_err(), "{refused}");
        }
    }

    #[test]
    fn n011_agent_strict_turn_through_an_injected_port_imports_once_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let path = write_source(scratch.path(), format);
            let source = StyleImportSource::read(&path).unwrap();
            let names = source.names();
            let calls: Calls = Arc::default();
            let tool = OwnedStrictTool {
                name: STYLE_IMPORT_TOOL.to_owned(), description: STYLE_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: import_parameters(&names),
            };
            let reply = json!({"style": SOURCE_STYLE, "name": "N011 포트 제목"}).to_string();
            let port = StrictTurnPort::new(ScriptedStrictPort { calls: Arc::clone(&calls), reply }, approved_model(), tool.clone());
            let answer = port.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)).unwrap();
            // Only the reviewed request and the tool with the local style list reach the port.
            assert_eq!(*calls.lock().unwrap(), [("승인한 요청 문구".to_owned(), tool.name.clone(), tool.parameters.clone())]);

            let call = parse_import_call(&answer, &names).unwrap();
            let (mut editor, opened) = open_target(scratch.path(), format);
            let before = editor.encode_document(opened, format).unwrap();
            let (review, _) = StyleImportReview::capture(&editor, opened, scope(1), format, source, &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap();
            assert_eq!(applied.revision, opened.revision + 1, "{format:?}: one edit");
            let names = editor.paragraph_style_declarations(applied).unwrap();
            assert_eq!(names.last().map(|(_, name)| name.as_str()), Some("N011 포트 제목"), "{format:?}");
            let undone = editor.undo(applied).unwrap();
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");
        }
    }

    #[test]
    fn n013_agent_strict_reply_is_bound_to_the_profile_entry_list() {
        let ids = vec!["report".to_owned(), "memo".to_owned()];
        let styles = vec!["기관 제목".to_owned(), "기관 메모".to_owned()];
        let schema = gallery_parameters(&ids, &styles);
        assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["properties"]["entry"]["enum"], json!(ids));
        assert_eq!(schema["properties"]["apply"]["enum"], json!(["기관 제목", "기관 메모", null]));

        assert_eq!(parse_gallery_call(&json!({"entry": "memo"}).to_string(), &ids, &styles).unwrap().entry(), "memo");
        let applied = parse_gallery_call(&json!({"entry": "memo", "apply": "기관 메모"}).to_string(), &ids, &styles).unwrap();
        assert_eq!((applied.entry(), applied.apply()), ("memo", Some("기관 메모")));
        assert_eq!(parse_gallery_call(&json!({"entry": "memo", "apply": null}).to_string(), &ids, &styles).unwrap().apply(), None);
        for refused in [
            json!({"entry": "unknown"}).to_string(),
            json!({"entry": "memo", "bind": true}).to_string(),
            json!({"entry": null}).to_string(),
            json!({"entry": "memo", "apply": "목록에 없는 스타일"}).to_string(),
            json!({"entry": "memo", "apply": 1}).to_string(),
            json!(["memo"]).to_string(),
            "메모 항목을 가져왔습니다.".to_owned(),
        ] {
            assert!(parse_gallery_call(&refused, &ids, &styles).is_err(), "{refused}");
        }
    }

    #[test]
    fn n013_agent_strict_turn_through_an_injected_port_imports_the_chosen_entry_once_in_both_formats() {
        use crate::agent_review::gallery_import::{GalleryImportReview, tests::{ENTRIES, PARAGRAPH, gallery_fixture, gallery_target}};
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (workspace, active, profile) = gallery_fixture(scratch.path(), format);
            let source = GalleryImportSource::read(&workspace, active, &profile).unwrap();
            let ids: Vec<_> = source.entries().into_iter().map(|(id, _)| id).collect();
            let styles = source.applicable_styles();
            let calls: Calls = Arc::default();
            let tool = OwnedStrictTool {
                name: GALLERY_IMPORT_TOOL.to_owned(), description: GALLERY_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: gallery_parameters(&ids, &styles),
            };
            let reply = json!({"entry": ENTRIES[1].0, "apply": null}).to_string();
            let port = StrictTurnPort::new(ScriptedStrictPort { calls: Arc::clone(&calls), reply }, approved_model(), tool.clone());
            let answer = port.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)).unwrap();
            // Only the reviewed request and the tool with the local entry list reach the port.
            assert_eq!(*calls.lock().unwrap(), [("승인한 요청 문구".to_owned(), tool.name.clone(), tool.parameters.clone())]);

            let call = parse_gallery_call(&answer, &ids, &styles).unwrap();
            let (mut editor, opened) = gallery_target(scratch.path(), Some(format));
            let before = editor.encode_document(opened, format).unwrap();
            let (review, _) = GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, source, &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap();
            assert_eq!(applied.application, Ok(()), "{format:?}");
            let applied = applied.version;
            assert_eq!(applied.revision, opened.revision + 1, "{format:?}: one edit");
            let names = editor.paragraph_style_declarations(applied).unwrap();
            assert!(names.iter().any(|(_, name)| name == ENTRIES[1].1), "{format:?}: {names:?}");
            assert!(!names.iter().any(|(_, name)| name == ENTRIES[0].1), "{format:?}: only the chosen entry");
            let undone = editor.undo(applied).unwrap();
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");
        }
    }

    /// 149 "기관 스타일 항목과 묶음 가져오기·바로 적용" through the strict turn: the model picks
    /// the linked bundle and one of its styles; the approval imports the three styles and applies
    /// the one, as two Undo steps.
    #[test]
    fn n013_agent_strict_turn_through_an_injected_port_imports_a_bundle_and_applies_one_style_in_both_formats() {
        use crate::agent_review::gallery_import::{
            GalleryImportReview, tests::{BUNDLE, PARAGRAPH, gallery_fixture, gallery_target, write_bundle_profile},
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (workspace, active, _) = gallery_fixture(scratch.path(), format);
            let profile = write_bundle_profile(scratch.path(), format);
            let source = GalleryImportSource::read(&workspace, active, &profile).unwrap();
            let ids: Vec<_> = source.entries().into_iter().map(|(id, _)| id).collect();
            let styles = source.applicable_styles();
            assert!(BUNDLE.iter().all(|name| styles.iter().any(|style| style == name)), "{format:?}: {styles:?}");
            let calls: Calls = Arc::default();
            let tool = OwnedStrictTool {
                name: GALLERY_IMPORT_TOOL.to_owned(), description: GALLERY_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: gallery_parameters(&ids, &styles),
            };
            let reply = json!({"entry": "bundle", "apply": BUNDLE[2]}).to_string();
            let port = StrictTurnPort::new(ScriptedStrictPort { calls: Arc::clone(&calls), reply }, approved_model(), tool.clone());
            let answer = port.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)).unwrap();
            assert_eq!(*calls.lock().unwrap(), [("승인한 요청 문구".to_owned(), tool.name.clone(), tool.parameters.clone())]);

            let call = parse_gallery_call(&answer, &ids, &styles).unwrap();
            let (mut editor, opened) = gallery_target(scratch.path(), Some(format));
            let before = editor.encode_document(opened, format).unwrap();
            let original = editor.paragraph_style(opened, PARAGRAPH).unwrap();
            let (review, shown) = GalleryImportReview::capture(&editor, opened, scope(1), format, true, PARAGRAPH, source, &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(shown.changed, BUNDLE.len() + 1, "{format:?}: {}", shown.after);
            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap();
            assert_eq!(applied.application, Ok(()), "{format:?}");
            assert_eq!(applied.version.revision, opened.revision + 2, "{format:?}: import and application");
            let declared = editor.paragraph_style_declarations(applied.version).unwrap();
            let last = declared.iter().find(|(_, name)| name == BUNDLE[2]).map(|(id, _)| *id);
            assert!(BUNDLE.iter().all(|name| declared.iter().any(|(_, declared)| declared == name)), "{format:?}: {declared:?}");
            assert_eq!(editor.paragraph_style(applied.version, PARAGRAPH).ok(), last, "{format:?}");
            let first = editor.undo(applied.version).unwrap();
            assert_eq!(editor.paragraph_style(first, PARAGRAPH), Ok(original), "{format:?}: the application is undone alone");
            let second = editor.undo(first).unwrap();
            assert!(editor.encode_document(second, format).unwrap() == before, "{format:?}: two Undo steps");
        }
    }

    #[test]
    fn n013_agent_style_order_strict_reply_is_bound_to_the_movable_style_list() {
        let names = vec!["N013 앞 스타일".to_owned(), "N013 뒤 스타일".to_owned()];
        let schema = order_parameters(&names);
        assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["properties"]["style"]["enum"], json!(names));
        assert_eq!(schema["properties"]["direction"]["enum"], json!(["up", "down"]));

        let call = parse_order_call(&json!({"style": names[1], "direction": "up"}).to_string(), &names).unwrap();
        assert_eq!(call.style(), names[1]);
        for refused in [
            json!({"style": "목록에 없는 스타일", "direction": "up"}).to_string(),
            json!({"style": names[0], "direction": "left"}).to_string(),
            json!({"style": names[0], "direction": "down", "steps": 3}).to_string(),
            json!({"style": names[0]}).to_string(),
            "앞 스타일을 아래로 옮겼습니다.".to_owned(),
        ] {
            assert!(parse_order_call(&refused, &names).is_err(), "{refused}");
        }
    }

    #[test]
    fn n013_agent_style_order_strict_turn_through_an_injected_port_moves_once_and_undoes_in_both_formats() {
        use crate::agent_review::style_order::{StyleOrderReview, movable_styles, tests::{BACK, FRONT, PARAGRAPH, order_target}};
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let (mut editor, opened, front, back) = order_target(scratch.path(), format);
            let before = editor.encode_document(opened, format).unwrap();
            let names = movable_styles(&editor.paragraph_style_declarations(opened).unwrap());
            let calls: Calls = Arc::default();
            let tool = OwnedStrictTool {
                name: STYLE_ORDER_TOOL.to_owned(), description: STYLE_ORDER_TOOL_DESCRIPTION.to_owned(),
                parameters: order_parameters(&names),
            };
            let reply = json!({"style": BACK, "direction": "up"}).to_string();
            let port = StrictTurnPort::new(ScriptedStrictPort { calls: Arc::clone(&calls), reply }, approved_model(), tool.clone());
            let answer = port.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)).unwrap();
            // Only the reviewed request and the tool with the local style list reach the port.
            assert_eq!(*calls.lock().unwrap(), [("승인한 요청 문구".to_owned(), tool.name.clone(), tool.parameters.clone())]);

            let call = parse_order_call(&answer, &names).unwrap();
            let (review, shown) = StyleOrderReview::capture(&editor, opened, scope(1), format, &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            assert_eq!(shown.changed, 2, "{format:?}");
            let moved = review.approve().apply(&mut editor, opened, scope(1)).unwrap();
            assert_eq!(moved.revision, opened.revision + 1, "{format:?}: one edit");
            let declared = editor.paragraph_style_declarations(moved).unwrap();
            assert!(declared.contains(&(front, BACK.to_owned())) && declared.contains(&(back, FRONT.to_owned())), "{format:?}: {declared:?}");
            assert_eq!(editor.paragraph_style(moved, PARAGRAPH), Ok(back), "{format:?}: the paragraph follows its style");
            let undone = editor.undo(moved).unwrap();
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");
        }
    }

    #[test]
    fn n013_agent_style_shortcut_strict_reply_is_bound_to_the_numberable_style_list() {
        let names = vec!["N013 번호 제목".to_owned(), "N013 번호 본문".to_owned()];
        let schema = shortcut_parameters(&names);
        assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["properties"]["digit"]["enum"], json!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]));
        assert_eq!(schema["properties"]["style"]["enum"], json!(["N013 번호 제목", "N013 번호 본문", null]));

        let call = parse_shortcut_call(&json!({"digit": 3, "style": names[0]}).to_string(), &names).unwrap();
        assert_eq!((call.digit(), call.style()), (3, Some(names[0].as_str())));
        assert_eq!(parse_shortcut_call(&json!({"digit": 0, "style": null}).to_string(), &names).unwrap().style(), None);
        for refused in [
            json!({"digit": 3, "style": "바탕글"}).to_string(),
            json!({"digit": 10, "style": names[0]}).to_string(),
            json!({"digit": 3}).to_string(),
            json!({"digit": 3, "style": names[0], "swap": 1}).to_string(),
            "Ctrl+3에 제목을 배정했습니다.".to_owned(),
        ] {
            assert!(parse_shortcut_call(&refused, &names).is_err(), "{refused}");
        }
    }

    /// The strict turn names a key and a style; the review moves the style between keys, and the
    /// changes and their reverse hold on the product's key model without touching the document.
    #[test]
    fn n013_agent_style_shortcut_strict_turn_through_an_injected_port_reassigns_once_and_reverses() {
        use crate::agent_review::style_shortcut::StyleShortcutReview;
        use jueony_editor_native::user_style_shortcuts::{AssignmentChange, StyleChoice, UserStyleShortcuts};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let (version, title) = editor.create_paragraph_style(blank, 0, "N013 번호 제목").unwrap();
        let (version, _) = editor.create_paragraph_style(version, 0, "N013 번호 본문").unwrap();
        let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let mut keys = UserStyleShortcuts::capture(&editor, &mut store, version).unwrap();
        keys.replace(&editor, &mut store, version, AssignmentChange {
            digit: 1, expected: None, replacement: Some(StyleChoice { id: title, name: "N013 번호 제목".into() }),
        }).unwrap();
        let state = StyleShortcutState { slots: keys.saved_slots(), choices: keys.choices(&editor, &mut store, version).unwrap() };
        let names = state.names();

        let calls: Calls = Arc::default();
        let tool = OwnedStrictTool {
            name: STYLE_SHORTCUT_TOOL.to_owned(), description: STYLE_SHORTCUT_TOOL_DESCRIPTION.to_owned(),
            parameters: shortcut_parameters(&names),
        };
        let reply = json!({"digit": 3, "style": "N013 번호 제목"}).to_string();
        let port = StrictTurnPort::new(ScriptedStrictPort { calls: Arc::clone(&calls), reply }, approved_model(), tool.clone());
        let answer = port.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)).unwrap();
        assert_eq!(*calls.lock().unwrap(), [("승인한 요청 문구".to_owned(), tool.name.clone(), tool.parameters.clone())]);

        let call = parse_shortcut_call(&answer, &names).unwrap();
        let (review, shown) = StyleShortcutReview::capture(1, version, &state, &call).unwrap();
        assert_eq!(shown.changed, 2, "Ctrl+1 is released and Ctrl+3 takes the style: {}", shown.after);
        let mut copy = keys.clone();
        for change in review.changes() {
            copy.replace(&editor, &mut store, version, change).unwrap();
        }
        assert_eq!(&copy.saved_slots(), review.after());
        assert!(copy.saved_slots()[1].is_none() && copy.saved_slots()[3].as_ref().is_some_and(|choice| choice.id == title));
        for change in review.reverse_changes() {
            copy.replace(&editor, &mut store, version, change).unwrap();
        }
        assert_eq!(&copy.saved_slots(), review.before(), "the reverse restores the keys");
        assert!(editor.encode_document(version, DocumentFormat::Hwpx).unwrap() == bytes, "number keys are not document edits");
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
mod g131_tests {
    use super::*;
    use jueony_editor_native::{
        agent_ports::{AgentModelPort, StrictTurnPort},
        model_runtime::{ApiKey, Cancellation, ModelSelection, NetworkConsent, OpenAiResponses},
    };
    use std::{net::{Ipv4Addr, TcpListener}, time::Duration};

    /// Menus 2141 (N011 style import) and 2142 (N013 gallery import): each path's own tool, sent
    /// for models that have no strict tool support. No tool port is made and no request leaves.
    #[test]
    #[ignore = "requires Windows loopback access"]
    fn g131_agent_style_and_gallery_import_refuse_a_model_without_tool_support_before_any_send() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let names = vec!["바탕글".to_owned(), "개요 1".to_owned()];
        let paths = [
            ("N011", OwnedStrictTool {
                name: STYLE_IMPORT_TOOL.to_owned(), description: STYLE_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: import_parameters(&names),
            }),
            ("N013", OwnedStrictTool {
                name: GALLERY_IMPORT_TOOL.to_owned(), description: GALLERY_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: gallery_parameters(&names, &[]),
            }),
        ];
        for (purpose, tool) in paths {
            for selection in [
                ModelSelection::openai("gpt-synthetic-text".to_owned()).unwrap(),
                ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
                ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap(),
                ModelSelection::hyperclova("HCX-005".to_owned()).unwrap(),
            ] {
                let consent = NetworkConsent::from_user_approval(&selection);
                let key = Arc::new(ApiKey::new("synthetic-g131-style-key".to_owned()).unwrap());
                let model = Arc::new(ApprovedModel::new(selection.clone(), consent, Some(key)).unwrap());
                let launched = crate::model_launch::strict_turn_port(purpose, Arc::clone(&model), tool.clone());
                assert_eq!(launched.err().map(|error| error.kind()), Some(std::io::ErrorKind::InvalidInput),
                    "{purpose} {selection:?}");
                let turn = StrictTurnPort::new(OpenAiResponses::loopback(port), model, tool.clone());
                assert_eq!(turn.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)),
                    Err(ModelFailure::InvalidModel), "{purpose} {selection:?}");
            }
        }
        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
    }
}
