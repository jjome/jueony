//! 동영상 넣기 and 소리 넣기: the dialogs, the poster a video shows on the page, and playing one in
//! the player Windows opens it with.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::hangul_dialog::{Control, Kind, Layout, c, field};
use crate::picture_files::{self, Pixels};
use crate::picture_form::{self as form, Form};
use crate::sound_recorder::{self, Recorder};

/// Files that only play: a document may name any file, and nothing else is ever opened.
const VIDEO_EXTENSIONS: [&str; 11] = ["mpg", "mpeg", "avi", "asf", "wmv", "mp4", "m4v", "mov", "mkv", "webm", "3gp"];
const SOUND_EXTENSIONS: [&str; 7] = ["wav", "mp3", "wma", "m4a", "aac", "flac", "mid"];

pub(crate) fn plays(extension: &str) -> bool {
    VIDEO_EXTENSIONS.iter().chain(&SOUND_EXTENSIONS).any(|known| extension.eq_ignore_ascii_case(known))
}

pub(crate) fn is_video(path: &Path) -> bool {
    let extension = picture_files::extension(path);
    VIDEO_EXTENSIONS.contains(&extension.as_str())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum VideoChoice {
    File { path: PathBuf, embed: bool, poster: Option<PathBuf> },
    Web { tag: String, poster: Option<PathBuf> },
}

const OK: u16 = IDOK.0 as u16;
const LOCAL: u16 = 11450;
const WEB: u16 = 11451;
const PATH: u16 = 11452;
const BROWSE: u16 = 11453;
const EMBED: u16 = 11454;
const TAG: u16 = 11455;
const POSTER: u16 = 11456;
const POSTER_BROWSE: u16 = 11457;

static VIDEO_LAYOUT: Layout = Layout { width: 480, height: 300, controls: &VIDEO_CONTROLS, decor: &[] };
static VIDEO_CONTROLS: [Control; 13] = [
    c(OK, Kind::DefaultButton, [386, 11, 82, 28], "넣기(&D)"),
    c(2, Kind::Button, [386, 45, 82, 28], "취소"),
    c(LOCAL, Kind::Radio, [16, 16, 200, 20], "로컬 동영상(&L)"),
    c(0, Kind::Label, [34, 42, 60, 20], "파일 이름"),
    field(PATH, [98, 42, 236, 22], ""),
    c(BROWSE, Kind::Button, [340, 41, 32, 24], "..."),
    c(EMBED, Kind::Check, [98, 70, 200, 20], "문서에 포함(&E)"),
    c(WEB, Kind::Radio, [16, 102, 200, 20], "웹 동영상(&W)"),
    c(0, Kind::Label, [34, 128, 70, 20], "동영상 태그"),
    c(TAG, Kind::TextArea, [34, 150, 338, 74], ""),
    c(0, Kind::Label, [16, 242, 76, 20], "대표 그림"),
    field(POSTER, [98, 242, 236, 22], ""),
    c(POSTER_BROWSE, Kind::Button, [340, 241, 32, 24], "..."),
];

/// 동영상 넣기.
pub(crate) fn choose_video(owner: HWND) -> Option<VideoChoice> {
    let outcome: RefCell<Option<VideoChoice>> = RefCell::new(None);
    let pick = |window: HWND, web: bool| {
        form::set_checked(window, LOCAL, !web);
        form::set_checked(window, WEB, web);
        for id in [PATH, BROWSE, EMBED] {
            form::enable(window, id, !web);
        }
        form::enable(window, TAG, web);
    };
    let open = |window: HWND| {
        form::set_checked(window, EMBED, true);
        pick(window, false);
    };
    let command = |window: HWND, id: u16, code: u16| {
        match (id, code) {
            (LOCAL, 0) => pick(window, false),
            (WEB, 0) => pick(window, true),
            (BROWSE, 0) => {
                let filters = [("동영상 파일", "*.mpg;*.mpeg;*.avi;*.asf;*.wmv;*.mp4;*.m4v;*.mov;*.mkv;*.webm;*.3gp")];
                if let Ok(Some(path)) = picture_files::choose_file(window, "동영상 넣기", &filters) {
                    form::set_text(window, PATH, &path.to_string_lossy());
                }
            }
            (POSTER_BROWSE, 0) => {
                if let Ok(Some(path)) = picture_files::choose_picture(window, "대표 그림") {
                    form::set_text(window, POSTER, &path.to_string_lossy());
                }
            }
            (OK, 0) => {
                let poster = form::text(window, POSTER);
                let poster = Some(poster.trim()).filter(|poster| !poster.is_empty()).map(PathBuf::from);
                let choice = if form::checked(window, WEB) {
                    let tag = form::text(window, TAG).trim().to_owned();
                    web_address(&tag).map(|_| VideoChoice::Web { tag, poster })
                } else {
                    let path = PathBuf::from(form::text(window, PATH).trim());
                    (path.is_file() && is_video(&path)).then(|| VideoChoice::File { path, embed: form::checked(window, EMBED), poster })
                };
                if choice.is_some() {
                    *outcome.borrow_mut() = choice;
                    form::close(window, OK);
                } else {
                    tell(window, if form::checked(window, WEB) {
                        "http 또는 https 주소가 든 동영상 태그를 붙여 넣으세요."
                    } else {
                        "동영상 파일(mpg·avi·asf·wmv·mp4 등)을 선택하세요."
                    });
                }
            }
            _ => return false,
        }
        true
    };
    form::run(owner, &Form { title: "동영상 넣기", layout: &VIDEO_LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    outcome.into_inner()
}

/// The files and choices of 소리 넣기.
#[derive(Debug)]
pub(crate) struct SoundChoice {
    pub(crate) path: PathBuf,
    pub(crate) embed: bool,
    /// 설명 달기: the icon's caption.
    pub(crate) description: String,
    /// Keeps a recording's temporary folder until the sound is in the document.
    pub(crate) _recording: Option<tempfile::TempDir>,
}

const DESCRIPTION: u16 = 11458;
const LISTEN: u16 = 11459;
const RECORD: u16 = 11460;
const STOP: u16 = 11461;
const RECORDED: u16 = 11462;
/// Sent by the recorder, not by a control.
const RECORD_TICK: u16 = 11463;
static SOUND_LAYOUT: Layout = Layout { width: 480, height: 188, controls: &SOUND_CONTROLS, decor: &[] };
static SOUND_CONTROLS: [Control; 13] = [
    c(OK, Kind::DefaultButton, [386, 11, 82, 28], "넣기(&D)"),
    c(2, Kind::Button, [386, 45, 82, 28], "취소"),
    c(0, Kind::Label, [16, 18, 78, 20], "소리 파일"),
    field(PATH, [98, 18, 236, 22], ""),
    c(BROWSE, Kind::Button, [340, 17, 32, 24], "..."),
    c(EMBED, Kind::Check, [98, 46, 150, 20], "문서에 포함(&E)"),
    c(LISTEN, Kind::Button, [262, 46, 72, 24], "재생(&P)"),
    c(0, Kind::Label, [16, 82, 78, 20], "설명 달기"),
    field(DESCRIPTION, [98, 82, 236, 22], ""),
    c(0, Kind::Label, [16, 120, 78, 20], "마이크"),
    c(RECORD, Kind::Button, [94, 118, 76, 24], "녹음(&R)"),
    c(STOP, Kind::Button, [176, 118, 76, 24], "중지(&T)"),
    c(RECORDED, Kind::Status, [264, 121, 204, 20], "10분까지 녹음합니다."),
];

/// 녹음 in 소리 넣기: what is being recorded, then the file it became.
#[derive(Default)]
struct Recording {
    recorder: RefCell<Option<Recorder>>,
    file: RefCell<Option<(tempfile::TempDir, PathBuf)>>,
}

impl Recording {
    /// The buttons while recording and while not.
    fn show(window: HWND, recording: bool) {
        for id in [PATH, BROWSE, LISTEN, RECORD] {
            form::enable(window, id, !recording);
        }
        form::enable(window, STOP, recording);
    }

    fn start(&self, window: HWND) {
        if self.recorder.borrow().is_some() {
            return;
        }
        match Recorder::start(window, RECORD_TICK) {
            Ok(recorder) => {
                *self.recorder.borrow_mut() = Some(recorder);
                Self::show(window, true);
                form::set_text(window, RECORDED, &format!("녹음 중 {}", sound_recorder::clock(0)));
            }
            Err(message) => tell(window, message),
        }
    }

    fn tick(&self, window: HWND) {
        let state = self.recorder.borrow().as_ref().map(|recorder| (recorder.seconds(), recorder.over()));
        match state {
            Some((_, true)) => {
                self.stop(window);
            }
            Some((seconds, false)) => form::set_text(window, RECORDED, &format!("녹음 중 {}", sound_recorder::clock(seconds))),
            // A late one, after 중지.
            None => {}
        }
    }

    /// Ends a recording under way and puts its file in 소리 파일; false when it gave no file.
    fn stop(&self, window: HWND) -> bool {
        let Some(recorder) = self.recorder.borrow_mut().take() else { return true };
        let samples = recorder.finish();
        Self::show(window, false);
        if samples.is_empty() {
            form::set_text(window, RECORDED, "");
            tell(window, "녹음된 소리가 없습니다. 마이크를 확인하세요.");
            return false;
        }
        let written = crate::send_documents::temporary_folder().and_then(|folder| {
            let path = folder.path().join("녹음.wav");
            std::fs::write(&path, sound_recorder::wav(&samples))?;
            Ok((folder, path))
        });
        let Ok((folder, path)) = written else {
            form::set_text(window, RECORDED, "");
            tell(window, "녹음을 파일로 저장하지 못했습니다. 디스크의 빈 자리를 확인하세요.");
            return false;
        };
        form::set_text(window, PATH, &path.to_string_lossy());
        // The file is a temporary one, so a link to it would soon point nowhere.
        form::set_checked(window, EMBED, true);
        *self.file.borrow_mut() = Some((folder, path));
        form::set_text(window, RECORDED, &format!("녹음함 {}", sound_recorder::clock(sound_recorder::length(&samples))));
        if sound_recorder::is_silent(&samples) {
            tell(window, "녹음에 소리가 들어 있지 않습니다. 마이크가 꺼져 있거나 Windows 설정의 개인 정보 및 보안 › 마이크에서 막혀 있을 수 있습니다.");
        }
        true
    }

    fn made(&self, path: &Path) -> bool {
        self.file.borrow().as_ref().is_some_and(|(_, file)| file == path)
    }
}

/// 소리 넣기.
pub(crate) fn choose_sound(owner: HWND) -> Option<SoundChoice> {
    let outcome: RefCell<Option<SoundChoice>> = RefCell::new(None);
    // Dropped on every way out of the dialog, which ends a recording and lets go of the microphone.
    let recording = Recording::default();
    let sound = |window: HWND| {
        let path = PathBuf::from(form::text(window, PATH).trim());
        let extension = picture_files::extension(&path);
        (path.is_file() && SOUND_EXTENSIONS.contains(&extension.as_str())).then_some(path)
    };
    let command = |window: HWND, id: u16, code: u16| {
        match (id, code) {
            (BROWSE, 0) => {
                if let Ok(Some(path)) = picture_files::choose_file(window, "소리 넣기", &[("소리 파일", "*.wav;*.mp3;*.wma;*.m4a;*.aac;*.flac;*.mid")]) {
                    form::set_text(window, PATH, &path.to_string_lossy());
                }
            }
            (LISTEN, 0) => match sound(window) {
                Some(path) => {
                    let _ = open_player(window, &path);
                }
                None => tell(window, "소리 파일을 선택하세요."),
            },
            (RECORD, 0) => recording.start(window),
            (STOP, 0) => {
                recording.stop(window);
            }
            (RECORD_TICK, 0) => recording.tick(window),
            (OK, 0) => {
                if !recording.stop(window) {
                    return true;
                }
                match sound(window) {
                    Some(path) => {
                        let embed = form::checked(window, EMBED) || recording.made(&path);
                        *outcome.borrow_mut() = Some(SoundChoice {
                            path, embed, description: form::text(window, DESCRIPTION).trim().to_owned(), _recording: None,
                        });
                        form::close(window, OK);
                    }
                    None => tell(window, "소리 파일을 선택하거나 녹음하세요."),
                }
            }
            _ => return false,
        }
        true
    };
    let open = |window: HWND| {
        form::set_checked(window, EMBED, true);
        Recording::show(window, false);
    };
    form::run(owner, &Form { title: "소리 넣기", layout: &SOUND_LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    let mut choice = outcome.into_inner()?;
    if recording.made(&choice.path) {
        choice._recording = recording.file.take().map(|(folder, _)| folder);
    }
    Some(choice)
}

fn tell(owner: HWND, message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(owner), windows::core::PCWSTR(wide.as_ptr()), windows::core::w!("Jueony"), MB_OK | MB_ICONINFORMATION) };
}

/// The page a web video's tag plays from: the tag's own `src`, else its first address.
pub(crate) fn web_address(tag: &str) -> Option<String> {
    let start = tag.find("src=").map(|at| at + 4).into_iter().chain([0])
        .find_map(|from| tag[from..].find("http://").or_else(|| tag[from..].find("https://")).map(|at| from + at))
        // A src without its scheme, as some sites give it.
        .map(|at| tag[at..].to_owned())
        .or_else(|| tag.find("src=\"//").map(|at| format!("https:{}", &tag[at + 5..])))?;
    let address: String = start.chars().take_while(|ch| !ch.is_whitespace() && !matches!(ch, '"' | '\'' | '<' | '>')).collect();
    let address = address.replace("&amp;", "&");
    (address.len() > 10).then_some(address)
}

/// The poster's size when nothing gives one: 16:9.
const POSTER_SIZE: (u32, u32) = (640, 360);

/// A frame of the video from Windows' own thumbnails, with a play mark over it; without one, a
/// dark frame with the mark and the file's name.
pub(crate) fn poster(file: Option<&Path>, title: &str) -> Option<(Vec<u8>, (u32, u32))> {
    let frame = file.and_then(thumbnail);
    let (width, height) = frame.as_ref().map_or(POSTER_SIZE, |frame| (frame.width, frame.height));
    let back = match frame.as_ref().and_then(Pixels::png) {
        Some(png) => format!("<image width=\"{width}\" height=\"{height}\" xlink:href=\"data:image/png;base64,{}\"/>", picture_files::base64(&png)),
        None => {
            let name: String = title.chars().take(48).collect();
            let name = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            format!(
                "<rect width=\"{width}\" height=\"{height}\" fill=\"#2b3138\"/><text x=\"{}\" y=\"{}\" font-family=\"Malgun Gothic, sans-serif\" font-size=\"18\" text-anchor=\"middle\" fill=\"#dfe3e8\">{name}</text>",
                width / 2, height - 28,
            )
        }
    };
    let (middle, centre, radius) = (f64::from(width) / 2.0, f64::from(height) / 2.0, f64::from(width.min(height)) * 0.14);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{width}\" height=\"{height}\">{back}<circle cx=\"{middle}\" cy=\"{centre}\" r=\"{radius}\" fill=\"#000\" fill-opacity=\"0.55\"/><path d=\"M{} {}v{}l{} {}z\" fill=\"#fff\"/></svg>",
        middle - radius * 0.35, centre - radius * 0.5, radius, radius * 0.9, -radius * 0.5,
    );
    Some((jueony_editor_native::picture_edits::svg_to_png(svg.as_bytes(), width, height)?, (width, height)))
}

fn thumbnail(path: &Path) -> Option<Pixels> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY};
    let _apartment = crate::file_dialog::DialogApartment::enter().ok()?;
    let name = windows::core::HSTRING::from(path.as_os_str());
    let factory: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(&name, None) }.ok()?;
    let bitmap = unsafe { factory.GetImage(SIZE { cx: POSTER_SIZE.0 as i32, cy: POSTER_SIZE.1 as i32 }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK) }.ok()?;
    let mut pixels = crate::screen_shot::bitmap_pixels(bitmap);
    let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
    if let Some(pixels) = &mut pixels {
        // A frame has no see-through parts; some thumbnails leave that channel empty.
        pixels.bgra.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
    }
    pixels
}

/// Plays a media file in the program Windows opens it with. Other kinds of file are refused: a
/// document must not start programs.
pub(crate) fn open_player(owner: HWND, path: &Path) -> Result<(), String> {
    if !plays(&picture_files::extension(path)) {
        return Err("동영상이나 소리 파일이 아니어서 열지 않았습니다.".to_owned());
    }
    if !path.is_file() {
        return Err(format!("파일을 찾을 수 없습니다: {}", path.display()));
    }
    open_in_windows(owner, &path.to_string_lossy()).then_some(()).ok_or_else(|| "재생할 프로그램을 열 수 없습니다.".to_owned())
}

/// Opens a web address the person agreed to.
pub(crate) fn open_address(owner: HWND, address: &str) -> bool {
    (address.starts_with("https://") || address.starts_with("http://")) && open_in_windows(owner, address)
}

/// Opens a web page Jueony has just written.
pub(crate) fn open_page(owner: HWND, page: &Path) -> bool {
    picture_files::extension(page) == "html" && page.is_file() && open_in_windows(owner, &page.to_string_lossy())
}

fn open_in_windows(owner: HWND, target: &str) -> bool {
    use windows::core::{PCWSTR, w};
    windows::core::link!("shell32.dll" "system" fn ShellExecuteW(
        owner: HWND, operation: PCWSTR, file: PCWSTR, parameters: PCWSTR, directory: PCWSTR, show: i32
    ) -> isize);
    const SW_SHOWNORMAL: i32 = 1;
    let wide: Vec<u16> = target.encode_utf16().chain([0]).collect();
    // ShellExecute reports success with a value above 32.
    unsafe { ShellExecuteW(owner, w!("open"), PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) > 32 }
}

/// An embedded video's file for the player, in this run's own temporary folder; the same video
/// is written once.
pub(crate) fn unpacked(bytes: &[u8], extension: &str) -> Result<PathBuf, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if !plays(extension) {
        return Err("동영상이나 소리 파일이 아니어서 열지 않았습니다.".to_owned());
    }
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let folder = std::env::temp_dir().join(format!("jueony-video-{}", std::process::id()));
    let failed = |_| "재생할 임시 파일을 만들 수 없습니다.".to_owned();
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let path = folder.join(format!("{:016x}.{}", hasher.finish(), extension.to_ascii_lowercase()));
    if !path.is_file() {
        std::fs::write(&path, bytes).map_err(failed)?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_gives_its_address_and_only_media_files_play() {
        assert_eq!(web_address("<iframe width=\"560\" src=\"https://video.example/embed/a?b=1&amp;c=2\" title=\"t\"></iframe>").as_deref(),
            Some("https://video.example/embed/a?b=1&c=2"));
        assert_eq!(web_address("<iframe src=\"//video.example/embed/a\">").as_deref(), Some("https://video.example/embed/a"));
        assert_eq!(web_address("<b>none</b>"), None);
        assert!(plays("MP4") && plays("wav"));
        assert!(!plays("exe") && !plays("lnk") && !plays("html"));
    }
}
