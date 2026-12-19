//! OLE 개체 삽입 (Hangul's Ctrl+N,O): Windows' own 개체 삽입 dialog, which Hangul 2024 also shows.
//! The object is created into an in-memory compound file; once saved (OleSave) that storage, with
//! the picture the object keeps for drawing, is what the document embeds.
//!
//! OLE 개체 편집 (두 번 누르기, 개체 > 편집): the stored object is loaded again (OleLoad) and its
//! program opens it (its primary verb). Whatever the program saves goes back into the storage,
//! with a fresh picture, when it closes.
//!
//! 아이콘으로 표시 keeps the program's icon with the file's name as the object's picture, stored
//! the way OLE stores one (`\x02OlePres000`, aspect 4), as Hangul shows it.
//!
//! 연결 (파일로부터 만들기): the storage is OLE's link object (`\x01Ole` keeps the file's moniker),
//! and the document marks the object as linked. A file whose program cannot link (a text file,
//! say) gets Windows' package, which is embedded. Opening a linked object opens its file.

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
    ADVF_PRIMEFIRST, CoTaskMemFree, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IAdviseSink_Impl, IDataObject, IMoniker, STATFLAG_NONAME,
    STATSTG, STGC_DEFAULT, STGM_CREATE, STGM_READ, STGM_READWRITE, STGM_SHARE_EXCLUSIVE, STGM_WRITE, STGMEDIUM, TYMED_ENHMF,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_ENHMETAFILE, IOF_CHECKDISPLAYASICON, IOF_CREATEFILEOBJECT, IOF_CREATELINKOBJECT, IOF_CREATENEWOBJECT, IOF_SELECTCREATENEW, IOleCache,
    IOleClientSite, IOleClientSite_Impl, IOleContainer, IOleLink, IOleObject, OLECLOSE_NOSAVE, OLEGETMONIKER, OLEIVERB_PRIMARY, OLEIVERB_SHOW,
    OLERENDER_DRAW, OLEUI_OK, OLEUIINSERTOBJECTW, OLEWHICHMK, OleCreateFromFile, OleDraw, OleGetIconOfFile,
    OleInitialize, OleIsRunning, OleLoad, OleRun, OleSave, OleSetContainedObject, OleUIInsertObjectW,
};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, PWSTR, Ref, implement, w};

/// An OLE object ready for the document: its compound-file storage, its size in HWP units
/// (1/7200 inch), whether it shows as an icon, whether it was made new (its program then opens
/// it, as in Hangul), and whether it is linked to a file rather than embedded.
#[derive(Clone, Debug)]
pub(crate) struct OleEmbedding {
    pub(crate) storage: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) icon: bool,
    pub(crate) new: bool,
    pub(crate) link: bool,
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
    // OLE's own link object, not a package that only names a file.
    let link = object.cast::<IOleLink>().is_ok();
    let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
    let data = storage_bytes(bytes)?;
    let (width, height) = hwp_size(cx, cy);
    Ok(OleEmbedding { storage: data, width, height, icon: icon.is_some(), new, link })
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

/// 개체 삽입: Windows' dialog (새로 만들기 or 파일로부터 만들기, 연결, 아이콘으로 표시); `None`
/// when cancelled.
pub(crate) fn choose(owner: HWND) -> Result<Option<OleEmbedding>, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = new_storage().map_err(|error| error.message())?;
    let mut file = [0_u16; 260];
    let mut object: *mut c_void = std::ptr::null_mut();
    let mut request = OLEUIINSERTOBJECTW {
        cbStruct: size_of::<OLEUIINSERTOBJECTW>() as u32,
        dwFlags: IOF_SELECTCREATENEW | IOF_CREATENEWOBJECT | IOF_CREATEFILEOBJECT | IOF_CREATELINKOBJECT,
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

/// Whether the clipboard holds an OLE object another program copied (OLE's "Embed Source" or
/// "Embedded Object").
pub(crate) fn clipboard_has_object() -> bool {
    use windows::Win32::System::DataExchange::{IsClipboardFormatAvailable, RegisterClipboardFormatW};
    [w!("Embed Source"), w!("Embedded Object")].into_iter().any(|name| {
        let format = unsafe { RegisterClipboardFormatW(name) };
        format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok()
    })
}

/// 붙이기 of a copied OLE object: it goes into the document embedded, as it was copied.
pub(crate) fn paste_object() -> Result<OleEmbedding, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let data = unsafe { windows::Win32::System::Ole::OleGetClipboard() }.map_err(|error| error.message())?;
    embed_data(&data)
}

/// 그림(메타 파일) 형식으로 개체 붙이기: a picture of the copied object, from the metafile its
/// program offers (or, offering none, one the object draws of itself), as a PNG at its own size.
pub(crate) fn clipboard_picture() -> Option<Vec<u8>> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let data = unsafe { windows::Win32::System::Ole::OleGetClipboard() }.ok()?;
    data_picture(&data)
}

/// The picture the clipboard offers as a metafile, as a PNG.
pub(crate) fn clipboard_drawing() -> Option<Vec<u8>> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let data = unsafe { windows::Win32::System::Ole::OleGetClipboard() }.ok()?;
    metafile_picture(&data_metafile(&data)?)
}

/// Whether the object on the clipboard is a piece of a Hangul document, told by its class.
pub(crate) fn clipboard_is_hangul_object() -> bool {
    use windows::Win32::System::Com::{CoTaskMemFree, ProgIDFromCLSID};
    if !clipboard_has_object() {
        return false;
    }
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let Ok(data) = (unsafe { windows::Win32::System::Ole::OleGetClipboard() }) else { return false };
    let Some(descriptor) = data_bytes(&data, w!("Object Descriptor")) else { return false };
    // OBJECTDESCRIPTOR: its size, then the object's class.
    let Some(class) = descriptor.get(4..20) else { return false };
    let class = GUID {
        data1: u32::from_le_bytes([class[0], class[1], class[2], class[3]]),
        data2: u16::from_le_bytes([class[4], class[5]]),
        data3: u16::from_le_bytes([class[6], class[7]]),
        data4: [class[8], class[9], class[10], class[11], class[12], class[13], class[14], class[15]],
    };
    let Ok(name) = (unsafe { ProgIDFromCLSID(&class) }) else { return false };
    let text = unsafe { name.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(name.0.cast())) };
    text.to_ascii_lowercase().starts_with("hwp")
}

/// The HWP file in the storage of a Hangul object on the clipboard.
pub(crate) fn hangul_object_document() -> Option<Vec<u8>> {
    use windows::Win32::System::Com::TYMED_ISTORAGE;
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    if !clipboard_is_hangul_object() {
        return None;
    }
    let _serial = serial();
    let data = unsafe { windows::Win32::System::Ole::OleGetClipboard() }.ok()?;
    [w!("Embed Source"), w!("Embedded Object")].into_iter().find_map(|name| {
        let format = FORMATETC {
            cfFormat: unsafe { RegisterClipboardFormatW(name) } as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32,
            lindex: -1, tymed: TYMED_ISTORAGE.0 as u32,
        };
        let mut medium = unsafe { data.GetData(&format) }.ok()?;
        let copied = (medium.tymed == TYMED_ISTORAGE.0 as u32).then(|| {
            let source: &Option<IStorage> = unsafe { &medium.u.pstg };
            let (bytes, storage) = new_storage().ok()?;
            unsafe { source.as_ref()?.CopyTo(None, None, &storage) }.ok()?;
            unsafe { storage.Commit(windows::Win32::System::Com::STGC_DEFAULT.0 as u32) }.ok()?;
            let header: Vec<u16> = "FileHeader\0".encode_utf16().collect();
            has_stream(&storage, &header).then(|| storage_bytes(&bytes).ok())?
        }).flatten();
        unsafe { windows::Win32::System::Ole::ReleaseStgMedium(&mut medium) };
        copied
    })
}

/// The global memory `data` offers under a registered format name.
fn data_bytes(data: &IDataObject, name: PCWSTR) -> Option<Vec<u8>> {
    use windows::Win32::System::Com::TYMED_HGLOBAL;
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows::Win32::System::Memory::GlobalSize;
    let format = FORMATETC {
        cfFormat: unsafe { RegisterClipboardFormatW(name) } as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32,
        lindex: -1, tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut medium = unsafe { data.GetData(&format) }.ok()?;
    let bytes = (medium.tymed == TYMED_HGLOBAL.0 as u32).then(|| unsafe { medium.u.hGlobal }).and_then(|memory| {
        let address = unsafe { GlobalLock(memory) };
        if address.is_null() {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(address.cast::<u8>(), GlobalSize(memory)) }.to_vec();
        let _ = unsafe { GlobalUnlock(memory) };
        Some(bytes)
    });
    unsafe { windows::Win32::System::Ole::ReleaseStgMedium(&mut medium) };
    bytes
}

/// An EMF or WMF file drawn at its own size, as a PNG.
pub(crate) fn any_metafile_picture(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.get(40..44) == Some(b" EMF") {
        return metafile_picture(bytes);
    }
    // A placeable WMF starts with its key, then the frame and its units to an inch.
    if let Some(head) = bytes.get(..22).filter(|head| head.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A])) {
        let word = |at: usize| i32::from(i16::from_le_bytes([head[at], head[at + 1]]));
        let inch = word(14).max(1);
        let pixels = |units: i32| u32::try_from(units.abs() * 96 / inch).unwrap_or(1).max(1);
        return jueony_editor_native::metafile_png(&bytes[22..], true, pixels(word(10) - word(6)), pixels(word(12) - word(8)));
    }
    matches!(bytes, [1 | 2, 0, 9, 0, ..]).then(|| jueony_editor_native::metafile_png(bytes, true, 400, 300)).flatten()
}

/// A new OLE object made from `data` (what a program put on the clipboard), in its own storage.
fn object_from_data(data: &IDataObject) -> Result<(IOleObject, ILockBytes, IStorage), String> {
    let (bytes, storage) = new_storage().map_err(|error| error.message())?;
    let mut object: *mut c_void = std::ptr::null_mut();
    unsafe {
        windows::Win32::System::Ole::OleCreateFromData(data, &IOleObject::IID, OLERENDER_DRAW, std::ptr::null(), None, &storage, &mut object)
    }.map_err(|error| error.message())?;
    if object.is_null() {
        return Err("개체를 만들지 못했습니다.".to_owned());
    }
    Ok((unsafe { IOleObject::from_raw(object) }, bytes, storage))
}

fn embed_data(data: &IDataObject) -> Result<OleEmbedding, String> {
    let (object, bytes, storage) = object_from_data(data)?;
    finish(&object, &storage, &bytes, None, false).map_err(|error| error.message())
}

fn data_picture(data: &IDataObject) -> Option<Vec<u8>> {
    let emf = data_metafile(data).or_else(|| {
        let (object, _bytes, _storage) = object_from_data(data).ok()?;
        let _ = unsafe { OleRun(&object) };
        let extent = unsafe { object.GetExtent(DVASPECT_CONTENT) }.ok().filter(|size| size.cx > 0 && size.cy > 0);
        let (cx, cy) = extent.map_or((5000, 3000), |size| (size.cx, size.cy));
        let drawn = draw_emf(&object, cx, cy);
        let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
        drawn
    })?;
    metafile_picture(&emf)
}

/// The enhanced metafile `data` offers for the object's content.
fn data_metafile(data: &IDataObject) -> Option<Vec<u8>> {
    let format = FORMATETC {
        cfFormat: CF_ENHMETAFILE.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32, lindex: -1, tymed: TYMED_ENHMF.0 as u32,
    };
    let mut medium = unsafe { data.GetData(&format) }.ok()?;
    let picture = (medium.tymed == TYMED_ENHMF.0 as u32).then(|| unsafe { medium.u.hEnhMetaFile });
    let bytes = picture.filter(|picture| !picture.is_invalid()).and_then(emf_bits);
    unsafe { windows::Win32::System::Ole::ReleaseStgMedium(&mut medium) };
    bytes
}

/// An EMF drawn at the size its frame gives (0.01 mm), at 96 dots an inch, as a PNG.
pub(crate) fn metafile_picture(emf: &[u8]) -> Option<Vec<u8>> {
    // ENHMETAHEADER: type, size, bounds (16 bytes), then the frame: left, top, right, bottom.
    let read = |at: usize| Some(i32::from_le_bytes(emf.get(at..at + 4)?.try_into().ok()?));
    let (left, top, right, bottom) = (read(24)?, read(28)?, read(32)?, read(36)?);
    let pixels = |hundredths: i32| u32::try_from(i64::from(hundredths) * 96 / 2540).ok().filter(|&count| count > 0);
    jueony_editor_native::metafile_png(emf, false, pixels(right - left)?, pixels(bottom - top)?)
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

/// 연결 without the dialog or the file's program: OLE's link object for the file at `path`, shown
/// as the file's icon (it keeps no picture of the file itself).
pub(crate) fn link_file(path: &std::path::Path) -> Result<OleEmbedding, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = new_storage().map_err(|error| error.message())?;
    let name = HSTRING::from(path.as_os_str());
    let moniker = unsafe { windows::Win32::System::Com::CreateFileMoniker(&name) }.map_err(|error| error.message())?;
    let mut object: *mut c_void = std::ptr::null_mut();
    unsafe { windows::Win32::System::Ole::OleCreateLink(&moniker, &IOleObject::IID, windows::Win32::System::Ole::OLERENDER_NONE, std::ptr::null(), None, &storage, &mut object) }
        .map_err(|error| error.message())?;
    if object.is_null() {
        return Err("개체를 만들지 못했습니다.".to_owned());
    }
    let object = unsafe { IOleObject::from_raw(object) };
    let icon = take_icon(unsafe { OleGetIconOfFile(&name, true) }).ok_or("아이콘을 얻지 못했습니다.")?;
    finish(&object, &storage, &bytes, Some(icon), false).map_err(|error| error.message())
}

/// The file a linked object (`data`, its stored compound file) refers to, as its moniker names
/// it; `None` for an embedded object.
pub(crate) fn link_source(data: &[u8]) -> Option<String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (_bytes, storage) = open_storage(data).ok()?;
    let mut raw: *mut c_void = std::ptr::null_mut();
    unsafe { OleLoad(&storage, &IOleObject::IID, None, &mut raw) }.ok()?;
    if raw.is_null() {
        return None;
    }
    let object = unsafe { IOleObject::from_raw(raw) };
    let link: IOleLink = object.cast().ok()?;
    let name = unsafe { link.GetSourceDisplayName() }.ok()?;
    let text = (!name.is_null()).then(|| unsafe { name.to_string() }.ok()).flatten();
    unsafe { CoTaskMemFree(Some(name.0.cast_const().cast())) };
    let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
    text.filter(|text| !text.is_empty())
}

/// 연결 끊기 without the source file: a still picture object, holding the metafile a linked object
/// (`data`) shows, as Windows keeps one (the enhanced metafile class).
pub(crate) fn static_copy(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::System::Com::StructuredStorage::WriteClassStg;
    const ENHANCED_METAFILE: GUID = GUID::from_u128(0x00000319_0000_0000_c000_000000000046);
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (_bytes, storage) = open_storage(data).ok()?;
    let (emf, cx, cy) = (0..10).find_map(|index| {
        let name = presentation_name(index);
        let stream = unsafe { storage.OpenStream(PCWSTR(name.as_ptr()), None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0) }.ok()?;
        let mut stat = STATSTG::default();
        unsafe { stream.Stat(&mut stat, STATFLAG_NONAME) }.ok()?;
        let length = u32::try_from(stat.cbSize).ok().filter(|length| *length <= 32 * 1024 * 1024)?;
        let mut bytes = vec![0_u8; length as usize];
        unsafe { stream.Read(bytes.as_mut_ptr().cast(), length, None) }.ok().ok()?;
        // The layout `write_presentation` writes: the EMF's clipboard format, then the sizes.
        let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        if (word(0)?, word(4)?) != (u32::MAX, 14) {
            return None;
        }
        let emf = bytes.get(40..)?.to_vec();
        (emf.get(40..44) == Some(b" EMF")).then_some((emf, word(28)? as i32, word(32)? as i32))
    })?;
    let (bytes, storage) = new_storage().ok()?;
    unsafe { WriteClassStg(&storage, &ENHANCED_METAFILE) }.ok()?;
    write_presentation(&storage, &emf, cx, cy, DVASPECT_CONTENT.0 as u32).ok()?;
    unsafe { storage.Commit(STGC_DEFAULT.0 as u32) }.ok()?;
    storage_bytes(&bytes).ok()
}

/// 두 번 누르기 on a linked object: its file opens in the program Windows opens it with, as
/// Hangul opens it.
pub(crate) fn open_link(owner: HWND, data: &[u8]) -> Result<(), String> {
    windows::core::link!("shell32.dll" "system" fn ShellExecuteW(
        owner: HWND, operation: PCWSTR, file: PCWSTR, parameters: PCWSTR, directory: PCWSTR, show: i32
    ) -> isize);
    const SW_SHOWNORMAL: i32 = 1;
    let source = link_source(data).ok_or("연결된 파일을 알 수 없습니다.")?;
    let wide: Vec<u16> = source.encode_utf16().chain([0]).collect();
    let opened = unsafe { ShellExecuteW(owner, w!("open"), PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // ShellExecute reports success with a value above 32.
    (opened > 32).then_some(()).ok_or_else(|| format!("연결된 파일을 열지 못했습니다: {source}"))
}

/// Whether the linked object in `data` follows its source by itself (자동) rather than when told to.
pub(crate) fn link_is_automatic(data: &[u8]) -> bool {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    // [MS-OLEDS] OLEStream: version, flags, then how the link is updated (1 always, 3 on call).
    let read = || -> Option<u32> {
        let (_bytes, storage) = open_storage(data).ok()?;
        let stream = unsafe { storage.OpenStream(w!("\u{1}Ole"), None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0) }.ok()?;
        let mut head = [0_u8; 12];
        let mut length = 0_u32;
        unsafe { stream.Read(head.as_mut_ptr().cast(), head.len() as u32, Some(&mut length)) }.ok().ok()?;
        (length == 12).then(|| u32::from_le_bytes([head[8], head[9], head[10], head[11]]))
    };
    read() == Some(1)
}

/// 자동 or 수동 업데이트: the linked object of `data` with that choice in its OLE stream. Its source
/// is not looked at.
pub(crate) fn set_link_automatic(data: &[u8], automatic: bool) -> Option<Vec<u8>> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = open_storage(data).ok()?;
    let open = || unsafe { storage.OpenStream(w!("\u{1}Ole"), None, STGM_READWRITE | STGM_SHARE_EXCLUSIVE, 0) }.ok();
    let mut head = [0_u8; 12];
    let mut length = 0_u32;
    {
        let stream = open()?;
        unsafe { stream.Read(head.as_mut_ptr().cast(), head.len() as u32, Some(&mut length)) }.ok().ok()?;
    }
    if length != 12 {
        return None;
    }
    head[8..].copy_from_slice(&(if automatic { 1_u32 } else { 3 }).to_le_bytes());
    {
        let stream = open()?;
        unsafe { stream.Write(head.as_ptr().cast(), head.len() as u32, None) }.ok().ok()?;
    }
    unsafe { storage.Commit(STGC_DEFAULT.0 as u32) }.ok()?;
    storage_bytes(&bytes).ok()
}

/// The metafile the object in `data` shows, to tell whether an update changed it.
pub(crate) fn shown_picture(data: &[u8]) -> Option<Vec<u8>> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (_bytes, storage) = open_storage(data).ok()?;
    (0..10).find_map(|index| {
        let name = presentation_name(index);
        let stream = unsafe { storage.OpenStream(PCWSTR(name.as_ptr()), None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0) }.ok()?;
        let mut stat = STATSTG::default();
        unsafe { stream.Stat(&mut stat, STATFLAG_NONAME) }.ok()?;
        let mut picture = vec![0_u8; usize::try_from(stat.cbSize).ok().filter(|size| *size > 0 && *size < 64 << 20)?];
        let mut length = 0_u32;
        unsafe { stream.Read(picture.as_mut_ptr().cast(), picture.len() as u32, Some(&mut length)) }.ok().ok()?;
        (length as usize == picture.len()).then_some(picture)
    })
}

/// OLE 연결's 지금 갱신: a linked object (`data`) brings its picture up to date from its source file
/// and is saved again; `None` for an object that is not linked.
pub(crate) fn update_link(data: &[u8]) -> Result<Option<OleEmbedding>, String> {
    let _serial = serial();
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = open_storage(data).map_err(|error| error.message())?;
    let mut raw: *mut c_void = std::ptr::null_mut();
    unsafe { OleLoad(&storage, &IOleObject::IID, None, &mut raw) }.map_err(|error| error.message())?;
    if raw.is_null() {
        return Err("개체를 읽지 못했습니다.".to_owned());
    }
    let object = unsafe { IOleObject::from_raw(raw) };
    let Ok(link) = object.cast::<IOleLink>() else {
        let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
        return Ok(None);
    };
    let updated = unsafe { link.Update(None) };
    let result = updated.and_then(|()| finish(&object, &storage, &bytes, None, false)).map(Some).map_err(|error| error.message());
    let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
    result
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

/// Windows' Packager (a file packed into the document, CLSID_Package): opening one hands the file
/// to the program Windows opens it with and keeps nothing to write back.
const CLSID_PACKAGE: GUID = GUID::from_u128(0x0003000c_0000_0000_c000_000000000046);

fn is_package(class: &GUID) -> bool {
    *class == CLSID_PACKAGE
}

/// The class a stored object's compound file names.
#[cfg(test)]
fn stored_class(data: &[u8]) -> Option<GUID> {
    let (_bytes, storage) = open_storage(data).ok()?;
    let mut stat = STATSTG::default();
    unsafe { storage.Stat(&mut stat, STATFLAG_NONAME.0 as u32) }.ok()?;
    Some(stat.clsid)
}

/// Whether Esc is down while one of Jueony's own windows is in front: the way out of a wait for a
/// program that never says it is done.
fn escape_pressed_here() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let front = unsafe { GetForegroundWindow() };
    let mut process = 0_u32;
    let _ = unsafe { GetWindowThreadProcessId(front, Some(&mut process)) };
    process == std::process::id() && unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) } as u16 & 0x8000 != 0
}

/// Pumps messages until the program editing `object` is done: it closed its window, the object
/// stopped running, or Esc was pressed in Jueony (a server can stay running with no window).
/// `owner` takes no other input meanwhile.
fn wait_for_program(owner: HWND, object: &IOleObject, state: &EditState) {
    use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, PostQuitMessage, QS_ALLINPUT, TranslateMessage, WM_QUIT,
    };
    let enabled = !unsafe { EnableWindow(owner, false) }.as_bool();
    let mut quit = None;
    while !state.closed.get() && unsafe { OleIsRunning(object) }.as_bool() && quit.is_none() && !escape_pressed_here() {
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
    // A package opens its file in another program and keeps running here with nothing to wait
    // for, so Jueony stays usable, as Hangul does.
    if unsafe { object.GetUserClassID() }.is_ok_and(|class| is_package(&class)) {
        let place = RECT { left: 0, top: 0, right: 1, bottom: 1 };
        let opened = unsafe { object.DoVerb(OLEIVERB_PRIMARY.0, std::ptr::null(), &site, 0, owner, &place) };
        let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
        let _ = unsafe { object.SetClientSite(None) };
        return opened.map(|()| None).map_err(|error| error.message());
    }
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
pub(crate) mod tests {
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

    /// What Explorer puts on the clipboard for a copied file: a data object naming it.
    fn file_data(path: &std::path::Path) -> windows::Win32::System::Com::IDataObject {
        use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};
        let _ = unsafe { super::OleInitialize(None) };
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(&windows::core::HSTRING::from(path.as_os_str()), None) }.unwrap();
        unsafe { item.BindToHandler(None, &BHID_DataObject) }.unwrap()
    }

    #[test]
    fn copied_data_becomes_an_embedded_object_or_a_picture_of_it() {
        with_file("paste", |path| {
            let _serial = super::serial();
            let data = file_data(path);
            let embedded = super::embed_data(&data).unwrap();
            assert!(embedded.storage.starts_with(&CFB) && !embedded.link && !embedded.new);
            assert!(embedded.width > 0 && embedded.height > 0);
            // Offering no metafile, the object draws one of itself for 그림(메타 파일) 형식.
            let png = super::data_picture(&data).expect("a picture of the object");
            assert!(png.starts_with(b"\x89PNG"));
        });
    }

    #[test]
    fn a_metafile_becomes_a_picture_at_its_own_size() {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Gdi::{CloseEnhMetaFile, CreateEnhMetaFileW, DeleteEnhMetaFile, GetStockObject, BLACK_BRUSH, FillRect, HBRUSH};
        // One inch by half an inch, filled black.
        let frame = RECT { left: 0, top: 0, right: 2540, bottom: 1270 };
        let canvas = unsafe { CreateEnhMetaFileW(None, None, Some(&frame), None) };
        let area = RECT { left: 0, top: 0, right: 96, bottom: 48 };
        unsafe { FillRect(canvas, &area, HBRUSH(GetStockObject(BLACK_BRUSH).0)) };
        let picture = unsafe { CloseEnhMetaFile(canvas) };
        let emf = super::emf_bits(picture).unwrap();
        let _ = unsafe { DeleteEnhMetaFile(Some(picture)) };
        let png = super::metafile_picture(&emf).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (96, 48));
        assert!(pixels[(24 * 96 + 48) * 3] < 64, "drawn black in the middle");
        assert_eq!(super::metafile_picture(b"not a metafile"), None);
    }

    #[test]
    fn updating_links_leaves_an_embedded_object_alone() {
        with_file("update-link", |path| {
            let embedded = super::embed_file(path, false).unwrap();
            assert!(super::update_link(&embedded.storage).unwrap().is_none(), "an embedded object has no link to update");
        });
    }

    /// A 4x4 24-bit bitmap of one colour.
    pub(crate) fn bitmap(blue: u8, green: u8, red: u8) -> Vec<u8> {
        let (width, height) = (4_u32, 4_u32);
        let row = (width * 3).div_ceil(4) * 4;
        let size = 54 + row * height;
        let mut bytes = Vec::with_capacity(size as usize);
        bytes.extend_from_slice(b"BM");
        for value in [size, 0, 54, 40] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&(width as i32).to_le_bytes());
        bytes.extend_from_slice(&(height as i32).to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&24_u16.to_le_bytes());
        for value in [0_u32, row * height, 2835, 2835, 0, 0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for _ in 0..height {
            for _ in 0..width {
                bytes.extend_from_slice(&[blue, green, red]);
            }
            bytes.resize(bytes.len() + (row - width * 3) as usize, 0);
        }
        bytes
    }

    /// OLE 연결 on a real link: a bitmap linked through Paint's OLE server takes the file's new
    /// content. It starts Paint, so it runs only when JUEONY_OLE_LINK_TEST is set.
    #[test]
    fn a_linked_bitmap_takes_its_files_new_picture() {
        if std::env::var_os("JUEONY_OLE_LINK_TEST").is_none() {
            return;
        }
        let folder = std::env::temp_dir().join(format!("jueony-ole-link-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("linked.bmp");
        std::fs::write(&path, bitmap(0, 0, 255)).unwrap();
        let linked = super::link_file(&path).unwrap();
        assert!(super::link_source(&linked.storage).is_some_and(|source| source.ends_with("linked.bmp")), "a real link");
        std::fs::write(&path, bitmap(255, 0, 0)).unwrap();
        let updated = super::update_link(&linked.storage);
        let _ = std::fs::remove_dir_all(&folder);
        let updated = updated.unwrap().expect("a linked object updates");
        assert_ne!(updated.storage, linked.storage, "the new picture is stored");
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
    fn a_linked_file_keeps_its_link_and_names_its_file() {
        with_file("link", |path| {
            let linked = super::link_file(path).unwrap();
            assert!(linked.link && linked.icon && linked.storage.starts_with(&CFB));
            assert_eq!(super::link_source(&linked.storage).as_deref(), path.to_str(), "the file it opens");
            // An embedded object names no file.
            let embedded = super::embed_file(path, false).unwrap();
            assert!(!embedded.link);
            assert_eq!(super::link_source(&embedded.storage), None);
        });
    }

    #[test]
    fn a_packed_file_is_known_as_a_package_and_a_link_is_not() {
        with_file("package", |path| {
            // A text file has no program that embeds it, so Windows packs it: opening it then must
            // not wait for the program (it never reports back).
            let embedded = super::embed_file(path, false).unwrap();
            assert!(super::stored_class(&embedded.storage).is_some_and(|class| super::is_package(&class)));
            let linked = super::link_file(path).unwrap();
            assert!(super::stored_class(&linked.storage).is_some_and(|class| !super::is_package(&class)));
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
