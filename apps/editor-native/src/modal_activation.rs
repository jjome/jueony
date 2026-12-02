//! Owned modal activation (N020).
//!
//! One ordered path: window evidence, a policy verdict, at most one refresh and one activation,
//! post-activation evidence, then semantic input. Every drift or permission failure ends the path
//! before input. There is no key injection fallback and no retry loop.
//!
//! The editor itself uses the evidence and verdict to hand activation from a disabled owner to
//! its modal. The bound semantic input is the driver for isolated and comparison harnesses.
#![cfg_attr(not(test), allow(dead_code))]

use std::ffi::c_void;

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, SetActiveWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetWindow, GetWindowThreadProcessId, IDCANCEL, IDOK, IsChild,
    IsWindow, IsWindowVisible, PostMessageW, SendMessageW, WM_ACTIVATE, WM_APP, WM_CHAR, WM_COMMAND,
};
use windows::core::BOOL;

/// Deferred activation records the original modal HWND and the previously observed active HWND.
pub(crate) const OWNER_MODAL_MESSAGE: u32 = WM_APP + 0x320;
const DM_GETDEFID: u32 = 0x0400;
const DC_HASDEFID: usize = 0x534B;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct WindowFacts {
    pub(crate) window: isize,
    pub(crate) exists: bool,
    pub(crate) visible: bool,
    pub(crate) enabled: bool,
    pub(crate) thread: u32,
    pub(crate) process: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ProcessFacts {
    pub(crate) session: Option<u32>,
    /// Mandatory integrity RID, for example 0x2000 for medium.
    pub(crate) integrity: Option<u32>,
}

/// One observation of an owner and the popup that currently takes its input.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ActivationEvidence {
    pub(crate) owner: WindowFacts,
    /// The last active usable popup in the owner's chain, or the owner when it has none.
    pub(crate) target: WindowFacts,
    pub(crate) target_owned: bool,
    pub(crate) foreground: isize,
    /// Active and focused windows of the target's UI thread.
    pub(crate) active: isize,
    pub(crate) focus: isize,
    pub(crate) focus_in_target: bool,
    pub(crate) caller_process: u32,
    pub(crate) caller: ProcessFacts,
    pub(crate) target_process: ProcessFacts,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Drift {
    Owner,
    Target,
    Activation,
    Focus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ActivationRefusal {
    OwnerGone,
    NoModal,
    TargetNotOwned,
    TargetHidden,
    TargetDisabled,
    EvidenceUnavailable,
    SessionMismatch,
    IntegrityBelowTarget,
    ActivationDenied,
    Drift(Drift),
    InputRejected,
}

impl std::fmt::Display for ActivationRefusal {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            Self::OwnerGone => "대화상자를 소유한 창이 없습니다.",
            Self::NoModal => "입력을 받을 모달 대화상자가 없습니다.",
            Self::TargetNotOwned => "활성 창이 이 창이 소유한 대화상자가 아닙니다.",
            Self::TargetHidden => "대화상자가 화면에 표시되지 않았습니다.",
            Self::TargetDisabled => "대화상자가 다른 창을 기다리고 있습니다.",
            Self::EvidenceUnavailable => "대화상자의 세션이나 권한 수준을 확인할 수 없습니다.",
            Self::SessionMismatch => "대화상자가 다른 Windows 세션에 있습니다.",
            Self::IntegrityBelowTarget => "대화상자의 권한 수준이 더 높아 입력을 보낼 수 없습니다.",
            Self::ActivationDenied => "대화상자를 활성화하지 못했습니다.",
            Self::Drift(_) => "확인한 뒤 대화상자나 포커스가 바뀌었습니다.",
            Self::InputRejected => "대화상자가 입력을 받지 않았습니다.",
        })
    }
}

impl std::error::Error for ActivationRefusal {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ActivationStep {
    Ready,
    Activate,
}

/// What "active" has to mean before input is allowed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ActivationPolicy {
    /// Message input needs the thread's active window. Desktop input also needs the foreground.
    pub(crate) require_foreground: bool,
}

impl ActivationPolicy {
    pub(crate) const THREAD: Self = Self { require_foreground: false };
    pub(crate) const FOREGROUND: Self = Self { require_foreground: true };
}

/// Pure verdict over one observation. Refusals never depend on a later retry.
pub(crate) fn judge(policy: ActivationPolicy, evidence: &ActivationEvidence) -> Result<ActivationStep, ActivationRefusal> {
    let (owner, target) = (evidence.owner, evidence.target);
    if !owner.exists {
        return Err(ActivationRefusal::OwnerGone);
    }
    // An enabled owner still takes input itself, so any popup it has is not modal.
    if !target.exists || target.window == owner.window || owner.enabled {
        return Err(ActivationRefusal::NoModal);
    }
    if !evidence.target_owned || target.process != owner.process {
        return Err(ActivationRefusal::TargetNotOwned);
    }
    if !target.visible {
        return Err(ActivationRefusal::TargetHidden);
    }
    if !target.enabled {
        return Err(ActivationRefusal::TargetDisabled);
    }
    if target.process != evidence.caller_process {
        // Another session never shares this desktop, and UIPI drops messages sent upward.
        let (Some(own), Some(other)) = (evidence.caller.session, evidence.target_process.session) else {
            return Err(ActivationRefusal::EvidenceUnavailable);
        };
        if own != other {
            return Err(ActivationRefusal::SessionMismatch);
        }
        let (Some(own), Some(other)) = (evidence.caller.integrity, evidence.target_process.integrity) else {
            return Err(ActivationRefusal::EvidenceUnavailable);
        };
        if own < other {
            return Err(ActivationRefusal::IntegrityBelowTarget);
        }
    }
    let active = evidence.active == target.window
        && (!policy.require_foreground || evidence.foreground == target.window);
    Ok(if active { ActivationStep::Ready } else { ActivationStep::Activate })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ModalInput<'a> {
    /// UTF-16 text for the control that held focus when the modal was bound.
    Text(&'a str),
    /// The dialog's current default command.
    Accept,
    Cancel,
}

pub(crate) trait ModalDesktop {
    fn evidence(&self, owner: isize) -> ActivationEvidence;
    /// One activation request. The coordinator never repeats it.
    fn activate(&self, target: isize) -> bool;
    fn deliver(&self, target: isize, focus: isize, input: ModalInput<'_>) -> bool;
}

/// Proof that one modal passed post-activation evidence. Input rechecks it every time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BoundModal {
    policy: ActivationPolicy,
    evidence: ActivationEvidence,
}

impl BoundModal {
    pub(crate) fn target(&self) -> isize {
        self.evidence.target.window
    }

    pub(crate) fn evidence(&self) -> &ActivationEvidence {
        &self.evidence
    }

    fn unchanged(&self, now: &ActivationEvidence) -> Result<(), ActivationRefusal> {
        let bound = &self.evidence;
        if now.owner != bound.owner {
            return Err(ActivationRefusal::Drift(Drift::Owner));
        }
        if now.target != bound.target || now.target_owned != bound.target_owned {
            return Err(ActivationRefusal::Drift(Drift::Target));
        }
        if judge(self.policy, now)? != ActivationStep::Ready {
            return Err(ActivationRefusal::Drift(Drift::Activation));
        }
        Ok(())
    }

    /// Sends one semantic input after a fresh observation matches the bound one.
    pub(crate) fn send(&self, desktop: &impl ModalDesktop, input: ModalInput<'_>) -> Result<(), ActivationRefusal> {
        let now = desktop.evidence(self.evidence.owner.window);
        self.unchanged(&now)?;
        if matches!(input, ModalInput::Text(_))
            && (!now.focus_in_target || now.focus != self.evidence.focus || now.focus == 0)
        {
            return Err(ActivationRefusal::Drift(Drift::Focus));
        }
        if desktop.deliver(now.target.window, now.focus, input) {
            Ok(())
        } else {
            Err(ActivationRefusal::InputRejected)
        }
    }
}

/// Evidence, verdict, one refresh, one activation, post-activation evidence.
pub(crate) fn bind_modal(
    desktop: &impl ModalDesktop, policy: ActivationPolicy, owner: isize,
) -> Result<BoundModal, ActivationRefusal> {
    let mut evidence = desktop.evidence(owner);
    if judge(policy, &evidence)? == ActivationStep::Activate {
        // The single refresh: the popup may have settled since the first observation.
        evidence = desktop.evidence(owner);
        if judge(policy, &evidence)? == ActivationStep::Activate {
            if !desktop.activate(evidence.target.window) {
                return Err(ActivationRefusal::ActivationDenied);
            }
            let after = desktop.evidence(owner);
            if after.owner != evidence.owner {
                return Err(ActivationRefusal::Drift(Drift::Owner));
            }
            if after.target != evidence.target {
                return Err(ActivationRefusal::Drift(Drift::Target));
            }
            if judge(policy, &after)? != ActivationStep::Ready {
                return Err(ActivationRefusal::ActivationDenied);
            }
            evidence = after;
        }
    }
    Ok(BoundModal { policy, evidence })
}

/// Live Win32 observation and message delivery for windows on this desktop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Win32Desktop;

fn handle(window: isize) -> HWND {
    HWND(std::ptr::without_provenance_mut(window as usize))
}

fn address(window: HWND) -> isize {
    window.0.addr() as isize
}

fn window_facts(window: HWND) -> WindowFacts {
    if window.0.is_null() || !unsafe { IsWindow(Some(window)) }.as_bool() {
        return WindowFacts { window: address(window), ..WindowFacts::default() };
    }
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    WindowFacts {
        window: address(window),
        exists: thread != 0,
        visible: unsafe { IsWindowVisible(window) }.as_bool(),
        enabled: unsafe { IsWindowEnabled(window) }.as_bool(),
        thread,
        process,
    }
}

fn usable_popup(owner: HWND, popup: HWND) -> bool {
    popup != owner && !popup.0.is_null()
        && unsafe { IsWindow(Some(popup)).as_bool() && IsWindowVisible(popup).as_bool() && IsWindowEnabled(popup).as_bool() }
}

/// The popup that takes the owner's input: the last active one when usable, else the enabled one.
fn modal_target(owner: HWND) -> HWND {
    windows::core::link!("user32.dll" "system" fn GetLastActivePopup(window: HWND) -> HWND);
    let last = unsafe { GetLastActivePopup(owner) };
    if usable_popup(owner, last) {
        return last;
    }
    match unsafe { GetWindow(owner, GW_ENABLEDPOPUP) } {
        Ok(popup) if usable_popup(owner, popup) => popup,
        // Keep an unusable popup so the verdict can name why it is refused.
        _ if !last.0.is_null() => last,
        _ => owner,
    }
}

fn owned_by(owner: HWND, popup: HWND) -> bool {
    let mut current = popup;
    for _ in 0..16 {
        match unsafe { GetWindow(current, GW_OWNER) } {
            Ok(next) if next == owner => return true,
            Ok(next) if !next.0.is_null() && next != current => current = next,
            _ => return false,
        }
    }
    false
}

fn process_facts(process: u32) -> ProcessFacts {
    windows::core::link!("kernel32.dll" "system" fn ProcessIdToSessionId(process: u32, session: *mut u32) -> BOOL);
    windows::core::link!("kernel32.dll" "system" fn OpenProcess(access: u32, inherit: BOOL, process: u32) -> HANDLE);
    windows::core::link!("kernel32.dll" "system" fn CloseHandle(handle: HANDLE) -> BOOL);
    windows::core::link!("advapi32.dll" "system" fn OpenProcessToken(process: HANDLE, access: u32, token: *mut HANDLE) -> BOOL);
    windows::core::link!("advapi32.dll" "system" fn GetTokenInformation(token: HANDLE, class: i32,
        information: *mut c_void, length: u32, needed: *mut u32) -> BOOL);
    windows::core::link!("advapi32.dll" "system" fn GetSidSubAuthorityCount(sid: *const c_void) -> *mut u8);
    windows::core::link!("advapi32.dll" "system" fn GetSidSubAuthority(sid: *const c_void, index: u32) -> *mut u32);
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_INTEGRITY_LEVEL: i32 = 25;

    let mut session = 0;
    let session = unsafe { ProcessIdToSessionId(process, &mut session) }.as_bool().then_some(session);
    let integrity = (|| {
        let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, BOOL(0), process) };
        if opened.0.is_null() {
            return None;
        }
        let mut token = HANDLE::default();
        let has_token = unsafe { OpenProcessToken(opened, TOKEN_QUERY, &mut token) }.as_bool();
        unsafe { let _ = CloseHandle(opened); }
        if !has_token {
            return None;
        }
        // TOKEN_MANDATORY_LABEL starts with a pointer to the label SID inside this buffer.
        let mut label = [0_u64; 16];
        let mut needed = 0;
        let read = unsafe {
            GetTokenInformation(token, TOKEN_INTEGRITY_LEVEL, label.as_mut_ptr().cast(),
                std::mem::size_of_val(&label) as u32, &mut needed)
        }.as_bool();
        unsafe { let _ = CloseHandle(token); }
        if !read {
            return None;
        }
        let sid = unsafe { *label.as_ptr().cast::<*const c_void>() };
        if sid.is_null() {
            return None;
        }
        let count = unsafe { GetSidSubAuthorityCount(sid) };
        if count.is_null() || unsafe { *count } == 0 {
            return None;
        }
        let last = unsafe { GetSidSubAuthority(sid, u32::from(*count) - 1) };
        (!last.is_null()).then(|| unsafe { *last })
    })();
    ProcessFacts { session, integrity }
}

fn thread_input(thread: u32) -> (HWND, HWND) {
    #[repr(C)]
    struct GuiThreadInfo {
        size: u32,
        flags: u32,
        active: HWND,
        focus: HWND,
        capture: HWND,
        menu_owner: HWND,
        move_size: HWND,
        caret: HWND,
        caret_rect: RECT,
    }
    windows::core::link!("user32.dll" "system" fn GetGUIThreadInfo(thread: u32, info: *mut GuiThreadInfo) -> BOOL);
    let mut info = GuiThreadInfo {
        size: std::mem::size_of::<GuiThreadInfo>() as u32,
        flags: 0,
        active: HWND::default(),
        focus: HWND::default(),
        capture: HWND::default(),
        menu_owner: HWND::default(),
        move_size: HWND::default(),
        caret: HWND::default(),
        caret_rect: RECT::default(),
    };
    if thread != 0 && unsafe { GetGUIThreadInfo(thread, &mut info) }.as_bool() {
        (info.active, info.focus)
    } else {
        (HWND::default(), HWND::default())
    }
}

fn current_thread() -> u32 {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    unsafe { GetCurrentThreadId() }
}

pub(crate) fn collect_evidence(owner: HWND) -> ActivationEvidence {
    windows::core::link!("user32.dll" "system" fn GetForegroundWindow() -> HWND);
    let owner_facts = window_facts(owner);
    if !owner_facts.exists {
        return ActivationEvidence { owner: owner_facts, ..ActivationEvidence::default() };
    }
    let target = modal_target(owner);
    let target_facts = window_facts(target);
    let (active, focus) = thread_input(target_facts.thread);
    let caller_process = std::process::id();
    let external = target_facts.exists && target_facts.process != caller_process;
    ActivationEvidence {
        owner: owner_facts,
        target: target_facts,
        target_owned: target != owner && owned_by(owner, target),
        foreground: address(unsafe { GetForegroundWindow() }),
        active: address(active),
        focus: address(focus),
        focus_in_target: !focus.0.is_null() && target_facts.exists
            && (focus == target || unsafe { IsChild(target, focus) }.as_bool()),
        caller_process,
        // Own dialogs share this process, so only an external target needs token evidence.
        caller: if external { process_facts(caller_process) } else { ProcessFacts::default() },
        target_process: if external { process_facts(target_facts.process) } else { ProcessFacts::default() },
    }
}

impl ModalDesktop for Win32Desktop {
    fn evidence(&self, owner: isize) -> ActivationEvidence {
        collect_evidence(handle(owner))
    }

    fn activate(&self, target: isize) -> bool {
        windows::core::link!("user32.dll" "system" fn SetForegroundWindow(window: HWND) -> BOOL);
        let target = handle(target);
        let facts = window_facts(target);
        if !facts.exists {
            return false;
        }
        if facts.thread == current_thread() {
            // SetActiveWindow also brings the popup forward while this application is in front.
            // It returns the previous active window, which may be null on success, so the
            // post-activation evidence decides whether the request worked.
            let _ = unsafe { SetActiveWindow(target) };
            true
        } else {
            unsafe { SetForegroundWindow(target) }.as_bool()
        }
    }

    fn deliver(&self, target: isize, focus: isize, input: ModalInput<'_>) -> bool {
        let (target, focus) = (handle(target), handle(focus));
        let facts = window_facts(target);
        if !facts.exists {
            return false;
        }
        let same_thread = facts.thread == current_thread();
        let command = |identifier: i32, required: bool| {
            let control = unsafe { GetDlgItem(Some(target), identifier) }.ok();
            if control.is_some_and(|control| !unsafe { IsWindowEnabled(control) }.as_bool()) || (required && control.is_none()) {
                return false;
            }
            // BN_CLICKED is zero, so the word is the bare command identifier.
            unsafe {
                PostMessageW(Some(target), WM_COMMAND, WPARAM(identifier as u16 as usize),
                    LPARAM(control.map_or(0, address)))
            }.is_ok()
        };
        match input {
            ModalInput::Text(text) => {
                if focus.0.is_null() || !unsafe { IsWindowEnabled(focus) }.as_bool() {
                    return false;
                }
                text.encode_utf16().all(|unit| {
                    if same_thread {
                        unsafe { SendMessageW(focus, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
                        true
                    } else {
                        unsafe { PostMessageW(Some(focus), WM_CHAR, WPARAM(unit.into()), LPARAM(1)) }.is_ok()
                    }
                })
            }
            ModalInput::Accept => {
                // Only this thread can ask the dialog without risking a hung peer.
                let default = same_thread
                    .then(|| unsafe { SendMessageW(target, DM_GETDEFID, None, None) }.0 as usize)
                    .filter(|answer| answer >> 16 == DC_HASDEFID)
                    .map_or(IDOK.0, |answer| (answer & 0xFFFF) as i32);
                command(default, true)
            }
            ModalInput::Cancel => command(IDCANCEL.0, false),
        }
    }
}

/// Activates the owned modal once when its disabled owner was activated instead.
fn redirect_owner_activation(owner: HWND, expected_target: isize, previous_active: isize) {
    let desktop = Win32Desktop;
    let evidence = desktop.evidence(address(owner));
    // The owner can finish activating after WM_ACTIVATE returns. If another window gained
    // activation instead, or a different dialog opened, the queued request is stale.
    if evidence.target.window == expected_target
        && (evidence.active == previous_active || evidence.active == address(owner))
        && judge(ActivationPolicy::THREAD, &evidence) == Ok(ActivationStep::Activate)
    {
        let _ = desktop.activate(expected_target);
    }
}

/// Owner window procedure hook. Returns true only for the private message it consumed.
///
/// A taskbar, automation or `SetForegroundWindow` request can activate an owner that a modal
/// dialog has disabled. Keyboard input then reaches no window. The owner defers one request and
/// hands activation to the dialog that actually takes input.
pub(crate) fn route_owner_message(owner: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> bool {
    match message {
        WM_ACTIVATE => {
            // The low word is WA_INACTIVE (0) when the owner loses activation.
            if word.0 & 0xFFFF != 0 && !unsafe { IsWindowEnabled(owner) }.as_bool() {
                let evidence = collect_evidence(owner);
                if judge(ActivationPolicy::THREAD, &evidence).is_ok() {
                    let _ = unsafe { PostMessageW(Some(owner), OWNER_MODAL_MESSAGE,
                        WPARAM(evidence.target.window as usize), LPARAM(evidence.active)) };
                }
            }
            false
        }
        OWNER_MODAL_MESSAGE => {
            redirect_owner_activation(owner, word.0 as isize, parameter.0);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const OWNER: isize = 0x10;
    const DIALOG: isize = 0x20;
    const EDIT: isize = 0x21;
    const OTHER: isize = 0x30;

    fn modal(active: isize) -> ActivationEvidence {
        let window = |window, enabled| WindowFacts { window, exists: true, visible: true, enabled, thread: 7, process: 70 };
        ActivationEvidence {
            owner: window(OWNER, false),
            target: window(DIALOG, true),
            target_owned: true,
            foreground: active,
            active,
            focus: if active == DIALOG { EDIT } else { 0 },
            focus_in_target: active == DIALOG,
            caller_process: 70,
            caller: ProcessFacts::default(),
            target_process: ProcessFacts::default(),
        }
    }

    #[derive(Default)]
    struct Script {
        observations: RefCell<Vec<ActivationEvidence>>,
        observed: Cell<usize>,
        activations: RefCell<Vec<isize>>,
        activation_succeeds: Cell<bool>,
        delivered: RefCell<Vec<(isize, isize, String)>>,
    }

    impl Script {
        fn new(observations: impl IntoIterator<Item = ActivationEvidence>) -> Self {
            let script = Self::default();
            script.observations.replace(observations.into_iter().collect());
            script.activation_succeeds.set(true);
            script
        }
    }

    impl ModalDesktop for Script {
        fn evidence(&self, owner: isize) -> ActivationEvidence {
            assert_eq!(owner, OWNER);
            let index = self.observed.replace(self.observed.get() + 1);
            let observations = self.observations.borrow();
            *observations.get(index).unwrap_or_else(|| panic!("unexpected observation {index}"))
        }

        fn activate(&self, target: isize) -> bool {
            self.activations.borrow_mut().push(target);
            self.activation_succeeds.get()
        }

        fn deliver(&self, target: isize, focus: isize, input: ModalInput<'_>) -> bool {
            let text = match input {
                ModalInput::Text(text) => text.to_owned(),
                ModalInput::Accept => "<accept>".to_owned(),
                ModalInput::Cancel => "<cancel>".to_owned(),
            };
            self.delivered.borrow_mut().push((target, focus, text));
            true
        }
    }

    #[test]
    fn n020_active_modal_binds_without_refresh_or_activation() {
        let desktop = Script::new([modal(DIALOG), modal(DIALOG)]);
        let bound = bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER).unwrap();
        assert_eq!((bound.target(), desktop.observed.get()), (DIALOG, 1));
        assert!(desktop.activations.borrow().is_empty());
        bound.send(&desktop, ModalInput::Text("검증 📝")).unwrap();
        assert_eq!(*desktop.delivered.borrow(), [(DIALOG, EDIT, "검증 📝".to_owned())]);
    }

    #[test]
    fn n020_inactive_modal_refreshes_once_and_activates_once() {
        let desktop = Script::new([modal(OWNER), modal(OWNER), modal(DIALOG)]);
        let bound = bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER).unwrap();
        assert_eq!((desktop.observed.get(), desktop.activations.borrow().as_slice()), (3, &[DIALOG][..]));
        assert_eq!(bound.evidence().active, DIALOG);

        // A popup that settles during the single refresh needs no activation request.
        let settled = Script::new([modal(OTHER), modal(DIALOG)]);
        bind_modal(&settled, ActivationPolicy::FOREGROUND, OWNER).unwrap();
        assert_eq!(settled.observed.get(), 2);
        assert!(settled.activations.borrow().is_empty());
    }

    #[test]
    fn n020_failed_or_ineffective_activation_is_not_repeated() {
        let denied = Script::new([modal(OTHER), modal(OTHER)]);
        denied.activation_succeeds.set(false);
        assert_eq!(bind_modal(&denied, ActivationPolicy::FOREGROUND, OWNER), Err(ActivationRefusal::ActivationDenied));
        assert_eq!((denied.observed.get(), denied.activations.borrow().len()), (2, 1));

        let ignored = Script::new([modal(OTHER), modal(OTHER), modal(OTHER)]);
        assert_eq!(bind_modal(&ignored, ActivationPolicy::FOREGROUND, OWNER), Err(ActivationRefusal::ActivationDenied));
        assert_eq!((ignored.observed.get(), ignored.activations.borrow().len()), (3, 1));

        // The thread policy accepts an active dialog that Windows keeps out of the foreground.
        let mut background = modal(DIALOG);
        background.foreground = OTHER;
        assert_eq!(judge(ActivationPolicy::THREAD, &background), Ok(ActivationStep::Ready));
        assert_eq!(judge(ActivationPolicy::FOREGROUND, &background), Ok(ActivationStep::Activate));
    }

    #[test]
    fn n020_policy_refuses_unsafe_targets_before_activation() {
        let change = |edit: fn(&mut ActivationEvidence)| {
            let mut evidence = modal(OTHER);
            edit(&mut evidence);
            evidence
        };
        let external = |edit: fn(&mut ActivationEvidence)| {
            let mut evidence = modal(OTHER);
            evidence.caller_process = 99;
            evidence.caller = ProcessFacts { session: Some(3), integrity: Some(0x2000) };
            evidence.target_process = ProcessFacts { session: Some(3), integrity: Some(0x2000) };
            edit(&mut evidence);
            evidence
        };
        for (evidence, refusal) in [
            (change(|evidence| evidence.owner.exists = false), ActivationRefusal::OwnerGone),
            (change(|evidence| evidence.owner.enabled = true), ActivationRefusal::NoModal),
            (change(|evidence| evidence.target = evidence.owner), ActivationRefusal::NoModal),
            (change(|evidence| evidence.target_owned = false), ActivationRefusal::TargetNotOwned),
            (change(|evidence| evidence.target.process = 71), ActivationRefusal::TargetNotOwned),
            (change(|evidence| evidence.target.visible = false), ActivationRefusal::TargetHidden),
            (change(|evidence| evidence.target.enabled = false), ActivationRefusal::TargetDisabled),
            (external(|evidence| evidence.target_process.session = None), ActivationRefusal::EvidenceUnavailable),
            (external(|evidence| evidence.target_process.session = Some(4)), ActivationRefusal::SessionMismatch),
            (external(|evidence| evidence.caller.integrity = None), ActivationRefusal::EvidenceUnavailable),
            (external(|evidence| evidence.target_process.integrity = Some(0x3000)), ActivationRefusal::IntegrityBelowTarget),
        ] {
            let desktop = Script::new([evidence]);
            assert_eq!(bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER), Err(refusal));
            assert!(desktop.activations.borrow().is_empty(), "{refusal:?}");
            assert!(desktop.delivered.borrow().is_empty(), "{refusal:?}");
        }
        assert_eq!(judge(ActivationPolicy::FOREGROUND, &external(|_| ())), Ok(ActivationStep::Activate));
    }

    #[test]
    fn n020_post_activation_drift_fails_closed() {
        let mut replaced = modal(0x40);
        replaced.target.window = 0x40;
        let desktop = Script::new([modal(OTHER), modal(OTHER), replaced]);
        assert_eq!(bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER), Err(ActivationRefusal::Drift(Drift::Target)));
        assert_eq!(desktop.activations.borrow().len(), 1);
        assert!(desktop.delivered.borrow().is_empty());

        let mut released = modal(DIALOG);
        released.owner.enabled = true;
        let desktop = Script::new([modal(OTHER), modal(OTHER), released]);
        assert_eq!(bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER), Err(ActivationRefusal::Drift(Drift::Owner)));
    }

    #[test]
    fn n020_every_input_rechecks_evidence_and_rejects_drift() {
        let mut nested = modal(0x50);
        nested.target.window = 0x50;
        let mut moved_focus = modal(DIALOG);
        moved_focus.focus = 0x22;
        let mut outside_focus = modal(DIALOG);
        outside_focus.focus_in_target = false;
        for (later, refusal) in [
            (modal(OTHER), ActivationRefusal::Drift(Drift::Activation)),
            (nested, ActivationRefusal::Drift(Drift::Target)),
            (moved_focus, ActivationRefusal::Drift(Drift::Focus)),
            (outside_focus, ActivationRefusal::Drift(Drift::Focus)),
        ] {
            let desktop = Script::new([modal(DIALOG), later]);
            let bound = bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER).unwrap();
            assert_eq!(bound.send(&desktop, ModalInput::Text("x")), Err(refusal));
            assert!(desktop.delivered.borrow().is_empty(), "{refusal:?}");
        }

        // Commands address the dialog, so a focus move inside it does not block them.
        let desktop = Script::new([modal(DIALOG), moved_focus, modal(DIALOG)]);
        let bound = bind_modal(&desktop, ActivationPolicy::FOREGROUND, OWNER).unwrap();
        bound.send(&desktop, ModalInput::Cancel).unwrap();
        bound.send(&desktop, ModalInput::Accept).unwrap();
        assert_eq!(desktop.delivered.borrow().len(), 2);
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod desktop_tests {
    use super::*;
    use std::cell::Cell;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, KillTimer, SW_SHOWNOACTIVATE, SetTimer, ShowWindow, WINDOW_EX_STYLE,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    thread_local! {
        static PEER: Cell<isize> = const { Cell::new(0) };
        static OTHER: Cell<isize> = const { Cell::new(0) };
        static STEP: Cell<u8> = const { Cell::new(0) };
        static PHASE: Cell<&'static str> = const { Cell::new("before modal") };
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let desktop = Win32Desktop;
        let evidence = desktop.evidence(address(owner));
        if judge(ActivationPolicy::THREAD, &evidence).is_err() {
            return;
        }
        let dialog = handle(evidence.target.window);
        let finish = |phase: &'static str| unsafe {
            PHASE.set(phase);
            STEP.set(u8::MAX);
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, None, None);
        };
        match STEP.get() {
            0 => {
                if unsafe { GetActiveWindow() } != dialog || !evidence.focus_in_target {
                    return finish("the modal did not start active with its own focus");
                }
                // A foreground request for the disabled owner arrives as its activation message.
                let peer = handle(PEER.get());
                unsafe {
                    let _ = SetActiveWindow(peer);
                    let _ = SetFocus(Some(peer));
                    if GetActiveWindow() != peer {
                        return finish("the unrelated window did not take activation");
                    }
                    SendMessageW(owner, WM_ACTIVATE, Some(WPARAM(1)), Some(LPARAM(address(peer))));
                    let other = handle(OTHER.get());
                    let _ = SetActiveWindow(other);
                    let _ = SetFocus(Some(other));
                    if GetActiveWindow() != other {
                        return finish("the second window did not take activation before dispatch");
                    }
                }
                STEP.set(1);
            }
            1 => {
                let other = handle(OTHER.get());
                if unsafe { GetActiveWindow() } != other {
                    return finish("the deferred activation stole focus from the newly selected window");
                }
                unsafe { SendMessageW(owner, WM_ACTIVATE, Some(WPARAM(1)), Some(LPARAM(address(other)))) };
                STEP.set(2);
            }
            2 => {
                if unsafe { GetActiveWindow() } != dialog {
                    return finish("the disabled owner kept activation away from its modal");
                }
                let bound = match bind_modal(&desktop, ActivationPolicy::THREAD, address(owner)) {
                    Ok(bound) if bound.target() == address(dialog) => bound,
                    _ => return finish("the redirected modal did not bind"),
                };
                if bound.send(&desktop, ModalInput::Cancel).is_err() {
                    return finish("the bound modal refused the cancel command");
                }
                PHASE.set("passed");
                STEP.set(3);
                unsafe { let _ = KillTimer(Some(owner), timer); }
            }
            _ => {}
        }
    }

    #[test]
    fn n020_disabled_owner_activation_returns_to_the_owned_modal() {
        crate::window::on_test_desktop("N020OwnerActivation", |_| {
            crate::window::with_test_editor_window(|owner| {
                let peer_window = || unsafe { CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("N020 다른 창"), WS_OVERLAPPEDWINDOW,
                    40, 40, 200, 100, None, None, None, None,
                ) }.unwrap();
                let peer = peer_window();
                let other = peer_window();
                unsafe {
                    let _ = ShowWindow(peer, SW_SHOWNOACTIVATE);
                    let _ = ShowWindow(other, SW_SHOWNOACTIVATE);
                    let _ = SetActiveWindow(owner);
                    let _ = SetFocus(Some(owner));
                }
                // An enabled owner has no modal to bind, and its activation is left alone.
                assert_eq!(bind_modal(&Win32Desktop, ActivationPolicy::THREAD, address(owner)).map(|_| ()),
                    Err(ActivationRefusal::NoModal));
                PEER.set(address(peer));
                OTHER.set(address(other));
                STEP.set(0);
                assert_ne!(unsafe { SetTimer(Some(owner), 0x4E20, 30, Some(drive)) }, 0);
                let answer = crate::insert_table_dialog::insert_table_options(owner);
                unsafe { let _ = KillTimer(Some(owner), 0x4E20); }
                assert_eq!((STEP.get(), PHASE.get()), (3, "passed"));
                assert!(matches!(answer, Ok(None)), "the cancel command did not close the table dialog");
                assert!(unsafe { IsWindowEnabled(owner) }.as_bool());
                assert_eq!(unsafe { GetActiveWindow() }, owner);
                unsafe {
                    DestroyWindow(other).unwrap();
                    DestroyWindow(peer).unwrap();
                }
            });
        });
    }
}
