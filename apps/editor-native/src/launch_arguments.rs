use std::ffi::{OsStr, OsString};
use std::os::windows::{ffi::{OsStrExt, OsStringExt}, fs::MetadataExt};
use std::path::{Component, Path, PathBuf, Prefix, absolute};
use std::{env, fmt, fs, io};

use windows::core::PCWSTR;

use crate::file_dialog::document_format;

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LaunchArguments {
    Blank,
    Open(PathBuf),
    /// 새 문서 (Alt+N) from a running window: a blank document, without the startup recovery
    /// check that the first window already made, as Hangul's new window opens.
    NewWindow,
    /// A link's or 상호 참조's 새 창으로 from a running window: the document, and where in it the
    /// caret goes, as the link in that window led.
    OpenAt(PathBuf, LaunchPlace),
}

/// Where 새 창으로 puts the caret in the document it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LaunchPlace {
    /// A body place (section, paragraph, byte), as a 상호 참조's target stands in the file.
    Body { section: usize, index: usize, byte: usize },
    /// A link's target after the `?`, by its 대상 종류 (0 a bookmark's name, 1 to 4 `#` and the ID
    /// of an outline paragraph, table, picture or equation).
    Link { target_type: u32, mark: String },
}

/// The option a running window passes when Alt+N starts another window.
pub(crate) const NEW_WINDOW_OPTION: &str = "--new-window";
/// The options a running window passes before the document for 새 창으로: `--at=s,p,b` or
/// `--link=type,mark`.
const AT_OPTION: &str = "--at=";
const LINK_OPTION: &str = "--link=";

impl LaunchPlace {
    /// The option that names this place on another window's command line.
    pub(crate) fn option(&self) -> OsString {
        match self {
            Self::Body { section, index, byte } => format!("{AT_OPTION}{section},{index},{byte}").into(),
            Self::Link { target_type, mark } => format!("{LINK_OPTION}{target_type},{mark}").into(),
        }
    }

    /// The place `argument` names, None when it is not a place option, and an error when it is
    /// one but malformed.
    fn parse(argument: &OsStr) -> Result<Option<Self>, LaunchArgumentError> {
        let Some(text) = argument.to_str() else { return Ok(None) };
        if let Some(numbers) = text.strip_prefix(AT_OPTION) {
            let parts: Vec<_> = numbers.split(',').map(str::parse::<usize>).collect();
            return match parts.as_slice() {
                [Ok(section), Ok(index), Ok(byte)] => Ok(Some(Self::Body { section: *section, index: *index, byte: *byte })),
                _ => Err(LaunchArgumentError::UnknownOption),
            };
        }
        if let Some(rest) = text.strip_prefix(LINK_OPTION) {
            return match rest.split_once(',') {
                Some((kind, mark)) if !mark.is_empty() => kind.parse().map(|target_type| Some(Self::Link { target_type, mark: mark.to_owned() }))
                    .map_err(|_| LaunchArgumentError::UnknownOption),
                _ => Err(LaunchArgumentError::UnknownOption),
            };
        }
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaunchArgumentError {
    TooManyArguments,
    UnknownOption,
    InvalidPath,
    NonLocalPath,
    UnsupportedFormat,
    ReparsePath,
    MissingFile,
    NotAFile,
    InspectFailed,
}

impl fmt::Display for LaunchArgumentError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::TooManyArguments => "시작할 때 한글 문서는 한 개만 열 수 있습니다.",
            Self::UnknownOption => "지원하지 않는 시작 옵션입니다.",
            Self::InvalidPath => "시작할 문서의 파일 경로를 확인하세요.",
            Self::NonLocalPath => "로컬 Windows 드라이브의 문서 경로를 지정하세요.",
            Self::UnsupportedFormat => "시작할 때 HWP 또는 HWPX 파일을 지정하세요.",
            Self::ReparsePath => "연결 또는 온라인 전용 위치의 문서는 시작할 때 열 수 없습니다.",
            Self::MissingFile => "시작할 문서를 찾을 수 없습니다.",
            Self::NotAFile => "시작할 문서에는 일반 파일을 지정하세요.",
            Self::InspectFailed => "시작할 문서의 경로나 접근 권한을 확인하세요.",
        })
    }
}

impl std::error::Error for LaunchArgumentError {}

/// Accept arguments after the executable name. The caller owns opening the selected file.
pub(crate) fn parse_launch_arguments(
    args: impl IntoIterator<Item = OsString>,
) -> Result<LaunchArguments, LaunchArgumentError> {
    let mut args = args.into_iter();
    let Some(argument) = args.next() else { return Ok(LaunchArguments::Blank) };
    if let Some(place) = LaunchPlace::parse(&argument)? {
        let Some(document) = args.next() else { return Err(LaunchArgumentError::InvalidPath) };
        if args.next().is_some() {
            return Err(LaunchArgumentError::TooManyArguments);
        }
        return local_document_path(document, env::current_dir).map(|path| LaunchArguments::OpenAt(path, place));
    }
    if args.next().is_some() {
        return Err(LaunchArgumentError::TooManyArguments);
    }
    if argument == NEW_WINDOW_OPTION {
        return Ok(LaunchArguments::NewWindow);
    }
    local_document_path(argument, env::current_dir).map(LaunchArguments::Open)
}

fn local_document_path(
    argument: OsString,
    working_directory: impl FnOnce() -> io::Result<PathBuf>,
) -> Result<PathBuf, LaunchArgumentError> {
    use LaunchArgumentError as Error;

    let mut units = argument.encode_wide();
    let first = units.next().ok_or(Error::InvalidPath)?;
    if first == u16::from(b'-') || first == u16::from(b'/') && !units.next().is_some_and(separator) {
        return Err(Error::UnknownOption);
    }
    if argument.encode_wide().last().is_some_and(separator) {
        return Err(Error::InvalidPath);
    }

    let requested = PathBuf::from(argument);
    let path = match requested.components().next() {
        Some(Component::Prefix(prefix)) => {
            if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                return Err(Error::NonLocalPath);
            }
            if !rooted_disk(&requested, prefix.kind()) {
                return Err(Error::InvalidPath);
            }
            requested
        }
        Some(Component::RootDir) | None => return Err(Error::InvalidPath),
        _ => working_directory().map_err(|_| Error::InspectFailed)?.join(requested),
    };
    validate_names(&path)?;
    if document_format(&path).is_none() {
        return Err(Error::UnsupportedFormat);
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else { return Err(Error::NonLocalPath) };
    let drive = match prefix.kind() {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) if rooted_disk(&path, prefix.kind()) => drive,
        _ => return Err(Error::NonLocalPath),
    };
    if !local_drive(drive) {
        return Err(Error::NonLocalPath);
    }

    let path = absolute(&path).map_err(|_| Error::InvalidPath)?;
    inspect_file(&path)?;
    Ok(path)
}

fn separator(unit: u16) -> bool {
    unit == u16::from(b'/') || unit == u16::from(b'\\')
}

fn rooted_disk(path: &Path, prefix: Prefix<'_>) -> bool {
    match prefix {
        Prefix::Disk(_) => path.is_absolute(),
        Prefix::VerbatimDisk(_) => path.as_os_str().encode_wide().nth(6) == Some(u16::from(b'\\')),
        _ => false,
    }
}

fn validate_names(path: &Path) -> Result<(), LaunchArgumentError> {
    let verbatim = matches!(path.components().next(), Some(Component::Prefix(prefix))
        if matches!(prefix.kind(), Prefix::VerbatimDisk(_)));
    for component in path.components() {
        match component {
            Component::Normal(name) if !regular_name(name) => return Err(LaunchArgumentError::InvalidPath),
            Component::CurDir | Component::ParentDir if verbatim => return Err(LaunchArgumentError::InvalidPath),
            _ => {}
        }
    }
    Ok(())
}

fn regular_name(name: &OsStr) -> bool {
    let units: Vec<_> = name.encode_wide().collect();
    if units.last().is_some_and(|&unit| unit == u16::from(b' ') || unit == u16::from(b'.'))
        || units.iter().any(|&unit| unit < 32 || u8::try_from(unit).is_ok_and(|byte| b"<>:\"|?*/\\".contains(&byte)))
    {
        return false;
    }
    let stem = units.split(|&unit| unit == u16::from(b'.')).next().unwrap_or(&[]);
    let end = stem.iter().rposition(|&unit| unit != u16::from(b' ')).map_or(0, |index| index + 1);
    let stem = &stem[..end];
    let dos = OsString::from_wide(stem);
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].iter().any(|device| dos.eq_ignore_ascii_case(device)) {
        return false;
    }
    if stem.len() == 4 && matches!(stem[3], 0x31..=0x39 | 0x00b9 | 0x00b2 | 0x00b3) {
        let port = OsString::from_wide(&stem[..3]);
        return !port.eq_ignore_ascii_case("COM") && !port.eq_ignore_ascii_case("LPT");
    }
    true
}

fn local_drive(drive: u8) -> bool {
    windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: PCWSTR) -> u32);
    let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
    // Query the volume type before inspecting any requested file components.
    let kind = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_CDROM | DRIVE_RAMDISK)
}

fn inspect_file(path: &Path) -> Result<(), LaunchArgumentError> {
    use LaunchArgumentError as Error;

    let mut components = path.components().peekable();
    let (Some(Component::Prefix(prefix)), Some(Component::RootDir)) = (components.next(), components.next()) else {
        return Err(Error::InvalidPath);
    };
    let mut current = PathBuf::from(prefix.as_os_str());
    current.push(r"\");
    while let Some(component) = components.next() {
        let Component::Normal(part) = component else { return Err(Error::InvalidPath) };
        current.push(part);
        let metadata = fs::symlink_metadata(&current).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Error::MissingFile,
            io::ErrorKind::NotADirectory => Error::NotAFile,
            _ => Error::InspectFailed,
        })?;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Error::ReparsePath);
        }
        if components.peek().is_none() {
            return if metadata.is_file() { Ok(()) } else { Err(Error::NotAFile) };
        }
        if !metadata.is_dir() {
            return Err(Error::NotAFile);
        }
    }
    Err(Error::NotAFile)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(paths: &[&str]) -> Result<LaunchArguments, LaunchArgumentError> {
        parse_launch_arguments(paths.iter().map(OsString::from))
    }

    #[test]
    fn blank_launch_and_extra_arguments_are_distinct() {
        assert_eq!(parse(&[]), Ok(LaunchArguments::Blank));
        assert_eq!(parse(&[NEW_WINDOW_OPTION]), Ok(LaunchArguments::NewWindow), "Alt+N's new window");
        assert_eq!(parse(&["--new-window-x"]), Err(LaunchArgumentError::UnknownOption));
        assert_eq!(parse(&["first.hwp", "second.hwpx"]), Err(LaunchArgumentError::TooManyArguments));
        assert_eq!(parse(&[""]), Err(LaunchArgumentError::InvalidPath));
        for option in ["--help", "-test.hwp", "/?", "/open.hwp"] {
            assert_eq!(parse(&[option]), Err(LaunchArgumentError::UnknownOption), "{option}");
        }
    }

    /// 새 창으로 names the place before the document; the place goes with the file.
    #[test]
    fn a_new_window_for_a_link_opens_its_document_at_the_place() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("다른 문서.hwpx");
        fs::write(&path, b"synthetic").unwrap();
        let places = [
            LaunchPlace::Body { section: 1, index: 12, byte: 9 },
            LaunchPlace::Link { target_type: 0, mark: "갈피, 1".to_owned() },
            LaunchPlace::Link { target_type: 2, mark: "#1273521928".to_owned() },
        ];
        for place in places {
            let parsed = parse_launch_arguments([place.option(), path.clone().into_os_string()]);
            assert_eq!(parsed, Ok(LaunchArguments::OpenAt(path.clone(), place.clone())), "{place:?}");
            let alone = parse_launch_arguments([place.option()]);
            assert_eq!(alone, Err(LaunchArgumentError::InvalidPath), "{place:?}");
            let extra = parse_launch_arguments([place.option(), path.clone().into_os_string(), path.clone().into_os_string()]);
            assert_eq!(extra, Err(LaunchArgumentError::TooManyArguments), "{place:?}");
        }
        assert_eq!(LaunchPlace::Body { section: 0, index: 3, byte: 6 }.option(), OsString::from("--at=0,3,6"));
        for bad in ["--at=1,2", "--at=a,b,c", "--at=1,2,3,4", "--link=0,", "--link=x,a", "--link=3"] {
            assert_eq!(parse(&[bad, path.to_str().unwrap()]), Err(LaunchArgumentError::UnknownOption), "{bad}");
        }
        assert_eq!(parse_launch_arguments([LaunchPlace::Link { target_type: 0, mark: "a".to_owned() }.option(), scratch.path().join("없음.hwp").into_os_string()]),
            Err(LaunchArgumentError::MissingFile));
    }

    #[test]
    fn existing_ascii_extensions_preserve_unicode_and_relative_paths_without_writing() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path();
        let nested = base.join("하위 경로");
        fs::create_dir(&nested).unwrap();
        for name in ["공문 📝.Hwp", "회의 결과 🙂.HwPx", "--명시적 문서.HWP"] {
            let path = base.join(name);
            let bytes = b"synthetic bytes only needed by the file opener";
            fs::write(&path, bytes).unwrap();
            let ordinary = parse_launch_arguments([path.clone().into_os_string()]).unwrap();
            assert_eq!(ordinary, LaunchArguments::Open(path.clone()));
            let extended = path.canonicalize().unwrap();
            let verbatim = parse_launch_arguments([extended.clone().into_os_string()]).unwrap();
            assert_eq!(verbatim, LaunchArguments::Open(extended));

            let relative = Path::new("하위 경로").join("..").join(name);
            let resolved = local_document_path(relative.into_os_string(), || Ok(base.to_path_buf())).unwrap();
            assert_eq!(resolved, path);
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn ambiguous_and_nonlocal_names_are_rejected_before_file_inspection() {
        use LaunchArgumentError as Error;

        for external in [r"\\server\share\파일.hwp", r"//server/share/file.hwpx", r"\\?\UNC\server\share\파일.hwp",
            r"\\.\C:\파일.hwp", r"\\?\GLOBALROOT\Device\HarddiskVolume1\file.hwp", r"\\?\C:file.hwp"] {
            assert_eq!(parse(&[external]), Err(Error::NonLocalPath), "{external}");
        }
        let relative = local_document_path("file.hwp".into(), || Ok(PathBuf::from(r"\\server\share\folder")));
        assert_eq!(relative, Err(Error::NonLocalPath));
        for invalid in [r"C:file.hwp", r"\file.hwp", r"C:\file.hwp\",
            r"C:\file.hwp:contents.hwpx", r"C:\folder.\file.hwpx", r"C:\question?.hwp",
            r"C:\Con.hwp", r"C:\nUl .Hwpx", r"C:\aux\file.hwpx", r"C:\COM1.hwp", r"C:\lpt².hwpx",
            r"C:\CONOUT$.hwp", r"C:\file.hwp "] {
            assert_eq!(parse(&[invalid]), Err(Error::InvalidPath), "{invalid}");
        }
    }

    #[test]
    fn extension_path_existence_and_regular_file_errors_remain_distinct() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path();
        let parse_file = |name: &str| parse_launch_arguments([base.join(name).into_os_string()]);
        fs::create_dir(base.join("folder.hwpx")).unwrap();
        fs::write(base.join("기존 파일.txt"), b"original").unwrap();
        assert_eq!(parse_file("folder.hwpx"), Err(LaunchArgumentError::NotAFile));
        assert_eq!(parse_file("기존 파일.txt"), Err(LaunchArgumentError::UnsupportedFormat));
        assert_eq!(parse_file("기존 파일.txt\\문서.hwp"), Err(LaunchArgumentError::NotAFile));
        assert_eq!(parse_file("missing.hwp"), Err(LaunchArgumentError::MissingFile));
        assert_eq!(fs::read(base.join("기존 파일.txt")).unwrap(), b"original");
        assert_eq!(fs::read_dir(base).unwrap().count(), 2);
    }
}
