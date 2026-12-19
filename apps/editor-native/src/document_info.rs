//! 문서 정보 (Ctrl+Q,I · Ctrl+Q,D): the facts its 일반 and 문서 통계 tabs show. Counting follows
//! Hangul 2024's help: a space or tab counts as one character, a word is a run between spaces,
//! and a paragraph is what Enter ends.

use std::path::Path;
use std::time::SystemTime;

/// 문서 통계 counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DocumentStatistics {
    /// 글자(공백 포함).
    pub(crate) characters: usize,
    /// 글자(공백 제외).
    pub(crate) characters_without_spaces: usize,
    /// 글자에 포함된 한자 수.
    pub(crate) hanja: usize,
    /// 낱말.
    pub(crate) words: usize,
    /// 줄.
    pub(crate) lines: usize,
    /// 문단.
    pub(crate) paragraphs: usize,
    /// 쪽.
    pub(crate) pages: usize,
}

/// Characters a document keeps for objects and breaks rather than as text.
fn is_control(ch: char) -> bool {
    (ch as u32) < 0x20 && !matches!(ch, '\t') || matches!(ch, '\u{fffc}' | '\u{200b}')
}

fn is_hanja(ch: char) -> bool {
    matches!(ch as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F)
}

impl DocumentStatistics {
    /// Counts the characters, words and paragraphs of `paragraphs`; lines and pages stay 0.
    pub(crate) fn of_text<'a>(paragraphs: impl IntoIterator<Item = &'a str>) -> Self {
        let mut counts = Self::default();
        for text in paragraphs {
            counts.paragraphs += 1;
            let mut in_word = false;
            for ch in text.chars().filter(|ch| !is_control(*ch)) {
                counts.characters += 1;
                if ch.is_whitespace() {
                    in_word = false;
                    continue;
                }
                counts.characters_without_spaces += 1;
                counts.hanja += usize::from(is_hanja(ch));
                if !in_word {
                    counts.words += 1;
                    in_word = true;
                }
            }
        }
        counts
    }
}

/// One laid-out run of text: its page, baseline, left and right edges and font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LineRun {
    pub(crate) page: u32,
    pub(crate) baseline: f64,
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) size: f64,
}

/// The lines the runs make: runs on one baseline of a page are one line unless a gap wider than
/// two characters parts them (table cells or columns side by side).
pub(crate) fn count_lines(runs: &[LineRun]) -> usize {
    let mut runs: Vec<LineRun> = runs.iter().copied().filter(|run| run.right > run.left).collect();
    runs.sort_by(|a, b| {
        a.page.cmp(&b.page)
            .then((a.baseline * 4.0).round().total_cmp(&(b.baseline * 4.0).round()))
            .then(a.left.total_cmp(&b.left))
    });
    let mut lines = 0;
    let mut previous: Option<LineRun> = None;
    for run in runs {
        let joins = previous.is_some_and(|last| {
            last.page == run.page && ((last.baseline - run.baseline).abs() * 4.0).round() == 0.0
                && run.left - last.right <= 2.0 * last.size.max(run.size).max(1.0)
        });
        if !joins {
            lines += 1;
        }
        previous = Some(match previous {
            Some(last) if joins => LineRun { right: last.right.max(run.right), ..run },
            _ => run,
        });
    }
    lines
}

/// 일반's rows: (label, value).
pub(crate) fn general_rows(path: Option<&Path>, unsaved: bool) -> Vec<(&'static str, String)> {
    let Some(path) = path else {
        return vec![
            ("종류", "저장하지 않은 새 문서".to_owned()),
            ("위치", String::new()),
            ("크기", String::new()),
            ("만든 날짜", String::new()),
            ("수정한 날짜", String::new()),
            ("사용한 날짜", String::new()),
            ("속성", if unsaved { "고친 내용 있음".to_owned() } else { String::new() }),
        ];
    };
    let kind = match path.extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("hwpx") => "한글 문서 (HWPX)",
        Some("hwp") => "한글 문서 (HWP)",
        _ => "문서",
    };
    let metadata = std::fs::metadata(path).ok();
    let date = |time: Option<SystemTime>| time.map(local_time).unwrap_or_default();
    let mut attributes = Vec::new();
    if metadata.as_ref().is_some_and(|metadata| metadata.permissions().readonly()) {
        attributes.push("읽기 전용");
    }
    if unsaved {
        attributes.push("고친 내용 있음");
    }
    vec![
        ("종류", kind.to_owned()),
        ("위치", path.parent().map(|folder| folder.display().to_string()).unwrap_or_default()),
        ("크기", metadata.as_ref().map(|metadata| file_size(metadata.len())).unwrap_or_default()),
        ("만든 날짜", date(metadata.as_ref().and_then(|metadata| metadata.created().ok()))),
        ("수정한 날짜", date(metadata.as_ref().and_then(|metadata| metadata.modified().ok()))),
        ("사용한 날짜", date(metadata.as_ref().and_then(|metadata| metadata.accessed().ok()))),
        ("속성", if attributes.is_empty() { "보통".to_owned() } else { attributes.join(", ") }),
    ]
}

/// "12.3KB (12,600바이트)", as Windows shows a file's size.
pub(crate) fn file_size(bytes: u64) -> String {
    let grouped = grouped(bytes);
    if bytes < 1024 {
        return format!("{grouped}바이트");
    }
    let (value, unit) = if bytes < 1024 * 1024 {
        (bytes as f64 / 1024.0, "KB")
    } else {
        (bytes as f64 / (1024.0 * 1024.0), "MB")
    };
    format!("{value:.1}{unit} ({grouped}바이트)")
}

/// A count with thousands separators.
pub(crate) fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index != 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The local year, month and day of `time`.
pub(crate) fn local_day(time: SystemTime) -> Option<(u16, u16, u16)> {
    let shown = local_time(time);
    let mut numbers = shown.split(|ch: char| !ch.is_ascii_digit()).filter(|part| !part.is_empty()).map(str::parse::<u16>);
    Some((numbers.next()?.ok()?, numbers.next()?.ok()?, numbers.next()?.ok()?))
}

/// A time stored as `2026-12-20T05:04:03Z` (with or without a fraction) in local time; None for
/// other text.
pub(crate) fn stored_time(text: &str) -> Option<String> {
    let (date, clock) = text.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.split('-').map(str::parse::<i64>);
    let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let mut clock = clock.split(':');
    let (hour, minute) = (clock.next()?.parse::<i64>().ok()?, clock.next()?.parse::<i64>().ok()?);
    let second = clock.next()?.split('.').next()?.parse::<i64>().ok()?;
    // Days from 1970-01-01 in the Gregorian calendar, the year counted from March.
    let (year, month) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + (153 * month + 2) / 5 + day - 1 - 719_468;
    let seconds = u64::try_from(days * 86_400 + hour * 3_600 + minute * 60 + second).ok()?;
    Some(local_time(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds))).filter(|shown| !shown.is_empty())
}

/// FILETIME ticks (UTC) as [`stored_time`] shows a stored time.
pub(crate) fn ticks_time(ticks: u64) -> String {
    let since = std::time::Duration::from_nanos(ticks.saturating_sub(116_444_736_000_000_000).saturating_mul(100));
    local_time(SystemTime::UNIX_EPOCH + since)
}

/// "2026년 12월 12일 토요일 오후 3:01:40" in local time.
#[cfg(windows)]
pub(crate) fn local_time(time: SystemTime) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    windows::core::link!("kernel32.dll" "system" fn FileTimeToSystemTime(
        file_time: *const FILETIME, system_time: *mut SYSTEMTIME
    ) -> windows::core::BOOL);
    windows::core::link!("kernel32.dll" "system" fn SystemTimeToTzSpecificLocalTime(
        zone: *const core::ffi::c_void, universal: *const SYSTEMTIME, local: *mut SYSTEMTIME
    ) -> windows::core::BOOL);
    let Ok(since) = time.duration_since(SystemTime::UNIX_EPOCH) else { return String::new() };
    // FILETIME counts 100 ns from 1601.
    let ticks = since.as_nanos() / 100 + 116_444_736_000_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut universal = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if !FileTimeToSystemTime(&file, &mut universal).as_bool()
            || !SystemTimeToTzSpecificLocalTime(std::ptr::null(), &universal, &mut local).as_bool()
        {
            return String::new();
        }
    }
    calendar_text(local.wYear, local.wMonth, local.wDay, local.wDayOfWeek, local.wHour, local.wMinute, local.wSecond)
}

#[cfg(not(windows))]
pub(crate) fn local_time(_: SystemTime) -> String {
    String::new()
}

pub(crate) fn calendar_text(year: u16, month: u16, day: u16, weekday: u16, hour: u16, minute: u16, second: u16) -> String {
    const DAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];
    let (half, twelve) = if hour < 12 { ("오전", hour) } else { ("오후", hour - 12) };
    let twelve = if twelve == 0 { 12 } else { twelve };
    format!(
        "{year}년 {month}월 {day}일 {}요일 {half} {twelve}:{minute:02}:{second:02}",
        DAYS.get(usize::from(weekday)).copied().unwrap_or(""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_counts_follow_hangul_help() {
        let counts = DocumentStatistics::of_text(["가나 다\t라", "", "漢字 abc  12", "그림\u{fffc}뒤"]);
        assert_eq!(counts.paragraphs, 4);
        // 가나 다\t라 = 6 with spaces; 漢字 abc  12 = 10; 그림뒤 = 3.
        assert_eq!(counts.characters, 6 + 10 + 3);
        assert_eq!(counts.characters_without_spaces, 4 + 7 + 3);
        assert_eq!(counts.hanja, 2);
        assert_eq!(counts.words, 3 + 3 + 1);
        assert_eq!((counts.lines, counts.pages), (0, 0));
    }

    #[test]
    fn runs_on_one_baseline_are_one_line_unless_far_apart() {
        let run = |page, baseline, left, right| LineRun { page, baseline, left, right, size: 10.0 };
        assert_eq!(count_lines(&[]), 0);
        let runs = [
            run(0, 100.0, 10.0, 50.0), run(0, 100.1, 52.0, 90.0), // one line in two runs
            run(0, 120.0, 10.0, 40.0),
            run(0, 140.0, 10.0, 40.0), run(0, 140.0, 300.0, 340.0), // two cells side by side
            run(1, 100.0, 10.0, 50.0), // the same baseline on the next page
            run(1, 160.0, 20.0, 20.0), // empty run
        ];
        assert_eq!(count_lines(&runs), 5);
    }

    #[test]
    fn sizes_and_dates_read_as_windows_shows_them() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(file_size(512), "512바이트");
        assert_eq!(file_size(12_600), "12.3KB (12,600바이트)");
        assert_eq!(file_size(3 * 1024 * 1024), "3.0MB (3,145,728바이트)");
        assert_eq!(calendar_text(2026, 12, 12, 6, 15, 1, 40), "2026년 12월 12일 토요일 오후 3:01:40");
        assert_eq!(calendar_text(2026, 1, 2, 5, 0, 5, 9), "2026년 1월 2일 금요일 오전 12:05:09");
    }

    #[test]
    fn a_new_document_has_no_file_facts() {
        let rows = general_rows(None, true);
        assert_eq!(rows[0], ("종류", "저장하지 않은 새 문서".to_owned()));
        assert!(rows.iter().any(|(label, value)| *label == "속성" && value == "고친 내용 있음"));
        let file = tempfile::NamedTempFile::with_suffix(".hwpx").unwrap();
        std::fs::write(file.path(), [0u8; 2048]).unwrap();
        let rows = general_rows(Some(file.path()), false);
        assert_eq!(rows[0].1, "한글 문서 (HWPX)");
        assert_eq!(rows[2].1, "2.0KB (2,048바이트)");
        assert!(!rows[4].1.is_empty(), "수정한 날짜");
        assert_eq!(rows[6].1, "보통");
    }
}
