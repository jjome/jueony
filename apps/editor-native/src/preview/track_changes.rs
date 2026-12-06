//! 변경 내용 추적: body paragraph text saved when tracking starts, the marks for text changed
//! since, and putting changed paragraphs back (적용 안 함).

use super::*;

/// What changed in one paragraph since the baseline: inserted text and where text was removed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ChangeMarks {
    /// Underline segments for inserted text: (left x, right x, line top y, line height) in page DIPs.
    pub(crate) inserted: Vec<[f32; 4]>,
    /// Points where text was deleted: (x, line top y, line height).
    pub(crate) deleted: Vec<[f32; 3]>,
}

/// Byte ranges that differ: the changed part of `before` and of `after`, at char boundaries.
pub(crate) fn changed_ranges(before: &str, after: &str) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    if before == after {
        return None;
    }
    let prefix = before.char_indices().zip(after.chars())
        .find(|((_, old), new)| old != new)
        .map_or(before.len().min(after.len()), |((byte, _), _)| byte);
    // Shrink the common prefix to a char boundary of `after` as well.
    let prefix = (0..=prefix).rev().find(|&byte| after.is_char_boundary(byte) && before.is_char_boundary(byte)).unwrap_or(0);
    let mut suffix = 0;
    for (old, new) in before[prefix..].chars().rev().zip(after[prefix..].chars().rev()) {
        if old != new {
            break;
        }
        suffix += old.len_utf8();
    }
    Some((prefix..before.len() - suffix, prefix..after.len() - suffix))
}

impl Preview {
    /// Every editable body paragraph's text, in order; at most a few thousand paragraphs.
    pub(crate) fn body_paragraph_texts(&self) -> Vec<(Paragraph, String)> {
        let mut texts = Vec::new();
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                texts.push((paragraph, text.to_owned()));
                if texts.len() >= 4000 {
                    return texts;
                }
            }
        }
        texts
    }

    /// Marks for the shown page: inserted text underlined line by line, deletions as points.
    pub(crate) fn change_marks(&self, baseline: &[(Paragraph, String)]) -> ChangeMarks {
        let mut marks = ChangeMarks::default();
        let Some(shown) = self.page().map(|page| page.index) else { return marks };
        for (paragraph, text) in self.body_paragraph_texts() {
            let before = baseline.iter().find(|(old, _)| *old == paragraph).map_or("", |(_, text)| text.as_str());
            let Some((removed, inserted)) = changed_ranges(before, &text) else { continue };
            let rect_at = |byte: usize| self.editor.caret_rect(self.version, TextPosition { paragraph, byte }).ok();
            if !removed.is_empty() {
                if let Some(rect) = rect_at(inserted.start).filter(|rect| rect.page_index == shown) {
                    marks.deleted.push([rect.x as f32, rect.y as f32, rect.height as f32]);
                }
            }
            if inserted.is_empty() {
                continue;
            }
            // Walk the inserted characters and start a new segment whenever the line changes.
            let mut segment: Option<[f32; 4]> = None;
            let boundaries = text[inserted.clone()].char_indices().map(|(offset, _)| inserted.start + offset)
                .chain(std::iter::once(inserted.end)).take(600);
            for byte in boundaries {
                let Some(rect) = rect_at(byte).filter(|rect| rect.page_index == shown) else { continue };
                let (x, y, height) = (rect.x as f32, rect.y as f32, rect.height as f32);
                match segment.as_mut() {
                    Some(current) if (current[2] - y).abs() < 0.5 => current[1] = x,
                    _ => {
                        if let Some(done) = segment.take() {
                            marks.inserted.push(done);
                        }
                        segment = Some([x, x, y, height]);
                    }
                }
            }
            marks.inserted.extend(segment.filter(|segment| segment[1] > segment[0]));
        }
        marks
    }

    /// The paragraph holding the caret, for accepting or rejecting one change.
    pub(crate) fn caret_paragraph(&self) -> Paragraph {
        self.caret.paragraph
    }

    /// 적용 안 함 for one paragraph: puts its baseline text back. Ok(false) when unchanged.
    pub(crate) fn reject_paragraph_change(
        &mut self, baseline: &[(Paragraph, String)], paragraph: Paragraph,
    ) -> Result<bool, DocumentError> {
        let then = baseline.iter().find(|(old, _)| *old == paragraph).map(|(_, text)| text.as_str())
            .ok_or(DocumentError::Unsupported)?;
        let now = self.editor.paragraph(self.version, paragraph)?.to_owned();
        if now == then {
            return Ok(false);
        }
        let start = TextPosition { paragraph, byte: 0 };
        let end = TextPosition { paragraph, byte: now.len() };
        let receipt = self.editor.paste_body(self.version, start, end, then)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(true)
    }

    /// 이전/다음 변경 내용: selects the changed text of the next changed paragraph after (or
    /// before) the caret's, wrapping around, and returns its bounds for scrolling.
    pub(crate) fn select_tracked_change(
        &mut self, baseline: &[(Paragraph, String)], forward: bool,
    ) -> Option<[BodyCaretRect; 2]> {
        let changes: Vec<TextRange> = self.body_paragraph_texts().into_iter().filter_map(|(paragraph, text)| {
            let before = baseline.iter().find(|(old, _)| *old == paragraph).map_or("", |(_, text)| text.as_str());
            changed_ranges(before, &text).map(|(_, inserted)| TextRange { paragraph, bytes: inserted })
        }).collect();
        let here = (self.caret.paragraph.section, self.caret.paragraph.index);
        let key = |range: &TextRange| (range.paragraph.section, range.paragraph.index);
        let target = if forward {
            changes.iter().find(|range| key(range) > here).or_else(|| changes.first())
        } else {
            changes.iter().rev().find(|range| key(range) < here).or_else(|| changes.last())
        }?.clone();
        let bounds = self.select_search_range(&target, true).ok()?;
        self.show_notice(format!("변경 내용 {}개 중 {}번째입니다.", changes.len(),
            changes.iter().position(|range| *range == target).map_or(1, |index| index + 1)));
        Some(bounds)
    }

    /// 적용 안 함: puts each changed paragraph's text back as in the baseline. Paragraphs added
    /// or removed since then cannot be put back this way.
    pub(crate) fn reject_changes(&mut self, baseline: &[(Paragraph, String)]) -> Result<usize, DocumentError> {
        let current = self.body_paragraph_texts();
        if current.len() != baseline.len() || current.iter().zip(baseline).any(|((now, _), (then, _))| now != then) {
            return Err(DocumentError::Unsupported);
        }
        let mut version = self.version;
        let mut last = None;
        let mut restored = 0;
        for ((paragraph, now), (_, then)) in current.iter().zip(baseline) {
            if now == then {
                continue;
            }
            let start = TextPosition { paragraph: *paragraph, byte: 0 };
            let end = TextPosition { paragraph: *paragraph, byte: now.len() };
            let receipt = self.editor.paste_body(version, start, end, then)?;
            version = receipt.version;
            last = Some(receipt);
            restored += 1;
        }
        if let Some(receipt) = last {
            self.cancel_pending_input();
            self.apply_edit(Ok(receipt));
        }
        Ok(restored)
    }
}

#[cfg(test)]
mod tests {
    use super::changed_ranges;

    #[test]
    fn changed_ranges_cover_only_the_edited_middle() {
        assert_eq!(changed_ranges("같은 글", "같은 글"), None);
        assert_eq!(changed_ranges("가나다", "가XY다"), Some((3..6, 3..5)));
        assert_eq!(changed_ranges("abc", "abcd"), Some((3..3, 3..4)));
        assert_eq!(changed_ranges("abcd", "ad"), Some((1..3, 1..1)));
        assert_eq!(changed_ranges("", "새 글"), Some((0..0, 0.."새 글".len())));
        assert_eq!(changed_ranges("한글", "한굴"), Some((3..6, 3..6)));
    }
}
