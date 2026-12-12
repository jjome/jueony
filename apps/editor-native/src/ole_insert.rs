//! OLE 개체 삽입 (Hangul's Ctrl+N,O): Windows' own 개체 삽입 dialog, which Hangul 2024 also shows.
//! The object is created into an in-memory compound file; once saved (OleSave) that storage, with
//! the picture the object keeps for drawing, is what the document embeds.

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::StructuredStorage::{
    CreateILockBytesOnHGlobal, GetHGlobalFromILockBytes, ILockBytes, IPersistStorage, IStorage, StgCreateDocfileOnILockBytes,
};
use windows::Win32::System::Com::{
    ADVF_PRIMEFIRST, DVASPECT_CONTENT, FORMATETC, STATFLAG_NONAME, STATSTG, STGC_DEFAULT, STGM_CREATE, STGM_READWRITE, STGM_SHARE_EXCLUSIVE, STGM_WRITE, TYMED_ENHMF,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_ENHMETAFILE, IOF_CREATEFILEOBJECT, IOF_CREATENEWOBJECT, IOF_DISABLEDISPLAYASICON, IOF_DISABLELINK, IOF_SELECTCREATENEW, IOleCache, IOleObject,
    OLECLOSE_NOSAVE, OLERENDER_DRAW, OLEUI_OK, OLEUIINSERTOBJECTW, OleCreateFromFile, OleDraw, OleInitialize, OleRun, OleSave,
    OleUIInsertObjectW,
};
use windows::core::{GUID, HSTRING, Interface, PWSTR};

/// An embedded OLE object ready for the document: its compound-file storage and its size in HWP
/// units (1/7200 inch).
#[derive(Clone, Debug)]
pub(crate) struct OleEmbedding {
    pub(crate) storage: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The largest size Jueony places an object at; bigger ones shrink to fit, keeping their shape.
const MAX_WIDTH: u32 = 40_000;
const MAX_HEIGHT: u32 = 50_000;

fn new_storage() -> windows::core::Result<(ILockBytes, IStorage)> {
    let bytes = unsafe { CreateILockBytesOnHGlobal(None, true) }?;
    let storage = unsafe { StgCreateDocfileOnILockBytes(&bytes, STGM_CREATE | STGM_READWRITE | STGM_SHARE_EXCLUSIVE, 0) }?;
    Ok((bytes, storage))
}

/// Saves the object into its storage and reads back the storage bytes and the object's size.
fn finish(object: &IOleObject, storage: &IStorage, bytes: &ILockBytes, new: bool) -> windows::core::Result<OleEmbedding> {
    // Keep an EMF picture of the object, which is what a page draws (Hangul and Jueony alike), and
    // let its program fill it in. A new object also gets its first look this way.
    if let Ok(cache) = object.cast::<IOleCache>() {
        let format = FORMATETC {
            cfFormat: CF_ENHMETAFILE.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0 as u32, lindex: -1, tymed: TYMED_ENHMF.0 as u32,
        };
        let _ = unsafe { cache.Cache(&format, ADVF_PRIMEFIRST.0 as u32) };
    }
    let _ = new;
    let _ = unsafe { OleRun(object) };
    let _ = unsafe { object.Update() };
    // HIMETRIC (0.01 mm); a server that cannot say gets Hangul's usual 5 cm × 3 cm.
    let extent = unsafe { object.GetExtent(DVASPECT_CONTENT) }.ok().filter(|size| size.cx > 0 && size.cy > 0);
    let (cx, cy) = extent.map_or((5000, 3000), |size| (size.cx, size.cy));
    let persist: IPersistStorage = object.cast()?;
    unsafe { OleSave(&persist, storage, true) }?;
    unsafe { persist.SaveCompleted(None) }?;
    // The page draws an object by the picture stored with it; some objects (a package made from
    // a file) keep none, so one drawn by the object itself is stored the way OLE stores pictures.
    if let Some(picture) = draw_emf(object, cx, cy) {
        let _ = write_presentation(storage, &picture, cx, cy);
    }
    unsafe { storage.Commit(STGC_DEFAULT.0 as u32) }?;
    let _ = unsafe { object.Close(OLECLOSE_NOSAVE) };
    let mut stat = STATSTG::default();
    unsafe { bytes.Stat(&mut stat, STATFLAG_NONAME.0 as u32) }?;
    let length = usize::try_from(stat.cbSize).map_err(|_| windows::core::Error::from_hresult(windows::Win32::Foundation::E_OUTOFMEMORY))?;
    let global = unsafe { GetHGlobalFromILockBytes(bytes) }?;
    let pointer = unsafe { GlobalLock(global) };
    if pointer.is_null() {
        return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL));
    }
    let data = unsafe { std::slice::from_raw_parts(pointer.cast::<u8>(), length) }.to_vec();
    let _ = unsafe { GlobalUnlock(global) };
    let to_hwp = |himetric: i32| u32::try_from(i64::from(himetric) * 7200 / 2540).unwrap_or(1).max(1);
    let (mut width, mut height) = (to_hwp(cx), to_hwp(cy));
    let scale = (f64::from(MAX_WIDTH) / f64::from(width)).min(f64::from(MAX_HEIGHT) / f64::from(height)).min(1.0);
    if scale < 1.0 {
        width = ((f64::from(width) * scale) as u32).max(1);
        height = ((f64::from(height) * scale) as u32).max(1);
    }
    Ok(OleEmbedding { storage: data, width, height })
}

/// The object drawn by itself into an enhanced metafile of `cx`×`cy` HIMETRIC.
fn draw_emf(object: &IOleObject, cx: i32, cy: i32) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{CloseEnhMetaFile, CreateEnhMetaFileW, DeleteEnhMetaFile, GetEnhMetaFileBits};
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
    let size = unsafe { GetEnhMetaFileBits(picture, None) } as usize;
    let mut bytes = vec![0_u8; size];
    let copied = size > 0 && unsafe { GetEnhMetaFileBits(picture, Some(&mut bytes)) } as usize == size;
    let _ = unsafe { DeleteEnhMetaFile(Some(picture)) };
    (drawn && copied).then_some(bytes)
}

/// An OLE presentation stream (`OlePres000`) holding `picture`, an EMF of `cx`×`cy` HIMETRIC.
fn write_presentation(storage: &IStorage, picture: &[u8], cx: i32, cy: i32) -> windows::core::Result<()> {
    let mut stream = Vec::with_capacity(picture.len() + 40);
    for value in [u32::MAX, 14, 4, 1, u32::MAX, 2, 0, cx as u32, cy as u32, picture.len() as u32] {
        stream.extend_from_slice(&value.to_le_bytes());
    }
    stream.extend_from_slice(picture);
    let name: Vec<u16> = "{2}OlePres000".encode_utf16().chain([0]).collect();
    let target = unsafe { storage.CreateStream(windows::core::PCWSTR(name.as_ptr()), STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE, 0, 0) }?;
    unsafe { target.Write(stream.as_ptr().cast(), stream.len() as u32, None) }.ok()
}

/// 개체 삽입: Windows' dialog (새로 만들기 or 파일로부터 만들기); `None` when cancelled.
pub(crate) fn choose(owner: HWND) -> Result<Option<OleEmbedding>, String> {
    let _ = unsafe { OleInitialize(None) };
    let (bytes, storage) = new_storage().map_err(|error| error.message())?;
    let mut file = [0_u16; 260];
    let mut object: *mut c_void = std::ptr::null_mut();
    let mut request = OLEUIINSERTOBJECTW {
        cbStruct: size_of::<OLEUIINSERTOBJECTW>() as u32,
        dwFlags: IOF_SELECTCREATENEW | IOF_CREATENEWOBJECT | IOF_CREATEFILEOBJECT | IOF_DISABLELINK | IOF_DISABLEDISPLAYASICON,
        hWndOwner: owner,
        lpszFile: PWSTR(file.as_mut_ptr()),
        cchFile: file.len() as u32,
        iid: IOleObject::IID,
        oleRender: OLERENDER_DRAW.0 as u32,
        lpIStorage: ManuallyDrop::new(Some(storage.clone())),
        ppvObj: &mut object,
        ..Default::default()
    };
    let result = unsafe { OleUIInsertObjectW(&request) };
    let new = request.dwFlags.0 & IOF_SELECTCREATENEW.0 != 0;
    unsafe { ManuallyDrop::drop(&mut request.lpIStorage) };
    if result != OLEUI_OK || object.is_null() {
        return if result == OLEUI_OK || result == 2 { Ok(None) } else { Err(format!("개체 삽입 창 오류 {result}")) };
    }
    let object = unsafe { IOleObject::from_raw(object) };
    finish(&object, &storage, &bytes, new).map(Some).map_err(|error| error.message())
}

/// 파일로부터 만들기 without the dialog: the file at `path` embedded as an OLE object.
pub(crate) fn embed_file(path: &std::path::Path) -> Result<OleEmbedding, String> {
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
    finish(&object, &storage, &bytes, false).map_err(|error| error.message())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_becomes_an_embedded_object_with_a_compound_storage() {
        let folder = std::env::temp_dir().join(format!("jueony-ole-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("embedded.txt");
        std::fs::write(&path, "개체로 넣을 글").unwrap();
        let embedded = super::embed_file(&path);
        let _ = std::fs::remove_dir_all(&folder);
        let embedded = embedded.unwrap();
        assert!(embedded.storage.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]), "a compound file");
        assert!(embedded.width > 0 && embedded.height > 0);
    }
}
