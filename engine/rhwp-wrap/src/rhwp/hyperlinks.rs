//! 하이퍼링크: links a run of body text to a web address, a file, a place in a Hangul document
//! or an e-mail address, as Hangul's 하이퍼링크 dialog does.
//!
//! An address is either a web address (`https://…`, stored as Hangul's web link) or a whole
//! Hangul link command `대상[|설명];종류;대상 종류;여는 방법;`, which the 하이퍼링크 dialog
//! builds for the other kinds (see `::rhwp::model::hyperlink::LinkCommand`, measured in Hangul
//! 2024 on 12-14).

use ::rhwp::document_core::hyperlink::HyperlinkTarget;
use ::rhwp::model::hyperlink::{web_command, LinkCommand};

use ::rhwp::model::control::{Control, FieldType};

use super::{typable_paragraph, EngineDocument};
use crate::{AppliedEdit, EditDocumentError, TextRange};

/// The link command for `uri`: a Hangul link command as it is, or a web address made into one.
pub(super) fn link_command(uri: &str) -> Result<String, EditDocumentError> {
    if LinkCommand::parse(uri).is_some() {
        return Ok(uri.to_owned());
    }
    web_command(uri).map_err(|_| EditDocumentError::InvalidRange)
}

/// What 고치기 shows for a link's command: a plain web link (no 설명, Hangul's defaults) as its
/// address, any other link as its whole command.
pub(super) fn link_address(command: &str) -> Option<String> {
    let link = LinkCommand::parse(command)?;
    let plain = link.category == 1 && link.target_type == 0 && link.open == 0 && link.tooltip.is_none();
    Some(if plain { link.target } else { command.to_owned() })
}

impl EngineDocument {
    pub(super) fn insert_hyperlink(&mut self, range: TextRange, uri: &str) -> Result<AppliedEdit, EditDocumentError> {
        self.insert_hyperlink_with_look(range, uri, [0, 0, 255], true, None)
    }

    /// Links body text to `uri` and dresses it in 하이퍼링크 글자 모양: `colour`, an underline of the
    /// same colour when `underline`, and a `shade` behind it, all in the same edit.
    pub(crate) fn insert_hyperlink_with_look(
        &mut self, range: TextRange, uri: &str, colour: [u8; 3], underline: bool, shade: Option<[u8; 3]>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &range.bytes)?;
        let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
        let (Some(start), Some(end)) = (scalar(range.bytes.start), scalar(range.bytes.end)) else {
            return Err(EditDocumentError::InvalidRange);
        };
        if start >= end {
            return Err(EditDocumentError::InvalidRange);
        }
        let command = link_command(uri)?;
        self.atomic_edit(|core| {
            // A link to an outline paragraph without an ID gives it the one the tree offered.
            super::link_places::claim_link_target(core, &command)?;
            core.insert_hyperlink_command_native(&HyperlinkTarget::body(target.section, target.paragraph), start, end, &command)
                .map_err(|_| EditDocumentError::EditFailed)?;
            // Hangul shows a new link in blue with a blue underline unless 환경 설정 says otherwise.
            let hex = |[red, green, blue]: [u8; 3]| format!("#{red:02X}{green:02X}{blue:02X}");
            let mut look = serde_json::json!({ "textColor": hex(colour) });
            if underline {
                look["underline"] = true.into();
                look["underlineType"] = "Bottom".into();
                look["underlineColor"] = hex(colour).into();
            }
            // Hangul 2024 (12-14) takes a shade off linked text unless 환경 설정 gives the link one.
            look["shadeColor"] = shade.map_or_else(|| "none".to_owned(), hex).into();
            core.apply_char_format_native(target.section, target.paragraph, start, end, &look.to_string())
                .map(|_| ())
                .map_err(|_| EditDocumentError::EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    /// 하이퍼링크 글자 모양's 문서 전체 적용 and 열어 본 링크: gives linked text at `ranges` the
    /// look `colour`, an underline in that colour or none, and `shade` or no shade, in one edit.
    /// Every range must lie in one link.
    pub(crate) fn restyle_hyperlinks(
        &mut self, ranges: &[TextRange], colour: [u8; 3], underline: bool, shade: Option<[u8; 3]>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let Some(first) = ranges.first() else { return Err(EditDocumentError::InvalidRange) };
        let mut spans = Vec::new();
        for range in ranges {
            let target = range.paragraph;
            let linked = self.body_hyperlinks(target).into_iter()
                .any(|(bytes, _)| bytes.start <= range.bytes.start && range.bytes.end <= bytes.end);
            let paragraph = super::body_paragraph(&self.core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
            let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
            let (Some(start), Some(end)) = (scalar(range.bytes.start), scalar(range.bytes.end)) else {
                return Err(EditDocumentError::InvalidRange);
            };
            if !linked || start >= end {
                return Err(EditDocumentError::InvalidRange);
            }
            spans.push((target, start, end));
        }
        let hex = |[red, green, blue]: [u8; 3]| format!("#{red:02X}{green:02X}{blue:02X}");
        let mut look = serde_json::json!({ "textColor": hex(colour), "underline": underline });
        if underline {
            look["underlineType"] = "Bottom".into();
            look["underlineColor"] = hex(colour).into();
        }
        // White is how 형광펜 takes a shade away.
        look["shadeColor"] = hex(shade.unwrap_or([255, 255, 255])).into();
        let look = look.to_string();
        self.atomic_edit(|core| {
            for (target, start, end) in &spans {
                core.apply_char_format_native(target.section, target.paragraph, *start, *end, &look)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first.paragraph, insertion_end: None })
    }

    /// The web addresses linked in a body paragraph, with their byte ranges.
    pub(crate) fn body_hyperlinks(&self, target: crate::BodyParagraph) -> Vec<(std::ops::Range<usize>, String)> {
        let Some(paragraph) = super::body_paragraph(&self.core, target) else { return Vec::new() };
        let Ok(links) = self.core.hyperlinks_native(&HyperlinkTarget::body(target.section, target.paragraph)) else { return Vec::new() };
        let byte = |scalar: usize| paragraph.text.char_indices().map(|(at, _)| at).chain(std::iter::once(paragraph.text.len())).nth(scalar);
        links.into_iter().filter_map(|link| Some((byte(link.start)?..byte(link.end)?, link.uri))).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn linked_text_keeps_its_address_and_stays_editable_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가 주어니 나" }).unwrap();
        let link = "가 ".len().."가 주어니".len();
        assert!(document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: link.clone() }, uri: "ftp://x" }).is_err());
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: link.clone() }, uri: "https://example.com/a" }).unwrap();
        assert_eq!(document.body_hyperlinks(paragraph), vec![(link.clone(), "https://example.com/a".to_owned())]);
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        let linked = page.text.iter().find(|run| run.text.contains("주어니")).unwrap();
        assert_eq!(linked.color, [0, 0, 255]);
        assert_ne!(linked.underline, crate::BodyUnderline::Off);
        assert!(page.text.iter().any(|run| run.text.starts_with('가') && run.color == [0, 0, 0]));
        // Text before the link can still be typed, and the caret is placed on that line.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫" }).unwrap();
        assert!(document.caret_rect(TextPosition { paragraph, byte: 0 }).is_ok());
        let moved = link.start + "첫".len()..link.end + "첫".len();
        // Enter after the link keeps it on its line; Enter before it carries it to the next.
        let end = document.paragraph_text(paragraph).unwrap().len();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte: end } }).unwrap();
        assert_eq!(document.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())]);
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "다음" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte: "첫".len() } }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "첫");
        assert_eq!(document.body_hyperlinks(second), vec![(link.clone(), "https://example.com/a".to_owned())]);
        document.apply(DocumentEdit::JoinParagraphs { first: paragraph }).unwrap_or_else(|_| panic!("join back"));
        assert_eq!(document.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())]);
        // 글자 색 still works on a linked line, outside and over the link.
        document.set_body_text_color(TextRange { paragraph, bytes: 0.."첫".len() }, [255, 0, 0]).unwrap();
        assert_eq!(document.body_text_color_at(TextPosition { paragraph, byte: 0 }).unwrap()[..3], [255, 0, 0]);
        assert_eq!(document.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "첫가 주어니 나", "{format:?}");
            assert_eq!(reopened.body_hyperlinks(paragraph), vec![(moved.clone(), "https://example.com/a".to_owned())], "{format:?}");
        }
    }

    #[test]
    fn typing_on_a_link_edge_stays_outside_the_link_in_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "Link here" }).unwrap();
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: 0..8 }, uri: "https://example.com/" }).unwrap();
        let uri = "https://example.com/".to_owned();
        // Just after the link, then just before it.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 8..8 }, replacement: "X한" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "Link herX한e");
        assert_eq!(document.body_hyperlinks(paragraph), vec![(0..8, uri.clone())]);
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "S" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "SLink herX한e");
        assert_eq!(document.body_hyperlinks(paragraph), vec![(1..9, uri.clone())]);
        assert!(document.caret_rect(TextPosition { paragraph, byte: 9 }).is_ok());
        // Inside the link is still refused.
        assert!(document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 3..3 }, replacement: "Q" }).is_err());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "SLink herX한e", "{format:?}");
            assert_eq!(reopened.body_hyperlinks(paragraph), vec![(1..9, uri.clone())], "{format:?}");
        }
    }

    #[test]
    fn links_take_a_new_look_together_and_keep_their_addresses() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "one two three" }).unwrap();
        for (bytes, uri) in [(0..3, "https://a.example/"), (8..13, "https://b.example/")] {
            document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes }, uri }).unwrap();
        }
        let links = document.body_hyperlinks(paragraph);
        let ranges: Vec<TextRange> = links.iter().map(|(bytes, _)| TextRange { paragraph, bytes: bytes.clone() }).collect();
        // Text outside a link is refused, and nothing changes.
        assert!(document.inner.restyle_hyperlinks(&[TextRange { paragraph, bytes: 3..6 }], [255, 0, 0], false, None).is_err());
        assert!(document.inner.restyle_hyperlinks(&[], [255, 0, 0], false, None).is_err());
        document.inner.restyle_hyperlinks(&ranges, [128, 0, 128], false, Some([255, 255, 0])).unwrap();
        let check = |document: &crate::Document, label: &str| {
            let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            for word in ["one", "three"] {
                let run = page.text.iter().find(|run| run.text.contains(word)).unwrap();
                assert_eq!(run.color, [128, 0, 128], "{label} {word}");
                assert_eq!(run.underline, crate::BodyUnderline::Off, "{label} {word}");
                assert_eq!(run.highlight, Some([255, 255, 0]), "{label} {word}");
            }
            let plain = page.text.iter().find(|run| run.text.contains("two")).unwrap();
            assert_eq!(plain.color, [0, 0, 0], "{label}");
            assert_eq!(document.body_hyperlinks(paragraph), links, "{label}");
        };
        check(&document, "edited");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            check(&open_document(&document.encode(format).unwrap()).unwrap(), &format!("{format:?}"));
        }
    }

    #[test]
    fn custom_line_break_lists_keep_a_mark_off_line_starts() {
        let line_starts = || {
            let mut document = new_document(NewDocument::default()).unwrap();
            let paragraph = BodyParagraph { section: 0, paragraph: 0 };
            let text = "가나다라마바사아자차#".repeat(60);
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: &text }).unwrap();
            let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            let mut lines: Vec<(f64, f64, char)> = page.text.iter().filter_map(|run| {
                Some((run.baseline_y, run.bounds.x, run.text.chars().next()?))
            }).collect();
            lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            lines.dedup_by(|later, earlier| (later.0 - earlier.0).abs() < 0.5);
            lines.into_iter().map(|(_, _, first)| first).collect::<Vec<char>>()
        };
        let plain = line_starts();
        assert!(plain.len() > 5, "{plain:?}");
        crate::Document::set_line_break_forbidden(Some(("# ", "")));
        let custom = line_starts();
        crate::Document::set_line_break_forbidden(None);
        assert!(!custom.contains(&'#'), "{custom:?}");
        assert_eq!(line_starts(), plain, "None brings back the built-in lists");
        assert!(plain.contains(&'#'), "the built-in lists let # start a line: {plain:?}");
        assert_ne!(custom, plain);
    }

    /// Lines a saved file stored follow 금칙 문자 사용자 설정 too: on opening, and when the rule
    /// is set while the document is open. Stored lines the rule allows keep their breaks.
    #[test]
    fn custom_line_break_lists_reach_stored_lines() {
        let line_starts = |document: &crate::Document| {
            let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            let mut lines: Vec<(f64, f64, char)> = page.text.iter().filter_map(|run| {
                Some((run.baseline_y, run.bounds.x, run.text.chars().next()?))
            }).collect();
            lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            lines.dedup_by(|later, earlier| (later.0 - earlier.0).abs() < 0.5);
            lines.into_iter().map(|(_, _, first)| first).collect::<Vec<char>>()
        };
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let text = "가나다라마바사아자차#".repeat(60);
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: &text }).unwrap();
        let stored = line_starts(&document);
        assert!(stored.contains(&'#'), "{stored:?}");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let opened_plain = open_document(&bytes).unwrap();
            assert!(!opened_plain.breaks_line_break_rule(), "{format:?}: the built-in lists leave stored lines alone");
            crate::Document::set_line_break_forbidden(Some(("#", "")));
            let opened = open_document(&bytes).unwrap();
            let mut kept_open = opened_plain;
            let breaks_before = kept_open.breaks_line_break_rule();
            let applied = kept_open.apply_line_break_rule();
            let breaks_after = kept_open.breaks_line_break_rule();
            // A rule the stored lines already keep changes nothing.
            crate::Document::set_line_break_forbidden(Some(("※", "")));
            let mut unaffected = open_document(&bytes).unwrap();
            let untouched = unaffected.apply_line_break_rule();
            crate::Document::set_line_break_forbidden(None);
            let opened_starts = line_starts(&opened);
            assert!(!opened_starts.contains(&'#'), "{format:?} opened: {opened_starts:?}");
            assert!(breaks_before && applied > 0 && !breaks_after, "{format:?}: {breaks_before} {applied} {breaks_after}");
            let applied_starts = line_starts(&kept_open);
            assert!(!applied_starts.contains(&'#'), "{format:?} applied: {applied_starts:?}");
            assert_eq!(untouched, 0, "{format:?}");
            assert_eq!(line_starts(&unaffected), stored, "{format:?}: allowed lines keep their breaks");
            assert_eq!(kept_open.paragraph_text(paragraph).unwrap(), text, "{format:?}: only the breaks change");
        }
    }

    #[test]
    fn highlight_shades_runs_and_white_removes_it() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가나다" }).unwrap();
        let middle = TextRange { paragraph, bytes: "가".len().."가나".len() };
        document.set_body_shade_color(middle.clone(), [255, 255, 0]).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        assert_eq!(page.text.iter().filter(|run| run.highlight == Some([255, 255, 0])).map(|run| run.text.as_str()).collect::<String>(), "나");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_shade_color_at(TextPosition { paragraph, byte: "가".len() }).unwrap()[..3], [255, 255, 0], "{format:?}");
        }
        document.set_body_shade_color(middle, [255, 255, 255]).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        assert!(page.text.iter().all(|run| run.highlight.is_none()));
    }
}

#[cfg(test)]
mod link_kind_tests {
    use crate::{
        new_document, open_document, BodyParagraph, CharacterFormat, DocumentEdit, DocumentFormat, FontWeight, ModifyData,
        NewDocument, TextPosition, TextRange,
    };

    fn section_xml(bytes: &[u8]) -> String {
        ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/section0.xml").unwrap()
    }

    fn xml(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    /// "앞 링크 뒤" with 링크 linked by `uri`.
    fn linked(uri: &str) -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 링크 뒤" }).unwrap();
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: "앞 ".len().."앞 링크".len() }, uri }).unwrap();
        document
    }

    /// The commands Hangul 2024's 하이퍼링크 dialog made (12-14, a private automation instance),
    /// with the address Jueony follows and the HWPX parameters Hangul saved for each.
    #[test]
    fn every_kind_of_link_is_stored_as_hangul_stores_it() {
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let link = "앞 ".len().."앞 링크".len();
        for (uri, command, address, params) in [
            ("https://example.com/a?b=1#c;d|e", "https\\://example.com/a\\?b=1\\#c\\;d\\|e;1;0;0;", "https://example.com/a?b=1#c;d|e",
                &["Path\">https://example.com/a?b=1#c;d|e<", "HWPHYPERLINK_TYPE_URL"][..]),
            ("http\\://www.example.com|설명말;1;0;0;", "http\\://www.example.com|설명말;1;0;0;", "http://www.example.com",
                &["Path\">http://www.example.com<", "ToolTip\">설명말<", "HWPHYPERLINK_TARGET_BOOKMARK", "HWPHYPERLINK_JUMP_CURRENTTAB"][..]),
            ("mailto\\:a@example.com\\?subject=제목 말\\;#\\:;2;0;0;", "mailto\\:a@example.com\\?subject=제목 말\\;#\\:;2;0;0;",
                "mailto:a@example.com?subject=제목 말;#:", &["Path\">mailto:a@example.com?subject=제목 말;#:<", "HWPHYPERLINK_TYPE_EMAIL"][..]),
            ("?책1;0;0;0;", "?책1;0;0;0;", "?책1", &["HWPHYPERLINK_TYPE_HWP", "cnt=\"5\""][..]),
            (";0;0;0;", ";0;0;0;", "", &["HWPHYPERLINK_TYPE_HWP", "cnt=\"5\""][..]),
            ("C\\:\\\\a\\\\t.hwp?책1;0;0;2;", "C\\:\\\\a\\\\t.hwp?책1;0;0;2;", "C:\\a\\t.hwp?책1",
                &["Path\">C:\\a\\t.hwp<", "HWPHYPERLINK_JUMP_NEWWINDOW"][..]),
            ("C\\:\\\\a\\\\t.txt;3;0;0;", "C\\:\\\\a\\\\t.txt;3;0;0;", "C:\\a\\t.txt", &["Path\">C:\\a\\t.txt<", "HWPHYPERLINK_TYPE_EX"][..]),
        ] {
            let document = linked(uri);
            let expected = vec![(link.clone(), address.to_owned())];
            assert_eq!(document.body_hyperlinks(paragraph), expected, "{uri}");
            let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
            let section = section_xml(&hwpx);
            assert!(section.contains(&format!("<hp:stringParam name=\"Command\">{}</hp:stringParam>", xml(command))), "{uri}: {section}");
            assert!(section.contains("<hp:integerParam name=\"Prop\">0</hp:integerParam>"), "{uri}");
            assert!(section.contains("dirty=\"1\"") && section.contains("fieldid=\"627600491\""), "{uri}");
            for param in params {
                assert!(section.contains(param), "{uri}: {param} in {section}");
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.body_hyperlinks(paragraph), expected, "{uri} {format:?}");
                let target = reopened.modify_target(TextPosition { paragraph, byte: link.start }).unwrap();
                let shown = if address.starts_with("https://") { address } else { command };
                assert_eq!(reopened.modify_data(paragraph, target.control),
                    Some(ModifyData::Hyperlink { text: "링크".into(), uri: shown.into() }), "{uri} {format:?}");
            }
        }
        // Not a Hangul command and not a web address.
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가나" }).unwrap();
        for uri in ["mailto:a@b.c", "C:\\a.txt", "x;a;0;0;", "?책\u{1}1;0;0;0;"] {
            assert!(document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: 0..3 }, uri }).is_err(), "{uri}");
        }
    }

    /// 하이퍼링크 고치기 turns a web link into an e-mail link and a bookmark link and back.
    #[test]
    fn modify_changes_a_link_into_another_kind() {
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = linked("https://example.com/");
        let control = document.modify_target(TextPosition { paragraph, byte: "앞 ".len() }).unwrap().control;
        for uri in ["mailto\\:a@example.com;2;0;0;", "?책1;0;0;0;", "https://example.org/x", "C\\:\\\\a\\\\t.txt;3;0;0;"] {
            let data = ModifyData::Hyperlink { text: "링크".into(), uri: uri.into() };
            assert!(document.set_modify_data(paragraph, control, &data).unwrap(), "{uri}");
            assert_eq!(document.modify_data(paragraph, control), Some(data.clone()), "{uri}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.modify_data(paragraph, control), Some(data.clone()), "{uri} {format:?}");
            }
        }
        let bad = ModifyData::Hyperlink { text: "링크".into(), uri: "ftp://x".into() };
        assert!(document.set_modify_data(paragraph, control, &bad).is_err());
    }

    /// Hangul 2024 (12-14): a new link takes blue, a blue underline and no shade over the text's
    /// own look; 링크 지우기 gives the text the paragraph style's look back but keeps its size.
    #[test]
    fn removing_a_link_gives_the_style_look_back_and_keeps_the_size() {
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 굵빨 뒤" }).unwrap();
        let word = TextRange { paragraph, bytes: "앞 ".len().."앞 굵빨".len() };
        let at = TextPosition { paragraph, byte: "앞 ".len() };
        let plain = TextPosition { paragraph, byte: 0 };
        document.set_body_character_format(word.clone(), CharacterFormat { weight: Some(FontWeight::Bold), slant: None }).unwrap();
        document.set_body_font_size(word.clone(), 1400).unwrap();
        document.set_body_text_color(word.clone(), [255, 0, 0]).unwrap();
        document.set_body_shade_color(word.clone(), [255, 255, 0]).unwrap();
        let size = document.body_font_size_at(at).unwrap();
        assert_ne!(size, document.body_font_size_at(plain).unwrap());
        document.apply(DocumentEdit::InsertHyperlink { range: word.clone(), uri: "http://r.example" }).unwrap();
        assert_eq!(document.body_text_color_at(at).unwrap()[..3], [0, 0, 255]);
        assert_eq!(document.body_character_format_at(at).unwrap().weight, FontWeight::Bold);
        assert_eq!(document.body_shade_color_at(at).unwrap()[..3], [255, 255, 255], "Hangul takes the shade off");
        let control = document.modify_target(at).unwrap().control;
        let remove = ModifyData::Hyperlink { text: "굵빨".into(), uri: String::new() };
        assert!(document.set_modify_data(paragraph, control, &remove).unwrap());
        let check = |document: &crate::Document, label: &str| {
            assert!(document.body_hyperlinks(paragraph).is_empty(), "{label}");
            assert_eq!(document.body_text_color_at(at).unwrap(), document.body_text_color_at(plain).unwrap(), "{label}");
            assert_eq!(document.body_underline_at(at).unwrap(), crate::BodyUnderline::Off, "{label}");
            assert_eq!(document.body_character_format_at(at).unwrap().weight, FontWeight::Regular, "{label}");
            assert_eq!(document.body_shade_color_at(at).unwrap()[..3], [255, 255, 255], "{label}");
            assert_eq!(document.body_font_size_at(at).unwrap(), size, "{label}: the link's size stays");
        };
        check(&document, "removed");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            check(&open_document(&document.encode(format).unwrap()).unwrap(), &format!("{format:?}"));
        }
    }
}

#[cfg(test)]
mod tab_tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn a_right_tab_with_a_dot_leader_places_the_page_number_at_the_edge() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let tabs = crate::ParagraphTabs { stops: vec![crate::ParagraphTabStop { position: 42520, alignment: 1, leader: 3 }], auto_left: false, auto_right: false };
        document.set_body_paragraph_tabs(paragraph, tabs).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "제목	3" }).unwrap();
        let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
        let title = page.text.iter().find(|run| run.text == "제목").expect("title run");
        let number = page.text.iter().find(|run| run.text == "3").expect("page number run");
        let dots = page.text.iter().find(|run| run.text.starts_with("․․")).expect("dot leader");
        assert!(dots.bounds.x + dots.bounds.width <= number.bounds.x, "the leader stops before the number");
        assert!(dots.bounds.x >= title.bounds.x + title.bounds.width - 1.0);
        // The number sits near the right edge of the 150 mm body, far past the title.
        assert!(number.bounds.x > title.bounds.x + 400.0, "{:?} {:?}", title.bounds, number.bounds);
    }

    #[test]
    fn a_typed_tab_stays_through_enter_backspace_formatting_and_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let [first, second] = [0, 1].map(|paragraph| BodyParagraph { section: 0, paragraph });
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "제목\t3" }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "제목\t3");
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: "제목\t3".len() } }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "둘째\t7" }).unwrap();
        document.set_body_text_color(TextRange { paragraph: first, bytes: 0.."제목".len() }, [0, 0, 255]).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(first).unwrap(), "제목\t3", "{format:?}");
            assert_eq!(reopened.paragraph_text(second).unwrap(), "둘째\t7", "{format:?}");
        }
        document.apply(DocumentEdit::JoinParagraphs { first }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "제목\t3둘째\t7");
        // Erasing the tab itself works too.
        let tab = "제목".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: tab..tab + 1 }, replacement: " " }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "제목 3둘째\t7");
    }
}


/// Hangul's 교정 부호 kinds Jueony places, in Jueony's order: the command (고침표 adds
/// `?<new text>` before its `;`), the HWPX field type, and the code Hangul writes for the
/// field in HWP paragraph text. All were read from documents Hangul 2024 saved.
/// Kinds 14 and up follow the caret marks: the two-part marks (자리 바꿈표, 줄 서로 바꿈표) keep
/// their second part's length in front of `;`, the 자리 옮김표 where they start and how far they
/// move (both in HWPUNIT), and 자료 연결 its address. Their names and codes are the ones the HWP
/// 5.0 document and Hangul 2024 use.
pub(crate) const MORE_MARKS: [(&str, &str, &[u8; 4]); 7] = [
    ("$RevisionSimpleInsert", "PROOFREADING_MARKS_SIMPLEINSERT", b"%%*e"), // 14 메모 고침표
    ("$RevisionLineLink", "PROOFREADING_MARKS_LINELINK", b"%%*i"), // 15 줄 이음표
    ("$RevisionTransfer", "PROOFREADING_MARKS_TRANSFER", b"%%*n"), // 16 자리 바꿈표
    ("$RevisionLineTransfer", "PROOFREADING_MARKS_LINETRANSFER", b"%%*t"), // 17 줄 서로 바꿈표
    ("$RevisionRightMove", "PROOFREADING_MARKS_RIGHTMOVE", b"%%*r"), // 18 오른 자리 옮김표
    ("$RevisionLeftMove", "PROOFREADING_MARKS_LEFTMOVE", b"%%*l"), // 19 왼 자리 옮김표
    ("$RevisionHyperlink", "PROOFREADING_MARKS_HYPERLINK", b"%%*h"), // 20 자료 연결
];

/// The field type Hangul 2024 gives a 메모 고침표.
const MEMO_MARK_TYPE: &str = "PROOFREADING_MARKS_CHANGE";

/// Whether the mark of `kind` carries wording (or numbers, or an address).
fn mark_has_text(kind: u8) -> bool {
    matches!(kind, 1 | 10 | 11 | 14 | 16..=20)
}

/// Whether the mark of `kind` sits at one point.
fn mark_at_caret(kind: u8) -> bool {
    matches!(kind, 9..=13)
}

pub(crate) const PROOF_MARKS: [(&str, &str, &[u8; 4]); 9] = [
    ("$RevisionClipping", "PROOFREADING_MARKS_CLIPPING", b"%%*C"), // 뺌표
    ("$RevisionSimpleChange", "PROOFREADING_MARKS_SIMPLECHANGE", b"%%*c"), // 고침표
    ("$RevisionDelete", "PROOFREADING_MARKS_DELETE", b"%%*d"), // 지움표
    ("$RevisionAttach", "PROOFREADING_MARKS_ATTACH", b"%%*a"), // 붙임표
    ("$RevisionLineAttach", "PROOFREADING_MARKS_LINEATTACH", b"%%*A"), // 줄 붙임표
    ("$RevisionSawtooth", "PROOFREADING_MARKS_SAWTOOTH", b"%%*S"), // 톱니표
    ("$RevisionThinking", "PROOFREADING_MARKS_THINKING", b"%%*T"), // 생각표
    ("$RevisionPraise", "PROOFREADING_MARKS_PRAISE", b"%%*P"), // 칭찬표
    ("$RevisionLine", "PROOFREADING_MARKS_LINE", b"%%*L"), // 줄표
];

/// The mark kind and 고침표 text a field command names, if it is one Jueony places.
/// Hangul's caret marks (kinds 9 to 13), all `$RevisionSign` fields that hold no text:
/// 띄움표, 넣음표, 부호 넣음표, 줄 바꿈표 and 줄 비움표, with the number Hangul writes for each.
/// 넣음표 and 부호 넣음표 carry their wording as `?<text>` before the number.
const SIGN_NUMBERS: [u8; 5] = [1, 15, 14, 2, 3];

/// The mark kind and its text that a field command names, if it is one Jueony places.
fn proof_kind(command: &str) -> Option<(u8, String)> {
    if let Some(rest) = command.strip_prefix("$RevisionSign") {
        let (text, number) = match rest.strip_prefix('?') {
            Some(rest) => rest.rsplit_once(';').and_then(|(head, _)| head.rsplit_once(';'))?,
            None => ("", rest.strip_prefix(';')?.strip_suffix(';')?),
        };
        let number: u8 = number.parse().ok()?;
        let index = SIGN_NUMBERS.iter().position(|value| *value == number)?;
        return Some((9 + index as u8, text.to_owned()));
    }
    // 오른·왼 자리 옮김표 as Hangul 2024 writes them (12-24): the distance, then 시작 위치, each
    // in 1/200 pt (`$RevisionRightMove;600;1000;` is 5 pt 부터 3 pt). The text is "start,distance"
    // in 1/100 pt.
    for (kind, stem) in [(18_u8, "$RevisionRightMove;"), (19, "$RevisionLeftMove;")] {
        let Some(rest) = command.strip_prefix(stem) else { continue };
        let mut parts = rest.trim_end_matches(';').split(';').map(|value| value.parse::<u32>().ok());
        if let (Some(Some(distance)), Some(Some(start)), None) = (parts.next(), parts.next(), parts.next()) {
            return Some((kind, format!("{},{}", start / 2, distance / 2)));
        }
    }
    PROOF_MARKS.iter().chain(&MORE_MARKS).position(|(stem, _, _)| {
        command.strip_prefix(stem).is_some_and(|rest| rest.is_empty() || rest == ";" || rest.starts_with('?'))
    }).map(|index| {
        let text = command.split_once('?').map_or("", |(_, rest)| rest.trim_end_matches(';'));
        (if index >= 9 { index as u8 + 5 } else { index as u8 }, text.to_owned())
    })
}

impl EngineDocument {
    /// 교정 부호: marks a run of body text with proofreading mark `kind` (see `PROOF_MARKS`),
    /// or places caret mark `kind` 9 to 13 (see `SIGN_NUMBERS`) at an empty `range`. `text` is
    /// the wording of 고침표, 넣음표 and 부호 넣음표. The text stays; the mark is a field.
    /// 메모 고침표 as Hangul 2024 stores it (12-24): a memo over the text whose field is named
    /// PROOFREADING_MARKS_CHANGE, with the code `%%mr` as its fieldid. `text` is the author, a unit
    /// separator and the memo's wording. Saved to HWP it is an ordinary memo: how Hangul writes the
    /// mark there has not been measured.
    fn insert_memo_mark(&mut self, range: TextRange, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        let (author, wording) = text.split_once('\u{1F}').ok_or(EditDocumentError::InvalidRange)?;
        let refused = |text: &str| text.is_empty() || text.chars().any(char::is_control);
        if refused(author) || refused(wording) || wording.encode_utf16().count() > 4000 || range.bytes.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = range.paragraph;
        typable_paragraph(&self.core, target, &range.bytes)?;
        let before: Vec<u32> = super::control_codes::field_ids(&self.core, target).into_iter().flatten().collect();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos() as u64 / 100);
        self.edit_annotation(&crate::AnnotationEdit::InsertMemo {
            paragraph: crate::CommentParagraph::Body(target), bytes: range.bytes.clone(), last: None, word: false,
            text: wording.to_owned(), author: author.to_owned(), created: now + 116_444_736_000_000_000,
        })?;
        self.atomic_edit(|core| {
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                .ok_or(EditDocumentError::EditFailed)?;
            let field = paragraph.controls.iter_mut().find_map(|control| match control {
                Control::Field(field) if field.field_type == FieldType::Memo && !before.contains(&field.field_id) => Some(field),
                _ => None,
            }).ok_or(EditDocumentError::EditFailed)?;
            field.raw_type = Some(MEMO_MARK_TYPE.to_owned());
            field.instance_id = Some(u32::from_be_bytes(*b"%%mr"));
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    pub(super) fn insert_proof_mark(&mut self, range: TextRange, kind: u8, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        if kind == 14 && text.contains('\u{1F}') {
            return self.insert_memo_mark(range, text);
        }
        let sign = mark_at_caret(kind).then(|| usize::from(kind - 9));
        let wording = mark_has_text(kind);
        // An address may hold a question mark; the command ends at its last semicolon.
        let barred: &[char] = if kind == 20 { &[';'] } else { &[';', '?'] };
        if text.contains(barred) || text.chars().any(char::is_control) || wording == text.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let (command, raw_type, code) = match sign {
            Some(index) => {
                let number = SIGN_NUMBERS.get(index).ok_or(EditDocumentError::InvalidRange)?;
                let command = if wording { format!("$RevisionSign?{text};{number};") } else { format!("$RevisionSign;{number};") };
                (command, "PROOFREADING_MARKS_SIGN", b"%sig")
            }
            None => {
                let index = if kind >= 14 { usize::from(kind) - 5 } else { usize::from(kind) };
                let (stem, raw_type, code) = *PROOF_MARKS.iter().chain(&MORE_MARKS).nth(index).ok_or(EditDocumentError::InvalidRange)?;
                let moved = matches!(kind, 18 | 19).then(|| text.split_once(',')).flatten()
                    .and_then(|(start, distance)| Some((start.parse::<u32>().ok()?, distance.parse::<u32>().ok()?)));
                let command = match moved {
                    // 자료 연결 holds a link command, as Hangul 2024 writes it (12-24): the address (with
                    // http:// put in front of a bare one) and what was typed as its 표시할 문자열.
                    _ if kind == 20 => {
                        let target = if text.contains("://") || text.starts_with("mailto:") { text.to_owned() } else { format!("http://{text}") };
                        LinkCommand { target, tooltip: Some(text.to_owned()), category: 1, target_type: 0, open: 0 }.encode()
                    }
                    // 자리 바꿈표 and 줄 서로 바꿈표 hold nothing but their name in Hangul 2024 (12-24:
                    // `$RevisionTransfer`, with no semicolon); where the two parts meet is worked out when drawn.
                    _ if matches!(kind, 16 | 17) => stem.to_owned(),
                    Some((start, distance)) => format!("{stem};{};{};", distance * 2, start * 2),
                    None if wording => format!("{stem}?{text};"),
                    None => format!("{stem};"),
                };
                (command, raw_type, code)
            }
        };
        let target = range.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &range.bytes)?;
        let scalar = |byte: usize| paragraph.text.get(..byte).map(|prefix| prefix.chars().count());
        let (Some(start), Some(end)) = (scalar(range.bytes.start), scalar(range.bytes.end)) else {
            return Err(EditDocumentError::InvalidRange);
        };
        // A caret mark sits at one point; the others cover text.
        // 오른·왼 자리 옮김표 go either way, as in Hangul.
        if (sign.is_some() && start != end) || (sign.is_none() && (start > end || (start == end && !matches!(kind, 4 | 18 | 19)))) {
            return Err(EditDocumentError::InvalidRange);
        }
        let before: Vec<u32> = super::control_codes::field_ids(&self.core, target).into_iter().flatten().collect();
        // Hangul numbers its proofreading marks across the document from 1.
        let number = 1 + self.core.document().sections.iter().flat_map(|section| section.paragraphs.iter())
            .flat_map(|paragraph| paragraph.controls.iter())
            .filter(|control| matches!(control, Control::Field(field) if proof_kind(&field.command).is_some()))
            .count();
        self.atomic_edit(|core| {
            // The core makes the field through its link command (or, for a point, its empty
            // 누름틀); the new field is then given the proofreading mark's identity.
            if start == end {
                core.insert_click_here_field_at(target.section, target.paragraph, start, "", "", "", true)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            } else {
                core.insert_hyperlink_native(&HyperlinkTarget::body(target.section, target.paragraph), start, end, "http://proof.invalid")
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                .ok_or(EditDocumentError::EditFailed)?;
            let field = paragraph.controls.iter_mut().find_map(|control| match control {
                Control::Field(field) if !before.contains(&field.field_id) => Some(field),
                _ => None,
            }).ok_or(EditDocumentError::EditFailed)?;
            field.field_type = FieldType::Unknown;
            // The core writes the field's own ID in the paragraph text, where Hangul expects the
            // mark's code; without it Hangul ignores the mark.
            field.ctrl_id = u32::from_be_bytes(*code);
            field.command = command;
            field.raw_type = Some(raw_type.to_owned());
            field.ctrl_data_name = None;
            // Hangul 2024 writes the mark's code as the field's fieldid too (12-23).
            field.instance_id = Some(u32::from_be_bytes(*code));
            // Hangul sets the dirty bit (0x8000) on marks over text and nothing on caret marks.
            // 줄 붙임표 is empty and yet dirty in Hangul's files.
            field.properties = if start == end && kind != 4 { 0 } else { 0x8000 };
            field.memo_index = number.try_into().map_err(|_| EditDocumentError::EditFailed)?;
            // Hangul gives these fields large instance-like IDs.
            field.field_id = 0x4B70_0000 + field.memo_index;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    /// The 자료 연결 marks in a body paragraph: their text and address.
    pub(crate) fn body_data_links(&self, target: crate::BodyParagraph) -> Vec<(std::ops::Range<usize>, String)> {
        self.body_proof_marks(target).into_iter().filter(|(_, kind, _)| *kind == 20).map(|(bytes, _, address)| (bytes, address)).collect()
    }

    /// The proofreading marks in a body paragraph: byte range, kind and 고침표 text.
    pub(crate) fn body_proof_marks(&self, target: crate::BodyParagraph) -> Vec<(std::ops::Range<usize>, u8, String)> {
        let Some(paragraph) = super::body_paragraph(&self.core, target) else { return Vec::new() };
        let byte = |scalar: usize| paragraph.text.char_indices().map(|(at, _)| at).chain(std::iter::once(paragraph.text.len())).nth(scalar);
        paragraph.field_ranges.iter().filter_map(|range| {
            let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
            // 자료 연결 as Hangul writes it is known by its field code; its command is a link command.
            let memo_mark = || (field.field_type == FieldType::Memo && field.raw_type.as_deref() == Some(MEMO_MARK_TYPE)).then(|| {
                (14, field.memo_paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("\n"))
            });
            let (kind, text) = proof_kind(&field.command).or_else(memo_mark).or_else(|| {
                (field.ctrl_id == u32::from_be_bytes(*b"%%*h")).then(|| LinkCommand::parse(&field.command)).flatten().map(|link| (20, link.target))
            })?;
            Some((byte(range.start_char_idx)?..byte(range.end_char_idx)?, kind, text))
        }).collect()
    }
}

/// Whether a field is one of the 교정 부호 Jueony knows.
pub(super) fn is_proof_mark(command: &str) -> bool {
    proof_kind(command).is_some()
}

#[cfg(test)]
mod proof_tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    #[test]
    fn every_proof_mark_wraps_its_text_and_survives_saving() {
        for kind in 0..14u8 {
            let mut seed = new_document(NewDocument::default()).unwrap();
            let body = BodyParagraph { section: 0, paragraph: 0 };
            seed.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "교정 부호 시험" }).unwrap();
            let text = match kind { 1 => "고친말", 10 => "넣을말", 11 => ",", _ => "" };
            let bytes = if kind >= 9 { 10..10 } else { 7..13 };
            seed.apply(DocumentEdit::InsertProofMark { range: TextRange { paragraph: body, bytes: bytes.clone() }, kind, text }).unwrap();
            let expected = vec![(bytes, kind, text.to_owned())];
            assert_eq!(seed.inner.body_proof_marks(body), expected);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&seed.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.paragraph_text(body).unwrap(), "교정 부호 시험", "{kind} {format:?}");
                assert_eq!(reopened.inner.body_proof_marks(body), expected, "{kind} {format:?}");
                assert!(reopened.inner.body_hyperlinks(body).is_empty(), "{kind} {format:?}");
            }
        }
    }

    /// 환경 설정's 하이퍼링크 글자 모양: a new link's colour, underline and shade, kept through saving.
    #[test]
    fn a_link_takes_its_look_and_keeps_it() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "링크 시험" }).unwrap();
        let range = TextRange { paragraph: body, bytes: 0.."링크".len() };
        document.insert_hyperlink_with_look(range, "https://example.com", [200, 0, 0], false, Some([255, 255, 0])).unwrap();
        let at = crate::TextPosition { paragraph: body, byte: 0 };
        let check = |document: &crate::Document, label: &str| {
            assert_eq!(&document.body_text_color_at(at).unwrap()[..3], &[200, 0, 0], "{label}");
            assert_eq!(&document.body_shade_color_at(at).unwrap()[..3], &[255, 255, 0], "{label}");
            assert_eq!(document.body_hyperlinks(body), vec![(0.."링크".len(), "https://example.com".to_owned())], "{label}");
        };
        check(&document, "edited");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            check(&open_document(&document.encode(format).unwrap()).unwrap(), &format!("{format:?}"));
        }
    }
}


#[cfg(test)]
mod line_break_tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn a_line_break_stays_inside_its_paragraph_and_survives_both_formats() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "가나다 라마바" }).unwrap();
        let at = "가나다 ".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: at..at }, replacement: "\n" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가나다 \n라마바");
        assert!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 1 }).is_err(), "still one paragraph");
        // The text after the break starts a new line below the first.
        let first = document.caret_rect(TextPosition { paragraph, byte: 0 }).unwrap();
        let second = document.caret_rect(TextPosition { paragraph, byte: at + 1 }).unwrap();
        assert!(second.y > first.y, "{second:?} should sit below {first:?}");
        // Typing after the break and deleting it both work.
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: at + 1..at + 1 }, replacement: "◆" }).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let reopened = open_document(&bytes).unwrap();
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "가나다 \n◆라마바", "{format:?}");
        }
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: at..at + 1 }, replacement: "" }).unwrap();
        assert_eq!(document.paragraph_text(paragraph).unwrap(), "가나다 ◆라마바");
    }
}
