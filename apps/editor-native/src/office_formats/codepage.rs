//! Text in the code pages other programs' files use.

const MB_ERR_INVALID_CHARS: u32 = 0x08;

/// `bytes` in Windows code page `page`; none when they do not fit it.
pub fn decode(page: u32, bytes: &[u8]) -> Option<String> {
    convert(page, bytes, true)
}

/// As [`decode`], with a replacement character for bytes that do not fit.
pub fn decode_loose(page: u32, bytes: &[u8]) -> String {
    convert(page, bytes, true).or_else(|| convert(page, bytes, false)).unwrap_or_default()
}

fn convert(page: u32, bytes: &[u8], strict: bool) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    let count = i32::try_from(bytes.len()).ok()?;
    let flags = if strict { MB_ERR_INVALID_CHARS } else { 0 };
    let length = unsafe { MultiByteToWideChar(page, flags, bytes.as_ptr(), count, std::ptr::null_mut(), 0) };
    let mut units = vec![0u16; usize::try_from(length).ok().filter(|length| *length > 0)?];
    let written = unsafe { MultiByteToWideChar(page, flags, bytes.as_ptr(), count, units.as_mut_ptr(), length) };
    units.truncate(usize::try_from(written).ok()?);
    Some(String::from_utf16_lossy(&units))
}

/// One character in code page `page`; none when the page lacks it.
pub fn encode_char(page: u32, letter: char) -> Option<Vec<u8>> {
    let mut units = [0u16; 2];
    let units = letter.encode_utf16(&mut units);
    let mut bytes = [0u8; 8];
    let mut missing = 0i32;
    let written = unsafe {
        WideCharToMultiByte(page, 0, units.as_ptr(), units.len() as i32, bytes.as_mut_ptr(), 8, std::ptr::null(), &mut missing)
    };
    (missing == 0 && written > 0).then(|| bytes[..written as usize].to_vec())
}

/// UTF-16 with its byte order mark.
pub fn decode_unicode(bytes: &[u8]) -> Option<String> {
    let (big, body) = match bytes {
        [0xFE, 0xFF, rest @ ..] => (true, rest),
        [0xFF, 0xFE, rest @ ..] => (false, rest),
        _ => (false, bytes),
    };
    let units: Vec<u16> = body.chunks_exact(2)
        .map(|pair| if big { u16::from_be_bytes([pair[0], pair[1]]) } else { u16::from_le_bytes([pair[0], pair[1]]) })
        .collect();
    String::from_utf16(&units).ok()
}

/// Text in the code the file says or shows: a byte order mark, UTF-8, the page `declared`, then Korean.
pub fn decode_any(bytes: &[u8], declared: Option<u32>) -> String {
    match bytes {
        [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => return decode_unicode(bytes).unwrap_or_default(),
        [0xEF, 0xBB, 0xBF, rest @ ..] => return String::from_utf8_lossy(rest).into_owned(),
        _ => {}
    }
    if let Some(text) = declared.filter(|page| *page != 65001).and_then(|page| decode(page, bytes)) {
        return text;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => decode_loose(949, bytes),
    }
}

/// The Windows code page a character set name means.
pub fn page_of(name: &str) -> Option<u32> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" => 65001,
        "euc-kr" | "ks_c_5601-1987" | "ksc5601" | "cp949" | "x-windows-949" | "korean" | "ms949" => 949,
        "johab" => 1361,
        "shift_jis" | "shift-jis" | "sjis" => 932,
        "gb2312" | "gbk" | "gb18030" => 936,
        "big5" => 950,
        "iso-8859-1" | "latin1" | "windows-1252" | "us-ascii" | "ascii" => 1252,
        "windows-1250" | "iso-8859-2" => 1250,
        "windows-1251" => 1251,
        _ => return None,
    })
}

windows::core::link!("kernel32.dll" "system" fn MultiByteToWideChar(
    code_page: u32, flags: u32, bytes: *const u8, byte_count: i32, units: *mut u16, unit_count: i32) -> i32);
windows::core::link!("kernel32.dll" "system" fn WideCharToMultiByte(
    code_page: u32, flags: u32, units: *const u16, unit_count: i32, bytes: *mut u8, byte_count: i32,
    default: *const u8, used_default: *mut i32) -> i32);
