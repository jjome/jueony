use std::os::windows::ffi::OsStringExt;
use std::{cell::{Cell, RefCell}, fmt, path::{Path, PathBuf}};

use jueony_editor_native::{
    DocumentFormat, DocumentSourceLocation, open,
    pdf_reference::PopplerPdfExtractor,
    temporary_references::{ExcelCitation, ExcelOriginal, ExcelReference, MixedReferenceCitation, TemporaryReferenceError, TemporaryReferences},
    reference_index::{Citation, ReferenceError, MAX_MATCHES},
    reference_open_snapshot::{OpenReferencePair, OpenReferenceSnapshot},
    workspaces::{FolderEntry, FolderEntryKind, FolderId, FolderRelativePath, LinkedFileIdentity, LinkedFolderError, LinkedOriginal, WorkspaceId, WorkspaceStore},
};
use sha2::{Digest, Sha256};

pub(crate) use crate::reference_approval::{SelectedReference, SelectedWorkspaceCitation};
use crate::reference_approval::{OpenPairCitation, OpenPairDisk};

#[path = "reference_office_selection.rs"]
mod office;
#[path = "reference_native_selection.rs"]
mod native;
#[path = "reference_linked_file_selection.rs"]
mod linked_file;
use jueony_editor_native::workspaces::LinkedFileId;
use native::worker::{
    FileStamp, MAX_AUTO_SOURCES, MixedSearch, SelectionStamp, PendingProbe, PendingSearch,
    PendingWatch, PreparedSearch, WatchUpdate,
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETSEL},
            Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT,
                DialogBoxIndirectParamW, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
                ES_READONLY, ES_WANTRETURN, EndDialog, GetDlgItem, GetWindowLongPtrW,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK,
                LBN_DBLCLK, LBN_SELCHANGE, LBS_EXTENDEDSEL, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_GETSEL,
                LB_RESETCONTENT, LB_SETCURSEL, LB_SETSEL, SendMessageW, SetDlgItemTextW, SetTimer, KillTimer, SetWindowLongPtrW,
                WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DROPFILES, WM_INITDIALOG, WM_TIMER, WS_BORDER,
                WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{Error, PCWSTR},
};

const CANCEL: u16 = IDCANCEL.0 as u16;
const CHOOSE: u16 = IDOK.0 as u16;
const STATUS: u16 = 100;
const WORKSPACE: u16 = 101;
const ROOTS: u16 = 102;
const FILES: u16 = 103;
const FOLDER_PATH: u16 = 104;
const PARENT: u16 = 105;
const OPEN_FOLDER: u16 = 106;
const REFRESH_FOLDER: u16 = 119;
const QUERY: u16 = 107;
const SEARCH: u16 = 108;
const SEARCH_QUESTION: u16 = 115;
const REFRESH: u16 = 116;
const OPEN_ORIGINAL: u16 = 117;
const OPEN_ORIGINAL_TAB: u16 = 120;
const EXCERPT_LABEL: u16 = 118;
const MATCHES: u16 = 109;
const EXCERPT: u16 = 110;
const SOURCE: u16 = 111;
const INSUFFICIENT: u16 = 112;
const ATTACH: u16 = 113;
const PASTE_FILE: u16 = 114;
const FAILED: isize = 3;
const MAX_QUERY_BYTES: usize = 4 * 1024;
const SEARCH_COMPLETION_TIMER: usize = 1;
const AUTO_REFRESH_TIMER: usize = 2;
const AUTO_REFRESH_INTERVAL_MS: u32 = 5_000;
const WATCH_HINT_TIMER: usize = 3;
const WATCH_HINT_INTERVAL_MS: u32 = 100;
const DIALOG_STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((2 * size_of::<isize>()) as i32);

#[derive(Debug)]
pub(crate) enum ReferenceSelectionDialogError {
    InvalidOwner,
    NoWorkspace,
    InsufficientEvidence,
    WrongFormat,
    Ocr(String),
    Reference(ReferenceError),
    Temporary(TemporaryReferenceError),
    Picker(Box<dyn std::error::Error>),
    Windows(Error),
}

impl fmt::Display for ReferenceSelectionDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOwner | Self::Windows(_) => output.write_str("참고 자료 선택 창을 열 수 없습니다."),
            Self::NoWorkspace => output.write_str("참고 자료를 검색할 업무를 먼저 선택하세요."),
            Self::InsufficientEvidence => output.write_str("자료 부족으로 인용을 선택하지 않았습니다. AI 요청을 보내지 않았습니다."),
            Self::WrongFormat => output.write_str("선택한 파일의 확장자와 참고 자료 형식을 확인하세요."),
            Self::Ocr(error) => write!(output, "PDF OCR: {error}"),
            Self::Reference(error) => write!(output, "{error}"),
            Self::Temporary(error) => write!(output, "{error}"),
            Self::Picker(error) => write!(output, "{error}"),
        }
    }
}

impl std::error::Error for ReferenceSelectionDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Reference(error) => Some(error),
            Self::Windows(error) => Some(error),
            _ => None,
        }
    }
}

/// The caller supplies the current workspace snapshot and permission-preserving linked file reader.
pub(crate) fn select_workspace_citation(
    owner: HWND,
    store: &mut WorkspaceStore,
    pdf: Option<&PopplerPdfExtractor>,
    load_file: impl Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath) -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError>,
    pick_file: impl FnOnce(HWND) -> Result<Option<PathBuf>, Box<dyn std::error::Error>>,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    select_workspace_citation_with_open_tab(owner, store, pdf, load_file, pick_file, None)
}

type OpenTabCapture<'a> = dyn Fn(
    &mut WorkspaceStore, WorkspaceId, u64, FolderId, &FolderRelativePath,
) -> std::io::Result<Option<OpenReferenceSnapshot>> + 'a;
type OpenSetVerify<'a> = dyn Fn(
    &mut WorkspaceStore, &OpenReferenceSnapshot, WorkspaceId, FolderId, &[FolderRelativePath],
) -> std::io::Result<()> + 'a;

pub(crate) struct OpenTabAccess<'a> {
    pub(crate) open_original: &'a dyn Fn(
        jueony_editor_native::workspaces::OpenedLinkedOriginal, LinkedOriginal, PathBuf,
    ) -> Result<(), String>,
    pub(crate) capture: &'a OpenTabCapture<'a>,
    pub(crate) verify_set: Option<&'a OpenSetVerify<'a>>,
    pub(crate) capture_pair: &'a OpenPairCapture<'a>,
    pub(crate) verify_pair: &'a OpenPairVerify<'a>,
    pub(crate) verify_disk: &'a OpenPairDiskVerify<'a>,
}

type OpenPairCapture<'a> = dyn Fn(
    &mut WorkspaceStore, WorkspaceId, u64, FolderId, &[FolderRelativePath],
) -> std::io::Result<Option<(OpenReferencePair, Option<usize>)>> + 'a;
type OpenPairVerify<'a> = dyn Fn(&mut WorkspaceStore, &OpenReferencePair)
    -> std::io::Result<[jueony_editor_native::workspaces::LinkedDocumentHold; 2]> + 'a;
type OpenPairDiskVerify<'a> = dyn Fn(&mut WorkspaceStore, &OpenPairDisk)
    -> std::io::Result<jueony_editor_native::workspaces::LinkedDocumentHold> + 'a;

pub(crate) fn select_workspace_citation_with_open_tab(
    owner: HWND,
    store: &mut WorkspaceStore,
    pdf: Option<&PopplerPdfExtractor>,
    load_file: impl Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath) -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError>,
    pick_file: impl FnOnce(HWND) -> Result<Option<PathBuf>, Box<dyn std::error::Error>>,
    access: Option<&OpenTabAccess<'_>>,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::*;

    validate_owner(owner)?;
    let snapshot = store.state();
    let workspace = snapshot.active_workspace().and_then(|id| snapshot.workspace(id)).ok_or(NoWorkspace)?;
    let workspace = workspace.id();
    let revision = snapshot.revision();
    let browser = DialogState::new(Stage::Browse(Browser {
        store,
        workspace,
        native_only: false,
        pdf: pdf.is_some(),
        roots: snapshot.workspace(workspace).ok_or(NoWorkspace)?.linked_folders().iter().map(|root| root.id()).collect(),
        files: snapshot.workspace(workspace).ok_or(NoWorkspace)?.linked_reference_files().iter()
            .filter(|file| path_format(file.path()).is_some() || is_excel(file.path()) || is_pdf(file.path()))
            .map(|file| file.id()).collect(),
        selected_file: Cell::new(None),
        registered_rows: RefCell::new(Vec::new()),
        selected_registered: RefCell::new(Vec::new()),
        cursor: RefCell::new(None),
        selected: RefCell::new(None),
        attach: Cell::new(false),
        supplied_file: RefCell::new(None),
    }));
    if !run_dialog(owner, &browser, "연결된 참고 문서 선택", 289, &BROWSER_CONTROLS)? {
        return Ok(None);
    }
    let Stage::Browse(browser) = browser.stage else { unreachable!() };
    if let Some(path) = browser.supplied_file.into_inner() {
        return select_temporary(owner, store, &path, revision);
    }
    if browser.attach.get() {
        let Some(path) = pick_file(owner).map_err(ReferenceSelectionDialogError::Picker)? else {
            return Ok(None);
        };
        return select_temporary(owner, store, &path, revision);
    }
    if let Some(id) = browser.selected_file.get() {
        let file = store.state().workspace(workspace).and_then(|scope| scope.linked_reference_files().iter()
            .find(|file| file.id() == id)).ok_or(WrongFormat)?;
        if is_pdf(file.path()) {
            return office::select_registered_pdf_ocr(owner, store, revision, id);
        }
        if is_excel(file.path()) {
            return office::select_registered_excel(owner, store, workspace, revision, id);
        }
        return linked_file::select(owner, store, workspace, revision, &browser.selected_registered.into_inner());
    }
    let (folder, paths) = browser.selected.into_inner().ok_or_else(|| Windows(display_error()))?;
    if let Some(access) = access
        && (2..=3).contains(&paths.len())
        && paths.iter().all(|path| path_format(path.as_path()).is_some())
        && let Some((pair, disk_position)) = (access.capture_pair)(store, workspace, revision, folder, &paths)
            .map_err(|error| Windows(Error::new(E_FAIL, error.to_string())))?
    {
        if let Some(position) = disk_position {
            let disk = |store: &WorkspaceStore| {
                native::NativeSources::new(store, workspace, revision, folder, vec![paths[position].clone()])
                    .map_err(|error| error.to_string())
            };
            return select_dirty_pair_with_disk(owner, store, pair, access, position, &disk);
        }
        return select_dirty_pair(owner, store, pair, access.verify_pair);
    }
    if let Some(access) = access
        && let [path] = paths.as_slice()
        && let Some(snapshot) = (access.capture)(store, workspace, revision, folder, path)
            .map_err(|error| Windows(Error::new(E_FAIL, error.to_string())))?
    {
        let find = |query: &str, _| {
            let matches = snapshot.find(query).map_err(|error| error.to_string())?;
            let rows = matches.citations.into_iter().map(|citation| {
                let label = format!("열린 문서 · {}", source_location(citation.location()));
                (label, SearchCitation::Native(citation))
            }).collect();
            Ok((rows, matches.has_more, 0))
        };
        let preview = |hit: &SearchCitation| match hit {
            SearchCitation::Native(citation) => snapshot.preview(citation).map(str::to_owned).map_err(|error| error.to_string()),
            SearchCitation::Office(_) => Err(WrongFormat.to_string()),
        };
        return match search_citation(owner, 1, false, false, Some(&find), &preview, None, None)? {
            Some(SearchCitation::Native(citation)) => snapshot.select(citation).map(SelectedReference::OpenTab)
                .map(Some).map_err(|error| Windows(Error::new(E_FAIL, error.to_string()))),
            Some(SearchCitation::Office(_)) => Err(WrongFormat),
            None => Ok(None),
        };
    }
    if let Some(access) = access
        && let Some(verify) = access.verify_set
        && (2..=native::MAX_NATIVE_SOURCES).contains(&paths.len())
        && paths.iter().all(|path| path_format(path.as_path()).is_some())
    {
        let mut opened = None;
        let mut closed = Vec::with_capacity(paths.len());
        for (position, path) in paths.iter().enumerate() {
            match (access.capture)(store, workspace, revision, folder, path)
                .map_err(|error| Windows(Error::new(E_FAIL, error.to_string())))?
            {
                None => closed.push(path.clone()),
                Some(snapshot) if opened.is_none() => opened = Some((position, snapshot)),
                Some(_) => return Err(Windows(Error::new(E_FAIL, "같은 열린 문서가 두 번 선택됐습니다."))),
            }
        }
        if let Some((open_position, snapshot)) = opened {
            let disk = |store: &WorkspaceStore| {
                native::NativeSources::new(store, workspace, revision, folder, closed.clone())
                    .map_err(|error| error.to_string())
            };
            let verify = |store: &mut WorkspaceStore, snapshot: &OpenReferenceSnapshot| {
                verify(store, snapshot, workspace, folder, &closed).map_err(|error| error.to_string())
            };
            return select_open_set(owner, store, snapshot, &disk, paths.len(), open_position, &load_file, &verify);
        }
    }
    if paths.iter().all(|path| is_office(path.as_path())) {
        return office::select(owner, store, folder, paths, pdf, revision);
    }
    if paths.iter().any(|path| path_format(path.as_path()).is_none())
        && !supported_mixed_selection(paths.iter().map(|path| path.as_path()))
    {
        return Err(WrongFormat);
    }
    let count = paths.len();
    let (paths, excel): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| path_format(path.as_path()).is_some());
    let mixed = !excel.is_empty();
    let sources = RefCell::new(Some(native::NativeSources::new(store, workspace, revision, folder, paths.clone()).map_err(Reference)?));
    let office = RefCell::new(None);
    let profile = store.directory().to_owned();
    let watch_paths: Vec<_> = paths.iter().chain(&excel).cloned().collect();
    let watch_parent = watch_paths.first().and_then(|path| path.as_path().parent());
    let same_watch_parent = watch_parent.is_some()
        && watch_paths.iter().all(|path| path.as_path().parent() == watch_parent);
    let watch_start = |generation| {
        PendingWatch::start(profile.clone(), workspace, revision, folder, watch_paths.clone(), generation)
    };
    let store = RefCell::new(store);
    let start = |generation, query, question, stable| {
        let mut slot = sources.borrow_mut();
        let sources = match slot.take() {
            Some(sources) => sources,
            None => native::NativeSources::new(&store.borrow(), workspace, revision, folder, paths.clone())
                .map_err(|error| error.to_string())?,
        };
        if mixed {
            let excel = MixedSearch { paths: excel.clone(), cached: office.borrow_mut().take() };
            PendingSearch::start_with_excel(sources, generation, query, question, stable,
                WorkspaceStore::read_linked_original_snapshot, Some(excel))
        } else {
            PendingSearch::start(sources, generation, query, question, stable, WorkspaceStore::read_linked_original_snapshot)
        }
    };
    let probe = || {
        let mut slot = sources.borrow_mut();
        if slot.is_none() {
            *slot = Some(native::NativeSources::new(&store.borrow(), workspace, revision, folder, paths.clone())
                .map_err(|error| error.to_string())?);
        }
        let sources = slot.as_ref().unwrap();
        if let [path] = excel.as_slice() {
            let stamp = office.borrow().as_ref().and_then(office::Sources::workbook_fingerprint)
                .ok_or("참고 자료를 다시 검색하세요.")?;
            PendingProbe::start_with_workbook(sources, Some((path, FileStamp::from_fingerprint(stamp))))
        } else {
            PendingProbe::start(sources)
        }
    };
    let verify_scope = || sources.borrow().as_ref().ok_or("참고 자료를 다시 검색하세요.")?
        .check_scope(&mut store.borrow_mut());
    let finish = |mut completion: PreparedSearch, generation, publish: &mut dyn FnMut(SearchOutput) -> windows::core::Result<()>| {
        let excel = completion.mixed.take();
        let (current, matches, hold) = completion.confirm(&mut store.borrow_mut(), generation)?;
        let (mut rows, mut more, unavailable) = native_rows(&current, matches)?;
        if let Some(excel) = excel {
            rows.extend(excel.rows);
            more |= excel.more;
            office.replace(Some(excel.sources));
        }
        sources.replace(Some(current));
        let result = publish((rows, more, unavailable)).map_err(|error| error.to_string());
        drop(hold);
        result
    };
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Native(citation) => sources.borrow().as_ref().ok_or("참고 자료를 다시 검색하세요.")?
            .preview(&mut store.borrow_mut(), &load_file, citation),
        SearchCitation::Office(hit) => office.borrow().as_ref().ok_or_else(|| WrongFormat.to_string())?
            .preview(&mut store.borrow_mut(), hit).map_err(|error| error.to_string()),
    };
    let bind_original = |hit: &SearchCitation| match hit {
        SearchCitation::Native(citation) => sources.borrow().as_ref().ok_or("참고 자료를 다시 검색하세요.")?
            .bind_original(&mut store.borrow_mut(), citation)
            .map(OriginalBinding::Native),
        SearchCitation::Office(hit) => office.borrow().as_ref().ok_or_else(|| WrongFormat.to_string())?
            .bind_original(&mut store.borrow_mut(), hit),
    };
    let open_original = |binding: &OriginalBinding| match binding {
        OriginalBinding::Native(binding) => original_source_text(binding, &mut store.borrow_mut()),
        OriginalBinding::Excel(binding) => binding.open(&mut store.borrow_mut()).map(str::to_owned),
        OriginalBinding::LinkedFile(_) => Err(WrongFormat.to_string()),
    };
    let pending_tab = RefCell::new(None);
    let original = OriginalActions {
        bind: &bind_original, open: &open_original,
        pending_tab: access.map(|_| &pending_tab),
    };
    let mut background = BackgroundSearch::new(&start, &finish);
    if excel.len() <= 1 && count <= MAX_AUTO_SOURCES {
        let mut auto = AutoRefresh::new(&probe, &verify_scope);
        auto.required_workbook = mixed.then_some(paths.len());
        if same_watch_parent { auto.watch_start = Some(&watch_start); }
        background.auto = Some(auto);
    }
    let citation = match search_citation(owner, count, !mixed, true, None, &preview, Some(original), Some(background))? {
        Some(SearchCitation::Native(citation)) => citation,
        Some(SearchCitation::Office(hit)) => return office.into_inner().ok_or(WrongFormat)?.selected(hit)
            .map(Some).map_err(ReferenceSelectionDialogError::Temporary),
        None => {
            if let (Some(access), Some(binding)) = (access, pending_tab.into_inner()) {
                let fail = |message: String| Windows(Error::new(E_FAIL, message));
                let snapshot = binding.open(&mut store.borrow_mut()).map_err(|error| fail(error.to_string()))?;
                let profile = store.borrow().directory().to_owned();
                (access.open_original)(snapshot, binding, profile).map_err(fail)?;
            }
            return Ok(None);
        }
    };
    let selected = sources.into_inner().ok_or_else(|| Windows(display_error()))?.into_selection(citation)
        .map_err(|error| Windows(Error::new(E_FAIL, error)))?;
    Ok(Some(SelectedReference::Native(selected)))
}

fn supported_mixed_selection<'a>(mut paths: impl Iterator<Item = &'a Path>) -> bool {
    paths.try_fold(0, |count, path| {
        (count < 64 && (path_format(path).is_some() || is_excel(path))).then_some(count + 1)
    }).is_some()
}

fn select_dirty_pair(
    owner: HWND, store: &mut WorkspaceStore, pair: OpenReferencePair, verify: &OpenPairVerify<'_>,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Windows, WrongFormat};
    let store = RefCell::new(store);
    let find = |query: &str, _| {
        let _holds = verify(&mut store.borrow_mut(), &pair).map_err(|error| error.to_string())?;
        let mut rows = Vec::new();
        let mut more = false;
        for (active, source) in pair.ordered_sources() {
            let matches = source.find(query).map_err(|error| error.to_string())?;
            more |= matches.has_more;
            let label = if active { "활성 열린 문서" } else { "비활성 열린 문서" };
            rows.extend(matches.citations.into_iter().map(|citation| (
                format!("{label} · {} · {}", display_path(source.relative_path().as_path()), citation_location(&citation)),
                SearchCitation::Native(citation),
            )));
        }
        more |= rows.len() > MAX_MATCHES;
        rows.truncate(MAX_MATCHES);
        Ok((rows, more, 0))
    };
    let preview = |hit: &SearchCitation| {
        let SearchCitation::Native(citation) = hit else { return Err(WrongFormat.to_string()) };
        let _holds = verify(&mut store.borrow_mut(), &pair).map_err(|error| error.to_string())?;
        pair.preview(citation).map(str::to_owned).map_err(|error| error.to_string())
    };
    match search_citation(owner, 2, false, false, Some(&find), &preview, None, None)? {
        Some(SearchCitation::Native(citation)) => {
            let _holds = verify(&mut store.borrow_mut(), &pair)
                .map_err(|error| Windows(Error::new(E_FAIL, error.to_string())))?;
            pair.preview(&citation).map_err(|error| Windows(Error::new(E_FAIL, error.to_string())))?;
            Ok(Some(SelectedReference::OpenPair { pair, selection: OpenPairCitation::Live(citation), companion: None }))
        }
        Some(SearchCitation::Office(_)) => Err(WrongFormat),
        None => Ok(None),
    }
}

fn select_dirty_pair_with_disk(
    owner: HWND, store: &mut WorkspaceStore, pair: OpenReferencePair, access: &OpenTabAccess<'_>,
    disk_position: usize, disk: &dyn Fn(&WorkspaceStore) -> Result<native::NativeSources, String>,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Windows, WrongFormat};
    let error = |message: String| Windows(Error::new(E_FAIL, message));
    let store = RefCell::new(store);
    let closed = RefCell::new(None::<native::NativeSources>);
    let pending_live = RefCell::new(None);
    let start = |generation, query: String, _, stable| {
        let hits = pair.ordered_sources().map(|(_, source)| source.find(&query).map_err(|error| error.to_string()));
        let [first, second] = hits;
        let live = [first?, second?];
        let sources = match closed.borrow_mut().take() {
            Some(sources) => sources,
            None => disk(&store.borrow())?,
        };
        let pending = PendingSearch::start(sources, generation, query, false, stable,
            WorkspaceStore::read_linked_original_snapshot)?;
        pending_live.replace(Some((generation, live)));
        Ok(pending)
    };
    let finish = |completion: PreparedSearch, generation, publish: &mut dyn FnMut(SearchOutput) -> windows::core::Result<()>| {
        let (stored, disk_matches, _holds) = completion.confirm(&mut store.borrow_mut(), generation)?;
        let companion = stored.sole_disk_reference()?;
        if pair.ordered_sources().iter().any(|(_, source)| source.original_identity() == companion.identity) {
            return Err("같은 원본 파일은 두 번 선택할 수 없습니다.".into());
        }
        let _live_holds = (access.verify_pair)(&mut store.borrow_mut(), &pair).map_err(|error| error.to_string())?;
        let _disk_hold = (access.verify_disk)(&mut store.borrow_mut(), &companion).map_err(|error| error.to_string())?;
        let (_, live) = pending_live.take().filter(|(seen, _)| *seen == generation)
            .ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        let (mut disk_rows, disk_more, unavailable) = native_rows(&stored, disk_matches)?;
        for (label, _) in &mut disk_rows { *label = format!("저장 문서 · {label}"); }
        let mut rows = Vec::new();
        let mut more = disk_more;
        for (position, ((active, source), matches)) in pair.ordered_sources().into_iter().zip(live).enumerate() {
            if position == disk_position { rows.append(&mut disk_rows); }
            let label = if active { "활성 열린 문서" } else { "비활성 열린 문서" };
            more |= matches.has_more;
            rows.extend(matches.citations.into_iter().map(|citation| (
                format!("{label} · {} · {}", display_path(source.relative_path().as_path()), citation_location(&citation)),
                SearchCitation::Native(citation),
            )));
        }
        rows.append(&mut disk_rows);
        more |= rows.len() > MAX_MATCHES;
        rows.truncate(MAX_MATCHES);
        closed.replace(Some(stored));
        publish((rows, more, unavailable)).map_err(|error| error.to_string())
    };
    let preview = |hit: &SearchCitation| {
        let SearchCitation::Native(citation) = hit else { return Err(WrongFormat.to_string()) };
        let _live_holds = (access.verify_pair)(&mut store.borrow_mut(), &pair).map_err(|error| error.to_string())?;
        let slot = closed.borrow();
        let sources = slot.as_ref().ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        let _disk_hold = (access.verify_disk)(&mut store.borrow_mut(), &sources.sole_disk_reference()?)
            .map_err(|error| error.to_string())?;
        match pair.preview(citation) {
            Ok(text) => Ok(text.to_owned()),
            Err(_) => sources.read(citation).map(|(_, text)| text.to_owned()),
        }
    };
    let background = BackgroundSearch::new(&start, &finish);
    match search_citation(owner, 3, false, true, None, &preview, None, Some(background))? {
        Some(SearchCitation::Native(citation)) => {
            let sources = closed.into_inner().ok_or(WrongFormat)?;
            let companion = sources.sole_disk_reference().map_err(error)?;
            let _live_holds = (access.verify_pair)(&mut store.borrow_mut(), &pair)
                .map_err(|err| error(err.to_string()))?;
            let _disk_hold = (access.verify_disk)(&mut store.borrow_mut(), &companion)
                .map_err(|err| error(err.to_string()))?;
            let selection = if pair.preview(&citation).is_ok() { OpenPairCitation::Live(citation) }
                else { OpenPairCitation::Disk(sources.into_selection(citation).map_err(error)?) };
            Ok(Some(SelectedReference::OpenPair { pair, selection, companion: Some(companion) }))
        }
        Some(SearchCitation::Office(_)) => Err(WrongFormat),
        None => Ok(None),
    }
}

fn select_open_set(
    owner: HWND,
    store: &mut WorkspaceStore,
    opened: OpenReferenceSnapshot,
    disk: &dyn Fn(&WorkspaceStore) -> Result<native::NativeSources, String>,
    count: usize,
    open_position: usize,
    load_file: &dyn Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath)
        -> Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError>,
    verify: &dyn Fn(&mut WorkspaceStore, &OpenReferenceSnapshot) -> Result<(), String>,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Windows, WrongFormat};
    let error = |message: String| Windows(Error::new(E_FAIL, message));
    verify(store, &opened).map_err(error)?;
    let store = RefCell::new(store);
    let closed = RefCell::new(None::<native::NativeSources>);
    let live_results = RefCell::new(None);
    let start = |generation, query: String, _, stable| {
        let live = opened.find(&query).map_err(|error| error.to_string())?;
        let sources = match closed.borrow_mut().take() {
            Some(sources) => sources,
            None => disk(&store.borrow())?,
        };
        let pending = PendingSearch::start(sources, generation, query, false, stable,
            WorkspaceStore::read_linked_original_snapshot)?;
        live_results.replace(Some((generation, live)));
        Ok(pending)
    };
    let finish = |completion: PreparedSearch, generation, publish: &mut dyn FnMut(SearchOutput) -> windows::core::Result<()>| {
        let (stored, matches, _hold) = completion.confirm(&mut store.borrow_mut(), generation)?;
        if stored.has_aliased_file(opened.original_identity()) {
            return Err("같은 원본 파일은 두 번 선택할 수 없습니다.".into());
        }
        verify(&mut store.borrow_mut(), &opened)?;
        let (_, live) = live_results.take().filter(|(current, _)| *current == generation)
            .ok_or_else(|| ReferenceError::StaleCitation.to_string())?;
        let mut insert_at = matches.citations.len();
        for (row, citation) in matches.citations.iter().enumerate() {
            if stored.selection_position(citation)? >= open_position {
                insert_at = row;
                break;
            }
        }
        let (mut rows, disk_more, unavailable) = native_rows(&stored, matches)?;
        for (label, _) in &mut rows {
            *label = format!("저장 문서 · {label}");
        }
        let open_rows = live.citations.into_iter().map(|citation| (
            format!("열린 문서 · {}", citation_location(&citation)),
            SearchCitation::Native(citation),
        ));
        rows.splice(insert_at..insert_at, open_rows);
        let more = live.has_more || disk_more || rows.len() > MAX_MATCHES;
        rows.truncate(MAX_MATCHES);
        closed.replace(Some(stored));
        publish((rows, more, unavailable)).map_err(|error| error.to_string())
    };
    let preview = |hit: &SearchCitation| {
        let SearchCitation::Native(citation) = hit else { return Err(WrongFormat.to_string()) };
        verify(&mut store.borrow_mut(), &opened)?;
        if let Ok(text) = opened.preview(citation) {
            return Ok(text.to_owned());
        }
        closed.borrow().as_ref().ok_or_else(|| ReferenceError::StaleCitation.to_string())?
            .preview(&mut store.borrow_mut(), load_file, citation)
    };
    let background = BackgroundSearch::new(&start, &finish);
    match search_citation(owner, count, false, true, None, &preview, None, Some(background))? {
        Some(SearchCitation::Native(citation)) => {
            verify(&mut store.borrow_mut(), &opened).map_err(error)?;
            if opened.preview(&citation).is_ok() {
                return opened.select(citation).map(SelectedReference::OpenTab).map(Some)
                    .map_err(|failure| error(failure.to_string()));
            }
            let source = closed.into_inner().ok_or(WrongFormat)?.into_selection(citation).map_err(error)?;
            Ok(Some(SelectedReference::ClosedWithOpenTab { source, opened }))
        }
        Some(SearchCitation::Office(_)) => Err(WrongFormat),
        None => Ok(None),
    }
}

fn native_rows(
    sources: &native::NativeSources, matches: jueony_editor_native::reference_index::ReferenceMatches,
) -> Result<SearchOutput, String> {
    let rows = matches.citations.into_iter().map(|citation| {
        let (label, _) = sources.read(&citation)?;
        let row = format!("{} · {}", visible_text(label), citation_location(&citation));
        Ok((row, SearchCitation::Native(citation)))
    }).collect::<Result<Vec<_>, String>>()?;
    Ok((rows, matches.has_more, sources.unavailable_count()))
}

fn select_temporary(
    owner: HWND, store: &mut WorkspaceStore, path: &Path, revision: u64,
) -> Result<Option<SelectedReference>, ReferenceSelectionDialogError> {
    use ReferenceSelectionDialogError::{Temporary, WrongFormat};
    if !is_temporary_file(path) {
        return Err(WrongFormat);
    }
    let mut references = TemporaryReferences::new(store).map_err(Temporary)?;
    if store.state().revision() != revision {
        return Err(Temporary(TemporaryReferenceError::WrongChat));
    }
    let id = references.attach(store, path).map_err(Temporary)?;
    let store = RefCell::new(store);
    let find = |query: &str, question| {
        let mut active = store.borrow_mut();
        let matches = if question { references.find_question(&mut active, &[id], query) }
            else { references.find(&mut active, &[id], query) }.map_err(|error| error.to_string())?;
        let label = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let rows = matches.citations.into_iter().map(|citation| {
            let row = format!("{} · {}", visible_text(label), citation_location(&citation));
            (row, SearchCitation::Native(citation))
        }).collect();
        Ok((rows, matches.has_more, 0))
    };
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Native(citation) => references.read_citation(&mut store.borrow_mut(), citation)
            .map(|(_, excerpt)| excerpt.to_owned()).map_err(|error| error.to_string()),
        _ => Err(WrongFormat.to_string()),
    };
    match search_citation(owner, 1, true, false, Some(&find), &preview, None, None)? {
        Some(SearchCitation::Native(citation)) => Ok(Some(SelectedReference::Temporary { references, citation, revision })),
        Some(_) => Err(WrongFormat),
        None => Ok(None),
    }
}

fn search_citation(
    owner: HWND, count: usize, questions: bool, refresh: bool, find: Option<&SearchQuery<'_>>, preview: &SearchPreview<'_>,
    original: Option<OriginalActions<'_>>, background: Option<BackgroundSearch<'_>>,
) -> Result<Option<SearchCitation>, ReferenceSelectionDialogError> {
    let can_open_original = original.is_some();
    let can_open_tab = can_open_original;
    let search = DialogState::new(Stage::Search(Search {
        count, questions, refresh, last_mode: Cell::new(None), find, preview, results: RefCell::new(None), selected: RefCell::new(None),
        insufficient: Cell::new(false), original, background, bound_original: RefCell::new(None),
    }));
    let controls: Vec<_> = SEARCH_CONTROLS.into_iter()
        .filter(|control| (questions || control.0 != SEARCH_QUESTION) && (refresh || control.0 != REFRESH)
            && (can_open_original || control.0 != OPEN_ORIGINAL)
            && (can_open_tab || control.0 != OPEN_ORIGINAL_TAB)).collect();
    let height = if can_open_tab { 316 } else { 296 };
    if !run_dialog(owner, &search, "참고 자료 인용문 선택", height, &controls)? {
        return Ok(None);
    }
    let Stage::Search(search) = search.stage else { unreachable!() };
    if search.insufficient.get() {
        return Err(ReferenceSelectionDialogError::InsufficientEvidence);
    }
    search.selected.into_inner().map(Some)
        .ok_or_else(|| ReferenceSelectionDialogError::Windows(display_error()))
}

fn is_pdf(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

fn is_excel(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"))
}

fn is_word(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("docx"))
}

fn is_office(path: &Path) -> bool {
    is_pdf(path) || is_word(path) || is_excel(path)
}

fn path_format(path: &Path) -> Option<DocumentFormat> {
    let extension = path.extension()?.to_str()?;
    if extension.eq_ignore_ascii_case("hwp") {
        Some(DocumentFormat::Hwp)
    } else if extension.eq_ignore_ascii_case("hwpx") {
        Some(DocumentFormat::Hwpx)
    } else {
        None
    }
}

fn bytes_format(bytes: &[u8]) -> Option<DocumentFormat> {
    if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
        Some(DocumentFormat::Hwp)
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some(DocumentFormat::Hwpx)
    } else {
        None
    }
}

fn is_temporary_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext|
        ["hwp", "hwpx", "txt", "md"].iter().any(|format| ext.eq_ignore_ascii_case(format)))
}

fn single_drop_file(drop: HDROP) -> Option<PathBuf> {
    if unsafe { DragQueryFileW(drop, u32::MAX, None) } != 1 {
        return None;
    }
    let length = unsafe { DragQueryFileW(drop, 0, None) } as usize;
    if !(1..=32_767).contains(&length) {
        return None;
    }
    let mut units = vec![0; length + 1];
    if unsafe { DragQueryFileW(drop, 0, Some(&mut units)) } as usize != length {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(&units[..length])))
}

pub(crate) fn pick_workspace_reference_document(
    owner: HWND, store: &WorkspaceStore, workspace: WorkspaceId, folder: FolderId,
) -> Result<Option<FolderRelativePath>, ReferenceSelectionDialogError> {
    let browser = DialogState::new(Stage::Browse(Browser {
        store, workspace, roots: vec![folder], files: Vec::new(), pdf: false, native_only: true,
        selected_file: Cell::new(None), registered_rows: RefCell::new(Vec::new()),
        selected_registered: RefCell::new(Vec::new()), cursor: RefCell::new(None),
        selected: RefCell::new(None), attach: Cell::new(false), supplied_file: RefCell::new(None),
    }));
    let controls: Vec<_> = BROWSER_CONTROLS.into_iter().filter_map(|mut control| {
        if matches!(control.0, ATTACH | PASTE_FILE) || control.0 == LABEL && control.2[1] == 270 {
            return None;
        }
        if control.0 == CANCEL { control.3 &= !(BS_DEFPUSHBUTTON as u32); }
        if control.0 == CHOOSE {
            control.3 |= BS_DEFPUSHBUTTON as u32;
            control.4 = "열기";
        }
        if control.0 == LABEL && control.2[0] == 164 { control.4 = "연결 HWP·HWPX 파일 한 개"; }
        Some(control)
    }).collect();
    if !run_dialog(owner, &browser, "업무 참고 폴더에서 원본 열기", 275, &controls)? {
        return Ok(None);
    }
    let Stage::Browse(browser) = browser.stage else { unreachable!() };
    let Some((selected_folder, mut paths)) = browser.selected.into_inner() else { return Ok(None) };
    if selected_folder != folder || paths.len() != 1 {
        return Err(ReferenceSelectionDialogError::WrongFormat);
    }
    Ok(paths.pop())
}

struct Browser<'a> {
    store: &'a WorkspaceStore,
    workspace: WorkspaceId,
    roots: Vec<FolderId>,
    files: Vec<LinkedFileId>,
    selected_file: Cell<Option<LinkedFileId>>,
    registered_rows: RefCell<Vec<LinkedFileId>>,
    selected_registered: RefCell<Vec<LinkedFileId>>,
    pdf: bool,
    native_only: bool,
    cursor: RefCell<Option<FolderCursor>>,
    selected: RefCell<Option<(FolderId, Vec<FolderRelativePath>)>>,
    attach: Cell<bool>,
    supplied_file: RefCell<Option<PathBuf>>,
}

struct FolderCursor {
    root: FolderId,
    relative: FolderRelativePath,
    entries: Vec<FolderEntry>,
}

impl Browser<'_> {
    fn supply_file(&self, window: HWND, path: Option<PathBuf>) -> windows::core::Result<bool> {
        if self.native_only { return Ok(false); }
        if let Some(path) = path.filter(|path| path.is_absolute() && is_temporary_file(path)) {
            self.supplied_file.replace(Some(path));
            return Ok(true);
        }
        set_text(window, STATUS, "HWP, HWPX, TXT, MD 파일 한 개를 놓거나 붙여넣으세요.")?;
        Ok(false)
    }

    fn initialize(&self, window: HWND) -> windows::core::Result<()> {
        let workspace = self.store.state().workspace(self.workspace).ok_or_else(display_error)?;
        set_text(window, WORKSPACE, &format!("현재 업무  {}", visible_text(workspace.name())))?;
        set_rows(window, ROOTS, workspace.linked_folders().iter().map(|root| display_path(root.directory()))
            .chain(workspace.linked_reference_files().iter().filter(|file| self.files.contains(&file.id()))
                .map(|file| format!("[파일] {}", visible_text(file.display_name())))))?;
        if let Some(root) = self.roots.first().copied() {
            send(window, ROOTS, LB_SETCURSEL, Some(WPARAM(0)), None)?;
            self.list(window, root, FolderRelativePath::root())
        } else if let Some(id) = self.files.first().copied() {
            send(window, ROOTS, LB_SETCURSEL, Some(WPARAM(0)), None)?;
            self.show_file(window, id)
        } else {
            set_buttons(window, [(PARENT, false), (OPEN_FOLDER, false), (REFRESH_FOLDER, false), (CHOOSE, false)])?;
            set_text(window, STATUS, "현재 업무에 검색할 연결 자료가 없습니다.")
        }
    }

    fn list(&self, window: HWND, root: FolderId, relative: FolderRelativePath) -> windows::core::Result<()> {
        self.selected_file.set(None);
        self.registered_rows.borrow_mut().clear();
        let (entries, notice) = match self.store.list_folder(self.workspace, root, &relative) {
            Ok(listing) => {
                let entries: Vec<_> = listing.entries.into_iter().filter(|entry| {
                    entry.kind == FolderEntryKind::Directory || path_format(entry.path.as_path()).is_some()
                        || (!self.native_only && (is_excel(entry.path.as_path()) || is_word(entry.path.as_path())
                            || (self.pdf && is_pdf(entry.path.as_path()))))
                }).collect();
                let notice = if entries.is_empty() {
                    "이 폴더에 검색할 수 있는 파일이나 하위 폴더가 없습니다.".to_owned()
                } else if listing.skipped > 0 {
                    format!("표시할 수 없는 항목 {}개를 건너뛰었습니다.", listing.skipped)
                } else {
                    String::new()
                };
                (entries, notice)
            }
            Err(error) => (Vec::new(), error.to_string()),
        };
        let folder = self.store.state().linked_folder(self.workspace, root).ok_or_else(display_error)?;
        let shown_path = display_path(&folder.directory().join(relative.as_path()));
        set_text(window, FOLDER_PATH, &shown_path)?;
        set_rows(window, FILES, entries.iter().map(|entry| {
            let name = display_path(Path::new(entry.path.as_path().file_name().unwrap_or_default()));
            if entry.kind == FolderEntryKind::Directory { format!("[폴더] {name}") } else { name }
        }))?;
        let has_parent = !relative.as_path().as_os_str().is_empty();
        self.cursor.replace(Some(FolderCursor { root, relative, entries }));
        set_buttons(window, [(PARENT, has_parent), (OPEN_FOLDER, false), (REFRESH_FOLDER, true), (CHOOSE, false)])?;
        set_text(window, STATUS, &notice)
    }

    fn show_file(&self, window: HWND, id: LinkedFileId) -> windows::core::Result<()> {
        let files = self.store.state().workspace(self.workspace).ok_or_else(display_error)?.linked_reference_files();
        let file = files.iter().find(|file| file.id() == id).ok_or_else(display_error)?;
        self.cursor.replace(None);
        self.selected_file.set(Some(id));
        set_text(window, FOLDER_PATH, &display_path(file.path()))?;
        set_buttons(window, [(PARENT, false), (OPEN_FOLDER, false), (REFRESH_FOLDER, false), (CHOOSE, true)])?;
        let mut rows = self.registered_rows.borrow_mut();
        rows.clear();
        if is_excel(file.path()) {
            set_rows(window, FILES, std::iter::empty())?;
            return set_text(window, STATUS, "연결된 Excel 원본 한 개를 검색합니다.");
        }
        if is_pdf(file.path()) {
            set_rows(window, FILES, std::iter::empty())?;
            return set_text(window, STATUS, "연결된 PDF 한 쪽을 로컬 OCR로 읽고 검토합니다.");
        }
        let native: Vec<_> = files.iter().filter(|file| path_format(file.path()).is_some()).collect();
        rows.extend(native.iter().map(|file| file.id()));
        set_rows(window, FILES, native.iter().map(|file|
            format!("{} · {}", visible_text(file.display_name()), display_path(file.path()))))?;
        let prior = rows.iter().position(|&row| row == id).ok_or_else(display_error)?;
        send(window, FILES, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(prior as isize)))?;
        set_text(window, STATUS, "연결된 HWP·HWPX를 한 개 또는 두 개 선택하세요.")
    }

    fn handle(&self, window: HWND, id: u16, notification: u32) -> windows::core::Result<bool> {
        if !self.native_only && id == PASTE_FILE && notification == 0 {
            let path = crate::clipboard::with_file_drop(window, single_drop_file).ok().flatten();
            return self.supply_file(window, path);
        }
        if !self.native_only && id == ATTACH && notification == 0 {
            self.attach.set(true);
            return Ok(true);
        }
        if id == ROOTS && notification == LBN_SELCHANGE {
            if let Some(row) = selected_row(window, ROOTS)? {
                if let Some(root) = self.roots.get(row).copied() {
                    self.list(window, root, FolderRelativePath::root())?;
                } else if let Some(id) = row.checked_sub(self.roots.len()).and_then(|row| self.files.get(row)).copied() {
                    self.show_file(window, id)?;
                }
            }
            return Ok(false);
        }
        if self.selected_file.get().is_some() {
            let rows = self.registered_rows.borrow();
            if rows.is_empty() { return Ok(id == CHOOSE && notification == 0); }
            if !matches!((id, notification), (FILES, LBN_SELCHANGE) | (CHOOSE, 0)) { return Ok(false); }
            let mut selected = Vec::new();
            for (row, &registered) in rows.iter().enumerate() {
                match send(window, FILES, LB_GETSEL, Some(WPARAM(row)), None)? {
                    0 => {}
                    1 => selected.push(registered),
                    _ => return Err(display_error()),
                }
            }
            let enabled = (1..=2).contains(&selected.len());
            set_buttons(window, [(CHOOSE, enabled)])?;
            if enabled && id == CHOOSE {
                self.selected_registered.replace(selected);
                return Ok(true);
            }
            return Ok(false);
        }
        if id == REFRESH_FOLDER && notification == 0 {
            let folder = self.cursor.borrow().as_ref().map(|cursor| (cursor.root, cursor.relative.clone()));
            if let Some((root, relative)) = folder {
                let profile = self.store.directory();
                let mut current = crate::workspace_session::WorkspaceSession::store_at(profile)
                    .map_err(|error| Error::new(E_FAIL, error.to_string()))?;
                native::check_scope(profile, self.workspace, self.store.state().revision(), &mut current)
                    .map_err(|message| Error::new(E_FAIL, message))?;
                self.list(window, root, relative)?;
            }
            return Ok(false);
        }
        let held = self.cursor.borrow();
        let Some(cursor) = held.as_ref() else { return Ok(false) };
        if id != FILES && (notification != 0 || !matches!(id, CHOOSE | PARENT | OPEN_FOLDER)) {
            return Ok(false);
        }
        let mut entries = Vec::new();
        if id != PARENT {
            for (row, entry) in cursor.entries.iter().enumerate() {
                match send(window, FILES, LB_GETSEL, Some(WPARAM(row)), None)? {
                    0 => {}
                    1 => entries.push(entry),
                    _ => return Err(display_error()),
                }
            }
        }
        let directory = entries.first().filter(|entry| {
            entries.len() == 1 && entry.kind == FolderEntryKind::Directory
        });
        let files_only = !entries.is_empty() && (!self.native_only || entries.len() == 1)
            && entries.iter().all(|entry| entry.kind == FolderEntryKind::File);
        let id = if id == FILES {
            match notification {
                LBN_SELCHANGE => {
                    set_buttons(window, [(OPEN_FOLDER, directory.is_some()),
                        (CHOOSE, files_only || self.native_only && directory.is_some())])?;
                    return Ok(false);
                }
                LBN_DBLCLK if self.native_only && (files_only || directory.is_some()) => CHOOSE,
                _ => return Ok(false),
            }
        } else { id };
        let id = if self.native_only && id == CHOOSE && directory.is_some() { OPEN_FOLDER } else { id };
        if id == CHOOSE {
            if files_only {
                let office_count = entries.iter().filter(|entry| is_office(entry.path.as_path())).count();
                if office_count != 0 && office_count != entries.len()
                    && !supported_mixed_selection(entries.iter().map(|entry| entry.path.as_path()))
                {
                    set_text(window, STATUS, "HWP·HWPX와 함께 검색할 자료는 XLSX만 선택하세요. 파일은 최대 64개입니다.")?;
                    return Ok(false);
                }
                let paths = entries.iter().map(|entry| entry.path.clone()).collect();
                self.selected.replace(Some((cursor.root, paths)));
                return Ok(true);
            }
            set_text(window, STATUS, "검색할 참고 자료 파일을 선택하세요.")?;
            return Ok(false);
        }
        let relative = match id {
            PARENT => cursor.relative.as_path().parent().and_then(|path| FolderRelativePath::parse(path).ok()),
            OPEN_FOLDER => directory.map(|item| item.path.clone()),
            _ => None,
        };
        let root = cursor.root;
        drop(held);
        if let Some(relative) = relative {
            self.list(window, root, relative)?;
        }
        Ok(false)
    }
}

#[derive(Clone, PartialEq)]
enum SearchCitation {
    Native(Citation),
    Office(office::OfficeHit),
}

impl SearchCitation {
    fn same_source(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native(left), Self::Native(right)) => left.same_source(right),
            (Self::Office(left), Self::Office(right)) => left.same_source(right),
            _ => false,
        }
    }
}

type SearchOutput = (Vec<(String, SearchCitation)>, bool, usize);
type SearchQuery<'a> = dyn Fn(&str, bool) -> Result<SearchOutput, String> + 'a;
type SearchPreview<'a> = dyn Fn(&SearchCitation) -> Result<String, String> + 'a;
type SearchStart<'a> = dyn Fn(u64, String, bool, Option<SelectionStamp>) -> Result<PendingSearch, String> + 'a;
type SearchPublish<'a> = dyn Fn(PreparedSearch, u64, &mut dyn FnMut(SearchOutput) -> windows::core::Result<()>)
    -> Result<(), String> + 'a;

struct BackgroundSearch<'a> {
    start: &'a SearchStart<'a>,
    publish: &'a SearchPublish<'a>,
    generation: Cell<u64>,
    pending: RefCell<Option<(u64, String, PendingSearch)>>,
    auto: Option<AutoRefresh<'a>>,
    deferred: Cell<Option<bool>>,
}

type ProbeStart<'a> = dyn Fn() -> Result<(PendingProbe, SelectionStamp), String> + 'a;
type WatchStart<'a> = dyn Fn(u64) -> std::io::Result<PendingWatch> + 'a;

struct AutoRefresh<'a> {
    start: &'a ProbeStart<'a>,
    verify_scope: &'a dyn Fn() -> Result<(), String>,
    active: Cell<bool>,
    queued: Cell<bool>,
    observed: Cell<Option<SelectionStamp>>,
    required_workbook: Option<usize>,
    probe: RefCell<Option<(u64, PendingProbe, SelectionStamp)>>,
    watch_start: Option<&'a WatchStart<'a>>,
    watch: RefCell<Option<PendingWatch>>,
}

impl<'a> AutoRefresh<'a> {
    fn new(start: &'a ProbeStart<'a>, verify_scope: &'a dyn Fn() -> Result<(), String>) -> Self {
        Self { start, verify_scope, active: Cell::new(false), queued: Cell::new(false),
            observed: Cell::new(None), required_workbook: None, probe: RefCell::new(None),
            watch_start: None, watch: RefCell::new(None) }
    }

    fn activate(&self, window: HWND, generation: u64) {
        self.active.set(unsafe { SetTimer(Some(window), AUTO_REFRESH_TIMER, AUTO_REFRESH_INTERVAL_MS, None) } != 0);
        if self.active.get()
            && let Some(start) = self.watch_start
            && let Ok(watch) = start(generation)
            && unsafe { SetTimer(Some(window), WATCH_HINT_TIMER, WATCH_HINT_INTERVAL_MS, None) } != 0
        {
            self.watch.replace(Some(watch));
        }
    }

    fn stop_watch(&self, window: HWND) {
        self.watch.take();
        let _ = unsafe { KillTimer(Some(window), WATCH_HINT_TIMER) };
    }

    fn stop(&self, window: HWND) {
        self.active.set(false);
        self.queued.set(false);
        self.observed.set(None);
        if let Some((_, probe, _)) = self.probe.borrow().as_ref() { probe.cancel(); }
        self.stop_watch(window);
        let _ = unsafe { KillTimer(Some(window), AUTO_REFRESH_TIMER) };
    }
}

impl<'a> BackgroundSearch<'a> {
    fn new(start: &'a SearchStart<'a>, publish: &'a SearchPublish<'a>) -> Self {
        Self { start, publish, generation: Cell::new(0), pending: RefCell::new(None),
            auto: None, deferred: Cell::new(None) }
    }

    fn invalidate(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
    }

    fn cancel_outdated(&self, window: HWND) {
        self.invalidate();
        self.deferred.set(None);
        if let Some(auto) = &self.auto { auto.stop(window); }
        let mut pending = self.pending.borrow_mut();
        if let Some((_, _, job)) = pending.as_ref() {
            job.cancel();
            if job.try_finish().is_some() {
                pending.take();
                let _ = unsafe { KillTimer(Some(window), SEARCH_COMPLETION_TIMER) };
            }
        }
    }
}

enum OriginalBinding {
    Native(LinkedOriginal),
    LinkedFile(Citation),
    Excel(ExcelOriginal),
}

impl SearchCitation {
    fn original_location(&self) -> Option<String> {
        match self {
            Self::Native(citation) => Some(source_location(citation.location())),
            Self::Office(hit) => hit.original_location(),
        }
    }
}

struct OriginalActions<'a> {
    pending_tab: Option<&'a RefCell<Option<LinkedOriginal>>>,
    bind: &'a dyn Fn(&SearchCitation) -> Result<OriginalBinding, String>,
    open: &'a dyn Fn(&OriginalBinding) -> Result<String, String>,
}

struct Search<'a> {
    background: Option<BackgroundSearch<'a>>,
    original: Option<OriginalActions<'a>>,
    bound_original: RefCell<Option<(SearchCitation, OriginalBinding)>>,
    count: usize,
    questions: bool,
    refresh: bool,
    last_mode: Cell<Option<bool>>,
    find: Option<&'a SearchQuery<'a>>,
    preview: &'a SearchPreview<'a>,
    results: RefCell<Option<SearchResults>>,
    selected: RefCell<Option<SearchCitation>>,
    insufficient: Cell<bool>,
}

struct SearchResults {
    query: String,
    citations: Vec<SearchCitation>,
}

impl Search<'_> {
    fn initialize(&self, window: HWND) -> windows::core::Result<()> {
        set_text(window, SOURCE, &format!("선택한 파일 {}개", self.count))?;
        if self.refresh { set_buttons(window, [(REFRESH, false)])?; }
        self.clear_original(window)?;
        send(window, QUERY, EM_SETLIMITTEXT, Some(WPARAM(MAX_QUERY_BYTES)), None)?;
        set_buttons(window, [(CHOOSE, false)])
    }

    fn clear_original(&self, window: HWND) -> windows::core::Result<()> {
        self.bound_original.replace(None);
        set_text(window, EXCERPT_LABEL, "선택한 인용문 원문")?;
        if self.original.is_some() { set_buttons(window, [(OPEN_ORIGINAL, false)])?; }
        if self.original.is_some() && control(window, OPEN_ORIGINAL_TAB).is_ok() {
            set_buttons(window, [(OPEN_ORIGINAL_TAB, false)])?;
        }
        Ok(())
    }

    fn reset(&self, window: HWND) -> windows::core::Result<()> {
        self.clear_original(window)?;
        self.results.replace(None);
        set_rows(window, MATCHES, std::iter::empty())?;
        set_text(window, EXCERPT, "")?;
        set_buttons(window, [(CHOOSE, false)])
    }

    fn find(&self, window: HWND, question: bool) -> windows::core::Result<()> {
        self.reset(window)?;
        let Some(query) = read_query(window)? else {
            return set_text(window, STATUS, "검색어를 UTF-8 4 KiB 이하로 입력하세요.");
        };
        if self.refresh {
            self.last_mode.set(Some(question));
            set_buttons(window, [(REFRESH, true)])?;
        }
        if let Some(background) = &self.background {
            background.cancel_outdated(window);
            if background.pending.borrow().is_some()
                || background.auto.as_ref().is_some_and(|auto| auto.probe.borrow().is_some())
            {
                background.deferred.set(Some(question));
                return set_text(window, STATUS, "이전 작업이 끝나면 검색합니다.");
            }
            return self.start_search(window, background, query, question, None);
        }
        let find = self.find.ok_or_else(display_error)?;
        self.show_results(window, query.clone(), find(&query, question))
    }

    fn start_search(&self, window: HWND, background: &BackgroundSearch<'_>, query: String, question: bool,
        stable: Option<SelectionStamp>) -> windows::core::Result<()> {
        let generation = background.generation.get();
        if unsafe { SetTimer(Some(window), SEARCH_COMPLETION_TIMER, 50, None) } == 0 {
            return set_text(window, STATUS, "검색 작업 상태 확인을 시작할 수 없습니다.");
        }
        match (background.start)(generation, query.clone(), question, stable) {
            Ok(job) => {
                background.pending.replace(Some((generation, query, job)));
                set_text(window, STATUS, "선택한 참고 자료를 검색하는 중입니다.")
            }
            Err(error) => {
                let _ = unsafe { KillTimer(Some(window), SEARCH_COMPLETION_TIMER) };
                set_text(window, STATUS, &error)
            }
        }
    }

    fn schedule_probe(&self, window: HWND) -> windows::core::Result<()> {
        let Some(background) = &self.background else { return Ok(()) };
        let Some(auto) = background.auto.as_ref().filter(|auto| auto.active.get()) else { return Ok(()) };
        if background.pending.borrow().is_some() || auto.probe.borrow().is_some() {
            auto.queued.set(true);
            return Ok(());
        }
        auto.queued.set(false);
        if unsafe { SetTimer(Some(window), SEARCH_COMPLETION_TIMER, 50, None) } == 0 {
            auto.stop(window);
            return set_text(window, STATUS, "참고 자료 상태 확인을 시작할 수 없습니다.");
        }
        match (auto.start)() {
            Ok((probe, indexed)) => {
                auto.probe.replace(Some((background.generation.get(), probe, indexed)));
                Ok(())
            }
            Err(error) => {
                auto.stop(window);
                let _ = unsafe { KillTimer(Some(window), SEARCH_COMPLETION_TIMER) };
                set_text(window, STATUS, &error)
            }
        }
    }

    fn poll_watch(&self, window: HWND) -> windows::core::Result<()> {
        let Some(background) = &self.background else { return Ok(()) };
        let Some(auto) = &background.auto else { return Ok(()) };
        let update = auto.watch.borrow().as_ref().map(PendingWatch::update);
        match update {
            Some(WatchUpdate::Hint(generation)) if generation == background.generation.get() && auto.active.get() => {
                self.schedule_probe(window)?;
                // A change still needs two stable observations, with at most one queued probe.
                self.schedule_probe(window)
            }
            Some(WatchUpdate::ScopeLost) => {
                background.cancel_outdated(window);
                self.reset(window)?;
                set_text(window, STATUS, "업무 또는 참고 자료 연결이 바뀌었습니다. 다시 선택하세요.")
            }
            Some(WatchUpdate::Unavailable | WatchUpdate::Hint(_)) => {
                auto.stop_watch(window);
                Ok(())
            }
            Some(WatchUpdate::Idle) | None => Ok(()),
        }
    }

    fn complete_probe(&self, window: HWND, background: &BackgroundSearch<'_>, auto: &AutoRefresh<'_>)
        -> windows::core::Result<()> {
        let (generation, indexed, result) = {
            let mut pending = auto.probe.borrow_mut();
            let Some((generation, probe, indexed)) = pending.as_ref() else { return Ok(()) };
            let Some(result) = probe.try_finish() else { return Ok(()) };
            let response = (*generation, *indexed, result);
            pending.take();
            response
        };
        let _ = unsafe { KillTimer(Some(window), SEARCH_COMPLETION_TIMER) };
        if let Some(question) = background.deferred.take() {
            return self.find(window, question);
        }
        if generation != background.generation.get() || !auto.active.get() {
            return Ok(());
        }
        let stamp = match result.and_then(|stamp| { (auto.verify_scope)()?; Ok(stamp) }) {
            Ok(stamp) => stamp,
            Err(error) => {
                auto.stop(window);
                self.reset(window)?;
                return set_text(window, STATUS, &error);
            }
        };
        if stamp == indexed && self.results.borrow().is_some() {
            auto.observed.set(None);
        } else if stamp.iter().any(Option::is_some)
            && auto.required_workbook.is_none_or(|slot| stamp[slot].is_some())
            && auto.observed.replace(Some(stamp)) == Some(stamp)
            && let (Some(query), Some(question)) = (read_query(window)?, self.last_mode.get())
        {
            auto.observed.set(None);
            return self.start_search(window, background, query, question, Some(stamp));
        } else {
            if stamp.iter().all(Option::is_none) || auto.required_workbook.is_some_and(|slot| stamp[slot].is_none()) {
                auto.observed.set(None);
            }
            self.reset(window)?;
            set_text(window, STATUS, "선택한 파일이 변경됐거나 읽을 수 없습니다. 원본 상태를 다시 확인합니다.")?;
        }
        if auto.queued.get() { self.schedule_probe(window)?; }
        Ok(())
    }

    fn complete(&self, window: HWND) -> windows::core::Result<()> {
        let Some(background) = &self.background else { return Ok(()) };
        let mut pending = background.pending.borrow_mut();
        let Some((_, _, job)) = pending.as_ref() else {
            drop(pending);
            return match &background.auto {
                Some(auto) => self.complete_probe(window, background, auto),
                None => Ok(()),
            };
        };
        let Some(result) = job.try_finish() else { return Ok(()) };
        let (generation, query, _) = pending.take().unwrap();
        drop(pending);
        let _ = unsafe { KillTimer(Some(window), SEARCH_COMPLETION_TIMER) };
        if let Some(question) = background.deferred.take() {
            drop(result);
            return self.find(window, question);
        }
        if generation != background.generation.get() {
            return set_text(window, STATUS, "검색어가 바뀌었습니다. 다시 검색하세요.");
        }
        let result = result.and_then(|result| {
            (background.publish)(result, generation, &mut |rows| self.show_results(window, query.clone(), Ok(rows)))
        });
        match result {
            Ok(()) => {
                if let Some(auto) = &background.auto
                    && !auto.active.get()
                {
                    auto.activate(window, generation);
                }
            }
            Err(error) => {
                if error == LinkedFolderError::AutomaticReadBudgetExceeded.to_string()
                    && let Some(auto) = &background.auto
                {
                    auto.stop(window);
                    self.reset(window)?;
                }
                set_text(window, STATUS, &error)?;
            }
        }
        if background.auto.as_ref().is_some_and(|auto| auto.queued.get()) { self.schedule_probe(window)?; }
        Ok(())
    }

    fn show_results(&self, window: HWND, query: String, results: Result<SearchOutput, String>) -> windows::core::Result<()> {
        match results {
            Ok((results, has_more, unavailable)) => {
                let count = results.len();
                let mut status = if count == 0 {
                    "자료 부족 · 선택한 파일에서 일치하는 인용문을 찾지 못했습니다.".to_owned()
                } else if results.first().is_some_and(|(_, first)| {
                    results.iter().skip(1).any(|(_, hit)| !first.same_source(hit))
                }) {
                    if has_more {
                        format!("처음 {count}개를 표시합니다. 자료의 판본과 근거 위치를 확인하세요.")
                    } else {
                        "여러 자료에서 찾았습니다. 판본과 근거 위치를 확인한 뒤 선택하세요.".to_owned()
                    }
                } else if has_more {
                    format!("처음 {count}개를 표시합니다. 검색어를 더 구체적으로 입력할 수 있습니다.")
                } else {
                    format!("검색 결과 {count}개")
                };
                if unavailable > 0 {
                    status = format!("자료 {unavailable}개 읽기 불가 · {status}");
                }
                let (rows, citations): (Vec<_>, Vec<_>) = results.into_iter().unzip();
                set_rows(window, MATCHES, rows.into_iter())?;
                self.results.replace(Some(SearchResults { query, citations }));
                set_text(window, STATUS, &status)
            }
            Err(error) => set_text(window, STATUS, &error.to_string()),
        }
    }

    fn handle(&self, window: HWND, id: u16, notification: u32) -> windows::core::Result<bool> {
        if id == INSUFFICIENT && notification == 0 {
            self.selected.replace(None);
            self.insufficient.set(true);
            return Ok(true);
        }
        if id == QUERY && notification == EN_CHANGE {
            if let Some(background) = &self.background { background.cancel_outdated(window); }
            self.last_mode.set(None);
            if self.refresh { set_buttons(window, [(REFRESH, false)])?; }
            self.reset(window)?;
            set_text(window, STATUS, "문자열 또는 질문을 입력한 뒤 검색하세요.")?;
        } else if self.refresh && id == REFRESH && notification == 0 {
            if let Some(question) = self.last_mode.get() {
                self.find(window, question)?;
            }
        } else if notification == 0 && (id == SEARCH || (self.questions && id == SEARCH_QUESTION)) {
            self.find(window, id == SEARCH_QUESTION)?;
        } else if (id == MATCHES && matches!(notification, LBN_SELCHANGE | LBN_DBLCLK))
            || (matches!(id, CHOOSE | OPEN_ORIGINAL | OPEN_ORIGINAL_TAB) && notification == 0)
        {
            let query = read_query(window)?;
            let row = selected_row(window, MATCHES)?;
            let results = self.results.borrow();
            let selected = results.as_ref().filter(|results| query.as_ref() == Some(&results.query))
                .and_then(|results| row.and_then(|row| results.citations.get(row)));
            let Some(citation) = selected else {
                self.clear_original(window)?;
                set_buttons(window, [(CHOOSE, false)])?;
                set_text(window, EXCERPT, "")?;
                return Ok(false);
            };
            if id == OPEN_ORIGINAL_TAB {
                let pending = self.original.as_ref().and_then(|actions| actions.pending_tab);
                if let Some(pending) = pending
                    && matches!(citation, SearchCitation::Native(_))
                    && self.bound_original.borrow().as_ref().is_some_and(|(bound, token)|
                        bound == citation && matches!(token, OriginalBinding::Native(_)))
                    && let Some((_, OriginalBinding::Native(binding))) = self.bound_original.take()
                {
                    pending.replace(Some(binding));
                    unsafe { EndDialog(window, CANCEL as isize)?; }
                    return Ok(false);
                }
            }
            if matches!(id, OPEN_ORIGINAL | OPEN_ORIGINAL_TAB) || (id == MATCHES && notification == LBN_DBLCLK) {
                let opened = {
                    let bound = self.bound_original.borrow();
                    match (&self.original, citation.original_location(), bound.as_ref()) {
                        (Some(actions), Some(location), Some((bound, token))) if bound == citation
                            && (id != OPEN_ORIGINAL_TAB || matches!(token, OriginalBinding::Excel(_))) =>
                            Some((location, (actions.open)(token))),
                        _ => None,
                    }
                };
                if let Some((location, result)) = opened {
                    match result {
                        Ok(text) => {
                            set_text(window, EXCERPT, &visible_text(&text))?;
                            set_text(window, EXCERPT_LABEL, &format!(
                                "원본 읽기 전용 · {location}",
                            ))?;
                            if id == OPEN_ORIGINAL_TAB {
                                if crate::story_dialog::inspect_reference_cell(window, &location, &visible_text(&text)).is_err() {
                                    set_text(window, STATUS, "검증한 Excel 셀을 표시할 수 없습니다.")?;
                                }
                                return Ok(false);
                            }
                            let preview = control(window, EXCERPT)?;
                            unsafe {
                                let _ = SetFocus(Some(preview));
                                SendMessageW(preview, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(0)));
                                SendMessageW(preview, EM_SCROLLCARET, None, None);
                            }
                        }
                        Err(error) => {
                            self.clear_original(window)?;
                            set_text(window, EXCERPT, "")?;
                            set_text(window, STATUS, &error)?;
                            set_buttons(window, [(CHOOSE, false), (OPEN_ORIGINAL, false)])?;
                            let query = control(window, QUERY)?;
                            unsafe { let _ = SetFocus(Some(query)); }
                        }
                    }
                }
                return Ok(false);
            }
            if id == MATCHES {
                let same = self.bound_original.borrow().as_ref().is_some_and(|(bound, _)| bound == citation);
                if !same { self.clear_original(window)?; }
            }
            match (self.preview)(citation) {
                Ok(excerpt) => {
                    set_text(window, EXCERPT_LABEL, "선택한 인용문 원문")?;
                    set_text(window, EXCERPT, &visible_text(&excerpt))?;
                    set_buttons(window, [(CHOOSE, true)])?;
                    if let Some(actions) = &self.original
                        && id == MATCHES && citation.original_location().is_some()
                        && self.bound_original.borrow().is_none()
                    {
                        match (actions.bind)(citation) {
                            Ok(token) => {
                                let excel = matches!(&token, OriginalBinding::Excel(_));
                                let can_open_tab = actions.pending_tab.is_some()
                                    && matches!(&token, OriginalBinding::Native(_))
                                    && matches!(citation, SearchCitation::Native(_));
                                self.bound_original.replace(Some((citation.clone(), token)));
                                set_buttons(window, [(OPEN_ORIGINAL, true)])?;
                                if control(window, OPEN_ORIGINAL_TAB).is_ok() {
                                    set_text(window, OPEN_ORIGINAL_TAB, if excel { "Excel 원본 셀 보기" }
                                        else { "원본 문서에서 열기" })?;
                                    set_buttons(window, [(OPEN_ORIGINAL_TAB, can_open_tab || excel)])?;
                                }
                            }
                            Err(error) => set_text(window, STATUS, &error)?,
                        }
                    }
                    if id == CHOOSE {
                        self.selected.replace(Some(citation.clone()));
                        return Ok(true);
                    }
                }
                Err(error) => {
                    self.clear_original(window)?;
                    set_text(window, EXCERPT, "")?;
                    set_buttons(window, [(CHOOSE, false)])?;
                    set_text(window, STATUS, &error)?;
                }
            }
        }
        Ok(false)
    }
}

fn original_source_text(binding: &LinkedOriginal, store: &mut WorkspaceStore) -> Result<String, String> {
    let snapshot = binding.open(store).map_err(|error| error.to_string())?;
    original_text(&snapshot.bytes, snapshot.location)
}

pub(crate) fn original_text(bytes: &[u8], location: DocumentSourceLocation) -> Result<String, String> {
    let mut editor = open();
    let document = editor.open_document(bytes).map_err(|_| "원본 문서를 미리 볼 수 없습니다.".to_owned())?;
    editor.source_text(document, location).map(str::to_owned)
        .map_err(|_| "선택한 원본 위치를 확인할 수 없습니다.".to_owned())
}

fn source_location(location: DocumentSourceLocation) -> String {
    match location {
        DocumentSourceLocation::Body(paragraph) => {
            format!("{}구역 본문 {}번째 문단", paragraph.section + 1, paragraph.index + 1)
        }
        DocumentSourceLocation::Cell(cell) => format!(
            "{}구역 {}번째 문단의 표 {} · 행 {} · 열 {} · 셀 문단 {}",
            cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
            usize::from(cell.row) + 1, usize::from(cell.column) + 1, cell.paragraph + 1,
        ),
    }
}

fn citation_location(citation: &Citation) -> String {
    let range = citation.bytes();
    format!("{} · UTF-8 {}..{}", source_location(citation.location()), range.start, range.end)
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    visible_text(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

pub(crate) fn visible_text(value: &str) -> String {
    use fmt::Write;

    let mut display = String::with_capacity(value.len());
    for character in value.chars() {
        if character.is_control() || matches!(character,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}'
        ) {
            let _ = write!(display, "〈U+{:04X}〉", character as u32);
        } else {
            display.push(character);
        }
    }
    display
}

enum Stage<'a> {
    Browse(Browser<'a>),
    Search(Search<'a>),
}

struct DialogState<'a> {
    stage: Stage<'a>,
    busy: Cell<bool>,
    failure: RefCell<Option<Error>>,
}

impl<'a> DialogState<'a> {
    fn new(stage: Stage<'a>) -> Self {
        Self { stage, busy: Cell::new(false), failure: RefCell::new(None) }
    }
}

fn validate_owner(owner: HWND) -> Result<(), ReferenceSelectionDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut pid)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || pid != std::process::id() {
        return Err(ReferenceSelectionDialogError::InvalidOwner);
    }
    Ok(())
}

fn run_dialog(
    owner: HWND,
    state: &DialogState<'_>,
    title: &str,
    height: u16,
    controls: &[Control],
) -> Result<bool, ReferenceSelectionDialogError> {
    validate_owner(owner)?;
    let template = dialog_template(title, height, controls);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(ReferenceSelectionDialogError::Windows)?;
    // The template and the stage's borrowed state outlive this synchronous modal call.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const DialogState<'_>) as isize),
        )
    };
    if let Some(error) = state.failure.take() {
        return Err(ReferenceSelectionDialogError::Windows(error));
    }
    match result {
        value if value == CANCEL as isize => Ok(false),
        value if value == CHOOSE as isize => Ok(true),
        _ => Err(ReferenceSelectionDialogError::Windows(Error::from_thread())),
    }
}

unsafe extern "system" fn dialog_proc(
    window: HWND, message: u32, word: WPARAM, parameter: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const DialogState<'_>) };
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        let result = match &state.stage {
            Stage::Browse(browser) => {
                if !browser.native_only { unsafe { DragAcceptFiles(window, true) }; }
                browser.initialize(window)
            }
            Stage::Search(search) => search.initialize(window),
        };
        if let Err(error) = result {
            fail_dialog(window, state, error);
        }
        return 1;
    }
    if message == WM_DROPFILES {
        let drop = HDROP(word.0 as *mut core::ffi::c_void);
        let path = single_drop_file(drop);
        unsafe { DragFinish(drop) };
        let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
        if let Some(state) = unsafe { pointer.as_ref() }
            && let Stage::Browse(browser) = &state.stage
            && !state.busy.get()
        {
            finish_command(window, state, browser.supply_file(window, path));
        }
        return 1;
    }
    let id = word.0 as u16;
    if message == WM_CLOSE || (message == WM_COMMAND && id == CANCEL) {
        let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
        if let Some(state) = unsafe { pointer.as_ref() }
            && let Stage::Search(search) = &state.stage
            && let Some(background) = &search.background
        {
            background.cancel_outdated(window);
        }
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_TIMER && matches!(word.0, SEARCH_COMPLETION_TIMER | AUTO_REFRESH_TIMER | WATCH_HINT_TIMER) {
        let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
        if let Some(state) = unsafe { pointer.as_ref() }
            && let Stage::Search(search) = &state.stage
            && !state.busy.replace(true)
        {
            let result = match word.0 {
                AUTO_REFRESH_TIMER => search.schedule_probe(window),
                WATCH_HINT_TIMER => search.poll_watch(window),
                _ => search.complete(window),
            };
            state.busy.set(false);
            finish_command(window, state, result.map(|()| false));
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let source = unsafe { GetDlgItem(Some(window), i32::from(id)) };
    if !source.is_ok_and(|control| control.0 as isize == parameter.0) {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    if state.busy.replace(true) {
        return 1;
    }
    let notification = ((word.0 >> 16) & 0xffff) as u32;
    let result = match &state.stage {
        Stage::Browse(browser) => browser.handle(window, id, notification),
        Stage::Search(search) => search.handle(window, id, notification),
    };
    state.busy.set(false);
    finish_command(window, state, result);
    1
}

fn finish_command(window: HWND, state: &DialogState<'_>, result: windows::core::Result<bool>) {
    match result {
        Ok(true) => {
            if let Err(error) = unsafe { EndDialog(window, CHOOSE as isize) } {
                fail_dialog(window, state, error);
            }
        }
        Ok(false) => {}
        Err(error) => fail_dialog(window, state, error),
    }
}

fn fail_dialog(window: HWND, state: &DialogState<'_>, error: Error) {
    state.failure.replace(Some(error));
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn display_error() -> Error {
    Error::new(E_FAIL, "참고 자료 목록을 표시할 수 없습니다.")
}

fn control(window: HWND, id: u16) -> windows::core::Result<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }
}

fn send(
    window: HWND, id: u16, message: u32, word: Option<WPARAM>, parameter: Option<LPARAM>,
) -> windows::core::Result<isize> {
    Ok(unsafe { SendMessageW(control(window, id)?, message, word, parameter) }.0)
}

fn set_buttons<const N: usize>(window: HWND, items: [(u16, bool); N]) -> windows::core::Result<()> {
    for (id, enabled) in items {
        let _ = unsafe { EnableWindow(control(window, id)?, enabled) };
    }
    Ok(())
}

fn set_rows(window: HWND, id: u16, rows: impl Iterator<Item = String>) -> windows::core::Result<()> {
    let list = control(window, id)?;
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (index, name) in rows.enumerate() {
        let units: Vec<_> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let inserted = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(units.as_ptr() as isize))) };
        if inserted.0 != index as isize {
            return Err(display_error());
        }
    }
    Ok(())
}

fn selected_row(window: HWND, id: u16) -> windows::core::Result<Option<usize>> {
    Ok(usize::try_from(send(window, id, LB_GETCURSEL, None, None)?).ok())
}

fn set_text(window: HWND, id: u16, text: &str) -> windows::core::Result<()> {
    let units: Vec<_> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetDlgItemTextW(window, i32::from(id), PCWSTR(units.as_ptr())) }
}

fn read_query(window: HWND) -> windows::core::Result<Option<String>> {
    let edit = control(window, QUERY)?;
    let length = unsafe { GetWindowTextLengthW(edit) } as usize;
    if length > MAX_QUERY_BYTES {
        return Ok(None);
    }
    let mut units = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(edit, &mut units) };
    let query = String::from_utf16(&units[..length]).ok().filter(|text| {
        read as usize == length && units[length] == 0 && text.len() <= MAX_QUERY_BYTES && !text.trim().is_empty()
    });
    Ok(query)
}

type Control = (u16, u16, [u16; 4], u32, &'static str);

const BUTTON: u16 = 0x0080;
const EDIT: u16 = 0x0081;
const STATIC: u16 = 0x0082;
const LIST: u16 = 0x0083;
const LABEL: u16 = u16::MAX;
const TABS: u32 = WS_TABSTOP.0;
const LIST_BOX: u32 = TABS | WS_BORDER.0 | WS_VSCROLL.0 | (LBS_NOINTEGRALHEIGHT | LBS_NOTIFY) as u32;
const FIELD: u32 = TABS | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
const TEXT_BOX: u32 = TABS | WS_BORDER.0 | WS_VSCROLL.0
    | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | ES_WANTRETURN) as u32;

const BROWSER_CONTROLS: [Control; 15] = [
    (CANCEL, BUTTON, [312, 248, 74, 16], TABS | BS_DEFPUSHBUTTON as u32, "취소"),
    (WORKSPACE, STATIC, [12, 10, 372, 12], 0, ""),
    (LABEL, STATIC, [12, 30, 142, 10], 0, "연결된 폴더 및 파일"),
    (ROOTS, LIST, [12, 43, 142, 142], LIST_BOX, ""),
    (LABEL, STATIC, [164, 30, 222, 10], 0, "참고 파일 (Ctrl/Shift로 여러 개 선택)"),
    (FILES, LIST, [164, 43, 222, 142], LIST_BOX | LBS_EXTENDEDSEL as u32, ""),
    (FOLDER_PATH, EDIT, [12, 191, 374, 14], FIELD | ES_READONLY as u32, ""),
    (PARENT, BUTTON, [12, 214, 76, 15], TABS, "상위 폴더"),
    (OPEN_FOLDER, BUTTON, [94, 214, 76, 15], TABS, "폴더 열기"),
    (REFRESH_FOLDER, BUTTON, [176, 214, 76, 15], TABS, "목록 새로 고침"),
    (STATUS, STATIC, [12, 235, 372, 12], 0, ""),
    (ATTACH, BUTTON, [12, 248, 106, 16], TABS, "임시 참고 파일 선택"),
    (PASTE_FILE, BUTTON, [124, 248, 90, 16], TABS, "파일 붙여넣기"),
    (LABEL, STATIC, [12, 270, 372, 12], 0, "임시 참고 파일 한 개를 이 창에 놓을 수 있습니다."),
    (CHOOSE, BUTTON, [220, 248, 86, 16], TABS, "선택 파일 검색"),
];

const SEARCH_CONTROLS: [Control; 17] = [
    (CANCEL, BUTTON, [312, 269, 74, 16], TABS | BS_DEFPUSHBUTTON as u32, "취소"),
    (LABEL, STATIC, [12, 10, 372, 10], 0, "선택한 참고 문서"),
    (SOURCE, EDIT, [12, 23, 282, 14], FIELD | ES_READONLY as u32, ""),
    (OPEN_ORIGINAL, BUTTON, [302, 22, 84, 16], TABS, "원본 확인"),
    (OPEN_ORIGINAL_TAB, BUTTON, [12, 290, 138, 16], TABS, "원본 문서에서 열기"),
    (LABEL, STATIC, [12, 45, 298, 10], 0, "검색 입력"),
    (QUERY, EDIT, [12, 58, 212, 15], FIELD, ""),
    (SEARCH, BUTTON, [230, 58, 74, 15], TABS, "문자열 찾기"),
    (SEARCH_QUESTION, BUTTON, [310, 58, 76, 15], TABS, "질문 검색"),
    (LABEL, STATIC, [12, 83, 374, 10], 0, "검색 결과의 문서 위치"),
    (MATCHES, LIST, [12, 96, 374, 83], LIST_BOX, ""),
    (EXCERPT_LABEL, STATIC, [12, 185, 374, 10], 0, "선택한 인용문 원문"),
    (EXCERPT, EDIT, [12, 198, 374, 51], TEXT_BOX, ""),
    (STATUS, STATIC, [12, 254, 372, 13], 0, ""),
    (INSUFFICIENT, BUTTON, [12, 269, 86, 16], TABS, "근거 부족"),
    (REFRESH, BUTTON, [106, 269, 106, 16], TABS, "선택 파일 새로고침"),
    (CHOOSE, BUTTON, [220, 269, 86, 16], TABS, "이 인용문 선택"),
];

fn dialog_template(title: &str, height: u16, controls: &[Control]) -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_SETFONT | DS_MODALFRAME | DS_CENTER) as u32;
    let mut units = Vec::new();
    dword(&mut units, style);
    dword(&mut units, 0);
    units.extend([controls.len() as u16, 0, 0, 398, height, 0, 0]);
    wide(&mut units, title);
    units.push(9);
    wide(&mut units, "Segoe UI");
    for (id, class, geometry, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        dword(&mut units, WS_CHILD.0 | WS_VISIBLE.0 | style);
        dword(&mut units, 0);
        units.extend(geometry);
        units.extend([*id, 0xffff, *class]);
        wide(&mut units, text);
        units.push(0);
    }
    units.chunks(2).map(|pair| {
        u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)
    }).collect()
}

fn dword(units: &mut Vec<u16>, number: u32) {
    units.extend([number as u16, (number >> 16) as u16]);
}

fn wide(units: &mut Vec<u16>, text: &str) {
    units.extend(text.encode_utf16());
    units.push(0);
}

#[cfg(test)]
mod original_preview_tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use sha2::Digest;
    use jueony_editor_native::{CellParagraph, CellTextRange, Paragraph, ReplaceCellText, TextPosition,
        workspaces::{WorkspaceChange, WorkspaceCommand}};
    use windows::Win32::UI::{Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{CreateDialogIndirectParamW, DestroyWindow, WM_TIMER}};

    mod excel_fixture {
        include!("../tests/support/excel_fixture.rs");
    }

    #[test]
    fn linked_browser_searches_same_stem_native_and_excel_citations() {
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&linked).unwrap();
        std::fs::create_dir(&profile).unwrap();
        let names = ["same.hwp", "same.hwpx", "same.xlsx"];
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let version = editor.paste_body(blank, at, at, "CITE-48000").unwrap().version;
        let hwp = editor.encode_document(version, DocumentFormat::Hwp).unwrap();
        let table_version = editor.insert_table(version, TextPosition { byte: "CITE-48000".len(), ..at }, 1, 2).unwrap();
        let anchor = Paragraph { section: 0, index: 1 };
        let table = editor.tables(table_version, anchor).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        let table_version = editor.replace_cell_text(ReplaceCellText {
            version: table_version, range: CellTextRange { paragraph: cell, bytes: 0..0 },
            replacement: "셀 CITE-48000",
        }).unwrap().version;
        let bytes = [
            hwp,
            editor.encode_document(table_version, DocumentFormat::Hwpx).unwrap(),
            excel_fixture::ranked_fixture("이전"),
        ];
        for (name, original) in names.iter().zip(&bytes) {
            std::fs::write(linked.join(name), original).unwrap();
        }
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "참고 자료 업무" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        assert!(store.list_folder(other, folder, &FolderRelativePath::root()).is_err());
        let state = DialogState::new(Stage::Browse(Browser {
            store: &store, workspace, roots: vec![folder], files: Vec::new(),
            selected_file: Cell::new(None), registered_rows: RefCell::new(Vec::new()),
            selected_registered: RefCell::new(Vec::new()), pdf: false, native_only: false,
            cursor: RefCell::new(None), selected: RefCell::new(None), attach: Cell::new(false),
            supplied_file: RefCell::new(None),
        }));
        let Stage::Browse(browser) = &state.stage else { unreachable!() };
        let module = unsafe { GetModuleHandleW(None) }.unwrap();
        let template = dialog_template("합성", 289, &BROWSER_CONTROLS);
        let window = unsafe {
            CreateDialogIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), None,
                Some(dialog_proc), LPARAM((&state as *const DialogState<'_>) as isize))
        }.unwrap();
        let result = (|| -> windows::core::Result<()> {
            send(window, FILES, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(-1)))?;
            let added = "새 근거.hwp";
            std::fs::write(linked.join(added), &bytes[0]).unwrap();
            assert!(!browser.handle(window, REFRESH_FOLDER, 0)?);
            assert_eq!(send(window, FILES, LB_GETSEL, Some(WPARAM(0)), None)?, 0);
            assert!(browser.cursor.borrow().as_ref().unwrap().entries.iter()
                .any(|entry| entry.path.as_path() == Path::new(added)));
            std::fs::remove_file(linked.join(added)).unwrap();
            assert!(!browser.handle(window, REFRESH_FOLDER, 0)?);
            let entries = browser.cursor.borrow();
            let entries = &entries.as_ref().unwrap().entries;
            assert_eq!(entries.len(), names.len());
            assert!(names.iter().all(|name| entries.iter().any(|entry| entry.path.as_path() == Path::new(name))));
            send(window, FILES, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(-1)))?;
            assert!(browser.handle(window, CHOOSE, 0)?);
            Ok(())
        })();
        unsafe { DestroyWindow(window) }.unwrap();
        result.unwrap();
        let (selected_folder, paths) = browser.selected.take().unwrap();
        drop(state);
        assert_eq!(selected_folder, folder);
        assert_eq!(paths.len(), 3);
        assert!(!supported_mixed_selection(paths.iter().map(FolderRelativePath::as_path)
            .chain(std::iter::once(Path::new("same.pdf")))));
        let identities: Vec<_> = paths.iter().map(|path| {
            store.read_linked_original_snapshot(workspace, folder, path).unwrap().1
        }).collect();
        assert!(identities.iter().enumerate().all(|(i, id)| !identities[..i].contains(id)));
        let (native_paths, excel): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| !is_excel(path.as_path()));
        let revision = store.state().revision();
        let native = native::NativeSources::new(&store, workspace, revision, folder, native_paths).unwrap();
        let pending = PendingSearch::start_with_excel(native, 1, "CITE-48000".to_owned(), false, None,
            WorkspaceStore::read_linked_original_snapshot, Some(MixedSearch { paths: excel, cached: None })).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut prepared = loop {
            if let Some(result) = pending.try_finish() { break result.unwrap(); }
            assert!(std::time::Instant::now() < deadline, "native worker timed out");
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let excel = prepared.mixed.take().unwrap();
        let (native, hits, hold) = prepared.confirm(&mut store, 1).unwrap();
        let (mut rows, _, _) = native_rows(&native, hits).unwrap();
        rows.extend(excel.rows);
        let office = excel.sources;
        drop(hold);
        let mut originals = Vec::new();
        for (name, location, original) in [
            ("same.hwp", DocumentSourceLocation::Body(at.paragraph), "CITE-48000"),
            ("same.hwpx", DocumentSourceLocation::Cell(cell), "셀 CITE-48000"),
        ] {
            let row_prefix = format!("{name} · ");
            let (_, SearchCitation::Native(citation)) = rows.iter().find(|(label, hit)| {
                label.starts_with(&row_prefix) && matches!(hit, SearchCitation::Native(hit) if hit.location() == location)
            }).unwrap()
            else { panic!("native citation") };
            let token = native.bind_original(&mut store, citation).unwrap();
            assert_eq!(original_source_text(&token, &mut store).unwrap(), original);
            originals.push(token);
        }
        let (_, SearchCitation::Office(hit)) = rows.iter().find(|(label, _)| label == "same.xlsx · 현행!C10").unwrap()
        else { panic!("Excel citation") };
        let OriginalBinding::Excel(token) = office.bind_original(&mut store, hit).unwrap()
        else { panic!("Excel original") };
        assert_eq!(token.open(&mut store).unwrap(), "열째 CITE-48000");
        let moved = scratch.path().join("relinked");
        std::fs::create_dir(&moved).unwrap();
        for (name, original) in names.iter().zip(&bytes) {
            std::fs::write(moved.join(name), original).unwrap();
        }
        store.relink_folder(workspace, revision, folder, &moved).unwrap();
        let excel_path = FolderRelativePath::parse(Path::new("same.xlsx")).unwrap();
        let (relinked, new_identity) = store.read_linked_original_snapshot(workspace, folder, &excel_path).unwrap();
        assert_eq!(relinked, bytes[2]);
        assert!(!identities.contains(&new_identity));
        assert!(native.check_scope(&mut store).is_err());
        assert!(originals.iter().all(|token| original_source_text(token, &mut store).is_err()));
        assert!(token.open(&mut store).is_err());
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(store.list_folder(other, folder, &FolderRelativePath::root()).is_err());
        assert!(token.open(&mut store).is_err());
        for (name, original) in names.iter().zip(&bytes) {
            assert_eq!(&std::fs::read(linked.join(name)).unwrap(), original);
        }
    }

    #[test]
    fn linked_original_button_keeps_the_selected_body_and_rejects_path_replacement() {
        exercise_original(false);
    }

    #[test]
    fn linked_original_button_keeps_the_selected_cell_and_rejects_path_replacement() {
        exercise_original(true);
    }

    #[test]
    fn linked_worker_dialog_does_not_publish_after_query_change_or_destroy() {
        exercise_worker_dialog(1);
    }

    #[test]
    fn linked_two_file_dialog_does_not_publish_after_query_change_or_destroy() {
        exercise_worker_dialog(2);
    }

    #[test]
    fn linked_three_file_dialog_does_not_publish_after_query_change_or_destroy() {
        exercise_worker_dialog(3);
    }

    fn exercise_worker_dialog(count: usize) {
        use std::{sync::mpsc, time::{Duration, Instant}};
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "별도 합성 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 검색 창" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, scratch.path()).unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let document = editor.paste_body(blank, at, at, "합성 근거 47000").unwrap().version;
        let file = scratch.path().join("worker.hwpx");
        let bytes = editor.encode_document(document, DocumentFormat::Hwpx).unwrap();
        let changed_document = editor.paste_body(document, at, at, "새 ").unwrap().version;
        let changed = editor.encode_document(changed_document, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        let relative = FolderRelativePath::parse(Path::new("worker.hwpx")).unwrap();
        let mut paths = vec![relative];
        if count >= 2 {
            let path = FolderRelativePath::parse(Path::new("other.hwp")).unwrap();
            std::fs::write(scratch.path().join(path.as_path()), editor.encode_document(changed_document, DocumentFormat::Hwp).unwrap()).unwrap();
            paths.push(path);
        }
        if count == 3 {
            let path = FolderRelativePath::parse(Path::new("alpha.hwpx")).unwrap();
            std::fs::write(scratch.path().join(path.as_path()), &bytes).unwrap();
            paths.push(path);
        }
        let store = RefCell::new(store);
        let (entered, ready) = mpsc::channel();
        let release = RefCell::new(None);
        let start = |generation, query, question, stable| {
            let store = store.borrow();
            let sources = native::NativeSources::new(&store, workspace, store.state().revision(), folder, paths.clone())
                .map_err(|error| error.to_string())?;
            let (resume, gate) = mpsc::channel();
            release.replace(Some(resume));
            let entered = entered.clone();
            let first = paths[0].clone();
            let selected = paths.clone();
            PendingSearch::start(sources, generation, query, question, stable, move |store, workspace, folder, path| {
                assert!(selected.contains(path));
                let snapshot = store.read_linked_original_snapshot(workspace, folder, path);
                if path == &first {
                    entered.send(()).unwrap();
                    gate.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                snapshot
            })
        };
        let published = Cell::new(0);
        let current = RefCell::new(None);
        let finish = |completion: PreparedSearch, generation, publish: &mut dyn FnMut(SearchOutput) -> windows::core::Result<()>| {
            let (sources, matches, _hold) = completion.confirm(&mut store.borrow_mut(), generation)?;
            if count == 3 && matches.citations.len() == 3 {
                let labels = matches.citations.iter().map(|hit| sources.read(hit).unwrap().0).collect::<Vec<_>>();
                assert_eq!(labels, ["worker.hwpx", "other.hwp", "alpha.hwpx"]);
            }
            publish(native_rows(&sources, matches)?).map_err(|error| error.to_string())?;
            current.replace(Some(sources));
            published.set(published.get() + 1);
            Ok(())
        };
        let probes = Cell::new(0);
        let probe = || {
            probes.set(probes.get() + 1);
            PendingProbe::start(current.borrow().as_ref().unwrap())
        };
        let verify = || current.borrow().as_ref().unwrap().check_scope(&mut store.borrow_mut());
        let mut background = BackgroundSearch::new(&start, &finish);
        if count <= 2 { background.auto = Some(AutoRefresh::new(&probe, &verify)); }
        let state = DialogState::new(Stage::Search(Search {
            background: Some(background),
            original: None, bound_original: RefCell::new(None), count: paths.len(), questions: true, refresh: true,
            last_mode: Cell::new(None), find: None,
            preview: &|_| panic!("no preview"), results: RefCell::new(None),
            selected: RefCell::new(None), insufficient: Cell::new(false),
        }));
        let Stage::Search(search) = &state.stage else { unreachable!() };
        let template = dialog_template("합성 검색", 296, &SEARCH_CONTROLS);
        let module = unsafe { GetModuleHandleW(None) }.unwrap();
        let window = unsafe {
            CreateDialogIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), None,
                Some(dialog_proc), LPARAM((&state as *const DialogState<'_>) as isize))
        }.unwrap();
        let begin = || {
            set_text(window, QUERY, "47000").unwrap();
            let button = control(window, SEARCH).unwrap();
            unsafe { SendMessageW(window, WM_COMMAND, Some(WPARAM(SEARCH.into())), Some(LPARAM(button.0 as isize))) };
            ready.recv_timeout(Duration::from_secs(5)).unwrap();
        };
        let finish_pending = || {
            release.take().unwrap().send(()).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            while search.background.as_ref().unwrap().pending.borrow().is_some() {
                unsafe { SendMessageW(window, WM_TIMER, Some(WPARAM(SEARCH_COMPLETION_TIMER)), None) };
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        begin();
        set_text(window, QUERY, "48000").unwrap();
        finish_pending();
        assert_eq!(published.get(), 0);
        begin();
        finish_pending();
        assert_eq!(published.get(), 1);
        assert_eq!(search.results.borrow().as_ref().unwrap().citations.len(), paths.len());
        if count == 3 {
            std::fs::remove_file(scratch.path().join("other.hwp")).unwrap();
            begin();
            finish_pending();
            let results = search.results.borrow();
            let sources = current.borrow();
            let labels = results.as_ref().unwrap().citations.iter()
                .map(|hit| match hit {
                    SearchCitation::Native(hit) => sources.as_ref().unwrap().read(hit).unwrap().0,
                    _ => panic!("native citation"),
                }).collect::<Vec<_>>();
            assert_eq!(labels, ["worker.hwpx", "alpha.hwpx"]);
        }
        if count == 3 {
            let before_close = published.get();
            begin();
            unsafe { DestroyWindow(window) }.unwrap();
            drop(state);
            release.take().unwrap().send(()).unwrap();
            assert_eq!(published.get(), before_close);
            return;
        }
        let wait_probes = || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while search.background.as_ref().unwrap().auto.as_ref().unwrap().probe.borrow().is_some() {
                unsafe { SendMessageW(window, WM_TIMER, Some(WPARAM(SEARCH_COMPLETION_TIMER)), None) };
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        let tick = || unsafe { SendMessageW(window, WM_TIMER, Some(WPARAM(AUTO_REFRESH_TIMER)), None) };
        let probe_tick = || { tick(); wait_probes(); };
        tick();
        tick();
        tick();
        assert_eq!(probes.get(), 1);
        wait_probes();
        assert_eq!(probes.get(), 2);
        assert_eq!(published.get(), 1);
        std::fs::write(&file, &changed).unwrap();
        probe_tick();
        assert!(search.results.borrow().is_none());
        std::fs::rename(&file, scratch.path().join("parked.hwpx")).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        probe_tick();
        assert_eq!(published.get(), 1);
        probe_tick();
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        finish_pending();
        assert_eq!(published.get(), 2);
        assert_eq!(search.results.borrow().as_ref().unwrap().citations.len(), count);
        tick();
        store.borrow_mut().apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        wait_probes();
        assert!(search.results.borrow().is_none());
        assert!(!search.background.as_ref().unwrap().auto.as_ref().unwrap().active.get());
        let before = probes.get();
        tick();
        assert_eq!(probes.get(), before);
        store.borrow_mut().apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        begin();
        unsafe { DestroyWindow(window) }.unwrap();
        drop(state);
        release.take().unwrap().send(()).unwrap();
        assert_eq!(published.get(), 2);
    }

    fn exercise_original(table_cell: bool) {
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 원본 확인" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let store = RefCell::new(store);
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let (version, expected, coordinate, bad_location) = if table_cell {
            let title = "표 원본 대조";
            let authored = editor.paste_body(blank, at, at, title).unwrap().version;
            let mut version = editor.insert_table(authored, TextPosition { byte: title.len(), ..at }, 1, 2).unwrap();
            let anchor = Paragraph { section: 0, index: 1 };
            let table = editor.tables(version, anchor).unwrap()[0];
            for (column, replacement) in [(0, "다른 셀 47000"), (1, "선택한 셀 47000")] {
                let paragraph = CellParagraph { table, row: 0, column, paragraph: 0 };
                version = editor.replace_cell_text(ReplaceCellText {
                    version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let invalid = DocumentSourceLocation::Cell(CellParagraph { table, row: 0, column: 2, paragraph: 0 });
            (version, "선택한 셀 47000", "행 1 · 열 2 · 셀 문단 1", Some(invalid))
        } else {
            let version = editor.paste_body(blank, at, at, "첫째 47000\n선택한 둘째 47000").unwrap().version;
            (version, "선택한 둘째 47000", "2번째 문단", None)
        };
        for (name, format) in [("same.hwp", DocumentFormat::Hwp), ("same.hwpx", DocumentFormat::Hwpx)] {
            let path = linked.join(name);
            let bytes = editor.encode_document(version, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let relative = FolderRelativePath::parse(Path::new(name)).unwrap();
            let revision = store.borrow().state().revision();
            if let Some(location) = bad_location {
                let token = LinkedOriginal::bind(&mut store.borrow_mut(), workspace, revision, folder,
                    relative.clone(), sha2::Sha256::digest(&bytes).into(), location).unwrap();
                assert!(original_source_text(&token, &mut store.borrow_mut()).is_err());
            }
            let sources = RefCell::new(native::NativeSources::new(&store.borrow(), workspace, revision, folder, vec![relative]).unwrap());
            let reads = Cell::new(0);
            let reader = |store: &WorkspaceStore, workspace, folder, path: &FolderRelativePath| {
                reads.set(reads.get() + 1);
                store.read_linked_original_snapshot(workspace, folder, path)
            };
            let find = |query: &str, question| {
                let hits = sources.borrow_mut().search(&mut store.borrow_mut(), &reader, query, question)?;
                Ok((hits.citations.into_iter().map(|hit| (citation_location(&hit), SearchCitation::Native(hit))).collect(), false, sources.borrow().unavailable_count()))
            };
            let preview = |hit: &SearchCitation| match hit {
                SearchCitation::Native(hit) => sources.borrow().preview(&mut store.borrow_mut(), &reader, hit),
                _ => panic!("native hit"),
            };
            let bind = |hit: &SearchCitation| match hit {
                SearchCitation::Native(hit) => sources.borrow().bind_original(&mut store.borrow_mut(), hit)
                    .map(OriginalBinding::Native),
                _ => panic!("native hit"),
            };
            let reopen = |token: &OriginalBinding| match token {
                OriginalBinding::Native(token) => original_source_text(token, &mut store.borrow_mut()),
                _ => panic!("native token"),
            };
            let state = DialogState::new(Stage::Search(Search {
                background: None,
                original: Some(OriginalActions { bind: &bind, open: &reopen, pending_tab: None }),
                bound_original: RefCell::new(None), count: 1, questions: true, refresh: true,
                last_mode: Cell::new(None), find: Some(&find), preview: &preview, results: RefCell::new(None),
                selected: RefCell::new(None), insufficient: Cell::new(false),
            }));
            let Stage::Search(search) = &state.stage else { unreachable!() };
            let template = dialog_template("합성", 296, &SEARCH_CONTROLS);
            let module = unsafe { GetModuleHandleW(None) }.unwrap();
            let window = unsafe {
                CreateDialogIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), None,
                    Some(dialog_proc), LPARAM((&state as *const DialogState<'_>) as isize))
            }.unwrap();
            let result = (|| -> windows::core::Result<()> {
                assert!(!unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
                set_text(window, QUERY, "47000")?;
                search.handle(window, SEARCH, 0)?;
                send(window, MATCHES, LB_SETCURSEL, Some(WPARAM(1)), None)?;
                std::fs::write(&path, b"changed after search").unwrap();
                search.handle(window, MATCHES, LBN_SELCHANGE)?;
                assert!(!unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
                std::fs::write(&path, &bytes).unwrap();
                let before_selection = path.with_extension("before-selection");
                std::fs::rename(&path, &before_selection).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                search.handle(window, MATCHES, LBN_SELCHANGE)?;
                assert!(!unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
                assert!(!unsafe { IsWindowEnabled(control(window, CHOOSE)?) }.as_bool());
                std::fs::remove_file(&path).unwrap();
                std::fs::rename(before_selection, &path).unwrap();
                search.handle(window, MATCHES, LBN_SELCHANGE)?;
                assert!(unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
                assert!(!search.handle(window, MATCHES, LBN_DBLCLK)?);
                assert!(search.selected.borrow().is_none());
                let text = |id| -> windows::core::Result<String> {
                    let item = control(window, id)?;
                    let mut buffer = [0; 256];
                    let len = unsafe { GetWindowTextW(item, &mut buffer) } as usize;
                    Ok(String::from_utf16_lossy(&buffer[..len]))
                };
                assert_eq!(text(EXCERPT)?, expected);
                assert_eq!(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() }, control(window, EXCERPT)?);
                assert!(text(EXCERPT_LABEL)?.contains(coordinate));
                if !table_cell {
                    let current_hit = || {
                        let results = search.results.borrow();
                        let SearchCitation::Native(hit) = &results.as_ref().unwrap().citations[1] else { panic!("native hit") };
                        hit.clone()
                    };
                    let prior = current_hit();
                    let relative = FolderRelativePath::parse(Path::new(name)).unwrap();
                    let (_, original_id) = store.borrow().read_linked_original_snapshot(workspace, folder, &relative).unwrap();
                    let mut changed_editor = open();
                    let blank = changed_editor.create_document().unwrap();
                    let changed = changed_editor.paste_body(blank, at, at, "첫째 47000\n수정한 둘째 47000").unwrap().version;
                    let changed_bytes = changed_editor.encode_document(changed, format).unwrap();
                    std::fs::write(&path, &changed_bytes).unwrap();
                    let (observed_bytes, changed_id) = store.borrow().read_linked_original_snapshot(workspace, folder, &relative).unwrap();
                    assert_eq!(changed_id, original_id);
                    assert_ne!(sha2::Sha256::digest(&observed_bytes), sha2::Sha256::digest(&bytes));

                    let before_timer = reads.get();
                    unsafe { SendMessageW(window, WM_TIMER, Some(WPARAM(1)), None) };
                    assert_eq!(reads.get(), before_timer);
                    assert_eq!(current_hit(), prior);
                    assert!(unsafe { IsWindowEnabled(control(window, REFRESH)?) }.as_bool());
                    search.handle(window, REFRESH, 0)?;
                    let updated = current_hit();
                    assert_eq!(updated.reference(), prior.reference());
                    assert_ne!(updated, prior);
                    assert!(sources.borrow().read(&prior).is_err());
                    assert!(!unsafe { IsWindowEnabled(control(window, CHOOSE)?) }.as_bool());
                    assert!(text(EXCERPT)?.is_empty());
                    send(window, MATCHES, LB_SETCURSEL, Some(WPARAM(1)), None)?;
                    search.handle(window, MATCHES, LBN_SELCHANGE)?;
                    search.handle(window, OPEN_ORIGINAL, 0)?;
                    assert_eq!(text(EXCERPT)?, "수정한 둘째 47000");

                    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
                    search.handle(window, REFRESH, 0)?;
                    assert!(search.results.borrow().as_ref().unwrap().citations.is_empty());
                    assert!(text(STATUS)?.contains("읽기 불가"));
                    assert!(sources.borrow().read(&updated).is_err());
                    drop(lock);

                    search.handle(window, REFRESH, 0)?;
                    let after_lock = current_hit();
                    assert_ne!(after_lock, updated);
                    std::fs::remove_file(&path).unwrap();
                    search.handle(window, REFRESH, 0)?;
                    assert!(search.results.borrow().as_ref().unwrap().citations.is_empty());
                    assert!(sources.borrow().read(&after_lock).is_err());
                    assert!(text(STATUS)?.contains("읽기 불가"));

                    std::fs::write(&path, &bytes).unwrap();
                    search.handle(window, REFRESH, 0)?;
                    send(window, MATCHES, LB_SETCURSEL, Some(WPARAM(1)), None)?;
                    search.handle(window, MATCHES, LBN_SELCHANGE)?;
                    assert!(unsafe { IsWindowEnabled(control(window, OPEN_ORIGINAL)?) }.as_bool());
                }
                let parked = path.with_extension("parked");
                std::fs::rename(&path, &parked).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                assert!(!search.handle(window, OPEN_ORIGINAL, 0)?);
                assert!(text(EXCERPT)?.is_empty());
                assert!(text(STATUS)?.contains("바뀌었습니다"));
                assert!(search.selected.borrow().is_none());

                let select_again = || -> windows::core::Result<()> {
                    search.handle(window, SEARCH, 0)?;
                    send(window, MATCHES, LB_SETCURSEL, Some(WPARAM(1)), None)?;
                    search.handle(window, MATCHES, LBN_SELCHANGE)?;
                    Ok(())
                };
                select_again()?;
                let locked = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
                assert!(!search.handle(window, OPEN_ORIGINAL, 0)?);
                assert!(text(EXCERPT)?.is_empty());
                drop(locked);

                select_again()?;
                store.borrow_mut().apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                assert!(!search.handle(window, OPEN_ORIGINAL, 0)?);
                assert!(text(EXCERPT)?.is_empty());
                assert!(text(STATUS)?.contains("업무"));
                search.handle(window, REFRESH, 0)?;
                assert!(search.results.borrow().is_none());
                assert!(text(STATUS)?.contains("업무"));
                store.borrow_mut().apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                Ok(())
            })();
            unsafe { DestroyWindow(window) }.unwrap();
            result.unwrap();
        }
    }
}

#[cfg(test)]
mod g009_drop_tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand};
    use windows::Win32::{
        Foundation::{GlobalFree, HGLOBAL},
        System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        UI::{Shell::DROPFILES, WindowsAndMessaging::{CreateDialogIndirectParamW, DestroyWindow}},
    };

    const REFUSED: &str = "HWP, HWPX, TXT, MD 파일 한 개를 놓거나 붙여넣으세요.";

    /// The shell file list that a drop or a file paste hands to the selection window.
    fn file_list(paths: &[PathBuf]) -> HGLOBAL {
        let wide: Vec<u16> = paths.iter()
            .flat_map(|path| path.as_os_str().encode_wide().chain([0])).chain([0]).collect();
        let header = size_of::<DROPFILES>();
        let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, header + wide.len() * size_of::<u16>()) }.unwrap();
        unsafe {
            let buffer = GlobalLock(memory).cast::<u8>();
            assert!(!buffer.is_null());
            buffer.cast::<DROPFILES>().write(DROPFILES {
                pFiles: header as u32, fWide: windows::core::BOOL(1), ..Default::default()
            });
            std::ptr::copy_nonoverlapping(wide.as_ptr(), buffer.add(header).cast(), wide.len());
            let _ = GlobalUnlock(memory);
        }
        memory
    }

    fn dropped(paths: &[PathBuf]) -> Option<PathBuf> {
        let memory = file_list(paths);
        let path = single_drop_file(HDROP(memory.0));
        let _ = unsafe { GlobalFree(Some(memory)) };
        path
    }

    fn status(window: HWND) -> String {
        let status = control(window, STATUS).unwrap();
        let mut units = vec![0; unsafe { GetWindowTextLengthW(status) } as usize + 1];
        let read = unsafe { GetWindowTextW(status, &mut units) } as usize;
        String::from_utf16(&units[..read]).unwrap()
    }

    fn browser(store: &WorkspaceStore, workspace: WorkspaceId, folder: FolderId, native_only: bool) -> Browser<'_> {
        Browser {
            store, workspace, roots: vec![folder], files: Vec::new(),
            selected_file: Cell::new(None), registered_rows: RefCell::new(Vec::new()),
            selected_registered: RefCell::new(Vec::new()), pdf: false, native_only,
            cursor: RefCell::new(None), selected: RefCell::new(None), attach: Cell::new(false),
            supplied_file: RefCell::new(None),
        }
    }

    #[test]
    fn g009_a_drop_or_file_paste_gives_exactly_one_path() {
        let scratch = tempfile::tempdir().unwrap();
        let first = scratch.path().join("참고 자료 😀.hwpx");
        let second = scratch.path().join("둘째.md");
        assert_eq!(dropped(std::slice::from_ref(&first)), Some(first.clone()));
        assert_eq!(dropped(&[first, second]), None, "several files are refused, not narrowed to one");
        assert_eq!(dropped(&[]), None);
    }

    #[test]
    fn g009_only_hwp_hwpx_txt_and_md_files_attach_without_a_folder() {
        for name in ["a.hwp", "b.HWPX", "c.Txt", "d.md"] {
            assert!(is_temporary_file(Path::new(name)), "{name}");
        }
        for name in ["e.pdf", "f.docx", "g.xlsx", "h", "i.md.bak", "j.hwp.lnk"] {
            assert!(!is_temporary_file(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn g009_the_selection_window_takes_one_pasted_file_and_refuses_the_rest() {
        let scratch = tempfile::tempdir().unwrap();
        let linked = scratch.path().join("linked");
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&linked).unwrap();
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 임시 자료" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &linked).unwrap();
        let valid = scratch.path().join("근거 😀.hwpx");

        let state = DialogState::new(Stage::Browse(browser(&store, workspace, folder, false)));
        let Stage::Browse(browser_state) = &state.stage else { unreachable!() };
        let module = unsafe { GetModuleHandleW(None) }.unwrap();
        let template = dialog_template("합성", 289, &BROWSER_CONTROLS);
        let window = unsafe {
            CreateDialogIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), None,
                Some(dialog_proc), LPARAM((&state as *const DialogState<'_>) as isize))
        }.unwrap();
        // The file paste button reads the file list the clipboard would hold.
        let paste = |paths: &[PathBuf]| -> windows::core::Result<bool> {
            browser_state.supplied_file.replace(None);
            let memory = file_list(paths);
            crate::clipboard::SYNTHETIC_FILE_CLIPBOARD.set(Some(HDROP(memory.0)));
            let taken = browser_state.handle(window, PASTE_FILE, 0);
            let unused = crate::clipboard::SYNTHETIC_FILE_CLIPBOARD.take();
            let _ = unsafe { GlobalFree(Some(memory)) };
            assert!(unused.is_none(), "the paste read the file list");
            taken
        };
        let result = (|| -> windows::core::Result<()> {
            set_text(window, STATUS, "")?;
            assert!(paste(std::slice::from_ref(&valid))?);
            assert_eq!(browser_state.supplied_file.borrow().as_deref(), Some(valid.as_path()));
            assert_eq!(status(window), "");
            for refused in [
                vec![valid.clone(), scratch.path().join("둘째.txt")],
                vec![PathBuf::from("상대 경로.hwp")],
                vec![scratch.path().join("근거.pdf")],
                vec![scratch.path().join("근거.docx")],
            ] {
                set_text(window, STATUS, "")?;
                assert!(!paste(&refused)?, "{refused:?}");
                assert!(browser_state.supplied_file.borrow().is_none(), "{refused:?}");
                assert_eq!(status(window), REFUSED, "{refused:?}");
            }
            Ok(())
        })();
        unsafe { DestroyWindow(window) }.unwrap();
        result.unwrap();
        drop(state);

        // The window that opens linked originals only never takes a temporary file.
        let native_only = browser(&store, workspace, folder, true);
        assert!(!native_only.supply_file(HWND::default(), Some(valid)).unwrap());
        assert!(native_only.supplied_file.borrow().is_none());
    }
}
