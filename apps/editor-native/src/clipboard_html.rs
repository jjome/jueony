use super::ClipboardError;

pub(super) const MAX_HTML_BYTES: usize = 256 * 1024;
const MAX_HEADER_BYTES: usize = 4096;
const MAX_RUNS: usize = 128;

/// Decode the Windows HTML clipboard envelope and retain only a single inline flow.
pub(super) fn decode(bytes: &[u8]) -> Result<Vec<(String, bool)>, ClipboardError> {
    use ClipboardError::{InvalidText, TooLarge, UnsupportedFormat};

    if bytes.len() > MAX_HTML_BYTES {
        return Err(TooLarge);
    }
    let prefix = &bytes[..bytes.len().min(MAX_HEADER_BYTES)];
    let start = prefix.split(|&byte| byte == b'\n')
        .find_map(|line| line.strip_prefix(b"StartHTML:").and_then(parse_offset))
        .ok_or(InvalidText)?;
    let header = std::str::from_utf8(prefix.get(..start).ok_or(InvalidText)?).map_err(|_| InvalidText)?;
    let offset = |key: &str| {
        let mut values = header.lines().filter_map(|line| line.strip_prefix(key));
        let value = values.next().and_then(|value| parse_offset(value.as_bytes())).ok_or(InvalidText)?;
        if values.next().is_some() { return Err(InvalidText); }
        Ok(value)
    };
    if !header.starts_with("Version:") || !header.ends_with('\n') || offset("StartHTML:")? != start {
        return Err(InvalidText);
    }
    let end = offset("EndHTML:")?;
    let first = offset("StartFragment:")?;
    let last = offset("EndFragment:")?;
    if !(start <= first && first < last && last <= end && end <= bytes.len()) {
        return Err(InvalidText);
    }
    let html = std::str::from_utf8(&bytes[start..end]).map_err(|_| InvalidText)?;
    if html.contains('\0')
        || !bytes[start..first].ends_with(b"<!--StartFragment-->")
        || !bytes[last..end].starts_with(b"<!--EndFragment-->")
    {
        return Err(InvalidText);
    }
    let fragment = html.get(first - start..last - start).ok_or(InvalidText)?;
    // Translate only the named entities supported in the inline format.
    let fragment = fragment.replace("&nbsp;", "&#160;")
        .replace("&hellip;", "&#8230;")
        .replace("&mdash;", "&#8212;");
    let wrapped = format!("<clipboard>{fragment}</clipboard>");
    let options = roxmltree::ParsingOptions { nodes_limit: 2048, ..Default::default() };
    let document = roxmltree::Document::parse_with_options(&wrapped, options).map_err(|_| InvalidText)?;
    let root = document.root_element();
    let mut significant = root.children().filter(|node| {
        node.is_element() || node.text().is_some_and(|text| !text.trim().is_empty())
    });
    let preserves_spaces = |node: roxmltree::Node<'_, '_>| {
        is_tag(node, "span") && node.attributes().len() == 1
            && node.attribute("style") == Some("white-space:pre-wrap")
    };
    let block = significant.next().filter(|node| {
        is_tag(*node, "p") || is_tag(*node, "div") || preserves_spaces(*node)
    });
    let content = block.filter(|_| significant.next().is_none()).unwrap_or(root);
    let preserve_spaces = preserves_spaces(content);
    if content != root && !preserve_spaces && content.attributes().len() != 0 {
        return Err(UnsupportedFormat);
    }
    let mut builder = Runs { preserve_spaces, ..Runs::default() };
    for child in content.children() {
        append(child, false, 0, &mut builder)?;
    }
    if builder.runs.is_empty() {
        return Err(UnsupportedFormat);
    }
    Ok(builder.runs)
}

fn parse_offset(value: &[u8]) -> Option<usize> {
    let value = std::str::from_utf8(value).ok()?.trim_ascii();
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn is_tag(node: roxmltree::Node<'_, '_>, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace().is_none()
        && node.tag_name().name().eq_ignore_ascii_case(name)
}

fn append(
    node: roxmltree::Node<'_, '_>, bold: bool, depth: usize, builder: &mut Runs,
) -> Result<(), ClipboardError> {
    if depth == 32 {
        return Err(ClipboardError::TooLarge);
    }
    if node.is_text() {
        return builder.append_text(node.text().unwrap_or_default(), bold);
    }
    if node.is_comment() || ["script", "style", "img", "link"].iter().any(|tag| is_tag(node, tag)) {
        return Ok(());
    }
    let emphasis = is_tag(node, "b") || is_tag(node, "strong");
    let span = is_tag(node, "span");
    let link = is_tag(node, "a") && node.attributes().all(|attr| attr.name() == "href");
    if !link && (!(emphasis || span) || node.attributes().len() != 0) {
        return Err(ClipboardError::UnsupportedFormat);
    }
    for child in node.children() {
        append(child, bold || emphasis, depth + 1, builder)?;
    }
    Ok(())
}

#[derive(Default)]
struct Runs {
    runs: Vec<(String, bool)>,
    space: Option<bool>,
    preserve_spaces: bool,
}

impl Runs {
    fn append_text(&mut self, text: &str, bold: bool) -> Result<(), ClipboardError> {
        for character in text.chars() {
            if !self.preserve_spaces && matches!(character, ' ' | '\t' | '\n' | '\r') {
                if !self.runs.is_empty() && self.space.is_none() {
                    self.space = Some(bold);
                }
                continue;
            }
            if character.is_control() {
                return Err(ClipboardError::InvalidText);
            }
            if let Some(weight) = self.space.take() {
                self.push(' ', weight)?;
            }
            self.push(character, bold)?;
        }
        Ok(())
    }

    fn push(&mut self, character: char, bold: bool) -> Result<(), ClipboardError> {
        if let Some((text, _)) = self.runs.last_mut().filter(|(_, weight)| *weight == bold) {
            text.push(character);
            return Ok(());
        }
        if self.runs.len() == MAX_RUNS {
            return Err(ClipboardError::TooLarge);
        }
        self.runs.push((character.to_string(), bold));
        Ok(())
    }
}

pub(super) fn encode_cut(text: &str, bold: &[std::ops::Range<usize>]) -> Result<Vec<u8>, ClipboardError> {
    use ClipboardError::{InvalidText, TooLarge, UnsupportedFormat};
    if text.len() > MAX_HTML_BYTES || bold.len() > MAX_RUNS {
        return Err(TooLarge);
    }
    let mut fragment = String::from("<span style=\"white-space:pre-wrap\">");
    let mut start = 0;
    for range in bold {
        let plain = text.get(start..range.start).ok_or(InvalidText)?;
        let emphasized = text.get(range.clone()).filter(|text| !text.is_empty()).ok_or(InvalidText)?;
        escape(&mut fragment, plain);
        fragment.push_str("<strong>");
        escape(&mut fragment, emphasized);
        fragment.push_str("</strong>");
        start = range.end;
    }
    escape(&mut fragment, text.get(start..).ok_or(InvalidText)?);
    fragment.push_str("</span>");
    let bytes = envelope(&fragment);
    let runs = decode(&bytes)?;
    let mut offset = 0;
    let mut decoded_bold = Vec::new();
    for (run, is_bold) in runs {
        let end = offset + run.len();
        if text.get(offset..end) != Some(run.as_str()) {
            return Err(UnsupportedFormat);
        }
        if is_bold {
            decoded_bold.push(offset..end);
        }
        offset = end;
    }
    if offset != text.len() || decoded_bold != bold {
        return Err(UnsupportedFormat);
    }
    Ok(bytes)
}

fn escape(output: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            _ => output.push(character),
        }
    }
}

pub(crate) fn envelope(fragment: &str) -> Vec<u8> {
    let header = |start, end, first, last| {
        format!("Version:1.0\r\nStartHTML:{start:010}\r\nEndHTML:{end:010}\r\nStartFragment:{first:010}\r\nEndFragment:{last:010}\r\n")
    };
    let before = "<html><body><!--StartFragment-->";
    let after = "<!--EndFragment--></body></html>";
    let start = header(0, 0, 0, 0).len();
    let first = start + before.len();
    let last = first + fragment.len();
    format!("{}{before}{fragment}{after}\0", header(start, last + after.len(), first, last)).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cut_markup_preserves_exact_unicode_whitespace_and_weight() {
        let text = " 한  🙂<& 글 ";
        let start = " 한  ".len();
        let bold = start..start + "🙂<&".len();
        let encoded = encode_cut(text, &[bold]).unwrap();
        assert_eq!(decode(&encoded).unwrap(), [
            (" 한  ".into(), false), ("🙂<&".into(), true), (" 글 ".into(), false),
        ]);
        assert!(encode_cut(text, &[start + 1..start + 3]).is_err());
        assert!(encode_cut("한\0글", &[]).is_err());
    }

    #[test]
    fn html_clipboard_offsets_and_inert_resources() {
        let input = envelope("<div>한 <strong>🙂&amp;</strong><script src='https://invalid.example/'>unsafe()</script><img src='https://invalid.example/a'/><a href='https://invalid.example/b'>글&nbsp;</a></div>");
        assert_eq!(decode(&input).unwrap(), [("한 ".into(), false), ("🙂&".into(), true), ("글\u{a0}".into(), false)]);
        let embedded = envelope("<p>한<strong>&#x1F680;&hellip;</strong>&mdash;&amp;mdash;</p>");
        assert_eq!(decode(&embedded).unwrap(), [
            ("한".into(), false), ("🚀…".into(), true), ("—&mdash;".into(), false),
        ]);
        assert_eq!(decode(&envelope("<b>&undeclared;</b>")), Err(ClipboardError::InvalidText));
        let mut invalid = envelope("🙂");
        let fragment = invalid.windows(4).position(|bytes| bytes == "🙂".as_bytes()).unwrap();
        let field = invalid.windows(14).position(|bytes| bytes == b"StartFragment:").unwrap() + 14;
        invalid[field..field + 10].copy_from_slice(format!("{:010}", fragment + 1).as_bytes());
        assert_eq!(decode(&invalid), Err(ClipboardError::InvalidText));
        assert_eq!(decode(&input[..input.len() - 8]), Err(ClipboardError::InvalidText));
        assert_eq!(decode(&vec![0; MAX_HTML_BYTES + 1]), Err(ClipboardError::TooLarge));
    }

    #[test]
    fn html_clipboard_rejects_complex_content_styles_and_external_entities() {
        for fragment in ["<p>첫째</p><p>둘째</p>", "<table><tr><td>셀</td></tr></table>",
            "<span style='font-weight:bold'>굵게</span>", "<!DOCTYPE foo SYSTEM 'https://invalid.example/x'>",
            "<em>기울임</em>", "<script/>", "<b>unclosed"] {
            assert!(decode(&envelope(fragment)).is_err(), "{fragment}");
        }
    }
}
