//! Screen state the native editor keeps per Windows profile: the editor
//! window's normal position, size and maximized state, and whether the left
//! workspace pane is shown. Each value is a small versioned JSON file in the
//! profile's view preferences folder. A missing, damaged or newer file means
//! the built-in default and is never rewritten by a reader.

use std::{
    fmt, fs,
    io::{self, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

const SCHEMA: u32 = 1;
const MAX_BYTES: u64 = 1024;
const REPARSE_POINT: u32 = 0x400;
const PLACEMENT_FILE: &str = "window-placement-v1.json";
const WORKSPACE_PANE_FILE: &str = "workspace-pane-v1.json";
/// Largest frame edge Windows accepts.
const MAX_EDGE: i32 = 32_767;
pub const MIN_FRAME: (i32, i32) = (200, 160);

/// The editor frame in the workspace coordinates `GetWindowPlacement` reports.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowPlacementState {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub maximized: bool,
    /// DPI of the window when the frame was recorded.
    pub dpi: u32,
}

impl WindowPlacementState {
    pub fn is_valid(&self) -> bool {
        let (width, height) = (i64::from(self.right) - i64::from(self.left), i64::from(self.bottom) - i64::from(self.top));
        width >= i64::from(MIN_FRAME.0) && height >= i64::from(MIN_FRAME.1)
            && width <= i64::from(MAX_EDGE) && height <= i64::from(MAX_EDGE)
            && [self.left, self.top, self.right, self.bottom].iter().all(|edge| edge.abs() <= MAX_EDGE)
            && (48..=960).contains(&self.dpi)
    }
}

#[derive(Debug)]
pub enum ScreenStateError {
    InvalidDirectory,
    InvalidValue,
    UnsupportedSchema(u32),
    Corrupt,
    Io(io::Error),
}

impl fmt::Display for ScreenStateError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidDirectory | Self::Io(_) => "화면 상태를 저장할 폴더에 접근할 수 없습니다.",
            Self::InvalidValue => "저장할 수 없는 화면 상태입니다.",
            Self::UnsupportedSchema(_) => "지원하지 않는 화면 상태 형식입니다. 파일은 그대로 두었습니다.",
            Self::Corrupt => "화면 상태 파일을 읽을 수 없습니다. 파일은 그대로 두었습니다.",
        })
    }
}

impl std::error::Error for ScreenStateError {}

impl From<io::Error> for ScreenStateError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Deserialize)]
struct Header {
    schema: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementRecord {
    schema: u32,
    placement: WindowPlacementState,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PaneRecord {
    schema: u32,
    shown: bool,
}

pub struct ScreenStateStore {
    directory: PathBuf,
}

impl ScreenStateStore {
    pub fn open(directory: &Path) -> Result<Self, ScreenStateError> {
        let metadata = fs::symlink_metadata(directory).map_err(|_| ScreenStateError::InvalidDirectory)?;
        if !directory.is_absolute() || !metadata.is_dir() || metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(ScreenStateError::InvalidDirectory);
        }
        Ok(Self { directory: directory.to_owned() })
    }

    pub fn load_window_placement(&self) -> Result<Option<WindowPlacementState>, ScreenStateError> {
        let Some(record) = self.read::<PlacementRecord>(PLACEMENT_FILE)? else { return Ok(None) };
        if !record.placement.is_valid() {
            return Err(ScreenStateError::Corrupt);
        }
        Ok(Some(record.placement))
    }

    pub fn save_window_placement(&self, placement: WindowPlacementState) -> Result<(), ScreenStateError> {
        if !placement.is_valid() {
            return Err(ScreenStateError::InvalidValue);
        }
        self.read::<PlacementRecord>(PLACEMENT_FILE)?;
        self.write(PLACEMENT_FILE, &PlacementRecord { schema: SCHEMA, placement })
    }

    /// Whether the workspace pane was last shown. A profile without a record
    /// keeps the pane hidden.
    pub fn load_workspace_pane(&self) -> Result<Option<bool>, ScreenStateError> {
        Ok(self.read::<PaneRecord>(WORKSPACE_PANE_FILE)?.map(|record| record.shown))
    }

    pub fn save_workspace_pane(&self, shown: bool) -> Result<(), ScreenStateError> {
        self.read::<PaneRecord>(WORKSPACE_PANE_FILE)?;
        self.write(WORKSPACE_PANE_FILE, &PaneRecord { schema: SCHEMA, shown })
    }

    fn read<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, ScreenStateError> {
        let path = self.directory.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() && metadata.file_attributes() & REPARSE_POINT == 0 => {}
            Ok(_) => return Err(ScreenStateError::Corrupt),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        let mut bytes = Vec::new();
        fs::File::open(&path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(ScreenStateError::Corrupt);
        }
        let header: Header = serde_json::from_slice(&bytes).map_err(|_| ScreenStateError::Corrupt)?;
        if header.schema != SCHEMA {
            return Err(ScreenStateError::UnsupportedSchema(header.schema));
        }
        serde_json::from_slice(&bytes).map(Some).map_err(|_| ScreenStateError::Corrupt)
    }

    fn write(&self, name: &str, value: &impl Serialize) -> Result<(), ScreenStateError> {
        let bytes = serde_json::to_vec(value).map_err(|_| ScreenStateError::InvalidValue)?;
        let mut stage = tempfile::Builder::new().prefix(".screen-state-").tempfile_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        stage.persist(self.directory.join(name)).map_err(|error| error.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: WindowPlacementState = WindowPlacementState { left: 40, top: 30, right: 1090, bottom: 850, maximized: false, dpi: 144 };

    #[test]
    fn n017_window_placement_and_workspace_pane_survive_a_new_store_and_default_when_absent() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ScreenStateStore::open(scratch.path()).unwrap();
        assert_eq!(store.load_window_placement().unwrap(), None);
        assert_eq!(store.load_workspace_pane().unwrap(), None);
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);

        store.save_window_placement(FRAME).unwrap();
        store.save_workspace_pane(true).unwrap();
        let reopened = ScreenStateStore::open(scratch.path()).unwrap();
        assert_eq!(reopened.load_window_placement().unwrap(), Some(FRAME));
        assert_eq!(reopened.load_workspace_pane().unwrap(), Some(true));

        let maximized = WindowPlacementState { maximized: true, left: -1900, right: -100, ..FRAME };
        reopened.save_window_placement(maximized).unwrap();
        reopened.save_workspace_pane(false).unwrap();
        assert_eq!(store.load_window_placement().unwrap(), Some(maximized));
        assert_eq!(store.load_workspace_pane().unwrap(), Some(false));
    }

    #[test]
    fn n017_invalid_frames_and_newer_or_damaged_files_are_refused_without_rewrite() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ScreenStateStore::open(scratch.path()).unwrap();
        for invalid in [
            WindowPlacementState { right: FRAME.left + MIN_FRAME.0 - 1, ..FRAME },
            WindowPlacementState { bottom: FRAME.top + MIN_FRAME.1 - 1, ..FRAME },
            WindowPlacementState { right: FRAME.left - 10, ..FRAME },
            WindowPlacementState { left: -40_000, ..FRAME },
            WindowPlacementState { dpi: 0, ..FRAME },
        ] {
            assert!(matches!(store.save_window_placement(invalid), Err(ScreenStateError::InvalidValue)));
        }
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);

        let newer = br#"{"schema":2,"shown":true,"panes":[]}"#;
        let pane = scratch.path().join(WORKSPACE_PANE_FILE);
        fs::write(&pane, newer).unwrap();
        assert!(matches!(store.load_workspace_pane(), Err(ScreenStateError::UnsupportedSchema(2))));
        assert!(matches!(store.save_workspace_pane(false), Err(ScreenStateError::UnsupportedSchema(2))));
        assert_eq!(fs::read(&pane).unwrap(), newer);

        let placement = scratch.path().join(PLACEMENT_FILE);
        let off_limits = br#"{"schema":1,"placement":{"left":0,"top":0,"right":10,"bottom":10,"maximized":false,"dpi":96}}"#;
        fs::write(&placement, off_limits).unwrap();
        assert!(matches!(store.load_window_placement(), Err(ScreenStateError::Corrupt)));
        fs::write(&placement, b"{").unwrap();
        assert!(matches!(store.load_window_placement(), Err(ScreenStateError::Corrupt)));
        assert!(matches!(store.save_window_placement(FRAME), Err(ScreenStateError::Corrupt)));
        assert_eq!(fs::read(&placement).unwrap(), b"{");
        assert!(matches!(ScreenStateStore::open(Path::new("relative")), Err(ScreenStateError::InvalidDirectory)));
    }
}
