#![allow(non_snake_case)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use jueony_editor_native::{DocumentSourceLocation, DocumentVersion, Paragraph};
use windows::Win32::Foundation::{
    E_FAIL, E_INVALIDARG, E_NOTIMPL, E_POINTER, HWND, LPARAM, POINT, RECT, WPARAM,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    FORMATETC, IDataObject,
};
use windows::Win32::System::Ole::{CONNECT_E_ADVISELIMIT, CONNECT_E_NOCONNECTION};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, PostMessageW, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::{BOOL, Error, GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result, implement};

use crate::text_store::{
    ActiveEnd, Access, CompositionStart, LocatedPendingEdit, LocatedPreedit, LockAction, Locks, PendingEdit, Preedit,
    Selection, StoreError, TextChange, TextSnapshot, TextStore,
};

#[cfg(test)]
use crate::text_store::ParagraphSnapshot;

pub const TSF_UPDATE_MESSAGE: u32 = WM_APP + 31;
const VIEW_COOKIE: u32 = 1;
static NEXT_UPDATE_OWNER: AtomicUsize = AtomicUsize::new(1);

#[derive(Clone, Copy, PartialEq)]
pub struct CaretRect {
    pub position: i32,
    pub screen: RECT,
    pub clipped: bool,
}

#[derive(Default, PartialEq)]
struct ViewGeometry {
    viewport: Option<RECT>,
    carets: Vec<CaretRect>,
}

pub struct TsfSession {
    document: ITfDocumentMgr,
    context: ITfContext,
    keystrokes: ITfKeystrokeMgr,
    previous_focus: Option<ITfDocumentMgr>,
    thread: ActivatedThread,
    state: Rc<StoreState>,
    _apartment: Apartment,
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[derive(Debug)]
pub(crate) struct KeyboardTestObservation {
    pub thread_focus: Option<bool>,
    pub document_focus: bool,
    pub foreground: Option<GUID>,
    pub open: Option<i32>,
    pub conversion: Option<u32>,
}

impl TsfSession {
    #[cfg(test)]
    pub fn new<'a>(hwnd: HWND, snapshot: impl Into<TextSnapshot<'a>>, story_writes_suspended: Rc<Cell<bool>>) -> Result<Self> {
        let projection = TextStore::new(snapshot).map_err(store_error)?;
        Self::from_store(hwnd, projection, story_writes_suspended)
    }

    pub(crate) fn from_store(hwnd: HWND, projection: TextStore, story_writes_suspended: Rc<Cell<bool>>) -> Result<Self> {
        let apartment = Apartment::initialize()?;
        let manager: ITfThreadMgr = unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)? };
        let id = unsafe { manager.Activate()? };
        let thread = ActivatedThread(manager);
        let keystrokes = thread.0.cast::<ITfKeystrokeMgr>()?;
        let document = unsafe { thread.0.CreateDocumentMgr()? };
        let state = Rc::new(StoreState::new(hwnd, projection, story_writes_suspended));
        let store: ITextStoreACP = ComStore { state: Rc::clone(&state) }.into();
        let mut context = None;
        let mut cookie = 0;
        let attached = (|| {
            unsafe { document.CreateContext(id, 0, &store, &mut context, &mut cookie)? };
            let context = context.ok_or_else(|| Error::from_hresult(E_POINTER))?;
            unsafe { document.Push(&context)? };
            let previous_focus = associate_focus(&thread.0, hwnd, Some(&document))?;
            Ok((context, previous_focus))
        })();
        let (context, previous_focus) = match attached {
            Ok(attached) => attached,
            Err(error) => {
                state.retire();
                let _ = unsafe { document.Pop(TF_POPF_ALL) };
                state.disconnect_sink();
                return Err(error);
            }
        };
        Ok(Self { document, context, keystrokes, previous_focus, thread, state, _apartment: apartment })
    }

    pub(crate) fn matches_attach_snapshot(&self, snapshot: TextSnapshot<'_>) -> bool {
        !self.lock_is_active() && self.document_change_ready()
            && self.state.projection.borrow().matches_snapshot(snapshot)
    }

    pub(crate) fn owns_keyboard_message(&self, msg: &MSG) -> bool {
        // A queued message can still name the editor while a native modal has focus.
        msg.hwnd == self.state.hwnd && unsafe { GetFocus() } == self.state.hwnd
    }

    pub(crate) fn owns_update(&self, owner: WPARAM) -> bool {
        !self.state.retired.get() && owner == self.state.update_owner
    }

    pub(crate) fn defer_modal_update(&self) {
        // The modal loop removed our message, but the editor did not process it.
        self.state.posted.set(false);
    }

    pub(crate) fn resume_modal_update(&self) -> Result<()> {
        if self.state.await_commit.get() || self.state.redraw.get() || self.state.locks.borrow().has_pending() {
            self.state.wake()?;
        }
        Ok(())
    }

    pub(crate) fn route_key(&self, msg: &MSG, plain_escape: bool) -> Result<bool> {
        if !self.owns_keyboard_message(msg) {
            return Ok(false);
        }
        if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP) {
            return Ok(false);
        }
        if self.state.key_route.borrow().is_some() {
            return self.forward_key(msg);
        }
        let cancel = if plain_escape && !self.lock_is_active() {
            self.state.projection.borrow().active_composition_checkpoint()
                .map(|start| (self.composition_generation(), start))
        } else {
            None
        };
        *self.state.key_route.borrow_mut() = Some(KeyRoute { before_write: None, cancelling: cancel.is_some() });
        let routed = self.forward_key(msg);
        let restored = cancel.map(|(generation, start)| {
            let handled = routed.as_ref().is_ok_and(|eaten| *eaten);
            self.complete_escape(generation, start, handled)
        });
        *self.state.key_route.borrow_mut() = None;
        if let Some(restored) = restored {
            self.resume_modal_update()?;
            if let Some((change, selection_changed)) = restored? {
                self.notify_projection_change(change, selection_changed, false)?;
                return Ok(true);
            }
        }
        routed
    }

    fn forward_key(&self, msg: &MSG) -> Result<bool> {
        unsafe {
            let eaten = match msg.message {
                WM_KEYDOWN | WM_SYSKEYDOWN => self.keystrokes.TestKeyDown(msg.wParam, msg.lParam)?.as_bool()
                    && self.keystrokes.KeyDown(msg.wParam, msg.lParam)?.as_bool(),
                WM_KEYUP | WM_SYSKEYUP => self.keystrokes.TestKeyUp(msg.wParam, msg.lParam)?.as_bool()
                    && self.keystrokes.KeyUp(msg.wParam, msg.lParam)?.as_bool(),
                _ => false,
            };
            Ok(eaten)
        }
    }

    fn complete_escape(
        &self, generation: u64, start: CompositionStart, handled: bool,
    ) -> Result<Option<(Option<TextChange>, bool)>> {
        if self.state.retired.get() || self.composition_generation() != generation || self.lock_is_active() {
            return Ok(None);
        }
        // A TIP can consume Escape by dismissing its candidate UI while keeping the composition.
        if !handled && self.is_composing() {
            self.finish_composition()?;
        }
        if self.state.retired.get() || self.is_composing() || self.composition_generation() != generation
            || self.lock_is_active()
        {
            return Ok(None);
        }
        let mut projection = self.state.projection.borrow_mut();
        let previous_selection = projection.selection();
        let change = projection.restore_composition_checkpoint(start);
        let selection_changed = self.state.selection_restored.replace(false)
            || projection.selection() != previous_selection;
        self.state.redraw.set(true);
        Ok(Some((change, selection_changed)))
    }

    pub fn is_composing(&self) -> bool {
        self.state.projection.borrow().is_composing()
    }

    pub fn lock_is_active(&self) -> bool {
        self.state.holds(Access::Read)
    }

    pub fn appended_preedit(&self) -> Option<Preedit> {
        self.state.projection.borrow().appended_preedit()
    }

    pub fn appended_preedit_at(&self, version: DocumentVersion, location: DocumentSourceLocation) -> Option<LocatedPreedit> {
        self.state.projection.borrow().appended_preedit_at(version, location)
    }

    pub fn take_redraw(&self) -> bool {
        self.state.redraw.replace(false)
    }

    #[cfg(all(test, any(feature = "model-loopback-tests", feature = "native-isolated-desktop-tests")))]
    pub(crate) fn set_test_composition(&self, composing: bool) -> bool {
        let mut store = self.state.projection.borrow_mut();
        if composing { store.begin_composition() } else { store.end_composition() }
    }

    #[cfg(test)]
    pub fn staging_view(&self) -> (Vec<u16>, Selection) {
        let projection = self.state.projection.borrow();
        (projection.units(0, -1).unwrap_or_default().to_vec(), projection.selection())
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn observe_keyboard_for_test(&self) -> KeyboardTestObservation {
        use windows::Win32::System::Variant::{VT_I4, VariantClear};

        // These are thread-manager compartments. Do not read or modify the global manager.
        let compartments = self.thread.0.cast::<ITfCompartmentMgr>().ok();
        let read = |id: &GUID| {
            let compartment = unsafe { compartments.as_ref()?.GetCompartment(id) }.ok()?;
            let mut value = unsafe { compartment.GetValue() }.ok()?;
            let result = unsafe {
                let native = &*value.Anonymous.Anonymous;
                (native.vt == VT_I4).then(|| native.Anonymous.lVal)
            };
            let _ = unsafe { VariantClear(&mut value) };
            result
        };
        KeyboardTestObservation {
            thread_focus: unsafe { self.thread.0.IsThreadFocus() }.ok().map(|focused| focused.as_bool()),
            document_focus: unsafe { self.thread.0.GetFocus() }.is_ok_and(|document| document == self.document),
            foreground: unsafe { self.keystrokes.GetForeground() }.ok().filter(|value| *value != GUID::from_u128(0)),
            open: read(&GUID_COMPARTMENT_KEYBOARD_OPENCLOSE),
            conversion: read(&GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION).map(|value| value as u32),
        }
    }

    /// Call when TSF_UPDATE_MESSAGE arrives. Commit the edit, then synchronize or reject it.
    pub fn take_pending_edit(&self, current: DocumentVersion, paragraph: Paragraph) -> Result<Option<PendingEdit>> {
        self.take_checked_edit(|projection| projection.pending_edit(current, paragraph))
    }

    pub fn take_pending_edit_at(
        &self, current: DocumentVersion, location: DocumentSourceLocation,
    ) -> Result<Option<LocatedPendingEdit>> {
        self.take_checked_edit(|projection| projection.pending_edit_at(current, location))
    }

    fn take_checked_edit<T>(
        &self, resolve: impl FnOnce(&TextStore) -> std::result::Result<Option<T>, StoreError>,
    ) -> Result<Option<T>> {
        self.state.posted.set(false);
        if self.state.cancelling_key() {
            return Ok(None);
        }
        if self.state.holds(Access::Read) {
            self.state.wake()?;
            return Ok(None);
        }
        if !self.state.await_commit.get() {
            return Ok(None);
        }
        let pending = resolve(&self.state.projection.borrow()).map_err(store_error)?;
        if pending.is_none() {
            self.state.await_commit.set(false);
        }
        Ok(pending)
    }

    /// Acknowledge an edit using the current canonical text. A rejected or stale edit must call
    /// this with the unchanged text and current version so that the session discards its staging.
    pub fn synchronize<'a>(&self, snapshot: impl Into<TextSnapshot<'a>>) -> Result<()> {
        if self.state.holds(Access::Read) {
            return Err(Error::from_hresult(TS_E_SYNCHRONOUS));
        }
        self.finish_composition()?;
        let snapshot = snapshot.into();
        let (change, selection_changed, target_changed) = {
            let mut projection = self.state.projection.borrow_mut();
            let old_selection = projection.selection();
            let target_changed = !projection.matches_target(snapshot.version, snapshot.paragraph);
            let change = projection.synchronize(snapshot).map_err(store_error)?;
            (change, projection.selection() != old_selection, target_changed)
        };
        let selection_changed = self.state.selection_restored.replace(false) || selection_changed;
        self.state.await_commit.set(false);
        self.notify_projection_change(change, selection_changed, target_changed)
    }

    fn notify_projection_change(&self, change: Option<TextChange>, selection_changed: bool, target_changed: bool) -> Result<()> {
        if change.is_some() || target_changed || selection_changed {
            self.state.geometry.borrow_mut().carets.clear();
            self.state.geometry_changed.set(true);
        }
        if let Some(advice) = self.state.advice() {
            unsafe {
                if let Some(change) = change.filter(|_| advice.wants(TS_AS_TEXT_CHANGE)) {
                    advice.sink.OnTextChange(TEXT_STORE_TEXT_CHANGE_FLAGS(0), &abi_change(change))?;
                }
                if selection_changed && advice.wants(TS_AS_SEL_CHANGE) {
                    advice.sink.OnSelectionChange()?;
                }
            }
        }
        Ok(())
    }

    pub fn finish_composition(&self) -> Result<()> {
        if self.is_composing() {
            if self.state.holds(Access::Read) {
                return Err(Error::from_hresult(TS_E_SYNCHRONOUS));
            }
            let services = self.context.cast::<ITfContextOwnerCompositionServices>()?;
            unsafe { services.TerminateComposition(None::<&ITfCompositionView>)? };
        }
        Ok(())
    }

    /// The window provides fresh screen-space rectangles after drawing the current projection.
    pub fn update_geometry(&self, viewport: RECT, carets: Vec<CaretRect>) -> Result<()> {
        if viewport.left >= viewport.right || viewport.top >= viewport.bottom {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        {
            let projection = self.state.projection.borrow();
            for caret in &carets {
                projection.query_insert(caret.position, caret.position, 0).map_err(store_error)?;
                if caret.screen.left > caret.screen.right || caret.screen.top >= caret.screen.bottom
                    || (!caret.clipped && !contains_rect(viewport, caret.screen)) {
                    return Err(Error::from_hresult(E_INVALIDARG));
                }
            }
        }
        let new = ViewGeometry { viewport: Some(viewport), carets };
        let mut state = self.state.geometry.borrow_mut();
        if *state != new {
            self.state.wake()?;
            *state = new;
            self.state.geometry_changed.set(true);
        }
        Ok(())
    }

    pub fn clear_geometry(&self) -> Result<()> {
        let mut state = self.state.geometry.borrow_mut();
        if state.viewport.is_some() {
            self.state.wake()?;
            *state = ViewGeometry::default();
            self.state.geometry_changed.set(true);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn geometry_snapshot(&self) -> (Option<RECT>, Vec<CaretRect>) {
        let geometry = self.state.geometry.borrow();
        (geometry.viewport, geometry.carets.clone())
    }

    /// Run outside a TSF callback and after accepting or rejecting any returned edit.
    pub fn flush_callbacks(&self) -> Result<()> {
        if self.state.cancelling_key() || self.state.holds(Access::Read) || self.state.await_commit.get() {
            return Ok(());
        }
        if self.state.selection_restored.replace(false) {
            if let Some(advice) = self.state.advice().filter(|advice| advice.wants(TS_AS_SEL_CHANGE)) {
                unsafe { advice.sink.OnSelectionChange()? };
            }
        }
        if self.state.geometry_changed.replace(false) {
            if let Some(advice) = self.state.advice().filter(|advice| advice.wants(TS_AS_LAYOUT_CHANGE)) {
                unsafe { advice.sink.OnLayoutChange(TS_LC_CHANGE, VIEW_COOKIE)? };
            }
        }
        let access = self.state.locks.borrow_mut().grant_pending();
        if let Some(access) = access {
            let _ = self.state.grant(access_flags(access));
        }
        Ok(())
    }

    pub fn document_change_ready(&self) -> bool {
        !self.state.await_commit.get() && !self.state.locks.borrow().has_pending() && !self.is_composing()
    }

    pub(crate) fn composition_generation(&self) -> u64 {
        self.state.composition_generation.get()
    }
}

impl Drop for TsfSession {
    fn drop(&mut self) {
        // Focus restoration and Pop can synchronously call the outgoing store.
        self.state.retire();
        let _ = associate_focus(&self.thread.0, self.state.hwnd, self.previous_focus.as_ref());
        let _ = unsafe { self.document.Pop(TF_POPF_ALL) };
        self.state.disconnect_sink();
    }
}

fn associate_focus(
    manager: &ITfThreadMgr, hwnd: HWND, document: Option<&ITfDocumentMgr>,
) -> Result<Option<ITfDocumentMgr>> {
    // S_OK permits a null previous manager, which the generated non-optional wrapper rejects.
    let mut previous = std::ptr::null_mut();
    unsafe {
        (Interface::vtable(manager).AssociateFocus)(
            manager.as_raw(), hwnd, document.map_or(std::ptr::null_mut(), Interface::as_raw), &mut previous,
        ).ok()?;
        Ok((!previous.is_null()).then(|| ITfDocumentMgr::from_raw(previous)))
    }
}

struct Apartment;

impl Apartment {
    fn initialize() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct ActivatedThread(ITfThreadMgr);

impl Drop for ActivatedThread {
    fn drop(&mut self) {
        let _ = unsafe { self.0.Deactivate() };
    }
}

#[derive(Clone)]
struct AdvisedSink {
    identity: IUnknown,
    sink: ITextStoreACPSink,
    mask: u32,
}

impl AdvisedSink {
    fn wants(&self, mask: u32) -> bool {
        self.mask & mask != 0
    }
}

struct KeyRoute {
    before_write: Option<CompositionStart>,
    cancelling: bool,
}

struct StoreState {
    hwnd: HWND,
    update_owner: WPARAM,
    projection: RefCell<TextStore>,
    locks: RefCell<Locks>,
    retired: Cell<bool>,
    story_writes_suspended: Rc<Cell<bool>>,
    sink: RefCell<Option<AdvisedSink>>,
    await_commit: Cell<bool>,
    composition_generation: Cell<u64>,
    key_route: RefCell<Option<KeyRoute>>,
    posted: Cell<bool>,
    geometry_changed: Cell<bool>,
    selection_restored: Cell<bool>,
    redraw: Cell<bool>,
    geometry: RefCell<ViewGeometry>,
}

impl StoreState {
    fn new(hwnd: HWND, projection: TextStore, story_writes_suspended: Rc<Cell<bool>>) -> Self {
        Self {
            hwnd,
            update_owner: WPARAM(NEXT_UPDATE_OWNER.fetch_update(
                Ordering::Relaxed, Ordering::Relaxed, |owner| owner.checked_add(1),
            ).expect("TSF update identity exhausted")),
            projection: RefCell::new(projection),
            locks: RefCell::new(Locks::default()),
            retired: Cell::new(false),
            story_writes_suspended,
            sink: RefCell::new(None),
            await_commit: Cell::new(false),
            composition_generation: Cell::new(0),
            key_route: RefCell::new(None),
            posted: Cell::new(false),
            geometry_changed: Cell::new(false),
            selection_restored: Cell::new(false),
            redraw: Cell::new(false),
            geometry: RefCell::new(ViewGeometry::default()),
        }
    }

    fn advice(&self) -> Option<AdvisedSink> {
        self.sink.borrow().clone()
    }

    fn retire(&self) {
        self.retired.set(true);
        *self.locks.borrow_mut() = Locks::default();
        self.await_commit.set(false);
        self.posted.set(false);
    }

    fn disconnect_sink(&self) {
        // Release the COM references after leaving the RefCell borrow.
        let advice = self.sink.borrow_mut().take();
        drop(advice);
    }

    fn writes_blocked(&self) -> bool {
        self.retired.get() || self.story_writes_suspended.get()
    }

    fn holds(&self, access: Access) -> bool {
        self.locks.borrow().holds(access)
    }

    fn require(&self, access: Access) -> Result<()> {
        if self.retired.get() || (access == Access::ReadWrite && self.writes_blocked()) {
            return Err(Error::from_hresult(TS_E_NOLOCK));
        }
        if self.holds(access) { Ok(()) } else { Err(Error::from_hresult(TS_E_NOLOCK)) }
    }

    fn wake(&self) -> Result<()> {
        if !self.retired.get() && !self.posted.get() {
            unsafe { PostMessageW(Some(self.hwnd), TSF_UPDATE_MESSAGE, self.update_owner, LPARAM(0))? };
            self.posted.set(true);
        }
        Ok(())
    }

    fn grant(&self, flags: TEXT_STORE_LOCK_FLAGS) -> HRESULT {
        // Do not hold a RefCell borrow across this call. The sink enters the store under the lock.
        let result = self.advice().map_or(E_FAIL, |advice| unsafe {
            (Interface::vtable(&advice.sink).OnLockGranted)(advice.sink.as_raw(), flags)
        });
        self.locks.borrow_mut().release();
        if self.locks.borrow().has_pending() || self.await_commit.get() {
            let _ = self.wake();
        }
        result
    }

    fn signal_text_change(&self) {
        if !self.projection.borrow().is_composing() {
            self.await_commit.set(true);
        }
        self.geometry.borrow_mut().carets.clear();
        self.redraw.set(true);
    }

    fn remember_precomposition_write(&self) {
        let mut route = self.key_route.borrow_mut();
        let Some(key) = route.as_mut().filter(|key| key.before_write.is_none()) else { return };
        let projection = self.projection.borrow();
        if !projection.is_composing() {
            // A TIP can insert initial units and move the selection before OnStartComposition.
            key.before_write = Some(projection.composition_checkpoint());
        }
    }

    fn cancelling_key(&self) -> bool {
        self.key_route.borrow().as_ref().is_some_and(|key| key.cancelling)
    }
}

#[implement(ITextStoreACP, ITfContextOwnerCompositionSink)]
struct ComStore {
    state: Rc<StoreState>,
}

fn store_error(error: StoreError) -> Error {
    let code = match error {
        StoreError::InvalidPosition => TS_E_INVALIDPOS,
        StoreError::InvalidText => E_INVALIDARG,
        StoreError::StaleVersion => E_FAIL,
    };
    Error::new(code, format!("TSF projection {error:?}"))
}

fn access_flags(access: Access) -> TEXT_STORE_LOCK_FLAGS {
    match access { Access::Read => TS_LF_READ, Access::ReadWrite => TS_LF_READWRITE }
}

fn abi_change(change: TextChange) -> TS_TEXTCHANGE {
    TS_TEXTCHANGE { acpStart: change.start, acpOldEnd: change.old_end, acpNewEnd: change.new_end }
}

fn verify_view(view: u32) -> Result<()> {
    if view == VIEW_COOKIE { Ok(()) } else { Err(Error::from_hresult(E_INVALIDARG)) }
}

fn contains_rect(outer: RECT, inner: RECT) -> bool {
    inner.left >= outer.left && inner.top >= outer.top
        && inner.right <= outer.right && inner.bottom <= outer.bottom
}

fn intersect_rect(a: RECT, b: RECT) -> Option<RECT> {
    let clipped = RECT {
        left: a.left.max(b.left), top: a.top.max(b.top),
        right: a.right.min(b.right), bottom: a.bottom.min(b.bottom),
    };
    (clipped.left < clipped.right && clipped.top < clipped.bottom).then_some(clipped)
}

unsafe fn write<T>(out: *mut T, value: T) -> Result<()> {
    if out.is_null() {
        return Err(Error::from_hresult(E_POINTER));
    }
    unsafe { out.write(value) };
    Ok(())
}

fn read_text(text: &PCWSTR, length: u32) -> Result<&[u16]> {
    if length == 0 {
        return Ok(&[]);
    }
    if text.is_null() || length as usize > isize::MAX as usize / size_of::<u16>() {
        return Err(Error::from_hresult(E_POINTER));
    }
    // TSF guarantees that the declared span remains readable for this callback.
    Ok(unsafe { std::slice::from_raw_parts(text.0, length as usize) })
}

impl ITextStoreACP_Impl for ComStore_Impl {
    fn AdviseSink(&self, iid: *const GUID, target: Ref<IUnknown>, mask: u32) -> Result<()> {
        if self.state.retired.get() {
            return Err(Error::from_hresult(E_FAIL));
        }
        if unsafe { iid.as_ref() } != Some(&ITextStoreACPSink::IID) {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        let identity: IUnknown = target.ok()?.cast()?;
        let sink: ITextStoreACPSink = identity.cast()?;
        let mut slot = self.state.sink.borrow_mut();
        if slot.as_ref().is_some_and(|advice| advice.identity != identity) {
            return Err(Error::from_hresult(CONNECT_E_ADVISELIMIT));
        }
        *slot = Some(AdvisedSink { identity, sink, mask });
        Ok(())
    }

    fn UnadviseSink(&self, target: Ref<IUnknown>) -> Result<()> {
        let identity: IUnknown = target.ok()?.cast()?;
        let mut slot = self.state.sink.borrow_mut();
        if slot.as_ref().is_none_or(|advice| advice.identity != identity) {
            return Err(Error::from_hresult(CONNECT_E_NOCONNECTION));
        }
        let advice = slot.take();
        drop(slot);
        drop(advice);
        Ok(())
    }

    fn RequestLock(&self, flags: u32) -> Result<HRESULT> {
        if self.state.retired.get() {
            return Ok(TS_E_SYNCHRONOUS);
        }
        if self.state.sink.borrow().is_none() {
            return Err(Error::from_hresult(E_FAIL));
        }
        let access = match TEXT_STORE_LOCK_FLAGS(flags & !TS_LF_SYNC) {
            TS_LF_READ => Access::Read,
            TS_LF_READWRITE => Access::ReadWrite,
            _ => return Err(Error::from_hresult(E_INVALIDARG)),
        };
        if access == Access::ReadWrite && self.state.story_writes_suspended.get() {
            return Ok(TS_E_SYNCHRONOUS);
        }
        let action = self.state.locks.borrow_mut().request(access, flags & TS_LF_SYNC != 0, self.state.await_commit.get());
        match action {
            LockAction::Grant => Ok(self.state.grant(TEXT_STORE_LOCK_FLAGS(flags))),
            LockAction::Queue => {
                self.state.wake()?;
                Ok(TS_S_ASYNC)
            }
            LockAction::DenySync => Ok(TS_E_SYNCHRONOUS),
        }
    }

    fn GetStatus(&self) -> Result<TS_STATUS> {
        Ok(TS_STATUS { dwDynamicFlags: 0, dwStaticFlags: TS_SS_NOHIDDENTEXT })
    }

    fn QueryInsert(&self, start: i32, end: i32, length: u32, result_start: *mut i32, result_end: *mut i32) -> Result<()> {
        let change = self.state.projection.borrow().query_insert(start, end, length).map_err(store_error)?;
        unsafe { write(result_start, change.start)?; write(result_end, change.new_end) }
    }

    fn GetSelection(&self, index: u32, count: u32, output: *mut TS_SELECTION_ACP, fetched: *mut u32) -> Result<()> {
        self.state.require(Access::Read)?;
        if count == 0 || (index != 0 && index != TS_DEFAULT_SELECTION) {
            return unsafe { write(fetched, 0) };
        }
        let sel = self.state.projection.borrow().selection();
        let active = match sel.active {
            ActiveEnd::Start => TS_AE_START,
            ActiveEnd::End => TS_AE_END,
            ActiveEnd::Unspecified => TS_AE_NONE,
        };
        unsafe {
            write(output, TS_SELECTION_ACP {
                acpStart: sel.start,
                acpEnd: sel.end,
                style: TS_SELECTIONSTYLE { ase: active, fInterimChar: BOOL::from(sel.interim) },
            })?;
            write(fetched, 1)
        }
    }

    fn SetSelection(&self, count: u32, selection: *const TS_SELECTION_ACP) -> Result<()> {
        self.state.require(Access::ReadWrite)?;
        if count != 1 {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        let selection = unsafe { selection.as_ref() }.ok_or_else(|| Error::from_hresult(E_POINTER))?;
        let active = match selection.style.ase {
            TS_AE_START => ActiveEnd::Start,
            TS_AE_END => ActiveEnd::End,
            TS_AE_NONE => ActiveEnd::Unspecified,
            _ => return Err(Error::from_hresult(E_INVALIDARG)),
        };
        self.state.wake()?;
        self.state.remember_precomposition_write();
        self.state.projection.borrow_mut().set_selection(Selection {
            start: selection.acpStart,
            end: selection.acpEnd,
            active,
            interim: selection.style.fInterimChar.as_bool(),
        }).map_err(store_error)?;
        self.state.redraw.set(true);
        Ok(())
    }

    fn GetText(&self, start: i32, end: i32, plain: PWSTR, capacity: u32, plain_count: *mut u32,
               runs: *mut TS_RUNINFO, run_capacity: u32, run_count: *mut u32, next: *mut i32) -> Result<()> {
        self.state.require(Access::Read)?;
        if plain_count.is_null() || run_count.is_null() || next.is_null()
            || (capacity > 0 && plain.is_null()) || (run_capacity > 0 && runs.is_null()) {
            return Err(Error::from_hresult(E_POINTER));
        }
        let store = self.state.projection.borrow();
        let units = store.units(start, end).map_err(store_error)?;
        let copied = units.len().min(capacity as usize);
        let described = if capacity == 0 { units.len() } else { copied };
        let has_run = run_capacity > 0 && described > 0;
        unsafe {
            if copied > 0 {
                std::ptr::copy_nonoverlapping(units.as_ptr(), plain.0, copied);
            }
            if has_run {
                runs.write(TS_RUNINFO { uCount: described as u32, r#type: TS_RT_PLAIN });
            }
            plain_count.write(copied as u32);
            run_count.write(u32::from(has_run));
            next.write(start + if has_run { described as i32 } else { copied as i32 });
        }
        Ok(())
    }

    fn SetText(&self, _flags: u32, start: i32, end: i32, text: &PCWSTR, length: u32) -> Result<TS_TEXTCHANGE> {
        self.state.require(Access::ReadWrite)?;
        let replacement = read_text(text, length)?;
        self.state.wake()?;
        self.state.remember_precomposition_write();
        let change = self.state.projection.borrow_mut().replace(start, end, replacement).map_err(store_error)?;
        self.state.signal_text_change();
        Ok(abi_change(change))
    }

    fn GetFormattedText(&self, _start: i32, _end: i32) -> Result<IDataObject> {
        Err(Error::from_hresult(E_NOTIMPL))
    }

    fn GetEmbedded(&self, _position: i32, _service: *const GUID, _iid: *const GUID) -> Result<IUnknown> {
        Err(Error::from_hresult(TS_E_NOOBJECT))
    }

    fn QueryInsertEmbedded(&self, _service: *const GUID, _format: *const FORMATETC) -> Result<BOOL> {
        Ok(BOOL(0))
    }

    fn InsertEmbedded(&self, _flags: u32, _start: i32, _end: i32, _data: Ref<IDataObject>) -> Result<TS_TEXTCHANGE> {
        Err(Error::from_hresult(E_NOTIMPL))
    }

    fn InsertTextAtSelection(&self, flags: u32, text: &PCWSTR, length: u32, start: *mut i32,
                             end: *mut i32, change: *mut TS_TEXTCHANGE) -> Result<()> {
        let query = flags & TS_IAS_QUERYONLY != 0;
        let no_query = flags & TS_IAS_NOQUERY != 0;
        if query && no_query || flags & !(TS_IAS_QUERYONLY | TS_IAS_NOQUERY) != 0 {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        self.state.require(if query { Access::Read } else { Access::ReadWrite })?;
        if (!no_query && (start.is_null() || end.is_null())) || (!query && change.is_null()) {
            return Err(Error::from_hresult(E_POINTER));
        }
        let mut range = self.state.projection.borrow().selection();
        // 수정: typing (or a composition starting) at an empty selection replaces the next character.
        if !query && range.start == range.end && crate::phrases::overwrite() {
            let projection = self.state.projection.borrow();
            if let Ok(after) = projection.units(range.end, projection.end()) {
                range.end += crate::phrases::overwritten_units(after, 0) as i32;
            }
        }
        let result = if query {
            abi_change(self.state.projection.borrow().query_insert(range.start, range.end, length).map_err(store_error)?)
        } else {
            self.SetText(0, range.start, range.end, text, length)?
        };
        unsafe {
            if !no_query {
                write(start, result.acpStart)?;
                write(end, result.acpNewEnd)?;
            }
            if !query {
                write(change, result)?;
            }
        }
        Ok(())
    }

    fn InsertEmbeddedAtSelection(&self, _flags: u32, _data: Ref<IDataObject>, _start: *mut i32,
                                 _end: *mut i32, _change: *mut TS_TEXTCHANGE) -> Result<()> {
        Err(Error::from_hresult(E_NOTIMPL))
    }

    fn RequestSupportedAttrs(&self, _flags: u32, _count: u32, _attributes: *const GUID) -> Result<()> { Ok(()) }

    fn RequestAttrsAtPosition(&self, position: i32, _count: u32, _attributes: *const GUID, _flags: u32) -> Result<()> {
        self.state.projection.borrow().units(position, position).map_err(store_error)?;
        Ok(())
    }

    fn RequestAttrsTransitioningAtPosition(&self, position: i32, count: u32, attributes: *const GUID, flags: u32) -> Result<()> {
        self.RequestAttrsAtPosition(position, count, attributes, flags)
    }

    fn FindNextAttrTransition(&self, start: i32, halt: i32, _count: u32, _attributes: *const GUID,
                              _flags: u32, next: *mut i32, found: *mut BOOL, offset: *mut i32) -> Result<()> {
        let store = self.state.projection.borrow();
        store.units(start.min(halt), start.max(halt)).map_err(store_error)?;
        unsafe { write(next, halt)?; write(found, BOOL(0))?; write(offset, 0) }
    }

    fn RetrieveRequestedAttrs(&self, _count: u32, _values: *mut TS_ATTRVAL, fetched: *mut u32) -> Result<()> {
        unsafe { write(fetched, 0) }
    }

    fn GetEndACP(&self) -> Result<i32> {
        self.state.require(Access::Read)?;
        Ok(self.state.projection.borrow().end())
    }

    fn GetActiveView(&self) -> Result<u32> { Ok(VIEW_COOKIE) }

    fn GetACPFromPoint(&self, view: u32, point: *const POINT, flags: u32) -> Result<i32> {
        verify_view(view)?;
        self.state.require(Access::Read)?;
        let point = unsafe { point.as_ref() }.ok_or_else(|| Error::from_hresult(E_POINTER))?;
        let geometry = self.state.geometry.borrow();
        let viewport = geometry.viewport.ok_or_else(|| Error::from_hresult(TS_E_NOLAYOUT))?;
        if flags & GXFPF_NEAREST == 0
            && (point.x < viewport.left || point.x >= viewport.right || point.y < viewport.top || point.y >= viewport.bottom) {
            return Err(Error::from_hresult(TS_E_INVALIDPOINT));
        }
        geometry.carets.iter().filter(|caret| !caret.clipped).min_by_key(|caret| {
            (i64::from(caret.screen.left) - i64::from(point.x)).abs()
                + (i64::from(caret.screen.top) - i64::from(point.y)).abs()
        }).map(|caret| caret.position).ok_or_else(|| Error::from_hresult(TS_E_NOLAYOUT))
    }

    fn GetTextExt(&self, view: u32, start: i32, end: i32, rect: *mut RECT, clipped: *mut BOOL) -> Result<()> {
        verify_view(view)?;
        self.state.require(Access::Read)?;
        self.state.projection.borrow().units(start, end).map_err(store_error)?;
        let geometry = self.state.geometry.borrow();
        if !geometry.carets.iter().any(|caret| caret.position == start)
            || !geometry.carets.iter().any(|caret| caret.position == end) {
            return Err(Error::from_hresult(TS_E_NOLAYOUT));
        }
        let mut range = geometry.carets.iter().filter(|caret| (start..=end).contains(&caret.position));
        let first = range.next().ok_or_else(|| Error::from_hresult(TS_E_NOLAYOUT))?;
        let mut bounds = first.screen;
        let mut any_clipped = first.clipped;
        for caret in range {
            bounds.left = bounds.left.min(caret.screen.left);
            bounds.top = bounds.top.min(caret.screen.top);
            bounds.right = bounds.right.max(caret.screen.right);
            bounds.bottom = bounds.bottom.max(caret.screen.bottom);
            any_clipped |= caret.clipped;
        }
        let viewport = geometry.viewport.ok_or_else(|| Error::from_hresult(TS_E_NOLAYOUT))?;
        let visible = intersect_rect(viewport, bounds);
        unsafe {
            write(rect, visible.unwrap_or_default())?;
            write(clipped, BOOL::from(any_clipped || visible != Some(bounds)))
        }
    }

    fn GetScreenExt(&self, view: u32) -> Result<RECT> {
        verify_view(view)?;
        self.state.geometry.borrow().viewport.ok_or_else(|| Error::from_hresult(TS_E_NOLAYOUT))
    }

    fn GetWnd(&self, view: u32) -> Result<HWND> {
        verify_view(view)?;
        Ok(self.state.hwnd)
    }
}

impl ITfContextOwnerCompositionSink_Impl for ComStore_Impl {
    fn OnStartComposition(&self, _view: Ref<ITfCompositionView>) -> Result<BOOL> {
        if self.state.writes_blocked() { return Ok(BOOL(0)); }
        self.state.wake()?;
        self.state.redraw.set(true);
        let before_write = self.state.key_route.borrow_mut().as_mut().and_then(|key| key.before_write.take());
        let started = self.state.projection.borrow_mut().begin_composition_from(before_write);
        if started {
            self.state.composition_generation.set(self.state.composition_generation.get().wrapping_add(1));
        }
        Ok(BOOL::from(started))
    }

    fn OnUpdateComposition(&self, _view: Ref<ITfCompositionView>, _new_range: Ref<ITfRange>) -> Result<()> {
        if self.state.writes_blocked() { return Ok(()); }
        self.state.redraw.set(true);
        self.state.wake()
    }

    fn OnEndComposition(&self, _view: Ref<ITfCompositionView>) -> Result<()> {
        if self.state.writes_blocked() { return Ok(()); }
        self.state.wake()?;
        if self.state.projection.borrow_mut().end_composition() {
            self.state.selection_restored.set(true);
        }
        self.state.await_commit.set(true);
        self.state.redraw.set(true);
        Ok(())
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "tsf_test_driver.rs"]
mod test_driver;

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{CellParagraph, TableAddress, open};
    use windows::Win32::Foundation::S_OK;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WS_CHILD,
    };
    use windows::core::w;

    const FIRST: Paragraph = Paragraph { section: 0, index: 0 };

    fn korean_snapshot(version: DocumentVersion) -> ParagraphSnapshot<'static> {
        ParagraphSnapshot { version, paragraph: FIRST, text: "한", caret: 3, anchor: None }
    }

    struct TestWindow(HWND);

    impl TestWindow {
        fn new() -> Result<Self> {
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!(""), WS_CHILD,
                    0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None,
                ).map(Self)
            }
        }
    }

    impl Drop for TestWindow {
        fn drop(&mut self) {
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    #[test]
    fn the_windows_tsf_manager_accepts_the_context() {
        let window = TestWindow::new().unwrap();
        let version = open().create_document().unwrap();
        let session = TsfSession::new(window.0, korean_snapshot(version), Rc::new(Cell::new(false))).unwrap();
        assert_eq!(unsafe { session.document.GetTop().unwrap() }, session.context);
        assert!(!session.is_composing());
        assert_eq!(session.staging_view().0, vec![0xd55c]);
        assert_eq!(session.take_pending_edit(version, FIRST).unwrap(), None);
    }

    #[test]
    fn the_tsf_session_rejects_other_cells_and_retires_old_geometry() {
        let window = TestWindow::new().unwrap();
        let version = open().create_document().unwrap();
        let cell = CellParagraph {
            table: TableAddress { anchor: FIRST, control: 0 }, row: 0, column: 0, paragraph: 0,
        };
        let location = DocumentSourceLocation::Cell(cell);
        let other = DocumentSourceLocation::Cell(CellParagraph { row: 1, ..cell });
        let snapshot = TextSnapshot { version, paragraph: location, text: "한", caret: 3, anchor: None };
        let session = TsfSession::new(window.0, snapshot, Rc::new(Cell::new(false))).unwrap();
        let viewport = RECT { left: 10, top: 20, right: 300, bottom: 400 };
        let caret = CaretRect {
            position: 1, screen: RECT { left: 28, top: 37, right: 29, bottom: 53 }, clipped: false,
        };
        session.update_geometry(viewport, vec![caret]).unwrap();
        let store: ITextStoreACP = ComStore { state: Rc::clone(&session.state) }.into();
        let composition = store.cast::<ITfContextOwnerCompositionSink>().unwrap();
        unsafe {
            assert!(composition.OnStartComposition(None::<&ITfCompositionView>).unwrap().as_bool());
        }
        session.state.projection.borrow_mut().replace(1, 1, &[0xac00]).unwrap();
        assert_eq!(session.appended_preedit_at(version, location).unwrap().text, "가");
        assert!(session.appended_preedit_at(version, other).is_none());
        assert!(session.appended_preedit().is_none());
        assert!(session.take_pending_edit_at(version, location).unwrap().is_none());
        unsafe { composition.OnEndComposition(None::<&ITfCompositionView>).unwrap() };
        assert!(session.take_pending_edit_at(version, other).is_err());
        assert!(session.take_pending_edit(version, FIRST).is_err());
        assert_eq!(session.take_pending_edit_at(version, location).unwrap(), Some(LocatedPendingEdit {
            expected: version, paragraph: location, bytes: 3..3, replacement: "가".into(), caret: 6, restored_anchor: None,
        }));

        // Same visible UTF-16 and selection still have a different geometry owner.
        let next = TextSnapshot { paragraph: other, text: "한가", caret: 6, ..snapshot };
        session.synchronize(next).unwrap();
        assert!(session.geometry_snapshot().1.is_empty());
        assert_eq!(session.take_pending_edit_at(version, other).unwrap(), None);
        assert!(session.appended_preedit_at(version, other).is_none());
        session.update_geometry(viewport, vec![caret]).unwrap();
        let new_version = DocumentVersion { revision: version.revision + 1, ..version };
        session.synchronize(TextSnapshot { version: new_version, ..next }).unwrap();
        assert!(session.geometry_snapshot().1.is_empty());

        // Switching back to the legacy body snapshot keeps its existing behavior.
        session.synchronize(korean_snapshot(new_version)).unwrap();
        assert_eq!(session.staging_view().0, vec![0xd55c]);
        assert_eq!(session.take_pending_edit(new_version, FIRST).unwrap(), None);
    }

    #[implement(ITextStoreACPSink)]
    struct LockProbe {
        store: ITextStoreACP,
        grants: Rc<Cell<u32>>,
    }

    impl ITextStoreACPSink_Impl for LockProbe_Impl {
        fn OnTextChange(&self, _flags: TEXT_STORE_TEXT_CHANGE_FLAGS, _change: *const TS_TEXTCHANGE) -> Result<()> { Ok(()) }
        fn OnSelectionChange(&self) -> Result<()> { Ok(()) }
        fn OnLayoutChange(&self, _code: TsLayoutCode, _view: u32) -> Result<()> { Ok(()) }
        fn OnStatusChange(&self, _flags: u32) -> Result<()> { Ok(()) }
        fn OnAttrsChange(&self, _start: i32, _end: i32, _count: u32, _attributes: *const GUID) -> Result<()> { Ok(()) }
        fn OnStartEditTransaction(&self) -> Result<()> { Ok(()) }
        fn OnEndEditTransaction(&self) -> Result<()> { Ok(()) }

        fn OnLockGranted(&self, flags: TEXT_STORE_LOCK_FLAGS) -> Result<()> {
            let write = flags.0 & TS_LF_READWRITE.0 == TS_LF_READWRITE.0;
            let end = unsafe { self.store.GetEndACP()? };
            if !write {
                let status = unsafe { self.store.RequestLock(TS_LF_READWRITE.0)? };
                if status != TS_S_ASYNC {
                    return Err(Error::from_hresult(E_FAIL));
                }
            } else {
                unsafe { self.store.SetText(0, end, end, &[0xac00])? };
            }
            self.grants.set(self.grants.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn g091_retired_tsf_store_cannot_reenter_the_replacement_on_the_same_hwnd() {
        let window = TestWindow::new().unwrap();
        let version = open().create_document().unwrap();
        let suspended = Rc::new(Cell::new(false));
        // An attached TSF context already owns the store's single advised sink.
        let projection = TextStore::new(korean_snapshot(version)).unwrap();
        let old_state = Rc::new(StoreState::new(window.0, projection, Rc::clone(&suspended)));
        let old_store: ITextStoreACP = ComStore { state: Rc::clone(&old_state) }.into();
        let old_composition = old_store.cast::<ITfContextOwnerCompositionSink>().unwrap();
        let grants = Rc::new(Cell::new(0));
        let sink: ITextStoreACPSink = LockProbe { store: old_store.clone(), grants: Rc::clone(&grants) }.into();
        unsafe {
            old_store.AdviseSink(&ITextStoreACPSink::IID, &sink, TS_AS_TEXT_CHANGE).unwrap();
            assert!(old_composition.OnStartComposition(None::<&ITfCompositionView>).unwrap().as_bool());
            assert_eq!(old_store.RequestLock(TS_LF_READ.0 | TS_LF_SYNC).unwrap(), S_OK);
        }
        assert!(old_state.locks.borrow().has_pending(), "sink reentered and queued a write");
        assert!(old_state.posted.get());
        old_state.retire();
        old_state.disconnect_sink();
        assert!(!old_state.locks.borrow().has_pending());
        assert!(!old_state.posted.get());
        assert!(old_state.advice().is_none());

        let location = DocumentSourceLocation::Cell(CellParagraph {
            table: TableAddress { anchor: FIRST, control: 0 }, row: 0, column: 0, paragraph: 0,
        });
        let snapshot = TextSnapshot { version, paragraph: location, text: "다", caret: 3, anchor: None };
        let new = TsfSession::new(window.0, snapshot, suspended).unwrap();
        assert!(!new.owns_update(old_state.update_owner));
        assert!(new.owns_update(new.state.update_owner));
        unsafe {
            assert!(!old_composition.OnStartComposition(None::<&ITfCompositionView>).unwrap().as_bool());
            old_composition.OnUpdateComposition(None::<&ITfCompositionView>, None::<&ITfRange>).unwrap();
            old_composition.OnEndComposition(None::<&ITfCompositionView>).unwrap();
            assert_eq!(old_store.SetText(0, 0, 0, &[0xac00]).unwrap_err().code(), TS_E_NOLOCK);
            for access in [TS_LF_READ, TS_LF_READWRITE] {
                assert_eq!(old_store.RequestLock(access.0).unwrap(), TS_E_SYNCHRONOUS);
            }
        }
        assert_eq!(grants.get(), 1);
        assert!(!old_state.await_commit.get());
        assert!(!old_state.posted.get());
        assert!(new.document_change_ready());
        assert_eq!(new.staging_view(), (vec![0xb2e4], Selection::caret(1)));

        let new_store: ITextStoreACP = ComStore { state: Rc::clone(&new.state) }.into();
        let new_composition = new_store.cast::<ITfContextOwnerCompositionSink>().unwrap();
        unsafe {
            assert!(new_composition.OnStartComposition(None::<&ITfCompositionView>).unwrap().as_bool());
            assert_eq!(new.state.locks.borrow_mut().request(Access::ReadWrite, true, false), LockAction::Grant);
            new_store.SetText(0, 1, 1, &[0xac00]).unwrap();
            new.state.locks.borrow_mut().release();
            new_composition.OnEndComposition(None::<&ITfCompositionView>).unwrap();
        }
        let edit = new.take_pending_edit_at(version, location).unwrap().unwrap();
        assert_eq!(edit.paragraph, location);
        assert_eq!(edit.replacement, "가");
        assert_eq!(edit.bytes, 3..3);
        new.synchronize(snapshot).unwrap();
        assert!(new.document_change_ready());
        assert_eq!(new.staging_view(), (vec![0xb2e4], Selection::caret(1)));
    }

    #[test]
    fn the_com_sink_reenters_for_an_async_write_and_the_composition_stays_staged() {
        let window = TestWindow::new().unwrap();
        let version = open().create_document().unwrap();
        let projection = TextStore::new(korean_snapshot(version)).unwrap();
        let state = Rc::new(StoreState::new(window.0, projection, Rc::new(Cell::new(false))));
        let store: ITextStoreACP = ComStore { state: Rc::clone(&state) }.into();
        let composition = store.cast::<ITfContextOwnerCompositionSink>().unwrap();
        let grants = Rc::new(Cell::new(0));
        let sink: ITextStoreACPSink = LockProbe { store: store.clone(), grants: Rc::clone(&grants) }.into();
        unsafe {
            store.AdviseSink(&ITextStoreACPSink::IID, &sink, TS_AS_TEXT_CHANGE).unwrap();
            assert!(composition.OnStartComposition(None::<&ITfCompositionView>).unwrap().as_bool());
            assert_eq!(store.RequestLock(TS_LF_READ.0 | TS_LF_SYNC).unwrap(), S_OK);
            assert_eq!(grants.get(), 1);
        }
        let access = state.locks.borrow_mut().grant_pending().unwrap();
        assert_eq!(access, Access::ReadWrite);
        assert_eq!(state.grant(access_flags(access)), S_OK);
        assert_eq!(grants.get(), 2);
        assert!(state.projection.borrow().pending_edit(version, FIRST).unwrap().is_none());
        unsafe {
            composition.OnEndComposition(None::<&ITfCompositionView>).unwrap();
            store.UnadviseSink(&sink).unwrap();
        }
        assert_eq!(state.projection.borrow().pending_edit(version, FIRST).unwrap(), Some(PendingEdit {
            expected: version, paragraph: FIRST, bytes: 3..3, replacement: "가".into(), caret: 6, restored_anchor: None,
        }));
    }
}
