//! OLE 개체 삽입 (Hangul's Ctrl+N,O): Windows' own 개체 삽입 dialog, which Hangul 2024 also shows.
//! The object is created into an in-memory compound file; once saved (OleSave) that storage, with
//! the picture the object keeps for drawing, is what the document embeds.
//!
//! OLE 개체 편집 (두 번 누르기, 개체 > 편집): the stored object is loaded again (OleLoad) and its
//! program opens it (its primary verb). Whatever the program saves goes back into the storage,
//! with a fresh picture, when it closes.
//!
//! 아이콘으로 표시 keeps the program's icon with the file's name as the object's picture, stored
//! the way OLE stores one (`\x02OlePres000`, aspect 4), as Hangul shows it. 연결 is not offered:
//! the document format Jueony writes cannot mark an object as linked.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use windows::Win32::Foundation::{E_FAIL, E_NOINTERFACE, E_NOTIMPL, HGLOBAL, HWND, RECT};
use windows::Win32::System::Com::StructuredStorage::{
    CreateILockBytesOnHGlobal, GetHGlobalFromILockBytes, ILockBytes, IPersistStorage, IStorage, StgCreateDocfileOnILockBytes,
    StgOpenStorageOnILockBytes,
};
use windows::Win32::System::Com::{
    ADVF_PRIMEFIRST, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IAdviseSink_Impl, IMoniker, STATFLAG_NONAME, STATSTG, STGC_DEFAULT,
    STGM_CREATE, STGM_READ, STGM_READWRITE, STGM_SHARE_EXCLUSIVE, STGM_WRITE, STGMEDIUM, TYMED_ENHMF,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_ENHMETAFILE, IOF_CHECKDISPLAYASICON, IOF_CREATEFILEOBJECT, IOF_CREATENEWOBJECT, IOF_DISABLELINK, IOF_SELECTCREATENEW, IOleCache,
    IOleClientSite, IOleClientSite_Impl, IOleContainer, IOleObject, OLECLOSE_NOSAVE, OLEGETMONIKER, OLEIVERB_PRIMARY, OLEIVERB_SHOW,
    OLERENDER_DRAW, OLEUI_OK, OLEUIINSERTOBJECTW, OLEWHICHMK, OleCreateFromFile, OleDraw, OleGetIconOfFile, OleInitialize, OleIsRunning,
    OleLoad, OleRun, OleSave, OleSetContainedObject, OleUIInsertObjectW,
};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, PWSTR, Ref, implement, w};

/// An embedded OLE object ready for the document: its compound-file storage, its size in HWP
/// units (1/7200 inch), whether it shows as an icon, and whether it was made new (its program
/// then opens it, as in Hangul).
#[derive(Clone, Debug)]
pub(crate) struct OleEmbedding {
    pub(crate) storage: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) icon: bool,
    pub(crate) new: bool,
}

/// What a program's editing left: the storage it saved, and a new size when the object's own
/// size changed.
#[derive(Clone, Debug)]
pub(crate) struct OleEdit {
    pub(crate) storage: Vec<u8>,
    pub(crate) size: Option<(u32, u32)>,
}

/// The largest size Jueony places an object at; bigger ones shrink to fit, keeping their shape.
const MAX_WIDTH: u32 = 40_000;
const MAX_HEIGHT: u32 = 50_000;
/// DVASPECT_ICON.
const ICON_ASPECT: u32 = 4;

/// Tests run side by side, and OLE's packager fails (E_FAIL) when two threads embed at once; the
/// app does all its OLE work on its one window thread.
#[cfg(test)]
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(not(test))]
fn serial() {}

fn new_storage() -> windows::core::Result<(ILockBytes, IStorage)> {
    let bytes = unsafe { CreateILockBytesOnHGlobal(None, true) }?;
    let storage = unsafe { StgCreateDocfileOnILockBytes(&bytes, STGM_CREATE | STGM_READWRITE | STGM_SHARE_EXCLUSIVE, 0) }?;
    Ok((bytes, storage))
}

/// A stored object's compound file opened for change in memory.
fn open_storage(data: &[u8]) -> windows::core::Result<(ILockBytes, IStorage)> {
    let bytes = unsafe { CreateILockBytesOnHGlobal(None, true) }?;
    let length = u32::try_from(data.len()).map_err(|_| windows::core::Error::from_hresult(E_FAIL))?;
    unsafe { bytes.WriteAt(0, data.as_ptr().cast(), length, None) }?;
    let storage = unsafe { StgOpenStorageOnILockBytes(&bytes, None, STGM_READWRITE | STGM_SHARE_EXCLUSIVE, None, None) }?;
    Ok((bytes, storage))
}

/// The bytes of the compound file in `bytes`.
fn storage_bytes(bytes: &ILockBytes) -> windows::core::Result<Vec<u8>> {
    let mut stat = STATSTG::default();
    unsafe { bytes.Stat(&mut stat, STATFLAG_NONAME.0 as u32) }?;
    let length = usize::try_from(stat.cbSize).map_err(|_| windows::core::Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY))?;
    let global = unsafe { GetHGlobalFromILockBytes(bytes) }?;
    let pointer = unsafe { GlobalLock(global) };
    if pointer.is_null() {
        return Err(windows::core::Error::from_hresult(E_FAIL));
    }
    let data = unsafe { std::slice::from_raw_parts(pointer.cast::<u8>(), length) }.to_vec();
    let _ = unsafe { GlobalUnlock(global) };
    Ok(data)
}

/// HIMETRIC (0.01 mm) as HWP units, shrunk to fit the largest size Jueony places.
fn hwp_size(cx: i32, cy: i32) -> (u32, u32) {
    let to_hwp = |himetric: i32| u32::try_from(i64::from(himetric) * 7200 / 2540).unwrap_or(1).max(1);
    let (mut width, mut height) = (to_hwp(cx), to_hwp(cy));
    let scale = (f64::from(MAX_WIDTH) / f64::from(width)).min(f64::from(MAX_HEIGHT) / f64::from(height)).min(1.0);
    if scale < 1.0 {
        width = ((f64::from(width) * scale) as u32).max(1);
        height = ((f64::from(height) * scale) as u32).max(1);
    }
    (width, height)
}

fn presentation_name(index: u32) -> Vec<u16> {
    format!("\u{2}OlePres{index:03}").encode_utf16().chain([0]).collect()
}

fn has_stream(storage: &IStorage, name: &[u16]) -> bool {
    unsafe { storage.OpenStream(PCWSTR(name.as_ptr()), None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0) }.is_ok()
}

/// The picture a page draws: for an icon, the icon (`icon`, an EMF of `cx`×`cy` HIMETRIC) as the
/// only presentation; otherwise the one OLE keeps, or, when it keeps none (a package made from a
/// file), one the object draws of itself.
fn store_picture(object: &IOleObject, storage: &IStorage, icon: Option<&IconPicture>, cx: i32, cy: i32) {
    if let Some(icon) = icon {
        let _ = write_presentation(storage, &icon.emf, icon.cx, icon.cy, ICON_ASPECT);
        for index in 1..10 {
            let name = presentation_name(index);
            let _ = unsafe { storage.DestroyElement(PCWSTR(name.as_ptr())) };
        }
    } else if !has_stream(storage, &presentation_name(0)) {
        if let Some(picture) = draw_emf(object, cx, cy) {
            let _ = write_presentation(storage, &picture, cx, cy, DVASPECT_CONTENT.0 as u32);
        }
    }
}

/// Saves the object into its storage and reads back the storage bytes and the object's size.
fn finish(object: &IOleObject, storage: &IStorage, bytes: &ILockBytes, icon: Option<IconPicture>, new: bool) -> windows::core::Result<OleEmbedding> {
    // Keep an EMF picture of the object, which is what a page draws (Hangul and Jueony alike), and
    // let its program fill it in. A new object also gets its first look this way.
    if icon.is_none() {
        if let Ok(cache) = object.cast::<IOleCache>() {
            let format = FORMATETC {
                cfFormat: CF_ENHMETAFILE.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32, lindex: -1, tymed: TYMED_ENHMF.0 as u32,
            };
            let _ = unsafe { cache.Cache(&format, ADVF_PRIMEFIRST.0 as u32) };
        }
    }
    let _ = unsafe { OleRun(object) };
    let _ = unsafe { object.Update() };
    // HIMETRIC (0.01 mm); a server that cannot say gets Hangul's usual 5 cm × 3 cm.
    let extent = unsafe { object.GetExtent(DVASPECT_CONTENT) }.ok().filter(|size| size.cx > 0 && size.cy > 0);
    let (cx, cy) = match &icon {
        Some(icon) => (icon.cx, icon.cy),
        None => extent.map_or((5000, 3000), |size| (size.cx, size.cy)),
    };
    let persist: IPersistStorage = object.cast()?;
    unsafe { OleSave(&persist, storage, true) }?;
    unsafe { persist.SaveCompleted(None) }?;
    store_picture(object, storage, icon.as_ref(), cx, cy);
    unsafe { storage.Commit(STGC_DEFAULT.0 as u32) }?;
    let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
    let data = storage_bytes(bytes)?;
    let (width, height) = hwp_size(cx, cy);
    Ok(OleEmbedding { storage: data, width, height, icon: icon.is_some(), new })
}

/// The object drawn by itself into an enhanced metafile of `cx`×`cy` HIMETRIC.
fn draw_emf(object: &IOleObject, cx: i32, cy: i32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::{CloseEnhMetaFile, CreateEnhMetaFileW, DeleteEnhMetaFile};
    let frame = RECT { left: 0, top: 0, right: cx, bottom: cy };
    let canvas = unsafe { CreateEnhMetaFileW(None, None, Some(&frame), None) };
    if canvas.is_invalid() {
        return None;
    }
    // Pixels at 96 dpi for the drawing; the metafile frame keeps the real size.
    let bounds = RECT { left: 0, top: 0, right: (cx * 96 / 2540).max(1), bottom: (cy * 96 / 2540).max(1) };
    let drawn = unsafe { OleDraw(object, DVASPECT_CONTENT.0 as u32, canvas, &bounds) }.is_ok();
    let picture = unsafe { CloseEnhMetaFile(canvas) };
    if picture.is_invalid() {
        return None;
    }
    let bytes = emf_bits(picture);
    let _ = unsafe { DeleteEnhMetaFile(Some(picture)) };
    bytes.filter(|_| drawn)
}

fn emf_bits(picture: windows::Win32::Graphics::Gdi::HENHMETAFILE) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::GetEnhMetaFileBits;
    let size = unsafe { GetEnhMetaFileBits(picture, None) } as usize;
    let mut bytes = vec![0_u8; size];
    (size > 0 && unsafe { GetEnhMetaFileBits(picture, Some(&mut bytes)) } as usize == size).then_some(bytes)
}

/// An icon with its label, as Windows gives it for an object or a file: an EMF of `cx`×`cy`
/// HIMETRIC.
#[derive(Clone, Debug)]
struct IconPicture {
    emf: Vec<u8>,
    cx: i32,
    cy: i32,
}

/// The icon in a METAFILEPICT global (the dialog's or OleGetIconOfFile's), which this frees.
fn take_icon(global: HGLOBAL) -> Option<IconPicture> {
    use windows::Win32::Foundation::GlobalFree;
    use windows::Win32::Graphics::Gdi::{DeleteEnhMetaFile, DeleteMetaFile, GetMetaFileBitsEx};
    use windows::Win32::System::DataExchange::{METAFILEPICT, SetWinMetaFileBits};
    if global.is_invalid() {
        return None;
    }
    let pointer = unsafe { GlobalLock(global) }.cast::<METAFILEPICT>();
    if pointer.is_null() {
        let _ = unsafe { GlobalFree(Some(global)) };
        return None;
    }
    let picture = unsafe { *pointer };
    let _ = unsafe { GlobalUnlock(global) };
    let size = unsafe { GetMetaFileBitsEx(picture.hMF, 0, None) };
    let mut wmf = vec![0_u8; size as usize];
    let copied = size > 0 && unsafe { GetMetaFileBitsEx(picture.hMF, size, Some(wmf.as_mut_ptr().cast())) } == size;
    let _ = unsafe { DeleteMetaFile(picture.hMF) };
    let _ = unsafe { GlobalFree(Some(global)) };
    if !copied || picture.xExt <= 0 || picture.yExt <= 0 {
        return None;
    }
    let enhanced = unsafe { SetWinMetaFileBits(&wmf, None, Some(&picture)) };
    if enhanced.is_invalid() {
        return None;
    }
    let emf = emf_bits(enhanced);
    let _ = unsafe { DeleteEnhMetaFile(Some(enhanced)) };
    Some(IconPicture { emf: emf?, cx: picture.xExt, cy: picture.yExt })
}

/// An OLE presentation stream (`\x02OlePres000`) holding `picture`, an EMF of `cx`×`cy`
/// HIMETRIC, for draw aspect `aspect`.
fn write_presentation(storage: &IStorage, picture: &[u8], cx: i32, cy: i32, aspect: u32) -> windows::core::Result<()> {
    let mut stream = Vec::with_capacity(picture.len() + 40);
    // Clipboard format (CF_ENHMETAFILE), no target device, aspect, lindex -1, ADVF_PRIMEFIRST.
    for value in [u32::MAX, 14, 4, aspect, u32::MAX, 2, 0, cx as u32, cy as u32, picture.len() as u32] {
        stream.extend_from_slice(&value.to_le_bytes());
    }
    stream.extend_from_slice(picture);
    let name = presentation_name(0);
    let target = unsafe { storage.CreateStream(PCWSTR(name.as_ptr()), STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE, 0, 0) }?;
    unsafe { target.Write(stream.as_ptr().cast(), stream.len() as u32, None) }.ok()
}

/// 개체 삽입: Windows' dialog (새로 만들기 or 파일로부터 만들기, 아이콘으로 표시); `None` when
/// cancelled.
pub(crate) fn choose(owner: HWND) -> Result<Option<OleEmbedding>, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = new_storage().map_err(|error| error.message())?;
    let mut file = [0_u16; 260];
    let mut object: *mut c_void = std::ptr::null_mut();
    let mut request = OLEUIINSERTOBJECTW {
        cbStruct: size_of::<OLEUIINSERTOBJECTW>() as u32,
        dwFlags: IOF_SELECTCREATENEW | IOF_CREATENEWOBJECT | IOF_CREATEFILEOBJECT | IOF_DISABLELINK,
        hWndOwner: owner,
        lpszFile: PWSTR(file.as_mut_ptr()),
        cchFile: file.len() as u32,
        iid: IOleObject::IID,
        oleRender: OLERENDER_DRAW.0 as u32,
        lpIStorage: ManuallyDrop::new(Some(storage.clone())),
        ppvObj: &mut object,
        ..Default::default()
    };
    let result = unsafe { OleUIInsertObjectW(&mut request) };
    let new = request.dwFlags.0 & IOF_SELECTCREATENEW.0 != 0;
    let icon = request.dwFlags.0 & IOF_CHECKDISPLAYASICON.0 != 0;
    let picture = take_icon(request.hMetaPict);
    unsafe { ManuallyDrop::drop(&mut request.lpIStorage) };
    if result != OLEUI_OK || object.is_null() {
        return if result == OLEUI_OK || result == 2 { Ok(None) } else { Err(format!("개체 삽입 창 오류 {result}")) };
    }
    let object = unsafe { IOleObject::from_raw(object) };
    finish(&object, &storage, &bytes, picture.filter(|_| icon), new).map(Some).map_err(|error| error.message())
}

/// 파일로부터 만들기 without the dialog: the file at `path` embedded as an OLE object, shown as
/// its icon when `icon`.
pub(crate) fn embed_file(path: &std::path::Path, icon: bool) -> Result<OleEmbedding, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = new_storage().map_err(|error| error.message())?;
    let name = HSTRING::from(path.as_os_str());
    let mut object: *mut c_void = std::ptr::null_mut();
    unsafe {
        OleCreateFromFile(&GUID::zeroed(), &name, &IOleObject::IID, OLERENDER_DRAW, std::ptr::null(), None, &storage, &mut object)
    }.map_err(|error| error.message())?;
    if object.is_null() {
        return Err("개체를 만들지 못했습니다.".to_owned());
    }
    let object = unsafe { IOleObject::from_raw(object) };
    let picture = if icon { Some(take_icon(unsafe { OleGetIconOfFile(&name, true) }).ok_or("아이콘을 얻지 못했습니다.")?) } else { None };
    finish(&object, &storage, &bytes, picture, false).map_err(|error| error.message())
}

/// A stored object loaded and saved again with a fresh picture, without opening its program.
pub(crate) fn refresh(data: &[u8]) -> Result<OleEmbedding, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = open_storage(data).map_err(|error| error.message())?;
    let mut object: *mut c_void = std::ptr::null_mut();
    unsafe { OleLoad(&storage, &IOleObject::IID, None, &mut object) }.map_err(|error| error.message())?;
    if object.is_null() {
        return Err("개체를 읽지 못했습니다.".to_owned());
    }
    let object = unsafe { IOleObject::from_raw(object) };
    finish(&object, &storage, &bytes, None, false).map_err(|error| error.message())
}

/// What the program and the document share while it edits the object.
#[derive(Default)]
struct EditState {
    object: RefCell<Option<IOleObject>>,
    saved: Cell<bool>,
    closed: Cell<bool>,
}

/// The document's side of an object being edited: the program saves through it and tells it when
/// its window goes.
#[implement(IOleClientSite)]
struct Site {
    storage: IStorage,
    state: Rc<EditState>,
}

#[allow(non_snake_case)]
impl IOleClientSite_Impl for Site_Impl {
    fn SaveObject(&self) -> windows::core::Result<()> {
        let object = self.state.object.borrow().clone().ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?;
        let persist: IPersistStorage = object.cast()?;
        unsafe { OleSave(&persist, &self.storage, true) }?;
        unsafe { persist.SaveCompleted(None) }?;
        unsafe { self.storage.Commit(STGC_DEFAULT.0 as u32) }?;
        self.state.saved.set(true);
        Ok(())
    }

    fn GetMoniker(&self, _assign: &OLEGETMONIKER, _which: &OLEWHICHMK) -> windows::core::Result<IMoniker> {
        Err(windows::core::Error::from_hresult(E_NOTIMPL))
    }

    fn GetContainer(&self) -> windows::core::Result<IOleContainer> {
        Err(windows::core::Error::from_hresult(E_NOINTERFACE))
    }

    fn ShowObject(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnShowWindow(&self, show: BOOL) -> windows::core::Result<()> {
        if !show.as_bool() {
            self.state.closed.set(true);
        }
        Ok(())
    }

    fn RequestNewObjectLayout(&self) -> windows::core::Result<()> {
        Err(windows::core::Error::from_hresult(E_NOTIMPL))
    }
}

#[implement(IAdviseSink)]
struct Sink {
    state: Rc<EditState>,
}

#[allow(non_snake_case)]
impl IAdviseSink_Impl for Sink_Impl {
    fn OnDataChange(&self, _format: *const FORMATETC, _medium: *const STGMEDIUM) {}
    fn OnViewChange(&self, _aspect: u32, _index: i32) {}
    fn OnRename(&self, _moniker: Ref<IMoniker>) {}
    fn OnSave(&self) {}
    fn OnClose(&self) {
        self.state.closed.set(true);
    }
}

/// Pumps messages until the program editing `object` is done: it closed its window, or the
/// object stopped running. `owner` takes no input meanwhile.
fn wait_for_program(owner: HWND, object: &IOleObject, state: &EditState) {
    use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, PostQuitMessage, QS_ALLINPUT, TranslateMessage, WM_QUIT,
    };
    let enabled = !unsafe { EnableWindow(owner, false) }.as_bool();
    let mut quit = None;
    while !state.closed.get() && unsafe { OleIsRunning(object) }.as_bool() && quit.is_none() {
        let _ = unsafe { MsgWaitForMultipleObjects(None, false, 250, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if message.message == WM_QUIT {
                quit = Some(message.wParam.0 as i32);
                break;
            }
            let _ = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
    if enabled {
        let _ = unsafe { EnableWindow(owner, true) };
    }
    if let Some(code) = quit {
        unsafe { PostQuitMessage(code) };
    }
}

/// OLE 개체 편집: the program that made the stored object (`data`) opens it, and the call returns
/// when it is done. `None` when nothing changed; `new` opens a just-made object for its first
/// content (Hangul shows it).
pub(crate) fn edit(owner: HWND, data: &[u8], new: bool) -> Result<Option<OleEdit>, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = open_storage(data).map_err(|error| error.message())?;
    let state = Rc::new(EditState::default());
    let site: IOleClientSite = Site { storage: storage.clone(), state: state.clone() }.into();
    let mut raw: *mut c_void = std::ptr::null_mut();
    unsafe { OleLoad(&storage, &IOleObject::IID, &site, &mut raw) }.map_err(|error| error.message())?;
    if raw.is_null() {
        return Err("개체를 읽지 못했습니다.".to_owned());
    }
    let object = unsafe { IOleObject::from_raw(raw) };
    state.object.replace(Some(object.clone()));
    let before = unsafe { object.GetExtent(DVASPECT_CONTENT) }.ok();
    let _ = unsafe { object.SetHostNames(w!("Jueony"), w!("Jueony 문서")) };
    let _ = unsafe { OleSetContainedObject(&object, true) };
    let sink: IAdviseSink = Sink { state: state.clone() }.into();
    let connection = unsafe { object.Advise(&sink) }.ok();
    let verb = if new { OLEIVERB_SHOW } else { OLEIVERB_PRIMARY };
    let place = RECT { left: 0, top: 0, right: 1, bottom: 1 };
    let opened = unsafe { object.DoVerb(verb.0, std::ptr::null(), &site, 0, owner, &place) };
    if opened.is_ok() {
        wait_for_program(owner, &object, &state);
    }
    if let Some(connection) = connection {
        let _ = unsafe { object.Unadvise(connection) };
    }
    let result = (|| -> windows::core::Result<Option<OleEdit>> {
        opened?;
        if !state.saved.get() {
            return Ok(None);
        }
        let after = unsafe { object.GetExtent(DVASPECT_CONTENT) }.ok().filter(|size| size.cx > 0 && size.cy > 0);
        let (cx, cy) = after.or(before).map_or((5000, 3000), |size| (size.cx, size.cy));
        // The picture OLE keeps was renewed by the save; an object keeping none is drawn again.
        if !has_stream(&storage, &presentation_name(0)) {
            store_picture(&object, &storage, None, cx, cy);
            unsafe { storage.Commit(STGC_DEFAULT.0 as u32) }?;
        }
        let changed = after.filter(|size| before.is_none_or(|old| old.cx != size.cx || old.cy != size.cy));
        let data = storage_bytes(&bytes)?;
        Ok(Some(OleEdit { storage: data, size: changed.map(|size| hwp_size(size.cx, size.cy)) }))
    })();
    let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
    let _ = unsafe { object.SetClientSite(None) };
    state.object.replace(None);
    result.map(|edited| edited.filter(|edited| edited.storage != data)).map_err(|error| error.message())
}

#[cfg(test)]
mod tests {
    const CFB: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

    fn with_file(name: &str, test: impl FnOnce(&std::path::Path)) {
        let folder = std::env::temp_dir().join(format!("jueony-ole-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("embedded.txt");
        std::fs::write(&path, "개체로 넣을 글").unwrap();
        test(&path);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The `\x02OlePres000` stream's header: format, aspect.
    fn presentation(storage: &[u8]) -> Option<(u32, u32)> {
        use windows::Win32::System::Com::{STGM_READ, STGM_SHARE_EXCLUSIVE};
        let (_bytes, opened) = super::open_storage(storage).ok()?;
        let name = super::presentation_name(0);
        let stream = unsafe { opened.OpenStream(windows::core::PCWSTR(name.as_ptr()), None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0) }.ok()?;
        let mut header = [0_u8; 16];
        let mut read = 0_u32;
        unsafe { stream.Read(header.as_mut_ptr().cast(), 16, Some(&mut read)) }.ok().ok()?;
        let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        (read == 16).then(|| (word(4), word(12)))
    }

    #[test]
    fn a_file_becomes_an_embedded_object_with_a_compound_storage() {
        with_file("embed", |path| {
            let embedded = super::embed_file(path, false).unwrap();
            assert!(embedded.storage.starts_with(&CFB), "a compound file");
            assert!(embedded.width > 0 && embedded.height > 0);
            assert_eq!(presentation(&embedded.storage), Some((14, 1)), "a picture of its content, as OLE names it");
        });
    }

    #[test]
    fn a_file_shown_as_an_icon_keeps_the_icon_as_its_picture() {
        with_file("icon", |path| {
            let embedded = super::embed_file(path, true).unwrap();
            assert!(embedded.icon && embedded.storage.starts_with(&CFB));
            assert_eq!(presentation(&embedded.storage), Some((14, super::ICON_ASPECT)), "the icon, as OLE keeps one");
            // An icon with the file's name under it stays small (Windows gives about 2.5 × 2 cm).
            assert!(embedded.width <= 14400 && embedded.height <= 14400, "{} × {}", embedded.width, embedded.height);
        });
    }

    #[test]
    fn a_stored_object_loads_and_saves_again() {
        with_file("refresh", |path| {
            let embedded = super::embed_file(path, false).unwrap();
            let again = super::refresh(&embedded.storage).unwrap();
            assert!(again.storage.starts_with(&CFB));
            assert_eq!(presentation(&again.storage), Some((14, 1)));
            assert_eq!((again.width, again.height), (embedded.width, embedded.height));
        });
    }
}
