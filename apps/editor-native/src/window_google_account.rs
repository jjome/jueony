//! Menu entries that connect or disconnect a Google account for Gemini requests.
//!
//! The editor never sees the account password. It opens the consent link in the user's
//! browser, waits on a worker for the single-use loopback return, and stores the result under
//! the current Windows account only if the window, tab and business are still the ones that
//! started the attempt and no other window changed the same connection meanwhile.
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

use jueony_editor_native::{
    model_runtime::{
        Cancellation,
        google_account::{
            CONNECTION_DESTINATIONS, GOOGLE_ACCOUNT_SCOPE, GoogleAccountError, GoogleConnection,
            GoogleDesktopRegistration, REGISTRATION_PATH_VARIABLE, revoke_account,
        },
        model_credentials::google_account_store::{
            GoogleAccountRecord, GoogleAccountStore, GoogleRegistrationSlot, SlotFingerprint,
        },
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
    document_tabs::DocumentTabId,
    model_job::google_account::institution_policy_configured,
};

const LINK_TIMER: usize = 0x4E32_3024;
const LINK_POLL_MS: u32 = 200;
const BUSY_NOTICE: &str = "진행 중인 AI 요청 또는 편집 검토가 끝난 뒤 Google 계정 연결을 바꾸세요.";

/// The window context that started an attempt. A result is saved only while it still holds.
#[derive(PartialEq, Eq)]
struct OwnerScope {
    tab: Option<DocumentTabId>,
    tab_epoch: u64,
    workspace: Option<(Option<WorkspaceId>, u64)>,
}

enum LinkWork {
    Connect(JoinHandle<Result<GoogleAccountRecord, GoogleAccountError>>),
    Disconnect(JoinHandle<Result<DisconnectOutcome, GoogleAccountError>>),
}

enum DisconnectOutcome {
    Removed,
    RevocationUnconfirmed(GoogleAccountError),
}

fn revoke_reviewed_connection(
    directory: &Path, slot: GoogleRegistrationSlot, seen: SlotFingerprint, cancellation: &Cancellation,
) -> Result<DisconnectOutcome, GoogleAccountError> {
    let store = GoogleAccountStore::open(directory)?;
    // Other writers fail immediately. Only this worker holds the slot during the bounded request.
    let lease = store.lock_if_unchanged(slot, seen)?.ok_or(GoogleAccountError::Changed)?;
    let record = lease.read()?.ok_or(GoogleAccountError::Changed)?;
    if cancellation.is_cancelled() { return Err(GoogleAccountError::Cancelled); }
    if institution_policy_configured() { return Err(GoogleAccountError::PolicyBlocked); }
    if GoogleDesktopRegistration::configured()?.map(|registration| registration.slot()) != Some(slot) {
        return Err(GoogleAccountError::Changed);
    }
    match revoke_account(&record, cancellation) {
        Ok(()) if lease.delete()? => Ok(DisconnectOutcome::Removed),
        Ok(()) => Err(GoogleAccountError::Changed),
        Err(error) => Ok(DisconnectOutcome::RevocationUnconfirmed(error)),
    }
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
    slot: GoogleRegistrationSlot,
    seen: SlotFingerprint,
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
pub(super) fn retire_google_account_link(hwnd: HWND) {
    if let Some(link) = LINKS.with_borrow_mut(|links| links.remove(&link_key(hwnd))) {
        link.cancellation.cancel();
        let _ = unsafe { KillTimer(Some(hwnd), LINK_TIMER) };
    }
}

unsafe extern "system" fn poll_google_account_link(hwnd: HWND, _: u32, _: usize, _: u32) {
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() };
    match state {
        Some(state) => state.finish_google_account_link_if_ready(hwnd),
        None => retire_google_account_link(hwnd),
    }
}

/// The destination review shown before anything is opened or contacted.
fn connection_review(registration: &GoogleDesktopRegistration) -> String {
    format!(
        "브라우저에서 Google 계정으로 로그인해 Gemini 요청 권한을 연결할까요?\n\n\
         등록 앱: {}\n할당량 프로젝트: {}\n요청 권한: {GOOGLE_ACCOUNT_SCOPE}\n\n\
         연결 주소\n{}\n\n\
         계정 비밀번호는 브라우저에만 입력합니다. 받은 토큰은 현재 Windows 계정으로 암호화해 \
         이 PC에만 저장합니다. 3분 안에 브라우저에서 승인하지 않으면 취소됩니다.\n\n\
         브라우저 승인 뒤 편집기에서 취소하면 기존 연결을 유지합니다. Google에서 이미 허용한 권한은 Google 계정에서 관리할 수 있습니다.",
        registration.client_id(), registration.project(), CONNECTION_DESTINATIONS.join("\n"),
    )
}

fn open_in_browser(owner: HWND, url: &str) -> bool {
    // The link is built from a validated registration and base64url values. Refuse anything
    // that is not the fixed Google consent address before handing it to the shell.
    let fixed = url.strip_prefix("https://accounts.google.com/o/oauth2/v2/auth?")
        .is_some_and(|query| query.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || b"-_.~%&=".contains(&byte)
        }));
    if !fixed {
        return false;
    }
    launch_default_browser(owner, url)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    static BROWSER_OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Desktop tests record the link instead of starting a real browser.
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
fn launch_default_browser(_owner: HWND, url: &str) -> bool {
    BROWSER_OPENED.with_borrow_mut(|opened| opened.push(url.to_owned()));
    true
}

#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_google_account_test.rs"]
mod flow_test;

#[cfg(not(all(test, feature = "native-isolated-desktop-tests")))]
fn launch_default_browser(owner: HWND, url: &str) -> bool {
    windows::core::link!("shell32.dll" "system" fn ShellExecuteW(
        owner: HWND, operation: PCWSTR, file: PCWSTR, parameters: PCWSTR, directory: PCWSTR, show: i32
    ) -> isize);
    const SW_SHOWNORMAL: i32 = 1;
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let launched = unsafe {
        ShellExecuteW(owner, w!("open"), PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    // ShellExecute reports success with a value above 32.
    launched > 32
}

impl WindowState {
    fn google_account_scope(&self, hwnd: HWND) -> Option<OwnerScope> {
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

    fn google_account_busy(&self) -> bool {
        self.model_session.has_request() || self.model_session.has_review()
    }

    /// Asks a yes/no question owned by this window. `None` means the dialog could not open.
    fn ask_google_account(&self, hwnd: HWND, question: &str, title: PCWSTR, icon: MESSAGEBOX_STYLE) -> Option<bool> {
        let question: Vec<u16> = question.encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), title, MB_YESNO | MB_DEFBUTTON2 | icon)
        };
        self.file_prompt.set(false);
        (answer.0 != 0).then_some(answer == IDYES)
    }

    fn offer_google_account_cancel(&self, hwnd: HWND) {
        let answer = self.ask_google_account(hwnd, "진행 중인 Google 계정 작업을 취소할까요?",
            w!("Google 계정 연결"), MB_ICONWARNING);
        if answer != Some(true) {
            return;
        }
        let cancelled = LINKS.with_borrow(|links| {
            links.get(&link_key(hwnd)).map(|link| link.cancellation.cancel()).is_some()
        });
        if cancelled {
            self.set_notice(hwnd, "Google 계정 작업을 취소하는 중입니다.");
        }
    }

    fn start_google_account_link(&self, hwnd: HWND, link: PendingLink) -> bool {
        LINKS.with_borrow_mut(|links| links.insert(link_key(hwnd), link));
        if unsafe { SetTimer(Some(hwnd), LINK_TIMER, LINK_POLL_MS, Some(poll_google_account_link)) } == 0 {
            retire_google_account_link(hwnd);
            return false;
        }
        true
    }

    pub(super) fn connect_google_account(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if has_pending_link(hwnd) {
            return self.offer_google_account_cancel(hwnd);
        }
        if self.google_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        let registration = match GoogleDesktopRegistration::configured() {
            Ok(Some(registration)) => registration,
            Ok(None) => return self.set_notice(hwnd, format!(
                "Google 데스크톱 앱 등록 파일의 경로를 {REGISTRATION_PATH_VARIABLE} 환경 변수로 지정한 뒤 다시 실행하세요.",
            )),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if institution_policy_configured() {
            return self.set_notice(hwnd, GoogleAccountError::PolicyBlocked.to_string());
        }
        let Some(scope) = self.google_account_scope(hwnd) else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없어 Google 계정 연결을 시작하지 않았습니다.");
        };
        match self.ask_google_account(hwnd, &connection_review(&registration), w!("Google 계정 연결"), MB_ICONINFORMATION) {
            Some(true) => {}
            Some(false) => return self.set_notice(hwnd, "Google 계정 연결을 시작하지 않았습니다."),
            None => return self.set_notice(hwnd, "Google 계정 연결 확인 창을 열 수 없습니다."),
        }
        // The review was modal. Start only if nothing changed while it was open.
        if self.tsf_is_composing() || has_pending_link(hwnd) {
            return;
        }
        if self.google_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        if self.google_account_scope(hwnd).as_ref() != Some(&scope) {
            return self.set_notice(hwnd, "확인하는 동안 탭이나 업무가 바뀌어 Google 계정 연결을 시작하지 않았습니다.");
        }
        let (directory, seen) = match crate::credential_session::open_google_account_store(true) {
            Ok(Some((directory, store))) => match store.fingerprint(registration.slot()) {
                Ok(seen) => (directory, seen),
                Err(error) => return self.set_notice(hwnd, GoogleAccountError::from(error).to_string()),
            },
            Ok(None) => return self.set_notice(hwnd, "모델 키 저장 폴더를 사용할 수 없습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let connection = match GoogleConnection::begin(&registration, institution_policy_configured(), true) {
            Ok(connection) => connection,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !open_in_browser(hwnd, connection.authorization_url()) {
            // Dropping the attempt closes its loopback receiver.
            return self.set_notice(hwnd, "기본 브라우저를 열 수 없어 Google 계정 연결을 취소했습니다.");
        }
        let cancellation = Cancellation::default();
        let signal = cancellation.clone();
        let worker = thread::Builder::new().name("jueony-google-account".into())
            .spawn(move || connection.complete(&signal));
        let Ok(worker) = worker else {
            return self.set_notice(hwnd, "Google 계정 연결 작업을 시작할 수 없습니다.");
        };
        let link = PendingLink {
            cancellation, work: LinkWork::Connect(worker), slot: registration.slot(), seen, directory, scope,
        };
        if !self.start_google_account_link(hwnd, link) {
            return self.set_notice(hwnd, "Google 계정 연결 작업을 시작할 수 없습니다.");
        }
        self.set_notice(hwnd, "브라우저에서 Google 계정 연결을 승인하세요. 같은 메뉴를 다시 선택하면 취소할 수 있습니다.");
    }

    fn current_google_disconnect_review(
        &self, hwnd: HWND, scope: &OwnerScope, directory: &Path, slot: GoogleRegistrationSlot, seen: SlotFingerprint,
    ) -> Result<(), GoogleAccountError> {
        if self.google_account_scope(hwnd).as_ref() != Some(scope)
            || GoogleDesktopRegistration::configured()?.map(|registration| registration.slot()) != Some(slot) {
            return Err(GoogleAccountError::Changed);
        }
        let (current_directory, store) = crate::credential_session::open_google_account_store(false)
            .map_err(|_| GoogleAccountError::Unavailable)?.ok_or(GoogleAccountError::Changed)?;
        if current_directory != directory || store.fingerprint(slot)? != seen {
            return Err(GoogleAccountError::Changed);
        }
        Ok(())
    }

    pub(super) fn disconnect_google_account(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if has_pending_link(hwnd) {
            return self.offer_google_account_cancel(hwnd);
        }
        if self.google_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        const NOT_CONNECTED: &str = "Gemini에 연결된 Google 계정이 없습니다.";
        let registration = match GoogleDesktopRegistration::configured() {
            Ok(Some(registration)) => registration,
            Ok(None) => return self.set_notice(hwnd, NOT_CONNECTED),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let slot = registration.slot();
        let (directory, store) = match crate::credential_session::open_google_account_store(false) {
            Ok(Some(opened)) => opened,
            Ok(None) => return self.set_notice(hwnd, NOT_CONNECTED),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let seen = match store.fingerprint(slot) {
            Ok(Some(seen)) => Some(seen),
            Ok(None) => return self.set_notice(hwnd, NOT_CONNECTED),
            Err(error) => return self.set_notice(hwnd, GoogleAccountError::from(error).to_string()),
        };
        let Some(scope) = self.google_account_scope(hwnd) else {
            return self.set_notice(hwnd, "현재 업무를 확인할 수 없어 Google 계정 연결을 바꾸지 않았습니다.");
        };
        // A record this Windows account cannot open, or a network closed by policy, leaves
        // only the local removal. Google keeps the grant until the user withdraws it there.
        let policy = institution_policy_configured();
        let local_only = policy || store.read(slot).ok().flatten().is_none();
        let question = if local_only {
            "Google에 철회를 요청할 수 없는 상태입니다. 이 PC에 저장된 Google 계정 연결만 삭제할까요?\n\n\
             Google 계정의 보안 설정에서 앱 접근 권한을 직접 철회할 수 있습니다."
        } else {
            "Gemini에 연결한 Google 계정을 해제할까요?\n\n\
             Google에 권한 철회를 요청한 뒤 이 PC에 저장된 토큰을 삭제합니다."
        };
        match self.ask_google_account(hwnd, question, w!("Google 계정 연결 해제"), MB_ICONWARNING) {
            Some(true) => {}
            Some(false) => return self.set_notice(hwnd, "Google 계정 연결을 유지했습니다."),
            None => return self.set_notice(hwnd, "Google 계정 연결 해제 확인 창을 열 수 없습니다."),
        }
        if self.tsf_is_composing() || has_pending_link(hwnd) {
            return;
        }
        if self.google_account_busy() {
            return self.set_notice(hwnd, BUSY_NOTICE);
        }
        if let Err(error) = self.current_google_disconnect_review(hwnd, &scope, &directory, slot, seen) {
            return self.set_notice(hwnd, error.to_string());
        }
        if institution_policy_configured() != policy {
            return self.set_notice(hwnd, "확인하는 동안 기관 정책이 바뀌었습니다. 연결 해제 메뉴에서 다시 확인하세요.");
        }
        if local_only { return self.finish_local_removal(hwnd, &directory, slot, seen); }
        let cancellation = Cancellation::default();
        let signal = cancellation.clone();
        let reviewed_directory = directory.clone();
        let worker = thread::Builder::new().name("jueony-google-account".into())
            .spawn(move || revoke_reviewed_connection(&reviewed_directory, slot, seen, &signal));
        let Ok(worker) = worker else {
            return self.set_notice(hwnd, "Google 계정 연결 해제 작업을 시작할 수 없습니다.");
        };
        let link = PendingLink { cancellation, work: LinkWork::Disconnect(worker), slot, seen, directory, scope };
        if !self.start_google_account_link(hwnd, link) {
            return self.set_notice(hwnd, "Google 계정 연결 해제 작업을 시작할 수 없습니다.");
        }
        self.set_notice(hwnd, "Google에 권한 철회를 요청하는 중입니다.");
    }

    fn finish_local_removal(&self, hwnd: HWND, directory: &Path, slot: GoogleRegistrationSlot, seen: SlotFingerprint) {
        let message = match crate::credential_session::remove_google_connection(directory, slot, seen) {
            Ok(true) => "이 PC에 저장된 Google 계정 연결을 삭제했습니다.".to_owned(),
            Ok(false) => GoogleAccountError::Changed.to_string(),
            Err(error) => error.to_string(),
        };
        self.set_notice(hwnd, message);
    }

    fn finish_google_account_link_if_ready(&self, hwnd: HWND) {
        // A dialog owned by this window is open. Decide after it closes.
        if self.file_prompt.get() {
            return;
        }
        let finished = LINKS.with_borrow(|links| {
            links.get(&link_key(hwnd)).is_some_and(|link| link.work.is_finished())
        });
        if !finished {
            return;
        }
        let _ = unsafe { KillTimer(Some(hwnd), LINK_TIMER) };
        let Some(link) = LINKS.with_borrow_mut(|links| links.remove(&link_key(hwnd))) else { return };
        let PendingLink { work, slot, seen, directory, scope, cancellation } = link;
        match work {
            LinkWork::Connect(worker) => {
                let outcome = worker.join().unwrap_or(Err(GoogleAccountError::Unavailable));
                let message = match outcome {
                    // An uncommitted record is zeroized on drop. Google revocation can also
                    // invalidate existing grants for the same user and project on other clients.
                    // Only the explicit Disconnect command should withdraw those grants.
                    Ok(_) if cancellation.is_cancelled() => GoogleAccountError::Cancelled.to_string(),
                    Ok(_) if self.google_account_scope(hwnd).as_ref() != Some(&scope) => {
                        "연결을 시작한 탭이나 업무가 바뀌어 Google 계정 연결을 저장하지 않았습니다. 다시 연결하세요.".to_owned()
                    }
                    Ok(record) => match crate::credential_session::save_google_connection(&directory, slot, seen, &record) {
                        Ok(true) if record.refresh_token().is_some() => {
                            "Google 계정을 Gemini에 연결했습니다. 만료되면 다음 요청 때 자동으로 갱신합니다.".to_owned()
                        }
                        Ok(true) => "Google 계정을 Gemini에 연결했습니다. 1시간 뒤에는 다시 연결해야 합니다.".to_owned(),
                        Ok(false) => GoogleAccountError::Changed.to_string(),
                        Err(error) => error.to_string(),
                    },
                    Err(error) => error.to_string(),
                };
                self.set_notice(hwnd, message);
            }
            LinkWork::Disconnect(worker) => {
                match worker.join().unwrap_or(Err(GoogleAccountError::Unavailable)) {
                    Ok(DisconnectOutcome::Removed) => {
                        self.set_notice(hwnd, "Google 계정 연결을 해제하고 저장된 토큰을 삭제했습니다.");
                    }
                    Ok(DisconnectOutcome::RevocationUnconfirmed(GoogleAccountError::Cancelled)) | Err(GoogleAccountError::Cancelled) => {
                        self.set_notice(hwnd, "Google 계정 연결 해제를 취소했습니다. 이 PC의 연결 정보는 유지했습니다.");
                    }
                    Err(error) => self.set_notice(hwnd, error.to_string()),
                    Ok(DisconnectOutcome::RevocationUnconfirmed(error)) => {
                        if let Err(error) = self.current_google_disconnect_review(hwnd, &scope, &directory, slot, seen) {
                            return self.set_notice(hwnd, error.to_string());
                        }
                        let question = format!(
                            "Google의 철회 응답을 확인하지 못했습니다.\n{error}\n\n\
                             이 PC에 저장된 Google 계정 연결만 삭제할까요?\n\
                             Google 계정의 보안 설정에서 앱 접근 권한을 직접 철회할 수 있습니다.",
                        );
                        match self.ask_google_account(hwnd, &question, w!("Google 계정 연결 해제"), MB_ICONWARNING) {
                            Some(true) => {
                                if self.tsf_is_composing() || has_pending_link(hwnd) { return; }
                                if self.google_account_busy() { return self.set_notice(hwnd, BUSY_NOTICE); }
                                match self.current_google_disconnect_review(hwnd, &scope, &directory, slot, seen) {
                                    Ok(()) => self.finish_local_removal(hwnd, &directory, slot, seen),
                                    Err(error) => self.set_notice(hwnd, error.to_string()),
                                }
                            }
                            _ => self.set_notice(hwnd, "Google 계정 연결을 유지했습니다."),
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_registration() -> GoogleDesktopRegistration {
        GoogleDesktopRegistration::parse(
            br#"{"client_id":"100-synthetic.apps.googleusercontent.com","project":"synthetic-quota","client_secret":"synthetic-client-secret"}"#,
        ).unwrap()
    }

    #[test]
    fn connection_review_names_every_destination_and_no_secret() {
        let review = connection_review(&synthetic_registration());
        for destination in CONNECTION_DESTINATIONS {
            assert!(review.contains(destination), "{destination}");
        }
        assert!(review.contains("100-synthetic.apps.googleusercontent.com"));
        assert!(review.contains("synthetic-quota"));
        assert!(review.contains(GOOGLE_ACCOUNT_SCOPE));
        assert!(!review.contains("synthetic-client-secret"));
    }

    #[test]
    fn browser_launch_refuses_anything_but_the_fixed_consent_address() {
        for refused in [
            "",
            "http://accounts.google.com/o/oauth2/v2/auth?client_id=x",
            "https://accounts.google.com.example.invalid/o/oauth2/v2/auth?client_id=x",
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=x y",
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=x\"&calc.exe",
            "https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http://127.0.0.1:1/",
            "file:///C:/Windows/System32/calc.exe",
        ] {
            assert!(!open_in_browser(HWND::default(), refused), "{refused}");
        }
    }

    #[test]
    fn retiring_a_window_without_an_attempt_is_a_no_op() {
        let hwnd = HWND(0x4E32 as *mut core::ffi::c_void);
        assert!(!has_pending_link(hwnd));
        retire_google_account_link(hwnd);
        assert!(!has_pending_link(hwnd));
    }
}
