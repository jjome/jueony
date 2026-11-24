use std::os::windows::ffi::OsStringExt;
use std::{cell::{Cell, RefCell}, collections::BTreeMap, fmt, path::{Path, PathBuf}};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentSourceLocation, open,
    pdf_reference::PopplerPdfExtractor,
    temporary_references::{ExcelCitation, ExcelReference, MixedReferenceCitation, TemporaryReferenceError, TemporaryReferences, WordCitation, WordReference},
    reference_index::{Citation, ReferenceError, ReferenceIndex},
    workspaces::{FolderEntry, FolderEntryKind, FolderId, FolderRelativePath, LinkedFolderError, WorkspaceId, WorkspaceStore},
};
use sha2::{Digest, Sha256};

#[path = "reference_office_selection.rs"]
mod office;
use windows::{
    Win32::{
        Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::EM_SETLIMITTEXT,
            Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT,
                DialogBoxIndirectParamW, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
                ES_READONLY, ES_WANTRETURN, EndDialog, GetDlgItem, GetWindowLongPtrW,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK,
                LBN_SELCHANGE, LBS_EXTENDEDSEL, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_GETSEL,
                LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
                WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DROPFILES, WM_INITDIALOG, WS_BORDER,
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
const QUERY: u16 = 107;
const SEARCH: u16 = 108;
const MATCHES: u16 = 109;
const EXCERPT: u16 = 110;
const SOURCE: u16 = 111;
const INSUFFICIENT: u16 = 112;
const ATTACH: u16 = 113;
const PASTE_FILE: u16 = 114;
const FAILED: isize = 3;
const MAX_QUERY_BYTES: usize = 4 * 1024;
const DIALOG_STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((2 * size_of::<isize>()) as i32);

pub(crate) struct SelectedWorkspaceCitation {
    pub(crate) workspace: WorkspaceId,
    pub(crate) workspace_revision: u64,
    pub(crate) folder: FolderId,
    pub(crate) relative_path: FolderRelativePath,
    pub(crate) source_sha256: [u8; 32],
    pub(crate) index: ReferenceIndex,
    pub(crate) citation: Citation,
}

pub(crate) enum SelectedReference {
    Native(SelectedWorkspaceCitation),
    Temporary { references: TemporaryReferences, citation: Citation, revision: u64 },
    Pdf { references: TemporaryReferences, citation: MixedReferenceCitation },
    Excel { reference: ExcelReference, citation: ExcelCitation },
    Word { reference: WordReference, citation: WordCitation },
}

#[derive(Debug)]
pub(crate) enum ReferenceSelectionDialogError {
    InvalidOwner,
    NoWorkspace,
    InsufficientEvidence,
    WrongFormat,
    Read(LinkedFolderError),
    Document(DocumentError),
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
            Self::Read(error) => write!(output, "{error}"),
            Self::Document(DocumentError::ProtectedDocument) => {
                output.write_str("보호된 참고 문서에서 원문을 검색할 수 없습니다.")
            }
            Self::Document(_) => output.write_str("선택한 참고 문서를 읽을 수 없습니다."),
            Self::Reference(error) => write!(output, "{error}"),
            Self::Temporary(error) => write!(output, "{error}"),
            Self::Picker(error) => write!(output, "{error}"),
        }
    }
}

impl std::error::Error for ReferenceSelectionDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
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
    load_file: impl Fn(&WorkspaceStore, WorkspaceId, FolderId, &FolderRelativePath) -> Result<Vec<u8>, LinkedFolderError>,
    pick_file: impl FnOnce(HWND) -> Result<Option<PathBuf>, Box<dyn std::error::Error>>,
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
        pdf: pdf.is_some(),
        roots: snapshot.workspace(workspace).ok_or(NoWorkspace)?.linked_folders().iter().map(|root| root.id()).collect(),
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
    let (folder, paths) = browser.selected.into_inner().ok_or_else(|| Windows(display_error()))?;
    if paths.iter().all(|path| is_office(path.as_path())) {
        return office::select(owner, store, folder, paths, pdf, revision);
    }
    let mut index = ReferenceIndex::new(workspace).map_err(Reference)?;
    let mut sources = BTreeMap::new();
    for path in paths {
        let label = path.as_path().file_name().and_then(|name| name.to_str()).ok_or(WrongFormat)?;
        let bytes = load_file(store, workspace, folder, &path).map_err(Read)?;
        if path_format(path.as_path()).zip(bytes_format(&bytes)).is_none_or(|(name, actual)| name != actual) {
            return Err(WrongFormat);
        }
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let mut editor = open();
        let document = editor.open_document(&bytes).map_err(Document)?;
        let reference = index.attach(workspace, label.to_owned(), &editor, document).map_err(Reference)?;
        sources.insert(reference, (path, digest));
    }
    let ids: Vec<_> = sources.keys().copied().collect();
    let find = |query: &str| {
        let matches = index.find(workspace, &ids, query).map_err(|error| error.to_string())?;
        let rows = matches.citations.into_iter().map(|citation| {
            let (label, _) = index.read(workspace, &citation).map_err(|error| error.to_string())?;
            let row = format!("{} · {}", visible_text(label), citation_location(&citation));
            Ok((row, SearchCitation::Native(citation)))
        }).collect::<Result<Vec<_>, String>>()?;
        Ok((rows, matches.has_more))
    };
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Native(citation) => index.read(workspace, citation)
            .map(|(_, excerpt)| excerpt.to_owned()).map_err(|error| error.to_string()),
        _ => Err(WrongFormat.to_string()),
    };
    let citation = match search_citation(owner, ids.len(), &find, &preview)? {
        Some(SearchCitation::Native(citation)) => citation,
        Some(_) => return Err(WrongFormat),
        None => return Ok(None),
    };
    let (relative_path, source_sha256) = sources.remove(&citation.reference())
        .ok_or_else(|| Windows(display_error()))?;
    Ok(Some(SelectedReference::Native(SelectedWorkspaceCitation {
        workspace, workspace_revision: revision, folder, relative_path, source_sha256, index, citation,
    })))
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
    let find = |query: &str| {
        let mut active = store.borrow_mut();
        let matches = references.find(&mut active, &[id], query).map_err(|error| error.to_string())?;
        let label = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let rows = matches.citations.into_iter().map(|citation| {
            let row = format!("{} · {}", visible_text(label), citation_location(&citation));
            (row, SearchCitation::Native(citation))
        }).collect();
        Ok((rows, matches.has_more))
    };
    let preview = |hit: &SearchCitation| match hit {
        SearchCitation::Native(citation) => references.read_citation(&mut store.borrow_mut(), citation)
            .map(|(_, excerpt)| excerpt.to_owned()).map_err(|error| error.to_string()),
        _ => Err(WrongFormat.to_string()),
    };
    match search_citation(owner, 1, &find, &preview)? {
        Some(SearchCitation::Native(citation)) => Ok(Some(SelectedReference::Temporary { references, citation, revision })),
        Some(_) => Err(WrongFormat),
        None => Ok(None),
    }
}

fn search_citation(
    owner: HWND, count: usize, find: &SearchQuery<'_>, preview: &SearchPreview<'_>,
) -> Result<Option<SearchCitation>, ReferenceSelectionDialogError> {
    let search = DialogState::new(Stage::Search(Search {
        count, find, preview, results: RefCell::new(None), selected: RefCell::new(None),
        insufficient: Cell::new(false),
    }));
    if !run_dialog(owner, &search, "참고 자료 인용문 선택", 296, &SEARCH_CONTROLS)? {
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

struct Browser<'a> {
    store: &'a WorkspaceStore,
    workspace: WorkspaceId,
    roots: Vec<FolderId>,
    pdf: bool,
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
        set_rows(window, ROOTS, workspace.linked_folders().iter().map(|root| display_path(root.directory())))?;
        if let Some(root) = self.roots.first().copied() {
            send(window, ROOTS, LB_SETCURSEL, Some(WPARAM(0)), None)?;
            self.list(window, root, FolderRelativePath::root())
        } else {
            set_buttons(window, [(PARENT, false), (OPEN_FOLDER, false), (CHOOSE, false)])?;
            set_text(window, STATUS, "현재 업무에 연결된 폴더가 없습니다.")
        }
    }

    fn list(&self, window: HWND, root: FolderId, relative: FolderRelativePath) -> windows::core::Result<()> {
        let (entries, notice) = match self.store.list_folder(self.workspace, root, &relative) {
            Ok(listing) => {
                let entries: Vec<_> = listing.entries.into_iter().filter(|entry| {
                    entry.kind == FolderEntryKind::Directory || path_format(entry.path.as_path()).is_some()
                        || is_excel(entry.path.as_path()) || is_word(entry.path.as_path())
                        || (self.pdf && is_pdf(entry.path.as_path()))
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
        set_buttons(window, [(PARENT, has_parent), (OPEN_FOLDER, false), (CHOOSE, false)])?;
        set_text(window, STATUS, &notice)
    }

    fn handle(&self, window: HWND, id: u16, notification: u32) -> windows::core::Result<bool> {
        if id == PASTE_FILE && notification == 0 {
            let path = crate::clipboard::with_file_drop(window, single_drop_file).ok().flatten();
            return self.supply_file(window, path);
        }
        if id == ATTACH && notification == 0 {
            self.attach.set(true);
            return Ok(true);
        }
        if id == ROOTS && notification == LBN_SELCHANGE {
            if let Some(root) = selected_row(window, ROOTS)?.and_then(|row| self.roots.get(row).copied()) {
                self.list(window, root, FolderRelativePath::root())?;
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
        let files_only = !entries.is_empty() && entries.iter().all(|entry| entry.kind == FolderEntryKind::File);
        if id == FILES {
            if notification == LBN_SELCHANGE {
                set_buttons(window, [(OPEN_FOLDER, directory.is_some()), (CHOOSE, files_only)])?;
            }
            return Ok(false);
        }
        if id == CHOOSE {
            if files_only {
                let office_count = entries.iter().filter(|entry| is_office(entry.path.as_path())).count();
                if office_count != 0 && office_count != entries.len() {
                    set_text(window, STATUS, "HWP·HWPX와 PDF·DOCX·XLSX는 각각 선택해 검색하세요.")?;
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

#[derive(Clone)]
enum SearchCitation {
    Native(Citation),
    Office(office::OfficeHit),
}

impl SearchCitation {
    fn same_source(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Native(left), Self::Native(right)) => left.reference() == right.reference(),
            (Self::Office(left), Self::Office(right)) => left.same_source(right),
            _ => false,
        }
    }
}

type SearchQuery<'a> = dyn Fn(&str) -> Result<(Vec<(String, SearchCitation)>, bool), String> + 'a;
type SearchPreview<'a> = dyn Fn(&SearchCitation) -> Result<String, String> + 'a;

struct Search<'a> {
    count: usize,
    find: &'a SearchQuery<'a>,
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
        set_text(window, SOURCE, &format!("{}개 파일", self.count))?;
        send(window, QUERY, EM_SETLIMITTEXT, Some(WPARAM(MAX_QUERY_BYTES)), None)?;
        set_buttons(window, [(CHOOSE, false)])
    }

    fn reset(&self, window: HWND) -> windows::core::Result<()> {
        self.results.replace(None);
        set_rows(window, MATCHES, std::iter::empty())?;
        set_text(window, EXCERPT, "")?;
        set_buttons(window, [(CHOOSE, false)])
    }

    fn find(&self, window: HWND) -> windows::core::Result<()> {
        self.reset(window)?;
        let Some(query) = read_query(window)? else {
            return set_text(window, STATUS, "검색어를 UTF-8 4 KiB 이하로 입력하세요.");
        };
        match (self.find)(&query) {
            Ok((results, has_more)) => {
                let count = results.len();
                let status = if count == 0 {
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
            self.reset(window)?;
            set_text(window, STATUS, "검색할 원문을 입력한 뒤 찾기를 누르세요.")?;
        } else if id == SEARCH && notification == 0 {
            self.find(window)?;
        } else if (id == MATCHES && notification == LBN_SELCHANGE) || (id == CHOOSE && notification == 0) {
            let query = read_query(window)?;
            let row = selected_row(window, MATCHES)?;
            let results = self.results.borrow();
            let selected = results.as_ref().filter(|results| query.as_ref() == Some(&results.query))
                .and_then(|results| row.and_then(|row| results.citations.get(row)));
            let Some(citation) = selected else {
                set_buttons(window, [(CHOOSE, false)])?;
                set_text(window, EXCERPT, "")?;
                return Ok(false);
            };
            match (self.preview)(citation) {
                Ok(excerpt) => {
                    set_text(window, EXCERPT, &visible_text(&excerpt))?;
                    set_buttons(window, [(CHOOSE, true)])?;
                    if id == CHOOSE {
                        self.selected.replace(Some(citation.clone()));
                        return Ok(true);
                    }
                }
                Err(error) => {
                    set_text(window, EXCERPT, "")?;
                    set_buttons(window, [(CHOOSE, false)])?;
                    set_text(window, STATUS, &error)?;
                }
            }
        }
        Ok(false)
    }
}

fn citation_location(citation: &Citation) -> String {
    let location = match citation.location() {
        DocumentSourceLocation::Body(paragraph) => {
            format!("{}구역 본문 {}번째 문단", paragraph.section + 1, paragraph.index + 1)
        }
        DocumentSourceLocation::Cell(cell) => format!(
            "{}구역 {}번째 문단의 표 {} · 행 {} · 열 {} · 셀 문단 {}",
            cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
            usize::from(cell.row) + 1, usize::from(cell.column) + 1, cell.paragraph + 1,
        ),
    };
    let range = citation.bytes();
    format!("{location} · UTF-8 {}..{}", range.start, range.end)
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    visible_text(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

fn visible_text(value: &str) -> String {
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
                unsafe { DragAcceptFiles(window, true) };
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
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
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

const BROWSER_CONTROLS: [Control; 14] = [
    (CANCEL, BUTTON, [312, 248, 74, 16], TABS | BS_DEFPUSHBUTTON as u32, "취소"),
    (WORKSPACE, STATIC, [12, 10, 372, 12], 0, ""),
    (LABEL, STATIC, [12, 30, 142, 10], 0, "연결된 폴더"),
    (ROOTS, LIST, [12, 43, 142, 142], LIST_BOX, ""),
    (LABEL, STATIC, [164, 30, 222, 10], 0, "참고 파일 (Ctrl/Shift로 여러 개 선택)"),
    (FILES, LIST, [164, 43, 222, 142], LIST_BOX | LBS_EXTENDEDSEL as u32, ""),
    (FOLDER_PATH, EDIT, [12, 191, 374, 14], FIELD | ES_READONLY as u32, ""),
    (PARENT, BUTTON, [12, 214, 76, 15], TABS, "상위 폴더"),
    (OPEN_FOLDER, BUTTON, [94, 214, 76, 15], TABS, "폴더 열기"),
    (STATUS, STATIC, [12, 235, 372, 12], 0, ""),
    (ATTACH, BUTTON, [12, 248, 106, 16], TABS, "임시 참고 파일 선택"),
    (PASTE_FILE, BUTTON, [124, 248, 90, 16], TABS, "파일 붙여넣기"),
    (LABEL, STATIC, [12, 270, 372, 12], 0, "임시 참고 파일 한 개를 이 창에 놓을 수 있습니다."),
    (CHOOSE, BUTTON, [220, 248, 86, 16], TABS, "선택 파일 검색"),
];

const SEARCH_CONTROLS: [Control; 13] = [
    (CANCEL, BUTTON, [312, 269, 74, 16], TABS | BS_DEFPUSHBUTTON as u32, "취소"),
    (LABEL, STATIC, [12, 10, 372, 10], 0, "선택한 참고 문서"),
    (SOURCE, EDIT, [12, 23, 374, 14], FIELD | ES_READONLY as u32, ""),
    (LABEL, STATIC, [12, 45, 298, 10], 0, "찾을 문자열"),
    (QUERY, EDIT, [12, 58, 298, 15], FIELD, ""),
    (SEARCH, BUTTON, [318, 58, 68, 15], TABS, "찾기"),
    (LABEL, STATIC, [12, 83, 374, 10], 0, "검색 결과의 문서 위치"),
    (MATCHES, LIST, [12, 96, 374, 83], LIST_BOX, ""),
    (LABEL, STATIC, [12, 185, 374, 10], 0, "선택한 인용문 원문"),
    (EXCERPT, EDIT, [12, 198, 374, 51], TEXT_BOX, ""),
    (STATUS, STATIC, [12, 254, 372, 13], 0, ""),
    (INSUFFICIENT, BUTTON, [12, 269, 86, 16], TABS, "근거 부족"),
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
