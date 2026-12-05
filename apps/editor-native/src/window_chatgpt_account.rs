//! Menu entries that connect or disconnect a ChatGPT account for OpenAI text requests.
//!
//! The editor never sees the account password. It opens OpenAI's sign-in page in the user's
//! browser, waits on a worker for the single-use loopback return, and stores the result under
//! the current Windows account only if the window, tab and business are still the ones that
//! started the attempt and no other window changed the connection meanwhile.
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

use jueony_editor_native::{
    model_runtime::{
        Cancellation,
        chatgpt_account::{
            CHATGPT_ACCOUNT_SCOPES, CONNECTION_DESTINATIONS, ChatGptAccountError, ChatGptConnection, agent_identity,
        },
        model_credentials::chatgpt_account_store::{AccountFingerprint, ChatGptAccountRecord, ChatGptAgent},
    },
    workspaces::WorkspaceId,
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            GWLP_USERDATA, GetWindowLongPtrW, IDYES, KillTimer, MB_DEFBUTTON2, MB_ICONINFORMATION,
            MB_ICONWARNING, MB_YESNO, MESSAGEBOX_STYLE, MessageBoxW, SetTimer,
        },
    },
    core::{PCWSTR, w},
};

use super::WindowState;
use crate::{
    credential_session::{ChatGptRevocationOutcome, revoke_reviewed_chatgpt_connection},
    document_tabs::DocumentTabId,
    model_job::google_account::institution_policy_configured,
};

const LINK_TIMER: usize = 0x4E32_3025;
const LINK_POLL_MS: u32 = 200;
const BUSY_NOTICE: &str = "진행 중인 AI 요청 또는 편집 검토가 끝난 뒤 ChatGPT 계정 연결을 바꾸세요.";
const SIGN_IN_PREFIX: &str = "https://auth.openai.com/api/accounts/authorize?";

#[derive(PartialEq, Eq)]
struct OwnerScope {
    tab: Option<DocumentTabId>,
    tab_epoch: u64,
    workspace: Option<(Option<WorkspaceId>, u64)>,
}

enum LinkWork {
    Connect(JoinHandle<Result<ChatGptAccountRecord, ChatGptAccountError>>),
    Disconnect(JoinHandle<Result<ChatGptRevocationOutcome, ChatGptAccountError>>),
}

impl LinkWork {
    fn is_finished(&self) -> bool {
        match self {
            Self::Connect(thread) => thread.is_finished(),
            Self::Disconnect(thread) => thread.is_finished(),
        }
    }
}

struct PendingLink {
    cancellation: Cancellation,
    work: LinkWork,
    agent: ChatGptAgent,
    seen: AccountFingerprint,
    directory: PathBuf,
    scope: OwnerScope,
}

thread_local! {
    // One attempt per editor window, owned by the window's own thread.
    static LINKS: RefCell<HashMap<isize, PendingLink>> = RefCell::new(HashMap::new());
}

fn link_key(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

fn has_pending_link(hwnd: HWND) -> bool {
    LINKS.with_borrow(|links| links.contains_key(&link_key(hwnd)))
}

/// Stops the attempt of a window that is going away. Its worker ends on the cancelled signal.
pub(super) fn retire_chatgpt_account_link(hwnd: HWND) {
    if let Some(link) = LINKS.with_borrow_mut(|links| links.remove(&link_key(hwnd))) {
        link.cancellation.cancel();
        let _ = unsafe { KillTimer(Some(hwnd), LINK_TIMER) };
    }
}

unsafe extern "system" fn poll_chatgpt_account_link(hwnd: HWND, _: u32, _: usize, _: u32) {
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() };
    match state {
        Some(state) => state.finish_chatgpt_account_link_if_ready(hwnd),
        None => retire_chatgpt_account_link(hwnd),
    }
}

/// The review shown before anything is opened or contacted.
fn connection_review() -> String {
    format!(
        "브라우저에서 ChatGPT 계정으로 로그인해 OpenAI 요청에 ChatGPT 요금제를 연결할까요?\n\n\
         요청 권한: {CHATGPT_ACCOUNT_SCOPES}\n\n연결 주소\n{}\n\n\
         계정 비밀번호는 브라우저에만 입력합니다. 받은 토큰은 현재 Windows 계정으로 암호화해 이 PC에만 저장합니다. \
         10분 안에 브라우저에서 승인하지 않으면 취소됩니다.\n\n\
         연결하면 OpenAI API 키가 저장되지 않은 동안 일반 텍스트 요청이 ChatGPT 요금제 사용량에서 처리됩니다. \
         도구를 쓰는 편집 기능에는 계속 OpenAI API 키가 필요합니다. \
         이 연결은 OpenAI가 개인 로컬 프로젝트에 허용한 방식이며, ChatGPT 설정의 사용량 화면에서 이 앱의 한도를 정할 수 있습니다.",
        CONNECTION_DESTINATIONS.join("\n"),
    )
}

fn open_in_browser(owner: HWND, url: &str) -> bool {
    // The link is built from checked identifiers and base64url values. Refuse anything that is
    // not OpenAI's fixed sign-in address before handing it to the shell.
    let fixed = url.strip_prefix(SIGN_IN_PREFIX).is_some_and(|query| {
        query.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.~%&=".contains(&byte))
    });
    fixed && super::window_google_account::launch_default_browser(owner, url)
}

impl WindowState {
    fn chatgpt_account_scope(&self, hwnd: HWND) -> Option<OwnerScope> {
        let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Self;
        if !std::ptr::eq(self, state) {
            return None;
        }
        Some(OwnerScope {
            tab: self.active_document_tab(),
            tab_epoch: self.manual_model_tab_epoch.get(),
            workspace: self.formatting_workspace().ok()?,
        })
    }

    fn chatgpt_account_busy(&self) -> bool {
        self.model_session.has_request() || self.model_session.has_review()
    }

    fn ask_chatgpt_account(&self, hwnd: HWND, question: &str, title: PCWSTR, icon: MESSAGEBOX_STYLE) -> Option<bool> {
        let question: Vec<u16> = question.encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), title, MB_YESNO | MB_DEFBUTTON2 | icon)
        };
        self.file_prompt.set(false);
        (answer.0 != 0).then_some(answer == IDYES)
    }

    fn offer_chatgpt_account_cancel(&self, hwnd: HWND) {
        let answer = self.ask_chatgpt_account(hwnd, "진행 중인 ChatGPT 계정 작업을 취소할까요?",
            w!("ChatGPT 계정 연결"), MB_ICONWARNING);
        if answer != Some(true) {
            return;
        }
        let cancelled = LINKS.with_borrow(|links| {
            links.get(&link_key(hwnd)).map(|link| link.cancellation.cancel()).is_some()
        });
        if cancelled {
            self.set_notice(hwnd, "ChatGPT 계정 작업을 취소하는 중입니다.");
        }
    }

    fn start_chatgpt_account_link(&self, hwnd: HWND, link: PendingLink) -> bool {
        LINKS.with_borrow_mut(|links| links.insert(link_key(hwnd), link));
        if unsafe { SetTimer(Some(hwnd), LINK_TIMER, LINK_POLL_MS, Some(poll_chatgpt_account_link)) } == 0 {
            retire_chatgpt_account_link(hwnd);
            return false;
        }
        true
    }

    pub(super) fn connect_chatgpt_account(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if has_pending_link(hwnd) {
            return self.offer_chatgpt_account_cancel(hwnd);
        }
        if self.chatgpt_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        if institution_policy_configured() {
            return self.set_notice(hwnd, ChatGptAccountError::PolicyBlocked.to_string());
        }
        let Some(scope) = self.chatgpt_account_scope(hwnd) else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없어 ChatGPT 계정 연결을 시작하지 않았습니다.");
        };
        match self.ask_chatgpt_account(hwnd, &connection_review(), w!("ChatGPT 계정 연결"), MB_ICONINFORMATION) {
            Some(true) => {}
            Some(false) => return self.set_notice(hwnd, "ChatGPT 계정 연결을 시작하지 않았습니다."),
            None => return self.set_notice(hwnd, "ChatGPT 계정 연결 확인 창을 열 수 없습니다."),
        }
        // The review was modal. Start only if nothing changed while it was open.
        if self.tsf_is_composing() || has_pending_link(hwnd) {
            return;
        }
        if self.chatgpt_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        if self.chatgpt_account_scope(hwnd).as_ref() != Some(&scope) {
            return self.set_notice(hwnd, "확인하는 동안 탭이나 업무가 바뀌어 ChatGPT 계정 연결을 시작하지 않았습니다.");
        }
        let (directory, agent, seen) = match crate::credential_session::open_chatgpt_account_store(true) {
            Ok(Some((directory, store))) => match agent_identity(&store).and_then(|agent| Ok((agent, store.fingerprint()?))) {
                Ok((agent, seen)) => (directory, agent, seen),
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            },
            Ok(None) => return self.set_notice(hwnd, "모델 키 저장 폴더를 사용할 수 없습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let connection = match ChatGptConnection::begin(&agent, institution_policy_configured(), true) {
            Ok(connection) => connection,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !open_in_browser(hwnd, connection.authorization_url()) {
            // Dropping the attempt closes its loopback receiver.
            return self.set_notice(hwnd, "기본 브라우저를 열 수 없어 ChatGPT 계정 연결을 취소했습니다.");
        }
        let cancellation = Cancellation::default();
        let signal = cancellation.clone();
        let worker = thread::Builder::new().name("jueony-chatgpt-account".into())
            .spawn(move || connection.complete(&signal));
        let Ok(worker) = worker else {
            return self.set_notice(hwnd, "ChatGPT 계정 연결 작업을 시작할 수 없습니다.");
        };
        let link = PendingLink { cancellation, work: LinkWork::Connect(worker), agent, seen, directory, scope };
        if !self.start_chatgpt_account_link(hwnd, link) {
            return self.set_notice(hwnd, "ChatGPT 계정 연결 작업을 시작할 수 없습니다.");
        }
        self.set_notice(hwnd, "브라우저에서 ChatGPT 계정 연결을 승인하세요. 같은 메뉴를 다시 선택하면 취소할 수 있습니다.");
    }

    fn current_chatgpt_disconnect_review(
        &self, hwnd: HWND, scope: &OwnerScope, directory: &Path, seen: AccountFingerprint,
    ) -> Result<(), ChatGptAccountError> {
        if self.chatgpt_account_scope(hwnd).as_ref() != Some(scope) {
            return Err(ChatGptAccountError::Changed);
        }
        let (current_directory, store) = crate::credential_session::open_chatgpt_account_store(false)
            .map_err(|_| ChatGptAccountError::Unavailable)?.ok_or(ChatGptAccountError::Changed)?;
        if current_directory != directory || store.fingerprint()? != seen {
            return Err(ChatGptAccountError::Changed);
        }
        Ok(())
    }

    pub(super) fn disconnect_chatgpt_account(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if has_pending_link(hwnd) {
            return self.offer_chatgpt_account_cancel(hwnd);
        }
        if self.chatgpt_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        const NOT_CONNECTED: &str = "연결된 ChatGPT 계정이 없습니다.";
        let (directory, store) = match crate::credential_session::open_chatgpt_account_store(false) {
            Ok(Some(opened)) => opened,
            Ok(None) => return self.set_notice(hwnd, NOT_CONNECTED),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let seen = match store.fingerprint() {
            Ok(Some(seen)) => Some(seen),
            Ok(None) => return self.set_notice(hwnd, NOT_CONNECTED),
            Err(error) => return self.set_notice(hwnd, ChatGptAccountError::from(error).to_string()),
        };
        let agent = match store.agent() {
            Ok(Some(agent)) => agent,
            Ok(None) | Err(_) => match agent_identity(&store) {
                Ok(agent) => agent,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            },
        };
        let Some(scope) = self.chatgpt_account_scope(hwnd) else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없어 ChatGPT 계정 연결을 바꾸지 않았습니다.");
        };
        let policy = institution_policy_configured();
        let local_only = policy || store.read().ok().flatten().is_none();
        let question = if local_only {
            "OpenAI에 연결 해제를 요청할 수 없는 상태입니다. 이 PC에 저장된 ChatGPT 계정 연결만 삭제할까요?\n\n\
             ChatGPT 설정의 연결된 앱 화면에서 이 앱의 접근을 직접 해제할 수 있습니다."
        } else {
            "ChatGPT 계정 연결을 해제할까요?\n\nOpenAI에 세션 종료를 요청한 뒤 이 PC에 저장된 토큰을 삭제합니다."
        };
        match self.ask_chatgpt_account(hwnd, question, w!("ChatGPT 계정 연결 해제"), MB_ICONWARNING) {
            Some(true) => {}
            Some(false) => return self.set_notice(hwnd, "ChatGPT 계정 연결을 유지했습니다."),
            None => return self.set_notice(hwnd, "ChatGPT 계정 연결 해제 확인 창을 열 수 없습니다."),
        }
        if self.tsf_is_composing() || has_pending_link(hwnd) {
            return;
        }
        if self.chatgpt_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        if let Err(error) = self.current_chatgpt_disconnect_review(hwnd, &scope, &directory, seen) {
            return self.set_notice(hwnd, error.to_string());
        }
        if institution_policy_configured() != policy {
            return self.set_notice(hwnd, "확인하는 동안 기관 정책이 바뀌었습니다. 연결 해제 메뉴에서 다시 확인하세요.");
        }
        if local_only {
            return self.finish_chatgpt_local_removal(hwnd, &directory, seen);
        }
        let cancellation = Cancellation::default();
        let signal = cancellation.clone();
        let reviewed_directory = directory.clone();
        let worker = thread::Builder::new().name("jueony-chatgpt-account".into())
            .spawn(move || revoke_reviewed_chatgpt_connection(&reviewed_directory, seen, &signal));
        let Ok(worker) = worker else {
            return self.set_notice(hwnd, "ChatGPT 계정 연결 해제 작업을 시작할 수 없습니다.");
        };
        let link = PendingLink { cancellation, work: LinkWork::Disconnect(worker), agent, seen, directory, scope };
        if !self.start_chatgpt_account_link(hwnd, link) {
            return self.set_notice(hwnd, "ChatGPT 계정 연결 해제 작업을 시작할 수 없습니다.");
        }
        self.set_notice(hwnd, "OpenAI에 ChatGPT 세션 종료를 요청하는 중입니다.");
    }

    fn finish_chatgpt_local_removal(&self, hwnd: HWND, directory: &Path, seen: AccountFingerprint) {
        let message = match crate::credential_session::remove_chatgpt_connection(directory, seen) {
            Ok(true) => "이 PC에 저장된 ChatGPT 계정 연결을 삭제했습니다.".to_owned(),
            Ok(false) => ChatGptAccountError::Changed.to_string(),
            Err(error) => error.to_string(),
        };
        self.set_notice(hwnd, message);
    }

    fn finish_chatgpt_account_link_if_ready(&self, hwnd: HWND) {
        // A dialog owned by this window is open. Decide after it closes.
        if self.file_prompt.get() {
            return;
        }
        let finished = LINKS.with_borrow(|links| links.get(&link_key(hwnd)).is_some_and(|link| link.work.is_finished()));
        if !finished {
            return;
        }
        let _ = unsafe { KillTimer(Some(hwnd), LINK_TIMER) };
        let Some(link) = LINKS.with_borrow_mut(|links| links.remove(&link_key(hwnd))) else { return };
        let PendingLink { work, agent, seen, directory, scope, cancellation } = link;
        match work {
            LinkWork::Connect(worker) => {
                let outcome = worker.join().unwrap_or(Err(ChatGptAccountError::Unavailable));
                let message = match outcome {
                    // An unsaved record is zeroized on drop. Only the explicit disconnect ends a session at OpenAI.
                    Ok(_) if cancellation.is_cancelled() => ChatGptAccountError::Cancelled.to_string(),
                    Ok(_) if institution_policy_configured() => ChatGptAccountError::PolicyBlocked.to_string(),
                    Ok(_) if self.chatgpt_account_scope(hwnd).as_ref() != Some(&scope) => {
                        "연결을 시작한 탭이나 업무가 바뀌어 ChatGPT 계정 연결을 저장하지 않았습니다. 다시 연결하세요.".to_owned()
                    }
                    Ok(record) => match crate::credential_session::save_chatgpt_connection(&directory, &agent, seen, &record) {
                        Ok(true) => "ChatGPT 계정을 연결했습니다. OpenAI API 키가 없으면 일반 텍스트 요청에 ChatGPT 요금제를 사용합니다.".to_owned(),
                        Ok(false) => ChatGptAccountError::Changed.to_string(),
                        Err(error) => error.to_string(),
                    },
                    Err(error) => error.to_string(),
                };
                self.set_notice(hwnd, message);
            }
            LinkWork::Disconnect(worker) => match worker.join().unwrap_or(Err(ChatGptAccountError::Unavailable)) {
                Ok(ChatGptRevocationOutcome::RevokedAndRemoved) => {
                    self.set_notice(hwnd, "ChatGPT 계정 연결을 해제하고 저장된 토큰을 삭제했습니다.");
                }
                Ok(ChatGptRevocationOutcome::RevocationUnconfirmed(ChatGptAccountError::Cancelled)) | Err(ChatGptAccountError::Cancelled) => {
                    self.set_notice(hwnd, "ChatGPT 계정 연결 해제를 취소했습니다. 이 PC의 연결 정보는 유지했습니다.");
                }
                Err(error) => self.set_notice(hwnd, error.to_string()),
                Ok(ChatGptRevocationOutcome::RevocationUnconfirmed(error)) => {
                    if let Err(error) = self.current_chatgpt_disconnect_review(hwnd, &scope, &directory, seen) {
                        return self.set_notice(hwnd, error.to_string());
                    }
                    let question = format!(
                        "OpenAI의 연결 해제 응답을 확인하지 못했습니다.\n{error}\n\n\
                         이 PC에 저장된 ChatGPT 계정 연결만 삭제할까요?\n\
                         ChatGPT 설정의 연결된 앱 화면에서 이 앱의 접근을 직접 해제할 수 있습니다.",
                    );
                    match self.ask_chatgpt_account(hwnd, &question, w!("ChatGPT 계정 연결 해제"), MB_ICONWARNING) {
                        Some(true) => {
                            if self.tsf_is_composing() || has_pending_link(hwnd) { return; }
                            if self.chatgpt_account_busy() { return self.set_notice(hwnd, BUSY_NOTICE); }
                            match self.current_chatgpt_disconnect_review(hwnd, &scope, &directory, seen) {
                                Ok(()) => self.finish_chatgpt_local_removal(hwnd, &directory, seen),
                                Err(error) => self.set_notice(hwnd, error.to_string()),
                            }
                        }
                        _ => self.set_notice(hwnd, "ChatGPT 계정 연결을 유지했습니다."),
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_review_names_every_destination_and_the_plan_scope() {
        let review = connection_review();
        for destination in CONNECTION_DESTINATIONS {
            assert!(review.contains(destination), "{destination}");
        }
        assert!(review.contains("chatgpt.tokens.use.direct"));
        assert!(review.contains("OpenAI API 키"));
    }

    #[test]
    fn browser_launch_refuses_anything_but_the_fixed_sign_in_address() {
        for refused in [
            "",
            "http://auth.openai.com/api/accounts/authorize?client_id=x",
            "https://auth.openai.com.example.invalid/api/accounts/authorize?client_id=x",
            "https://auth.openai.com/api/accounts/authorize",
            "https://auth.openai.com/api/accounts/authorize?client_id=x y",
            "https://auth.openai.com/api/accounts/authorize?client_id=x\"&calc.exe",
            "https://auth.openai.com/api/accounts/authorize?redirect_uri=http://127.0.0.1:1/",
            "file:///C:/Windows/System32/calc.exe",
        ] {
            assert!(!open_in_browser(HWND::default(), refused), "{refused}");
        }
    }

    #[test]
    fn retiring_a_window_without_an_attempt_is_a_no_op() {
        let hwnd = HWND(0x4E33 as *mut core::ffi::c_void);
        assert!(!has_pending_link(hwnd));
        retire_chatgpt_account_link(hwnd);
        assert!(!has_pending_link(hwnd));
    }
}
