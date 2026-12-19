//! 상용구: short forms (준말) that expand to saved text (본말), kept per user in
//! `%LOCALAPPDATA%\Jueony\Phrases\phrases.tsv`.

use crate::profile_directory::{ProfileArea, ProfileDirectory};

/// One saved phrase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Phrase {
    pub(crate) short: String,
    pub(crate) text: String,
}

fn file() -> Option<std::path::PathBuf> {
    named_file("phrases.tsv")
}

pub(crate) fn named_file(name: &str) -> Option<std::path::PathBuf> {
    Some(user_data_folder()?.join(name))
}

/// Kept in the profile folder: the folder 매크로와 상용구 파일 moved Jueony's data files to.
/// Not a `.txt` file, so [`copy_user_data`] never carries it along.
const DATA_LOCATION: &str = "data-location.ini";

fn profile_folder() -> Option<std::path::PathBuf> {
    ProfileDirectory::for_current_user(ProfileArea::Phrases).ok()?.ensure().ok()
}

/// The folder holding Jueony's own data files: the profile folder, or where 매크로와 상용구
/// 파일 moved them while that folder still exists.
pub(crate) fn user_data_folder() -> Option<std::path::PathBuf> {
    let home = profile_folder()?;
    let moved = std::fs::read_to_string(home.join(DATA_LOCATION)).ok()
        .map(|text| std::path::PathBuf::from(text.trim())).filter(|folder| !folder.as_os_str().is_empty() && folder.is_dir());
    Some(moved.unwrap_or(home))
}

/// The folder 매크로와 상용구 파일 shows: empty while the data stays in the profile folder.
pub(crate) fn moved_data_folder() -> String {
    match (user_data_folder(), profile_folder()) {
        (Some(current), Some(home)) if current != home => current.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// 매크로와 상용구 파일: copies the data files to `folder` (None: back to the profile folder)
/// and keeps them there from now on.
pub(crate) fn move_user_data(folder: Option<&std::path::Path>) -> std::io::Result<()> {
    let home = profile_folder().ok_or_else(|| std::io::Error::other("no profile folder"))?;
    let current = user_data_folder().unwrap_or_else(|| home.clone());
    let target = folder.map_or_else(|| home.clone(), std::path::Path::to_path_buf);
    if target == current {
        return Ok(());
    }
    copy_user_data(&current, &target)?;
    match folder.filter(|_| target != home) {
        Some(folder) => std::fs::write(home.join(DATA_LOCATION), folder.to_string_lossy().as_bytes()),
        None => match std::fs::remove_file(home.join(DATA_LOCATION)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        },
    }
}

/// 사용자 정의 데이터 저장하기 / 불러오기: copies Jueony's own data files (상용구, 빠른 교정,
/// 환경 설정 and the like: `.txt`, `.tsv` and `.json` files directly in `from`) into `to`.
/// Returns how many were copied; other files and folders are left alone.
pub(crate) fn copy_user_data(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut copied = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let data = path.extension().and_then(|extension| extension.to_str())
            .is_some_and(|extension| ["txt", "tsv", "json"].iter().any(|wanted| extension.eq_ignore_ascii_case(wanted)));
        if entry.file_type()?.is_file() && data {
            std::fs::copy(&path, to.join(entry.file_name()))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// 빠른 교정: Jueony's own starting list of 틀린 말 → 맞는 말, used until the user saves one.
const DEFAULT_CORRECTIONS: [(&str, &str); 11] = [
    ("(c)", "©"), ("(r)", "®"), ("(tm)", "™"), ("->", "→"), ("<-", "←"), ("=>", "⇒"), ("...", "…"),
    ("1/2", "½"), ("teh", "the"), ("adn", "and"), ("taht", "that"),
];

thread_local! {
    /// 빠른 교정 동작: on by default, as in Hangul.
    static QUICK_CORRECT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub(crate) fn quick_correct_enabled() -> bool {
    QUICK_CORRECT.get()
}

pub(crate) fn toggle_quick_correct() {
    QUICK_CORRECT.set(!QUICK_CORRECT.get());
}

thread_local! {
    /// 빠른 교정 효과음: a short sound when a word is corrected, on by default as in Hangul.
    static QUICK_CORRECT_SOUND: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub(crate) fn quick_correct_sound() -> bool {
    QUICK_CORRECT_SOUND.get()
}

pub(crate) fn toggle_quick_correct_sound() {
    QUICK_CORRECT_SOUND.set(!QUICK_CORRECT_SOUND.get());
}

/// 문자표's registered characters, shown as 사용자 문자표's 사용자 등록 문자.
pub(crate) fn load_symbols() -> Vec<char> {
    named_file("symbols.txt").and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default()
        .chars().filter(|ch| !ch.is_control() && !ch.is_whitespace()).collect()
}

pub(crate) fn save_symbols(symbols: &[char]) -> bool {
    named_file("symbols.txt").is_some_and(|path| std::fs::write(path, symbols.iter().collect::<String>()).is_ok())
}

/// 편집 용지's registered paper kinds: name, short edge and long edge in millimetres.
pub(crate) fn load_papers() -> Vec<(String, f64, f64)> {
    let source = named_file("papers.tsv").and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    // A file saved by another editor may start with a byte-order mark.
    source.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let mut parts = line.split('\t');
        let (name, short, long) = (parts.next()?, parts.next()?.parse::<f64>().ok()?, parts.next()?.parse::<f64>().ok()?);
        (!name.is_empty() && short > 0.0 && long > 0.0).then(|| (name.to_owned(), short, long))
    }).collect()
}

pub(crate) fn save_papers(papers: &[(String, f64, f64)]) -> bool {
    let text: String = papers.iter().map(|(name, short, long)| format!("{name}\t{short}\t{long}\n")).collect();
    named_file("papers.tsv").is_some_and(|path| std::fs::write(path, text).is_ok())
}

/// The 빠른 교정 list: the user's saved one, or Jueony's starting list.
pub(crate) fn load_corrections() -> Vec<Phrase> {
    match named_file("quick_correct.tsv").and_then(|path| std::fs::read_to_string(path).ok()) {
        Some(source) => parse(&source),
        None => DEFAULT_CORRECTIONS.iter().map(|(short, text)| Phrase { short: (*short).to_owned(), text: (*text).to_owned() }).collect(),
    }
}

pub(crate) fn save_corrections(corrections: &[Phrase]) -> bool {
    named_file("quick_correct.tsv").is_some_and(|path| std::fs::write(path, format(corrections)).is_ok())
}

/// 변경 내용 표시 설정 as the user last set it.
pub(crate) fn load_track_display() -> crate::track_display_dialog::Display {
    named_file("track_display.txt").and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|line| crate::track_display_dialog::Display::from_line(&line)).unwrap_or_default()
}

thread_local! {
    static TRACK_DISPLAY: std::cell::Cell<Option<crate::track_display_dialog::Display>> = const { std::cell::Cell::new(None) };
}

/// 변경 내용 표시 설정 in use while drawing. Tests never read the user's file.
pub(crate) fn track_display() -> crate::track_display_dialog::Display {
    TRACK_DISPLAY.get().unwrap_or_else(|| {
        let display = if cfg!(test) { Default::default() } else { load_track_display() };
        TRACK_DISPLAY.set(Some(display));
        display
    })
}

pub(crate) fn save_track_display(display: crate::track_display_dialog::Display) -> bool {
    TRACK_DISPLAY.set(Some(display));
    named_file("track_display.txt").is_some_and(|path| std::fs::write(path, display.to_line()).is_ok())
}

/// 붙이기 옵션 단추 표시: a button beside what was pasted offers its text alone.
pub(crate) const PASTE_BUTTON: u16 = 3012;
/// 스크립트 실행 확인: a macro asks before it runs even where the security level would let it.
pub(crate) const SCRIPT_CONFIRM: u16 = 3021;
/// 저장할 때 개인 정보 검색.
pub(crate) const PRIVACY_ON_SAVE: u16 = 3112;
/// 입력기 언어 표시: the status bar says whether typing gives Hangul or Latin letters.
pub(crate) const INPUT_LANGUAGE: u16 = 3710;
/// 시작 설정: what opens first when Jueony starts without a document.
pub(crate) const START_SETTING: u16 = 3024;
pub(crate) const START_SETTINGS: [&str; 4] = ["빈 문서", "문서 시작 도우미", "마지막에 연 문서", "문서마당"];

/// The chosen 시작 설정, as an index into `START_SETTINGS`.
pub(crate) fn start_setting() -> usize {
    preference_text(START_SETTING).trim().parse::<usize>().ok().filter(|index| *index < START_SETTINGS.len()).unwrap_or(0)
}

/// 환경 설정 choices Jueony acts on: 파일 메뉴에 최근 문서 보이기, 표 안에서 <Tab>으로 셀 이동,
/// 확인하고 끝내기, 제목 표시줄에 파일 경로 표시.
pub(crate) const SHOW_RECENT: u16 = 3003;
pub(crate) const TABLE_TAB: u16 = 3015;
pub(crate) const CONFIRM_QUIT: u16 = 3017;
pub(crate) const TITLE_PATH: u16 = 3711;
/// 백업 파일 만듦: the file being saved over is kept as `.bak` first.
pub(crate) const BACKUP: u16 = 3101;
/// 문서를 불러올 때 문서 첫 줄로 커서 이동: an opened document starts at its top, not where it was left.
pub(crate) const OPEN_AT_START: u16 = 3010;
/// 도구 상자 풍선 도움말 표시: a ribbon or toolbar button names its command under the pointer.
pub(crate) const TOOLTIPS: u16 = 3706;
/// 삽입 잠금: <Insert> does not switch typing to 수정 (overwrite).
pub(crate) const INSERT_LOCK: u16 = 3020;
/// 개요 번호 삽입 문단에 개요 스타일 자동 적용: 개요 적용 and 수준 changes also set "개요 N".
pub(crate) const OUTLINE_STYLE: u16 = 3014;
/// 최근 문서 목록에 임시 폴더 문서 표시: documents in the temporary folder stay on 최근 문서.
pub(crate) const RECENT_TEMP: u16 = 3005;

/// Whether 최근 문서 lists `path`: always, unless it is in the temporary folder and
/// 최근 문서 목록에 임시 폴더 문서 표시 is off.
pub(crate) fn recent_path_shown(path: &std::path::Path) -> bool {
    preference(RECENT_TEMP) || !in_temporary_folder(path, &std::env::temp_dir())
}

/// Whether `path` lies outside the temporary folder.
pub(crate) fn outside_temporary_folder(path: &std::path::Path) -> bool {
    !in_temporary_folder(path, &std::env::temp_dir())
}

/// 하이퍼링크 글자 모양: 열어 보지 않은 링크's colour and 음영 색 (indexes into the lists below) and 밑줄.
pub(crate) const LINK_COLOUR: u16 = 3034;
pub(crate) const LINK_SHADE: u16 = 3029;
pub(crate) const LINK_UNDERLINE: u16 = 3030;
pub(crate) const LINK_COLOURS: [(&str, [u8; 3]); 5] =
    [("파랑", [0, 0, 255]), ("검정", [0, 0, 0]), ("빨강", [255, 0, 0]), ("초록", [0, 128, 0]), ("보라", [128, 0, 128])];
pub(crate) const LINK_SHADES: [(&str, Option<[u8; 3]>); 5] =
    [("없음", None), ("노랑", Some([255, 255, 0])), ("연두", Some([204, 255, 153])), ("하늘색", Some([204, 236, 255])), ("분홍", Some([255, 204, 229]))];

/// 금칙 문자 설정: 사용자 설정 ("1" in 3227) lays lines out by 줄 앞 (3229: no line starts with
/// these) and 줄 뒤 (3231: no line ends with these) instead of the built-in lists.
pub(crate) const LINE_RULES_CUSTOM: u16 = 3227;
pub(crate) const LINE_START_CHARS: u16 = 3229;
pub(crate) const LINE_END_CHARS: u16 = 3231;
/// The engine's built-in lists, shown in the fields until the user edits them.
pub(crate) const DEFAULT_LINE_START: &str = ")]},.!?;:'\"\u{3001}\u{3002}\u{2026}\u{00B7}\u{2027}\u{2015}\u{30FC}\u{300B}\u{300D}\u{300F}\u{3011}\u{FF09}\u{FF5D}\u{3015}\u{3009}\u{FF1E}\u{226B}\u{FF3D}\u{FE5E}\u{301E}\u{2019}\u{201D}\u{FF0C}\u{FF0E}\u{FF01}\u{FF1F}\u{FF1B}\u{FF1A}%\u{2030}\u{2103}\u{00B0}\u{FF05}";
pub(crate) const DEFAULT_LINE_END: &str = "([{'\"\u{300A}\u{300C}\u{300E}\u{3010}\u{FF08}\u{FF5B}\u{3014}\u{3008}\u{FF1C}\u{226A}\u{FF3B}\u{301D}\u{2018}\u{201C}$\u{20A9}\u{00A3}\u{20AC}\u{00A5}\u{FF04}\u{FFE5}";

/// The 줄 앞 and 줄 뒤 lists 사용자 설정 uses: the saved ones, or the built-in ones.
pub(crate) fn line_break_lists() -> (String, String) {
    let pick = |id, default: &str| Some(preference_text(id)).filter(|text| !text.trim().is_empty()).unwrap_or_else(|| default.to_owned());
    (pick(LINE_START_CHARS, DEFAULT_LINE_START), pick(LINE_END_CHARS, DEFAULT_LINE_END))
}

/// Hands 금칙 문자 설정 to the engine for layout on this thread.
pub(crate) fn apply_line_break_rules() {
    if preference_text(LINE_RULES_CUSTOM).trim() == "1" {
        let (start, end) = line_break_lists();
        jueony_editor_native::set_line_break_forbidden(Some((&start, &end)));
    } else {
        jueony_editor_native::set_line_break_forbidden(None);
    }
}

/// 글꼴 목록 › 탭별 목록으로 표시 ("1"): the format bar's 글꼴 list comes in tabs by kind.
pub(crate) const FONT_LIST_TABS: u16 = 3307;

/// 기타 › 단위 표시: the unit dialogs show lengths and widths in, as Hangul 2024's help puts it;
/// an index into `UNITS`, unset until chosen (each dialog then keeps its own unit). Dialogs that
/// do not take a unit in Hangul's list (편집 용지, 인쇄, 글자 모양, 문단 모양 and the like) keep theirs.
pub(crate) const UNIT_SHOWN: u16 = 3713;
/// Name, field suffix and HWPUNITs (1/7200 inch) per unit.
pub(crate) const UNITS: [(&str, &str, f64); 6] = [
    ("포인트(pt)", "pt", 100.0), ("밀리미터(mm)", "mm", 7200.0 / 25.4), ("센티미터(cm)", "cm", 7200.0 / 2.54),
    ("인치(˝)", "˝", 7200.0), ("파이카(pi)", "pi", 1200.0), ("픽셀(px)", "px", 75.0),
];

/// The chosen 단위 표시, as an index into `UNITS`.
pub(crate) fn shown_unit() -> Option<usize> {
    preference_text(UNIT_SHOWN).trim().parse::<usize>().ok().filter(|index| *index < UNITS.len())
}

/// The unit a dialog field shows: 단위 표시's when chosen, else the field's own (`suffix`).
pub(crate) fn length_unit(suffix: &str) -> (&'static str, f64) {
    let own = UNITS.iter().position(|(_, unit, _)| *unit == suffix).unwrap_or(1);
    let (_, unit, per) = UNITS[shown_unit().unwrap_or(own)];
    (unit, per)
}

/// `hwp` HWPUNITs in the field's unit, with at most two decimals and no trailing zeros.
pub(crate) fn format_length(hwp: f64, suffix: &str) -> String {
    let (_, per) = length_unit(suffix);
    let text = format!("{:.2}", hwp / per);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// A typed length in the field's unit, as HWPUNITs.
pub(crate) fn parse_length(text: &str, suffix: &str) -> Option<f64> {
    let value = text.trim().parse::<f64>().ok().filter(|value| value.is_finite())?;
    Some(value * length_unit(suffix).1)
}

/// 글꼴 목록 설정: the user's own list of often used fonts, shown as a tab of 탭별 목록 under
/// its name. Stored as the name on the first line, then one font per line.
pub(crate) const FONT_USER_LIST: u16 = 3308;
pub(crate) const FONT_USER_LIST_DEFAULT_NAME: &str = "자주 쓰는 글꼴";

/// The user's font list and its name; None while it holds no font.
pub(crate) fn user_font_list() -> Option<(String, Vec<String>)> {
    parse_user_font_list(&preference_text(FONT_USER_LIST))
}

pub(crate) fn parse_user_font_list(text: &str) -> Option<(String, Vec<String>)> {
    let mut lines = text.lines().map(str::trim);
    let name = lines.next().filter(|name| !name.is_empty()).unwrap_or(FONT_USER_LIST_DEFAULT_NAME).to_owned();
    let fonts: Vec<String> = lines.filter(|font| !font.is_empty()).map(str::to_owned).collect();
    (!fonts.is_empty()).then_some((name, fonts))
}

pub(crate) fn format_user_font_list(name: &str, fonts: &[String]) -> String {
    if fonts.is_empty() {
        return String::new();
    }
    let name = Some(name.trim()).filter(|name| !name.is_empty()).unwrap_or(FONT_USER_LIST_DEFAULT_NAME);
    std::iter::once(name.to_owned()).chain(fonts.iter().cloned()).collect::<Vec<_>>().join("\n")
}

/// 대표 글꼴 등록 › 영문 글꼴을 대표 글꼴로 자동 등록: an English-only font chosen as 대표 goes on
/// every language, as Hangul's registered English fonts do; off, it goes on 영문 only.
pub(crate) const ENGLISH_REPRESENTATIVE: u16 = 3312;

pub(crate) fn font_list_tabs() -> bool {
    preference_text(FONT_LIST_TABS).trim() == "1"
}

/// 하이퍼링크 글자 모양's 글꼴: a font name links take; empty keeps the text's own font.
pub(crate) const LINK_FONT: u16 = 3027;
pub(crate) const LINK_FONT_KEEP: &str = "본문 글꼴 유지";

pub(crate) fn hyperlink_font() -> Option<String> {
    Some(preference_text(LINK_FONT).trim().to_owned()).filter(|name| !name.is_empty())
}

/// 열어 본 링크: the colour a link takes once followed (an index into `LINK_COLOURS`, 보라 when unset).
pub(crate) const LINK_VISITED_COLOUR: u16 = 3032;
pub(crate) const LINK_VISITED_DEFAULT: usize = 4;

/// How a followed link looks: 열어 본 링크's colour with the new-link underline and shade.
pub(crate) fn visited_hyperlink_look() -> jueony_editor_native::HyperlinkLook {
    let index = preference_text(LINK_VISITED_COLOUR).trim().parse::<usize>().unwrap_or(LINK_VISITED_DEFAULT);
    let colour = LINK_COLOURS.get(index).map_or(LINK_COLOURS[LINK_VISITED_DEFAULT].1, |(_, colour)| *colour);
    jueony_editor_native::HyperlinkLook { text: colour, ..hyperlink_look() }
}

/// How a new hyperlink looks, from 환경 설정.
pub(crate) fn hyperlink_look() -> jueony_editor_native::HyperlinkLook {
    let index = |id| preference_text(id).trim().parse::<usize>().unwrap_or(0);
    jueony_editor_native::HyperlinkLook {
        text: LINK_COLOURS.get(index(LINK_COLOUR)).map_or([0, 0, 255], |(_, colour)| *colour),
        underline: preference(LINK_UNDERLINE),
        shade: LINK_SHADES.get(index(LINK_SHADE)).and_then(|(_, shade)| *shade),
    }
}

/// 코드 형식 › 텍스트 읽기: 지정 (3501 "1") reads text files in 3502's code; 판단 후 확인 works it out.
pub(crate) const TEXT_READ_FIXED: u16 = 3501;
pub(crate) const TEXT_READ_CODE: u16 = 3502;
/// 코드 형식 › 텍스트 저장: 지정 (3506 "1") writes text files in 3507's code; 판단 후 확인 writes UTF-8.
pub(crate) const TEXT_SAVE_FIXED: u16 = 3506;
pub(crate) const TEXT_SAVE_CODE: u16 = 3507;
/// 텍스트 저장 › 줄바꿈 유지: a text file keeps the lines as the pages break them.
pub(crate) const TEXT_KEEP_LINES: u16 = 3509;

/// The code a text file is saved in: an index into `text_import::TEXT_CODES`, 0 for UTF-8 with a
/// byte order mark.
pub(crate) fn text_save_code() -> usize {
    if preference_text(TEXT_SAVE_FIXED).trim() != "1" {
        return 0;
    }
    preference_text(TEXT_SAVE_CODE).trim().parse::<usize>().ok().filter(|code| *code < crate::text_import::TEXT_CODES.len()).unwrap_or(0)
}

/// 코드 형식 › HTML 읽기: 지정 (3511 "1") reads pages in 3512's code; 자동 판단 and 판단 후 확인
/// go by the page's own charset, then work it out. 소스와 함께 읽기 brings the HTML source in.
pub(crate) const HTML_READ_FIXED: u16 = 3511;
pub(crate) const HTML_READ_CODE: u16 = 3512;
pub(crate) const HTML_WITH_SOURCE: u16 = 3515;

/// HTML 읽기's chosen code, when 지정 is on.
pub(crate) fn html_read_code() -> Option<usize> {
    (preference_text(HTML_READ_FIXED).trim() == "1")
        .then(|| preference_text(HTML_READ_CODE).trim().parse::<usize>().ok())
        .flatten()
        .filter(|code| *code < crate::text_import::TEXT_CODES.len())
}

/// 글꼴 › 오피스 글꼴 우선 표시: the font list puts the fonts Windows and Office share first.
/// 일부분 선택만으로 개체 전체 선택: 개체 선택's box takes every object it touches, not only those inside.
pub(crate) const PARTIAL_OBJECT_SELECT: u16 = 3601;
/// 개체 › 그림(메타 파일) 형식으로 개체 붙이기: an OLE object another program copied pastes as a
/// picture of it (its metafile) instead of an object.
pub(crate) const OBJECT_PASTE_AS_PICTURE: u16 = 3619;
/// 모든 오피스 문서 표시: 문서 열기 lists every document Jueony can bring in, Word's DOCX included.
pub(crate) const ALL_OFFICE: u16 = 3006;
pub(crate) const OFFICE_FONTS_FIRST: u16 = 3310;
const OFFICE_FONTS: [&str; 18] = [
    "맑은 고딕", "굴림", "굴림체", "돋움", "돋움체", "바탕", "바탕체", "궁서", "궁서체",
    "Arial", "Calibri", "Cambria", "Times New Roman", "Segoe UI", "Verdana", "Tahoma", "Courier New", "Georgia",
];

/// `names` in the order the font list shows them: as they are, or with 오피스 글꼴 우선 표시 the
/// Office fonts first, each group keeping its own order.
pub(crate) fn font_list_order(names: &[String]) -> Vec<usize> {
    order_fonts(names, preference(OFFICE_FONTS_FIRST))
}

fn order_fonts(names: &[String], office_first: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    if office_first {
        order.sort_by_key(|&index| !OFFICE_FONTS.contains(&names[index].as_str()));
    }
    order
}

/// 코드 형식 › HTML 문서 붙이기 형식 지정 (3519) and its choice (3520): 0 원본 모양 유지, 1 텍스트만.
/// 주의 글꼴 알림: opening a document names the fonts it asks for that this computer lacks.
pub(crate) const FONT_WARNING: u16 = 3318;
pub(crate) const HTML_PASTE_CHOSEN: u16 = 3519;
pub(crate) const HTML_PASTE_KIND: u16 = 3520;
pub(crate) const HTML_PASTE_KINDS: [&str; 2] = ["원본 모양 유지", "텍스트만"];

/// Whether HTML on the clipboard is pasted as its plain text.
pub(crate) fn html_paste_as_text() -> bool {
    preference(HTML_PASTE_CHOSEN) && preference_text(HTML_PASTE_KIND).trim() == "1"
}

/// 텍스트 읽기 › 문단 단위: lines between empty lines join into one paragraph.
pub(crate) const TEXT_BY_PARAGRAPH: u16 = 3504;

/// The code a text file is read in: an index into `text_import::TEXT_CODES`, 0 working it out.
pub(crate) fn text_read_code() -> usize {
    if preference_text(TEXT_READ_FIXED).trim() != "1" {
        return 0;
    }
    preference_text(TEXT_READ_CODE).trim().parse::<usize>().ok().filter(|code| *code < crate::text_import::TEXT_CODES.len()).unwrap_or(0)
}

/// 임시 폴더에 저장할 때 안내문 띄우기: saving into the temporary folder says it may be cleaned away.
pub(crate) const TEMP_SAVE_NOTICE: u16 = 3107;
/// 새 문서를 저장할 때 문서 암호 설정: a new document's first save goes on to 문서 암호 설정.
pub(crate) const NEW_SAVE_PASSWORD: u16 = 3106;
/// 미리 보기 이미지 저장: a save writes page 1 as the file's preview picture.
pub(crate) const PREVIEW_IMAGE: u16 = 3109;
/// 화면 글꼴을 뚜렷하게 보이기: the page view draws text with ClearType edges.
pub(crate) const CRISP_TEXT: u16 = 3304;
/// 마우스로 두 번 누르기 한 곳에 입력 가능: a double click below the text types from that line.
pub(crate) const CLICK_TYPE: u16 = 3016;
/// 편집 영역에서 마우스로 가리키면 설명 표시: a link shows its address while the pointer rests on it.
pub(crate) const POINTER_TIPS: u16 = 3707;
/// 세로 눈금자에 문단 시작/끝 기호 표시: the vertical ruler brackets the caret's paragraph.
pub(crate) const RULER_PARAGRAPH: u16 = 3705;
/// 개체 설명문 표시: with 가리키면 설명 표시, a picture shows its 개체 설명문 under the pointer.
pub(crate) const OBJECT_TIPS: u16 = 3708;
/// 서식 도구 상자에서 글꼴 미리 보기: the format bar's font list shows each name in its own font.
pub(crate) const FONT_PREVIEW: u16 = 3301;
/// 변경 내용 저장 시 최종본 함께 저장: while changes are tracked, a save also writes 이름_최종본.
pub(crate) const FINAL_COPY: u16 = 3108;
/// 저장 파일 형식에 인터넷 문서(*.htm) 추가: 다른 이름으로 저장 also offers an HTML copy.
pub(crate) const HTML_TYPE: u16 = 3113;
/// 저장 파일 형식에 인터넷 문서 추가's list: the pages as they look, or text that flows in a browser.
pub(crate) const HTML_SAVE_KIND: u16 = 3114;
pub(crate) const HTML_SAVE_KINDS: [&str; 2] = ["쪽 모양 그대로", "웹 문서(글이 흐름)"];
/// 한글 표준 문서(*.hwpx) 백그라운드 저장: 저장하기 writes the file while editing goes on.
pub(crate) const BACKGROUND_SAVE: u16 = 3111;
/// 고화질 그림 압축 안 함: 그림 용량 줄이기 leaves pictures alone when they go in or are saved.
pub(crate) const KEEP_FINE_PICTURES: u16 = 3615;
/// 간편 도움말 표시: a button's balloon also says what the command does.
pub(crate) const EASY_HELP: u16 = 3709;
/// 동시 저장: each save also writes the document as 형식 ((3116: 0 PDF, 1 HWP, 2 HWPX, 3 HTML)) beside it
/// or, with 3117 at 1, in 저장 경로 (3119).
pub(crate) const SIM_SAVE: u16 = 3115;
pub(crate) const SIM_SAVE_FORMAT: u16 = 3116;
pub(crate) const SIM_SAVE_PLACE: u16 = 3117;
pub(crate) const SIM_SAVE_FOLDER: u16 = 3119;
/// 바탕 문서: the file a new document starts from; empty for a blank one.
pub(crate) const TEMPLATE_DOCUMENT: u16 = 3137;
pub(crate) const SIM_SAVE_FORMATS: [&str; 4] = ["PDF 문서(*.pdf)", "한글 문서(*.hwp)", "한글 표준 문서(*.hwpx)", "인터넷 문서(*.htm)"];
pub(crate) const SIM_SAVE_PLACES: [&str; 2] = ["문서와 같은 폴더", "저장 경로"];
/// 다음 형식으로 파일 저장: the format a new document is first saved in.
pub(crate) const SAVE_FORMAT: u16 = 3123;
pub(crate) const SAVE_FORMATS: [&str; 2] = ["한글 표준 문서(*.hwpx)", "한글 문서(*.hwp)"];

pub(crate) fn new_save_format() -> jueony_editor_native::DocumentFormat {
    if preference_text(SAVE_FORMAT).trim() == "1" { jueony_editor_native::DocumentFormat::Hwp } else { jueony_editor_native::DocumentFormat::Hwpx }
}

/// 동시 저장's format and folder (none: beside the document).
pub(crate) fn companion_copy() -> (u8, Option<std::path::PathBuf>) {
    let index = |id| preference_text(id).trim().parse::<u8>().unwrap_or(0);
    let folder = preference_text(SIM_SAVE_FOLDER);
    let folder = (index(SIM_SAVE_PLACE) == 1 && !folder.trim().is_empty()).then(|| std::path::PathBuf::from(folder.trim()));
    (index(SIM_SAVE_FORMAT).min(3), folder)
}

fn in_temporary_folder(path: &std::path::Path, temporary: &std::path::Path) -> bool {
    let plain = |path: &std::path::Path| {
        let text = path.to_string_lossy().to_lowercase();
        std::path::PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
    };
    let temporary = plain(temporary);
    !temporary.as_os_str().is_empty() && plain(path).starts_with(temporary)
}
/// 한글 문서(*.hwp) 압축 저장: a changed HWP document is saved with its streams deflated.
pub(crate) const COMPRESS: u16 = 3110;
/// 저장할 때 개인 정보 지우기: a save empties 지은이 and names no person as the last to save.
pub(crate) const REMOVE_PERSONAL: u16 = 3145;

/// Keeps the 환경 설정 choices in `ticks` and `texts`, leaving the others as they are (저장 설정).
pub(crate) fn update_preferences(ticks: &[(u16, bool)], texts: &[(u16, String)]) -> bool {
    let kept = PREFERENCES.map(|(id, _)| (id, ticks.iter().find(|(chosen, _)| *chosen == id).map_or_else(|| preference(id), |(_, on)| *on)));
    let _ = preference_text(USER_NAME);
    let mut all = TEXT_CACHE.with_borrow(|cache| cache.clone().unwrap_or_default());
    for (id, text) in texts {
        match all.iter_mut().find(|(kept, _)| kept == id) {
            Some((_, value)) => value.clone_from(text),
            None => all.push((*id, text.clone())),
        }
    }
    save_preferences(&kept) && save_preference_texts(&all)
}

/// Each kept choice with its state before the user saves one, as Hangul starts.
pub(crate) const PREFERENCES: [(u16, bool); 42] = [
    (BACKGROUND_SAVE, false), (KEEP_FINE_PICTURES, false), (EASY_HELP, false), (PASTE_BUTTON, false), (SCRIPT_CONFIRM, false), (PRIVACY_ON_SAVE, false), (INPUT_LANGUAGE, false),
    (COMPRESS, true), (REMOVE_PERSONAL, false),
    (SHOW_RECENT, true), (TABLE_TAB, true), (CONFIRM_QUIT, false), (TITLE_PATH, false), (BACKUP, false), (OPEN_AT_START, false),
    (TOOLTIPS, true), (INSERT_LOCK, false), (OUTLINE_STYLE, true), (RECENT_TEMP, true), (TEMP_SAVE_NOTICE, false), (LINK_UNDERLINE, true), (NEW_SAVE_PASSWORD, false), (CRISP_TEXT, false), (CLICK_TYPE, false), (SIM_SAVE, false), (POINTER_TIPS, true), (RULER_PARAGRAPH, false), (OBJECT_TIPS, true), (FONT_PREVIEW, true), (FINAL_COPY, false), (HTML_TYPE, false), (TEXT_BY_PARAGRAPH, false), (TEXT_KEEP_LINES, false), (HTML_WITH_SOURCE, false), (HTML_PASTE_CHOSEN, false), (FONT_WARNING, true), (OFFICE_FONTS_FIRST, false), (PREVIEW_IMAGE, false), (PARTIAL_OBJECT_SELECT, false), (ALL_OFFICE, false), (ENGLISH_REPRESENTATIVE, true), (OBJECT_PASTE_AS_PICTURE, false),
];

thread_local! {
    static OVERWRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether typing is in 수정 (overwrite) rather than 삽입; 삽입 잠금 keeps it 삽입.
pub(crate) fn overwrite() -> bool {
    OVERWRITE.get() && !preference(INSERT_LOCK)
}

/// <Insert>: switches 삽입 and 수정 unless 삽입 잠금 holds; returns whether it switched.
pub(crate) fn toggle_overwrite() -> bool {
    if preference(INSERT_LOCK) {
        OVERWRITE.set(false);
        return false;
    }
    OVERWRITE.set(!OVERWRITE.get());
    true
}

/// In 수정, how many UTF-16 units after an empty selection at `at` the next typed character
/// replaces: one character, never a paragraph end, a control or an object.
pub(crate) fn overwritten_units(text: &[u16], at: usize) -> usize {
    match text.get(at) {
        Some(&unit) if (0xD800..0xDC00).contains(&unit) && text.get(at + 1).is_some_and(|low| (0xDC00..0xE000).contains(low)) => 2,
        Some(&unit) if unit >= 0x20 && unit != 0xFFFC && !(0xD800..0xE000).contains(&unit) => 1,
        _ => 0,
    }
}

thread_local! {
    static PREFERENCE_CACHE: std::cell::RefCell<Option<Vec<(u16, bool)>>> = const { std::cell::RefCell::new(None) };
}

/// Reads `id=0|1` lines; a choice that is missing or damaged keeps its starting state.
pub(crate) fn parse_preferences(source: &str) -> Vec<(u16, bool)> {
    PREFERENCES.iter().map(|&(id, start)| {
        let saved = source.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim().parse::<u16>().ok()? != id {
                return None;
            }
            match value.trim() { "1" => Some(true), "0" => Some(false), _ => None }
        });
        (id, saved.unwrap_or(start))
    }).collect()
}

pub(crate) fn format_preferences(values: &[(u16, bool)]) -> String {
    values.iter().map(|&(id, on)| format!("{id}={}\n", u8::from(on))).collect()
}

/// Whether a kept 환경 설정 choice is on. Tests never read the user's file.
pub(crate) fn preference(id: u16) -> bool {
    PREFERENCE_CACHE.with_borrow_mut(|cache| {
        let values = cache.get_or_insert_with(|| {
            let source = if cfg!(test) { None } else { named_file("preferences.txt").and_then(|path| std::fs::read_to_string(path).ok()) };
            parse_preferences(&source.unwrap_or_default())
        });
        values.iter().any(|&(kept, on)| kept == id && on)
    })
}

/// 환경 설정's typed values Jueony acts on: 최근 문서 count and the 사용자 정보 fields.
pub(crate) const RECENT_SHOWN: u16 = 3004;
pub(crate) const USER_NAME: u16 = 3202;
/// 사용자 정보: 사용자 이름 to 기타, by their field ids.
pub(crate) const USER_INFO: [u16; 12] = [3202, 3204, 3206, 3208, 3210, 3212, 3214, 3216, 3218, 3220, 3222, 3224];
/// 백업 파일's 저장 경로; empty keeps the backup beside the document.
pub(crate) const BACKUP_FOLDER: u16 = 3103;

/// Where a `.bak` copy of `document` goes before it is saved over: 저장 경로, or beside it.
pub(crate) fn backup_path(document: &std::path::Path) -> Option<std::path::PathBuf> {
    let folder = preference_text(BACKUP_FOLDER);
    let folder = if folder.trim().is_empty() { document.parent()?.to_path_buf() } else { std::path::PathBuf::from(folder.trim()) };
    let mut name = document.file_name()?.to_os_string();
    name.push(".bak");
    Some(folder.join(name))
}

thread_local! {
    static TEXT_CACHE: std::cell::RefCell<Option<Vec<(u16, String)>>> = const { std::cell::RefCell::new(None) };
    /// When `preference_texts.txt` was last looked at, and the time it was modified then.
    static TEXT_STAMP: std::cell::Cell<Option<(std::time::Instant, Option<std::time::SystemTime>)>> = const { std::cell::Cell::new(None) };
    /// How many times 사용자 정보 has changed since Jueony started (`user_info_generation`).
    static USER_INFO_GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts the changes of 환경 설정's 사용자 정보 seen by this process: saved here, or by another
/// Jueony window (its file read anew). A document whose 사용자 정보 fields caught up with an older
/// count shows the new values once it comes to the front.
pub(crate) fn user_info_generation() -> u64 {
    USER_INFO_GENERATION.get()
}

/// 지은이 for a new document: 환경 설정's 사용자 이름, else the Windows `login` name, as Hangul
/// 2024 wrote it with an empty 사용자 정보 (12-17).
pub(crate) fn summary_author(login: Option<String>) -> String {
    let name = preference_text(USER_NAME);
    let name = name.trim();
    if name.is_empty() { login.map(|login| login.trim().to_owned()).unwrap_or_default() } else { name.to_owned() }
}

/// 사용자 정보's values in `values`, in `USER_INFO` order.
fn user_info_of(values: &[(u16, String)]) -> [String; 12] {
    USER_INFO.map(|id| values.iter().find(|(kept, _)| *kept == id).map(|(_, value)| value.clone()).unwrap_or_default())
}

/// Takes `values` as the typed 환경 설정 values, counting a 사용자 정보 change.
fn replace_texts(cache: &mut Option<Vec<(u16, String)>>, values: Vec<(u16, String)>) {
    let old = cache.get_or_insert_with(Vec::new);
    if user_info_of(old) != user_info_of(&values) {
        USER_INFO_GENERATION.set(USER_INFO_GENERATION.get() + 1);
    }
    *cache = Some(values);
}

/// Reads `preference_texts.txt` again when another Jueony window saved it (looked at once a second).
fn reload_changed_texts() {
    let now = std::time::Instant::now();
    if TEXT_STAMP.get().is_some_and(|(at, _)| now.duration_since(at) < std::time::Duration::from_secs(1)) {
        return;
    }
    let path = named_file("preference_texts.txt");
    let modified = path.as_ref().and_then(|path| std::fs::metadata(path).ok()).and_then(|meta| meta.modified().ok());
    let Some((_, before)) = TEXT_STAMP.replace(Some((now, modified))) else { return };
    if before == modified {
        return;
    }
    let source = path.and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    let values = parse_preference_texts(&source);
    TEXT_CACHE.with_borrow_mut(|cache| {
        if cache.is_some() {
            replace_texts(cache, values);
        }
    });
}

/// Reads `id=value` lines of typed 환경 설정 values; a line break in a value is kept as `\n`.
pub(crate) fn parse_preference_texts(source: &str) -> Vec<(u16, String)> {
    // A file saved by another editor may start with a byte-order mark.
    source.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let (key, value) = line.split_once('=')?;
        Some((key.trim().parse::<u16>().ok()?, value.replace("\\n", "\n").replace("\\\\", "\\")))
    }).collect()
}

pub(crate) fn format_preference_texts(values: &[(u16, String)]) -> String {
    values.iter().map(|(id, value)| format!("{id}={}\n", value.replace('\\', "\\\\").replace('\n', "\\n"))).collect()
}

/// A typed 환경 설정 value, empty until the user saves one. Tests never read the user's file.
pub(crate) fn preference_text(id: u16) -> String {
    if !cfg!(test) {
        reload_changed_texts();
    }
    TEXT_CACHE.with_borrow_mut(|cache| {
        let values = cache.get_or_insert_with(|| {
            let source = if cfg!(test) { None } else { named_file("preference_texts.txt").and_then(|path| std::fs::read_to_string(path).ok()) };
            parse_preference_texts(&source.unwrap_or_default())
        });
        values.iter().find(|(kept, _)| *kept == id).map(|(_, value)| value.clone()).unwrap_or_default()
    })
}

pub(crate) fn save_preference_texts(values: &[(u16, String)]) -> bool {
    // The values saved over are read first, so that a changed 사용자 정보 counts.
    let _ = preference_text(USER_NAME);
    TEXT_CACHE.with_borrow_mut(|cache| replace_texts(cache, values.to_vec()));
    if cfg!(test) {
        return true;
    }
    named_file("preference_texts.txt").is_some_and(|path| std::fs::write(path, format_preference_texts(values)).is_ok())
}

/// 파일 메뉴에 최근 문서 보이기's count: 1 to 10, ten until the user types one.
pub(crate) fn recent_shown() -> usize {
    preference_text(RECENT_SHOWN).trim().parse::<usize>().ok().filter(|count| (1..=10).contains(count)).unwrap_or(10)
}

/// 기본 용지's 제본: "0" 한쪽, "1" 맞쪽, "2" 위로.
pub(crate) const BINDING: u16 = 3411;

/// The 제본 new documents start with; none for 한쪽, which a blank document already has.
pub(crate) fn new_document_binding() -> Option<jueony_editor_native::PageBinding> {
    match preference_text(BINDING).trim() {
        "1" => Some(jueony_editor_native::PageBinding::Facing),
        "2" => Some(jueony_editor_native::PageBinding::Top),
        _ => None,
    }
}

thread_local! {
    static NEW_DOCUMENT_PROGRAM: std::cell::Cell<Option<jueony_editor_native::CompatibleProgram>> = const { std::cell::Cell::new(None) };
}

/// 호환 문서's "현재 설정 값을 새 문서에 적용": the program new documents start with, kept in
/// `compatible_document.txt` by its HWPX `targetProgram` name. Hangul keeps it in its 새 문서
/// template (12-16), so it is a file of its own here, apart from 환경 설정's values that the 환경
/// 설정 dialog writes over as a whole. Tests never read the user's file.
pub(crate) fn new_document_program() -> jueony_editor_native::CompatibleProgram {
    if let Some(program) = NEW_DOCUMENT_PROGRAM.get() {
        return program;
    }
    let source = if cfg!(test) { None } else { named_file("compatible_document.txt").and_then(|path| std::fs::read_to_string(path).ok()) };
    let program = parse_compatible_program(&source.unwrap_or_default());
    NEW_DOCUMENT_PROGRAM.set(Some(program));
    program
}

/// Keeps `program` for new documents; false when the file could not be written.
pub(crate) fn save_new_document_program(program: jueony_editor_native::CompatibleProgram) -> bool {
    NEW_DOCUMENT_PROGRAM.set(Some(program));
    if cfg!(test) {
        return true;
    }
    named_file("compatible_document.txt").is_some_and(|path| std::fs::write(path, format!("{}\n", compatible_program_name(program))).is_ok())
}

/// HWPX's `targetProgram` names, which Hangul writes for each program.
pub(crate) fn compatible_program_name(program: jueony_editor_native::CompatibleProgram) -> &'static str {
    use jueony_editor_native::CompatibleProgram::*;
    match program {
        Hangul => "HWP201X",
        Hangul2007 => "HWP200X",
        MsWord => "MS_WORD",
        Hunmin => "Hunmin",
    }
}

/// The program a `compatible_document.txt` names; 한글 문서 for anything else.
pub(crate) fn parse_compatible_program(source: &str) -> jueony_editor_native::CompatibleProgram {
    use jueony_editor_native::CompatibleProgram::*;
    let name = source.trim_start_matches('\u{feff}').trim();
    [Hangul2007, MsWord, Hunmin].into_iter().find(|program| compatible_program_name(*program) == name).unwrap_or(Hangul)
}

/// 최근 문서 and 불러오기: where a document opens, "1" 새 창으로 or "2" 현재 창에 새 탭으로.
pub(crate) const RECENT_TARGET: u16 = 3001;
pub(crate) const OPEN_TARGET: u16 = 3008;

/// Where `RECENT_TARGET` or `OPEN_TARGET` opens a document: 1 a new window, 2 a new tab, and
/// 0 (nothing chosen) in place of the current document after asking to keep its changes.
pub(crate) fn open_target(id: u16) -> u8 {
    match preference_text(id).trim() {
        "1" => 1,
        "2" => 2,
        _ => 0,
    }
}

/// 개체 › 표 위치: "배치,가로,세로" (0 어울림 / 1 자리 차지 / 2 글 앞으로 / 3 글 뒤로; 0 왼쪽 / 1 가운데 /
/// 2 오른쪽; 0 위 / 1 가운데 / 2 아래).
pub(crate) const TABLE_POSITION: u16 = 3603;

/// 표 위치 › 본문 위치: which side text runs on beside an 어울림 table (0 양쪽, 1 왼쪽, 2 오른쪽,
/// 3 큰 쪽); none until chosen.
pub(crate) const TABLE_TEXT_FLOW: u16 = 3609;
pub(crate) const TABLE_TEXT_FLOWS: [&str; 4] = ["양쪽", "왼쪽", "오른쪽", "큰 쪽"];

pub(crate) fn table_text_flow() -> Option<u8> {
    preference_text(TABLE_TEXT_FLOW).trim().parse::<u8>().ok().filter(|flow| usize::from(*flow) < TABLE_TEXT_FLOWS.len())
}

/// The 표 위치 chosen in 환경 설정; none until one is set, leaving new tables as the engine makes them.
pub(crate) fn table_position() -> Option<[u8; 3]> {
    parse_table_position(&preference_text(TABLE_POSITION))
}

pub(crate) fn parse_table_position(text: &str) -> Option<[u8; 3]> {
    let values: Vec<u8> = text.trim().split(',').map(|part| part.trim().parse::<u8>().ok()).collect::<Option<_>>()?;
    match values[..] {
        [wrap, across, down] if wrap < 4 && across < 3 && down < 3 => Some([wrap, across, down]),
        _ => None,
    }
}

/// 사용자 이름, for the memos and changes this user writes; "사용자" until one is typed.
pub(crate) fn user_name() -> String {
    let name = preference_text(USER_NAME);
    if name.trim().is_empty() { "사용자".to_owned() } else { name.trim().to_owned() }
}

pub(crate) fn save_preferences(values: &[(u16, bool)]) -> bool {
    PREFERENCE_CACHE.set(Some(values.to_vec()));
    named_file("preferences.txt").is_some_and(|path| std::fs::write(path, format_preferences(values)).is_ok())
}

thread_local! {
    static SKIN: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
}

/// 스킨 설정 as chosen: 0 밝게, 1 연한 회색, 2 어둡게, 3 시스템 설정, 4 사용자 정의.
/// Tests never read the user's file.
pub(crate) fn skin_choice() -> u8 {
    SKIN.get().unwrap_or_else(|| {
        let saved = if cfg!(test) { None } else { named_file("skin.txt").and_then(|path| std::fs::read_to_string(path).ok()) };
        let skin = saved.and_then(|text| text.trim().parse::<u8>().ok()).filter(|skin| *skin <= 4).unwrap_or(0);
        SKIN.set(Some(skin));
        skin
    })
}

/// The skin to draw: 시스템 설정 follows Windows' app mode (어둡게 when apps are dark, else 밝게);
/// 사용자 정의, or a user skin under 미리 보기, is 4.
pub(crate) fn skin() -> u8 {
    if crate::custom_skin::previewing() {
        return 4;
    }
    resolve_skin(skin_choice(), windows_apps_dark)
}

fn resolve_skin(choice: u8, apps_dark: impl FnOnce() -> bool) -> u8 {
    match choice {
        3 if apps_dark() => 2,
        3 => 0,
        4 => 4,
        other => other.min(2),
    }
}

/// Windows › 개인 설정 › 색: whether apps are set to the dark mode.
fn windows_apps_dark() -> bool {
    windows::core::link!("advapi32.dll" "system" fn RegGetValueW(
        key: isize, subkey: windows::core::PCWSTR, value: windows::core::PCWSTR, flags: u32,
        kind: *mut u32, data: *mut core::ffi::c_void, size: *mut u32
    ) -> i32);
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x10;
    let mut light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows::core::w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, std::ptr::null_mut(),
            (&mut light as *mut u32).cast(), &mut size,
        )
    };
    read == 0 && light == 0
}

pub(crate) fn save_skin(skin: u8) -> bool {
    SKIN.set(Some(skin.min(4)));
    named_file("skin.txt").is_some_and(|path| std::fs::write(path, skin.min(4).to_string()).is_ok())
}

/// 메모 모양: how memo boxes are drawn in the page margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemoLook {
    /// 너비 in tenths of a millimetre; the box never grows past the margin it sits in.
    pub(crate) width: u16,
    pub(crate) edge: u8,
    pub(crate) line: u8,
    pub(crate) weight: u8,
    pub(crate) fill: u8,
    /// 선택 색, for the memo being worked on.
    pub(crate) active: u8,
}

pub(crate) const MEMO_EDGES: [(&str, [u8; 3]); 5] =
    [("주황", [240, 150, 30]), ("검정", [0, 0, 0]), ("빨강", [220, 40, 40]), ("파랑", [40, 90, 220]), ("초록", [40, 150, 70])];
/// 실선 and 없음 came first; saved looks keep these places.
pub(crate) const MEMO_LINES: [&str; 12] = [
    "실선", "없음", "점선", "파선", "일점쇄선", "이점쇄선", "긴 파선", "원형 점선", "이중 실선", "얇고 굵은 이중선", "굵고 얇은 이중선", "삼중선",
];
/// The names HWPX gives [`MEMO_LINES`].
pub(crate) const MEMO_LINE_NAMES: [&str; 12] = [
    "SOLID", "NONE", "DOT", "DASH", "DASH_DOT", "DASH_DOT_DOT", "LONG_DASH", "CIRCLE", "DOUBLE_SLIM", "SLIM_THICK", "THICK_SLIM", "SLIM_THICK_SLIM",
];
/// 굵기 with the number HWP gives it.
pub(crate) const MEMO_WEIGHTS: [(&str, u8); 5] = [("0.12 mm", 1), ("0.4 mm", 6), ("0.7 mm", 9), ("1.0 mm", 10), ("2.0 mm", 12)];
pub(crate) const MEMO_FILLS: [(&str, [u8; 3]); 5] = [
    ("연한 노랑", [255, 244, 196]), ("흰색", [255, 255, 255]), ("연한 파랑", [222, 235, 255]), ("연한 초록", [224, 245, 224]),
    ("연한 분홍", [255, 228, 236]),
];

pub(crate) const MEMO_ACTIVES: [(&str, [u8; 3]); 5] = [
    ("노랑", [255, 226, 110]), ("하늘색", [192, 219, 251]), ("초록", [180, 230, 180]), ("분홍", [255, 200, 215]), ("회색", [215, 215, 215]),
];

impl Default for MemoLook {
    fn default() -> Self {
        Self { width: 550, edge: 0, line: 0, weight: 0, fill: 0, active: 0 }
    }
}

impl MemoLook {
    pub(crate) fn to_line(self) -> String {
        format!("{} {} {} {} {} {}", self.width, self.edge, self.line, self.weight, self.fill, self.active)
    }

    /// Reads a saved line; anything outside the offered choices is not a look.
    pub(crate) fn from_line(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace().map(str::parse::<u16>);
        let mut next = || parts.next()?.ok();
        let look = Self { width: next()?, edge: next()? as u8, line: next()? as u8, weight: next()? as u8, fill: next()? as u8, active: 0 };
        // Looks saved before 선택 색 came have five numbers.
        let look = match parts.next() {
            Some(active) => Self { active: active.ok()? as u8, ..look },
            None => look,
        };
        let fits = (100..=2100).contains(&look.width) && usize::from(look.edge) < MEMO_EDGES.len()
            && usize::from(look.line) < MEMO_LINES.len() && usize::from(look.weight) < MEMO_WEIGHTS.len()
            && usize::from(look.fill) < MEMO_FILLS.len() && usize::from(look.active) < MEMO_ACTIVES.len();
        (fits && parts.next().is_none()).then_some(look)
    }

    /// The look as a document keeps it.
    pub(crate) fn to_shape(self) -> jueony_editor_native::annotations::MemoShape {
        let colour = |[r, g, b]: [u8; 3]| u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16;
        jueony_editor_native::annotations::MemoShape {
            width: (f64::from(self.width) / 10.0 * 7200.0 / 25.4).round() as u32,
            line: MEMO_LINE_NAMES[usize::from(self.line)].to_owned(), weight: MEMO_WEIGHTS[usize::from(self.weight)].1,
            edge: colour(MEMO_EDGES[usize::from(self.edge)].1), fill: colour(MEMO_FILLS[usize::from(self.fill)].1),
            active: colour(MEMO_ACTIVES[usize::from(self.active)].1),
        }
    }

    /// The choices that make `shape`, if it is one the dialog offers.
    pub(crate) fn of_shape(shape: &jueony_editor_native::annotations::MemoShape) -> Option<Self> {
        let same = |[r, g, b]: [u8; 3], value: u32| u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16 == value;
        Some(Self {
            width: ((f64::from(shape.width) * 254.0 / 7200.0).round() as i64).clamp(100, 2100) as u16,
            edge: MEMO_EDGES.iter().position(|(_, rgb)| same(*rgb, shape.edge))? as u8,
            line: MEMO_LINE_NAMES.iter().position(|name| *name == shape.line)? as u8,
            weight: MEMO_WEIGHTS.iter().position(|(_, weight)| *weight == shape.weight)? as u8,
            fill: MEMO_FILLS.iter().position(|(_, rgb)| same(*rgb, shape.fill))? as u8,
            active: MEMO_ACTIVES.iter().position(|(_, rgb)| same(*rgb, shape.active))? as u8,
        })
    }
}

thread_local! {
    static MEMO_LOOK: std::cell::Cell<Option<MemoLook>> = const { std::cell::Cell::new(None) };
}

/// The memo look in use. Tests never read the user's file.
pub(crate) fn memo_look() -> MemoLook {
    MEMO_LOOK.get().unwrap_or_else(|| {
        let saved = if cfg!(test) { None } else { named_file("memo_look.txt").and_then(|path| std::fs::read_to_string(path).ok()) };
        let look = saved.and_then(|line| MemoLook::from_line(&line)).unwrap_or_default();
        MEMO_LOOK.set(Some(look));
        look
    })
}

pub(crate) fn save_memo_look(look: MemoLook) -> bool {
    MEMO_LOOK.set(Some(look));
    named_file("memo_look.txt").is_some_and(|path| std::fs::write(path, look.to_line()).is_ok())
}

/// 로마자 등록: Hangul words with the spelling the user saved for them.
pub(crate) fn load_romans() -> Vec<Phrase> {
    named_file("romans.tsv").and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save_romans(romans: &[Phrase]) -> bool {
    named_file("romans.tsv").is_some_and(|path| std::fs::write(path, format(romans)).is_ok())
}

/// 외래어 표기: foreign words (lower case) with the Hangul spelling the user gave them.
pub(crate) fn load_loanwords() -> Vec<Phrase> {
    named_file("loanwords.tsv").and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save_loanwords(loanwords: &[Phrase]) -> bool {
    named_file("loanwords.tsv").is_some_and(|path| std::fs::write(path, format(loanwords)).is_ok())
}

/// The correction for the word just typed before a space: (replacement, word length in bytes).
pub(crate) fn correction<'a>(corrections: &'a [Phrase], before_space: &str) -> Option<(&'a str, usize)> {
    let word_start = before_space.char_indices().rev().find(|(_, ch)| ch.is_whitespace()).map_or(0, |(at, ch)| at + ch.len_utf8());
    let word = &before_space[word_start..];
    corrections.iter().find(|entry| entry.short == word).map(|entry| (entry.text.as_str(), word.len()))
}

/// Reads the list from its text form: one `short<TAB>text` per line, tabs and line breaks in
/// the text escaped as `\t` and `\n`.
pub(crate) fn parse(source: &str) -> Vec<Phrase> {
    // A file saved by another editor may start with a byte-order mark.
    source.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let (short, text) = line.split_once('\t')?;
        let text = text.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\");
        (!short.is_empty()).then(|| Phrase { short: short.to_owned(), text })
    }).collect()
}

pub(crate) fn format(phrases: &[Phrase]) -> String {
    phrases.iter().map(|phrase| {
        let text = phrase.text.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n");
        format!("{}\t{}\n", phrase.short, text)
    }).collect()
}

pub(crate) fn load() -> Vec<Phrase> {
    file().and_then(|path| std::fs::read_to_string(path).ok()).map(|source| parse(&source)).unwrap_or_default()
}

pub(crate) fn save(phrases: &[Phrase]) -> bool {
    file().is_some_and(|path| std::fs::write(path, format(phrases)).is_ok())
}

/// Adds or replaces the phrase for `short`.
pub(crate) fn upsert(phrases: &mut Vec<Phrase>, short: &str, text: &str) {
    match phrases.iter_mut().find(|phrase| phrase.short == short) {
        Some(phrase) => phrase.text = text.to_owned(),
        None => phrases.push(Phrase { short: short.to_owned(), text: text.to_owned() }),
    }
}

/// The saved text for the word that ends at the caret, and that word's length in bytes.
pub(crate) fn expansion<'a>(phrases: &'a [Phrase], before_caret: &str) -> Option<(&'a str, usize)> {
    phrases.iter()
        .filter(|phrase| before_caret.ends_with(&phrase.short))
        .filter(|phrase| {
            // The short form must be a whole word, not the end of a longer one.
            before_caret[..before_caret.len() - phrase.short.len()].chars().last().is_none_or(char::is_whitespace)
        })
        .max_by_key(|phrase| phrase.short.len())
        .map(|phrase| (phrase.text.as_str(), phrase.short.len()))
}

#[cfg(test)]
mod tests {
    use super::{
        CONFIRM_QUIT, MemoLook, PREFERENCES, Phrase, SHOW_RECENT, TITLE_PATH, correction, expansion, format, format_preferences, parse,
        memo_look, parse_preferences, preference, upsert,
    };

    #[test]
    fn dialog_lengths_follow_the_chosen_unit_or_keep_their_own() {
        super::save_preference_texts(&[]);
        // Unset: a mm field stays in mm, a pt field in pt.
        assert_eq!(super::length_unit("mm").0, "mm");
        assert_eq!(super::format_length(2834.6457, "mm"), "10");
        assert_eq!(super::format_length(1000.0, "pt"), "10");
        // 센티미터 chosen: both show centimetres and read them back.
        super::save_preference_texts(&[(super::UNIT_SHOWN, "2".to_owned())]);
        assert_eq!(super::length_unit("pt").0, "cm");
        assert_eq!(super::format_length(7200.0, "mm"), "2.54");
        assert_eq!(super::parse_length(" 2.54 ", "pt").map(f64::round), Some(7200.0));
        super::save_preference_texts(&[(super::UNIT_SHOWN, "3".to_owned())]);
        assert_eq!(super::format_length(3600.0, "mm"), "0.5");
        assert_eq!(super::parse_length("abc", "mm"), None);
        super::save_preference_texts(&[(super::UNIT_SHOWN, "9".to_owned())]);
        assert_eq!(super::length_unit("mm").0, "mm", "an index past the list is unset");
        super::save_preference_texts(&[]);
    }

    #[test]
    fn the_system_skin_follows_windows_and_the_others_stay_as_chosen() {
        assert_eq!(super::resolve_skin(3, || true), 2);
        assert_eq!(super::resolve_skin(3, || false), 0);
        for choice in 0..=2 {
            assert_eq!(super::resolve_skin(choice, || true), choice);
        }
        assert_eq!(super::resolve_skin(4, || true), 4);
        assert_eq!(super::resolve_skin(9, || true), 2);
        // Reading Windows' setting does not fail, whichever mode this computer uses.
        let _ = super::windows_apps_dark();
    }

    #[test]
    fn the_user_font_list_keeps_its_name_and_fonts() {
        let text = super::format_user_font_list(" 보고서 ", &["Arial".to_owned(), "맑은 고딕".to_owned()]);
        assert_eq!(super::parse_user_font_list(&text), Some(("보고서".to_owned(), vec!["Arial".to_owned(), "맑은 고딕".to_owned()])));
        let unnamed = super::format_user_font_list("", &["Arial".to_owned()]);
        assert_eq!(super::parse_user_font_list(&unnamed).unwrap().0, super::FONT_USER_LIST_DEFAULT_NAME);
        assert_eq!(super::format_user_font_list("보고서", &[]), "");
        assert_eq!(super::parse_user_font_list(""), None);
        // It survives the text preference file's line-break escaping.
        super::save_preference_texts(&[(super::FONT_USER_LIST, text.clone())]);
        let saved = super::format_preference_texts(&[(super::FONT_USER_LIST, text.clone())]);
        assert_eq!(super::parse_preference_texts(&saved), vec![(super::FONT_USER_LIST, text)]);
        assert_eq!(super::user_font_list().unwrap().1.len(), 2);
        super::save_preference_texts(&[]);
    }

    #[test]
    fn the_author_and_changes_of_user_info_follow_the_preferences() {
        // Hangul 2024 with an empty 사용자 정보 wrote the Windows login name as 지은이 (12-17).
        assert_eq!(super::summary_author(Some(" 로그인 ".to_owned())), "로그인");
        assert_eq!(super::summary_author(None), "");
        let start = super::user_info_generation();
        super::save_preference_texts(&[(super::RECENT_SHOWN, "5".to_owned())]);
        assert_eq!(super::user_info_generation(), start, "another preference is no 사용자 정보 change");
        super::save_preference_texts(&[(super::RECENT_SHOWN, "5".to_owned()), (super::USER_NAME, " 시험 사용자 ".to_owned())]);
        assert_eq!(super::user_info_generation(), start + 1);
        assert_eq!(super::summary_author(Some("로그인".to_owned())), "시험 사용자");
        super::save_preference_texts(&[(super::USER_NAME, " 시험 사용자 ".to_owned())]);
        assert_eq!(super::user_info_generation(), start + 1, "사용자 정보 kept");
        super::save_preference_texts(&[(super::USER_NAME, " 시험 사용자 ".to_owned()), (super::USER_INFO[1], "시험 회사".to_owned())]);
        assert_eq!(super::user_info_generation(), start + 2);
        super::save_preference_texts(&[]);
    }

    #[test]
    fn table_text_flow_reads_one_of_four_sides() {
        for (text, wanted) in [("", None), ("2", Some(2)), ("3", Some(3)), ("4", None), ("왼쪽", None)] {
            super::save_preference_texts(&[(super::TABLE_TEXT_FLOW, text.to_owned())]);
            assert_eq!(super::table_text_flow(), wanted, "{text}");
        }
        super::save_preference_texts(&[]);
    }

    #[test]
    fn user_data_copies_only_jueony_data_files() {
        let scratch = tempfile::tempdir().unwrap();
        let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
        std::fs::create_dir_all(from.join("nested")).unwrap();
        for (name, text) in [("preferences.txt", "3003=1"), ("papers.tsv", "A4"), ("defaults.json", "{}"), ("notes.exe", "x"), ("nested/inner.txt", "y")] {
            std::fs::write(from.join(name), text).unwrap();
        }
        assert_eq!(super::copy_user_data(&from, &to).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(to.join("preferences.txt")).unwrap(), "3003=1");
        assert!(!to.join("notes.exe").exists() && !to.join("nested").exists());
        // Copying back over older files replaces them.
        std::fs::write(to.join("preferences.txt"), "3003=0").unwrap();
        assert_eq!(super::copy_user_data(&to, &from).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(from.join("preferences.txt")).unwrap(), "3003=0");
    }

    #[test]
    fn a_text_preference_file_with_a_byte_order_mark_still_reads() {
        let values = super::parse_preference_texts("\u{feff}3137=C:\\\\문서\\\\바탕.hwp\n3119=\n");
        assert_eq!(values, vec![(3137, "C:\\문서\\바탕.hwp".to_owned()), (3119, String::new())]);
        assert_eq!(super::parse_preference_texts(&super::format_preference_texts(&values)), values);
    }

    #[test]
    fn quick_correct_replaces_a_whole_typed_word() {
        let list = vec![Phrase { short: "(c)".into(), text: "©".into() }, Phrase { short: "teh".into(), text: "the".into() }];
        assert_eq!(correction(&list, "see teh"), Some(("the", 3)));
        assert_eq!(correction(&list, "(c)"), Some(("©", 3)));
        assert_eq!(correction(&list, "seteh"), None);
        assert_eq!(correction(&list, "tea"), None);
    }

    #[test]
    fn phrases_round_trip_and_expand_whole_words() {
        let mut phrases = Vec::new();
        upsert(&mut phrases, "ㄱㅅ", "감사합니다.");
        upsert(&mut phrases, "주소", "서울특별시\t중구\n세종대로");
        upsert(&mut phrases, "ㄱㅅ", "고맙습니다.");
        assert_eq!(phrases.len(), 2);
        assert_eq!(parse(&format(&phrases)), phrases);
        assert_eq!(expansion(&phrases, "인사 ㄱㅅ"), Some(("고맙습니다.", "ㄱㅅ".len())));
        assert_eq!(expansion(&phrases, "ㄱㅅ"), Some(("고맙습니다.", "ㄱㅅ".len())));
        assert_eq!(expansion(&phrases, "새주소"), None);
        assert_eq!(expansion(&[Phrase { short: "a".into(), text: "b".into() }], "x"), None);
    }

    #[test]
    fn a_skin_shifts_greys_and_keeps_icon_colours() {
        use crate::hangul_chrome::{rgb, skin_colour};
        let (white, text, blue) = (rgb(255, 255, 255), rgb(34, 34, 34), rgb(40, 130, 220));
        assert_eq!(skin_colour(0, white).r, 1.0);
        assert!(skin_colour(1, white).r < 0.93 && skin_colour(1, white).r > 0.88);
        assert!(skin_colour(2, white).r < 0.2 && skin_colour(2, text).r > 0.75);
        for skin in 0..3 {
            assert_eq!(skin_colour(skin, blue).b, blue.b);
        }
        assert_eq!(super::skin(), 0);
    }

    #[test]
    fn a_memo_look_round_trips_and_refuses_choices_that_are_not_offered() {
        let look = MemoLook { width: 320, edge: 3, line: 1, weight: 2, fill: 4, active: 3 };
        assert_eq!(MemoLook::from_line(&look.to_line()), Some(look));
        assert_eq!(MemoLook::from_line(&MemoLook::default().to_line()), Some(MemoLook::default()));
        for damaged in ["", "550 0 0 0", "550 0 0 0 0 0 0", "50 0 0 0 0", "550 9 0 0 0", "550 0 12 0 0", "550 0 0 5 0", "550 0 0 0 5", "x 0 0 0 0"] {
            assert_eq!(MemoLook::from_line(damaged), None, "{damaged}");
        }
        assert_eq!(memo_look(), MemoLook::default());
    }

    #[test]
    fn preferences_keep_their_start_until_a_valid_line_changes_them() {
        assert_eq!(parse_preferences(""), PREFERENCES.to_vec());
        assert_eq!(parse_preferences("3003=0\n3711=1\n3017=yes\n9=1\n3101=1\n"), vec![(3003, false), (3015, true), (3017, false), (3711, true), (3101, true), (3010, false), (3706, true), (3020, false), (3014, true), (3005, true), (3107, false), (3030, true), (3106, false), (3304, false), (3016, false), (3115, false), (3707, true), (3705, false), (3708, true), (3301, true), (3108, false), (3113, false), (3504, false), (3509, false), (3515, false), (3519, false), (3318, true), (3310, false), (3109, false), (3601, false), (3006, false), (3312, true), (3619, false)]);
        let saved = [(3003, false), (3015, false), (3017, true), (3711, true), (3101, false), (3010, true), (3706, false), (3020, true), (3014, true), (3005, false), (3107, true), (3030, false), (3106, true), (3304, true), (3016, true), (3115, true), (3707, false), (3705, true), (3708, false), (3301, false), (3108, true), (3113, true), (3504, true), (3509, true), (3515, true), (3519, true), (3318, false), (3310, true), (3109, true), (3601, true), (3006, true), (3312, true), (3619, true)];
        assert_eq!(parse_preferences(&format_preferences(&saved)), saved.to_vec());
        assert!(preference(SHOW_RECENT) && preference(super::TABLE_TAB) && !preference(CONFIRM_QUIT) && !preference(TITLE_PATH));
    }

    #[test]
    fn overwrite_replaces_one_character_but_not_a_paragraph_end_or_object() {
        let text: Vec<u16> = "가😀\u{FFFC}\t".encode_utf16().collect();
        assert_eq!(super::overwritten_units(&text, 0), 1);
        assert_eq!(super::overwritten_units(&text, 1), 2);
        assert_eq!(super::overwritten_units(&text, 3), 0);
        assert_eq!(super::overwritten_units(&text, 4), 0);
        assert_eq!(super::overwritten_units(&text, 5), 0);
        assert!(!super::overwrite());
        assert!(super::toggle_overwrite() && super::overwrite());
        assert!(super::toggle_overwrite() && !super::overwrite());
    }

    #[test]
    fn the_font_list_keeps_its_order_until_office_fonts_go_first() {
        let names = ["함초롬바탕", "Arial", "휴먼명조", "맑은 고딕"].map(str::to_owned);
        assert_eq!(super::font_list_order(&names), vec![0, 1, 2, 3]);
        assert_eq!(super::order_fonts(&names, true), vec![1, 3, 0, 2]);
    }

    #[test]
    fn temporary_folder_documents_are_recognised_with_or_without_the_long_prefix() {
        let temporary = std::path::Path::new(r"C:\Users\Someone\AppData\Local\Temp");
        assert!(super::in_temporary_folder(std::path::Path::new(r"\\?\C:\Users\Someone\AppData\Local\Temp\a.hwp"), temporary));
        assert!(super::in_temporary_folder(std::path::Path::new(r"c:\users\someone\appdata\local\temp\sub\b.hwpx"), temporary));
        assert!(!super::in_temporary_folder(std::path::Path::new(r"C:\Users\Someone\Documents\c.hwp"), temporary));
        assert!(!super::in_temporary_folder(std::path::Path::new(r"C:\Users\Someone\AppData\Local\Temporary\d.hwp"), temporary));
        assert!(super::recent_path_shown(&std::env::temp_dir().join("e.hwp")), "shown while the choice keeps its start");
    }

    #[test]
    fn table_position_reads_three_choices_and_refuses_the_rest() {
        assert_eq!(super::parse_table_position("1,0,0"), Some([1, 0, 0]));
        assert_eq!(super::parse_table_position(" 3, 2 ,2 "), Some([3, 2, 2]));
        for refused in ["", "4,0,0", "0,3,0", "0,0,3", "1,0", "1,0,0,0", "a,0,0"] {
            assert_eq!(super::parse_table_position(refused), None, "{refused:?}");
        }
        assert_eq!(super::table_position(), None);
        assert_eq!(super::new_document_binding(), None);
        assert!(!super::html_paste_as_text(), "HTML keeps its look until 텍스트만 is chosen");
    }

    #[test]
    fn new_documents_keep_the_program_compatible_document_chose() {
        use jueony_editor_native::CompatibleProgram::*;
        assert_eq!(super::new_document_program(), Hangul, "new documents are 한글 문서 until 호환 문서 says otherwise");
        for program in [Hangul, Hangul2007, MsWord, Hunmin] {
            let line = format!("\u{feff}{}\r\n", super::compatible_program_name(program));
            assert_eq!(super::parse_compatible_program(&line), program);
            assert!(super::save_new_document_program(program));
            assert_eq!(super::new_document_program(), program);
        }
        for unknown in ["", "MS WORD", "2", "hwp201x"] {
            assert_eq!(super::parse_compatible_program(unknown), Hangul, "{unknown:?}");
        }
        super::save_new_document_program(Hangul);
    }
}
