//! N047: the license and third-party notice files that ship beside the editor executable.
//! The Help menu reads them from the install folder, so the viewer shows exactly what was packaged.

use std::path::{Path, PathBuf};

/// Upper bound for one notice file. The largest shipped file is about 0.6 MB.
const MAX_NOTICE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NoticeView {
    Product,
    ThirdParty,
    Engine,
    Svg2Pdf,
    RustCrates,
    RustLibrary,
}

impl NoticeView {
    pub(crate) const ALL: [Self; 6] =
        [Self::Product, Self::ThirdParty, Self::Engine, Self::Svg2Pdf, Self::RustCrates, Self::RustLibrary];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Product => "Jueony 이용허락",
            Self::ThirdParty => "제3자 소프트웨어 고지",
            Self::Engine => "rhwp 엔진 라이선스와 고지",
            Self::Svg2Pdf => "svg2pdf 라이선스와 고지",
            Self::RustCrates => "Rust 구성요소(crate) 고지",
            Self::RustLibrary => "Rust 표준 라이브러리 고지",
        }
    }

    /// Files in display order. Optional files are shown only when the package carries them.
    fn files(self) -> &'static [(&'static str, bool)] {
        match self {
            Self::Product => &[("LICENSE.txt", true)],
            Self::ThirdParty => &[("THIRD_PARTY_NOTICES.md", true)],
            Self::Engine => &[("rhwp-LICENSE.txt", true), ("rhwp-THIRD_PARTY_LICENSES.md", true)],
            Self::Svg2Pdf => &[
                ("svg2pdf-LICENSE-MIT.txt", true), ("svg2pdf-LICENSE-APACHE.txt", true), ("svg2pdf-NOTICE.txt", true),
            ],
            Self::RustCrates => &[("NATIVE-CRATE-NOTICES.md", true), ("NATIVE-GIX-NOTICES.md", false)],
            Self::RustLibrary => &[("Rust-COPYRIGHT-library.html", true)],
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum NoticeError {
    NoInstallFolder,
    Missing(&'static str),
    TooLarge(&'static str),
    Unreadable(&'static str),
}

impl std::fmt::Display for NoticeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoInstallFolder => f.write_str("설치 폴더를 찾지 못해 고지를 열 수 없습니다."),
            Self::Missing(name) => write!(f, "설치본에 고지 파일 {name}이(가) 없습니다. 패키지를 다시 설치하세요."),
            Self::TooLarge(name) => write!(f, "고지 파일 {name}이(가) 허용 크기를 넘어 열지 않았습니다."),
            Self::Unreadable(name) => write!(f, "고지 파일 {name}을(를) 읽지 못했습니다."),
        }
    }
}

/// The folder that holds the running executable and the files packaged beside it.
pub(crate) fn install_folder() -> Result<PathBuf, NoticeError> {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)).ok_or(NoticeError::NoInstallFolder)
}

/// Text for the read-only viewer. Lines end in CRLF for the Win32 edit control.
pub(crate) fn notice_text(view: NoticeView, folder: &Path) -> Result<String, NoticeError> {
    let mut sections = Vec::new();
    for &(name, required) in view.files() {
        let path = folder.join(name);
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => return Err(NoticeError::Unreadable(name)),
            Err(_) if !required => continue,
            Err(_) => return Err(NoticeError::Missing(name)),
        };
        if metadata.len() > MAX_NOTICE_BYTES {
            return Err(NoticeError::TooLarge(name));
        }
        let bytes = std::fs::read(&path).map_err(|_| NoticeError::Unreadable(name))?;
        let text = String::from_utf8_lossy(&bytes);
        let body = if name.ends_with(".html") { html_text(&text) } else { text.into_owned() };
        sections.push(format!("===== {name} =====\n\n{}", body.trim_matches(['\n', '\r', '\u{feff}'])));
    }
    let joined = sections.join("\n\n");
    Ok(joined.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n"))
}

/// Plain text from the Rust distribution's HTML notice: tags dropped, block ends kept as line breaks,
/// script and style bodies skipped and the common entities decoded.
fn html_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&decode_entities(&rest[..start]));
        let Some(end) = rest[start..].find('>') else { rest = ""; break };
        let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
        rest = &rest[start + end + 1..];
        let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        if !tag.starts_with('/') && matches!(name, "script" | "style") {
            let close = format!("</{name}");
            rest = rest.to_ascii_lowercase().find(&close).map_or("", |at| {
                let after = &rest[at..];
                after.find('>').map_or("", |gt| &after[gt + 1..])
            });
            continue;
        }
        // Items break before themselves; larger blocks break on both sides and leave a blank line.
        let closing = tag.starts_with('/');
        if (!closing && matches!(name, "br" | "li" | "tr"))
            || matches!(name, "p" | "div" | "h1" | "h2" | "h3" | "h4" | "pre" | "ul" | "ol" | "table" | "hr")
        {
            out.push('\n');
        }
    }
    out.push_str(&decode_entities(rest));
    let mut lines = Vec::new();
    let mut blank = false;
    for line in out.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            if !blank && !lines.is_empty() { lines.push(""); }
            blank = true;
        } else {
            lines.push(line);
            blank = false;
        }
    }
    lines.join("\n")
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let decoded = tail.find(';').filter(|&end| end <= 10).and_then(|end| {
            let entity = &tail[1..end];
            let ch = match entity {
                "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'),
                "apos" | "#39" => Some('\''), "nbsp" => Some(' '), "copy" => Some('©'),
                _ => entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(|ch| (ch, end))
        });
        match decoded {
            Some((ch, end)) => { out.push(ch); rest = &tail[end + 1..]; }
            None => { out.push('&'); rest = &tail[1..]; }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_with(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(folder.path().join(name), text).unwrap();
        }
        folder
    }

    #[test]
    fn n047_every_view_names_a_packaged_notice_file() {
        let packaged = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/Package-NativeEditor.ps1")).unwrap();
        for view in NoticeView::ALL {
            assert!(!view.title().is_empty());
            for (name, _) in view.files() {
                assert!(packaged.contains(&format!("'{name}'")), "{name} is not in the package payload");
            }
        }
    }

    #[test]
    fn n047_reads_sections_in_order_with_crlf_and_skips_absent_optional_files() {
        let folder = folder_with(&[("NATIVE-CRATE-NOTICES.md", "\u{feff}# crates\nrow\n")]);
        let text = notice_text(NoticeView::RustCrates, folder.path()).unwrap();
        assert_eq!(text, "===== NATIVE-CRATE-NOTICES.md =====\r\n\r\n# crates\r\nrow");
        std::fs::write(folder.path().join("NATIVE-GIX-NOTICES.md"), "gix\r\n").unwrap();
        let text = notice_text(NoticeView::RustCrates, folder.path()).unwrap();
        assert!(text.ends_with("\r\n\r\n===== NATIVE-GIX-NOTICES.md =====\r\n\r\ngix"), "{text}");
    }

    #[test]
    fn n047_reports_a_missing_or_oversized_required_notice() {
        let folder = folder_with(&[("rhwp-LICENSE.txt", "MIT")]);
        assert_eq!(notice_text(NoticeView::Engine, folder.path()), Err(NoticeError::Missing("rhwp-THIRD_PARTY_LICENSES.md")));
        assert!(NoticeError::Missing("x").to_string().contains("다시 설치"));
        let large = std::fs::File::create(folder.path().join("LICENSE.txt")).unwrap();
        large.set_len(MAX_NOTICE_BYTES + 1).unwrap();
        assert_eq!(notice_text(NoticeView::Product, folder.path()), Err(NoticeError::TooLarge("LICENSE.txt")));
    }

    #[test]
    fn n047_rust_library_html_becomes_readable_text() {
        let html = "<html><head><style>p{x:1}</style><script>var a='<p>';</script></head><body>\
            <h1>Rust &amp; friends</h1><p>Copyright &copy; 2014 &lt;authors&gt;&#33; &#x41;&nbsp;B</p>\
            <ul><li>MIT</li><li>Apache-2.0</li></ul>&unknown; & tail</body></html>";
        let folder = folder_with(&[("Rust-COPYRIGHT-library.html", html)]);
        let text = notice_text(NoticeView::RustLibrary, folder.path()).unwrap();
        assert_eq!(text, "===== Rust-COPYRIGHT-library.html =====\r\n\r\nRust & friends\r\n\r\nCopyright © 2014 <authors>! A B\r\n\r\nMIT\r\nApache-2.0\r\n&unknown; & tail");
    }
}
