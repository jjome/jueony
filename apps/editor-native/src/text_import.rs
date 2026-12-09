//! 불러오기 of a text file (*.txt), as 환경 설정 › 코드 형식 › 텍스트 읽기 says: the code a file is
//! read in, and whether lines join into 문단 단위 paragraphs.

/// 텍스트 읽기 › 지정's codes: 자동 (byte order mark, then UTF-8, then 한국어), 유니코드 (UTF-16),
/// UTF-8 and 한국어 (KS 완성형, code page 949).
pub(crate) const TEXT_CODES: [&str; 4] = ["자동 판단", "유니코드(UTF-16)", "UTF-8", "한국어(KS 완성형)"];

/// The text of `bytes` in code `code` (an index into [`TEXT_CODES`]) and the code it was read in.
pub(crate) fn decode(bytes: &[u8], code: usize) -> Option<(String, usize)> {
    let utf16 = |bytes: &[u8], big: bool| {
        let units: Vec<u16> = bytes.chunks_exact(2)
            .map(|pair| if big { u16::from_be_bytes([pair[0], pair[1]]) } else { u16::from_le_bytes([pair[0], pair[1]]) })
            .collect();
        String::from_utf16(&units).ok()
    };
    match code {
        1 => match bytes {
            [0xFE, 0xFF, rest @ ..] => utf16(rest, true),
            [0xFF, 0xFE, rest @ ..] => utf16(rest, false),
            _ => utf16(bytes, false),
        }.map(|text| (text, 1)),
        2 => std::str::from_utf8(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)).ok().map(|text| (text.to_owned(), 2)),
        3 => korean(bytes).map(|text| (text, 3)),
        _ => match bytes {
            [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => decode(bytes, 1),
            [0xEF, 0xBB, 0xBF, ..] => decode(bytes, 2),
            _ => std::str::from_utf8(bytes).ok().map(|text| (text.to_owned(), 2)).or_else(|| decode(bytes, 3)),
        },
    }
}

/// Bytes in the Korean Windows code page (949).
fn korean(bytes: &[u8]) -> Option<String> {
    const MB_ERR_INVALID_CHARS: u32 = 0x08;
    if bytes.is_empty() {
        return Some(String::new());
    }
    let count = i32::try_from(bytes.len()).ok()?;
    let length = unsafe { MultiByteToWideChar(949, MB_ERR_INVALID_CHARS, bytes.as_ptr(), count, std::ptr::null_mut(), 0) };
    let mut units = vec![0u16; usize::try_from(length).ok().filter(|length| *length > 0)?];
    let written = unsafe { MultiByteToWideChar(949, MB_ERR_INVALID_CHARS, bytes.as_ptr(), count, units.as_mut_ptr(), length) };
    units.truncate(usize::try_from(written).ok()?);
    String::from_utf16(&units).ok()
}

/// HTML 읽기: the text a browser would show, one paragraph per block (p, div, li, headings,
/// table rows, br); script and style are left out and character references decoded.
pub(crate) fn html_text(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        // Line breaks in the source are spaces, as a browser shows them.
        text.push_str(&rest[..open].replace(['\r', '\n'], " "));
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else { rest = ""; break };
        let tag = after[..close].trim().to_ascii_lowercase();
        let name: String = tag.trim_start_matches('/').chars().take_while(|ch| ch.is_ascii_alphanumeric()).collect();
        rest = &after[close + 1..];
        if (name == "script" || name == "style") && !tag.starts_with('/') {
            // Skip to the matching end tag.
            let end = format!("</{name}");
            let lower = rest.to_ascii_lowercase();
            rest = lower.find(&end).and_then(|at| rest[at..].find('>').map(|close| &rest[at + close + 1..])).unwrap_or("");
            continue;
        }
        let block = matches!(name.as_str(), "p" | "div" | "br" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "title" | "table");
        if block && (name == "br" || tag.starts_with('/')) {
            text.push('\n');
        } else if name == "td" || name == "th" {
            text.push('\t');
        }
    }
    text.push_str(&rest.replace(['\r', '\n'], " "));
    let decoded = decode_references(&text);
    decoded.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode_references(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = after.find(';').filter(|end| *end <= 10);
        let decoded = end.and_then(|end| {
            let name = &after[..end];
            match name {
                "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
                _ => name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")).and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|number| number.parse().ok()))
                    .and_then(char::from_u32),
            }
        });
        match (decoded, end) {
            (Some(ch), Some(end)) => {
                out.push(ch);
                rest = &after[end + 1..];
            }
            _ => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character set an HTML page declares in a meta tag, as a [`TEXT_CODES`] index.
pub(crate) fn html_declared_code(bytes: &[u8]) -> Option<usize> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_lowercase();
    let at = head.find("charset=")? + "charset=".len();
    let name: String = head[at..].trim_start_matches(['"', '\'']).chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_').collect();
    match name.as_str() {
        "utf-8" | "utf8" => Some(2),
        "euc-kr" | "ks_c_5601-1987" | "cp949" | "x-windows-949" | "korean" => Some(3),
        "utf-16" | "utf-16le" => Some(1),
        _ => None,
    }
}

/// 텍스트 저장: `text` in code `code` (an index into [`TEXT_CODES`]; 자동 writes UTF-8 with its
/// byte order mark). None when 한국어 cannot hold a character.
pub(crate) fn encode(text: &str, code: usize) -> Option<Vec<u8>> {
    match code {
        1 => Some([0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()),
        2 => Some(text.as_bytes().to_vec()),
        3 => to_korean(text),
        _ => Some([0xEF, 0xBB, 0xBF].iter().copied().chain(text.bytes()).collect()),
    }
}

fn to_korean(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let count = i32::try_from(units.len()).ok()?;
    let mut lossy = 0i32;
    let length = unsafe { WideCharToMultiByte(949, 0, units.as_ptr(), count, std::ptr::null_mut(), 0, std::ptr::null(), &mut lossy) };
    if lossy != 0 {
        return None;
    }
    let mut bytes = vec![0u8; usize::try_from(length).ok().filter(|length| *length > 0)?];
    let written = unsafe { WideCharToMultiByte(949, 0, units.as_ptr(), count, bytes.as_mut_ptr(), length, std::ptr::null(), &mut lossy) };
    if lossy != 0 {
        return None;
    }
    bytes.truncate(usize::try_from(written).ok()?);
    Some(bytes)
}

/// The paragraphs of `text`, one per line, or with `by_paragraph` (문단 단위) one per block of
/// lines between empty lines, its lines joined by a space. Lines end with "\r\n".
pub(crate) fn paragraphs(text: &str, by_paragraph: bool) -> String {
    let lines = text.lines().map(|line| line.trim_end_matches('\r'));
    if !by_paragraph {
        return lines.collect::<Vec<_>>().join("\r\n");
    }
    let mut blocks: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(line.trim());
        }
    }
    if !current.is_empty() {
        blocks.push(current.join(" "));
    }
    blocks.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_read_as_chosen_or_worked_out() {
        let utf8 = "가나 abc".as_bytes();
        assert_eq!(decode(utf8, 0), Some(("가나 abc".to_owned(), 2)));
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(utf8);
        assert_eq!(decode(&bom, 0).unwrap().0, "가나 abc");
        let mut wide = vec![0xFF, 0xFE];
        wide.extend("가나".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&wide, 0), Some(("가나".to_owned(), 1)));
        // "가나" in code page 949.
        let korean = [0xB0, 0xA1, 0xB3, 0xAA];
        assert_eq!(decode(&korean, 0), Some(("가나".to_owned(), 3)));
        assert_eq!(decode(&korean, 3).unwrap().0, "가나");
        assert_eq!(decode(&korean, 2), None, "not UTF-8");
    }

    #[test]
    fn html_gives_its_shown_text_by_blocks() {
        let html = "<html><head><title>제목</title><style>p{color:red}</style><script>var a = '<p>';</script></head>\
            <body><h1>큰 &amp; 제목</h1><p>첫 문단\n  이어짐<br>새 줄</p><table><tr><td>가</td><td>나</td></tr></table>\
            <p>&lt;끝&gt; &#54620;&#xAE00;</p></body></html>";
        assert_eq!(html_text(html), "제목\n큰 & 제목\n첫 문단 이어짐\n새 줄\n가 나\n<끝> 한글");
        assert_eq!(html_declared_code(b"<meta charset=\"euc-kr\">"), Some(3));
        assert_eq!(html_declared_code(b"<meta http-equiv=\"Content-Type\" content=\"text/html; charset=UTF-8\">"), Some(2));
        assert_eq!(html_declared_code(b"<p>no meta</p>"), None);
    }

    #[test]
    fn text_is_written_in_the_chosen_code_and_read_back() {
        let text = "가나 abc
둘째";
        for code in 0..TEXT_CODES.len() {
            let bytes = encode(text, code).unwrap();
            assert_eq!(decode(&bytes, 0).unwrap().0, text, "code {code}");
        }
        assert_eq!(encode("가나", 3).unwrap(), vec![0xB0, 0xA1, 0xB3, 0xAA]);
        assert_eq!(encode("😀", 3), None, "한국어 has no emoji");
    }

    #[test]
    fn lines_become_paragraphs_or_join_by_blank_lines() {
        let text = "첫 줄\r\n이어진 줄\r\n\r\n둘째 문단\n";
        assert_eq!(paragraphs(text, false), "첫 줄\r\n이어진 줄\r\n\r\n둘째 문단");
        assert_eq!(paragraphs(text, true), "첫 줄 이어진 줄\r\n둘째 문단");
    }
}

windows::core::link!("kernel32.dll" "system" fn MultiByteToWideChar(
    code_page: u32, flags: u32, source: *const u8, source_length: i32, target: *mut u16, target_length: i32,
) -> i32);
windows::core::link!("kernel32.dll" "system" fn WideCharToMultiByte(
    code_page: u32, flags: u32, source: *const u16, source_length: i32, target: *mut u8, target_length: i32,
    default_char: *const u8, used_default: *mut i32,
) -> i32);
