//! What 미리 보기, 인쇄, PDF로 저장하기 and 그림으로 저장하기 ask of the document: each page's body
//! area and the bookmarks its outline paragraphs make.

use super::*;

/// 1/96 inch per HWPUNIT.
const DIPS: f32 = 96.0 / 7200.0;

impl Preview {
    /// Each page's body area (left, top, right, bottom in page DIPs): the paper less its margins,
    /// 머리말, 꼬리말 and 제본.
    pub(crate) fn page_body_areas(&self) -> Vec<[f32; 4]> {
        let count = self.page_count().unwrap_or(0);
        let mut areas = Vec::with_capacity(count as usize);
        for section in 0.. {
            let Ok(setup) = self.editor.section_page_setup(self.version, section) else { break };
            let start = |section| {
                let at = TextPosition { paragraph: Paragraph { section, index: 0 }, byte: 0 };
                self.editor.caret_rect(self.version, at).ok().map(|rect| rect.page_index)
            };
            let first = if section == 0 { 0 } else { start(section).unwrap_or(areas.len() as u32) };
            let end = if self.editor.section_page_setup(self.version, section + 1).is_ok() { start(section + 1).unwrap_or(count) } else { count };
            let binding = self.editor.section_page_binding(self.version, section).ok();
            let side = |length: PageLength| length.0 as f32 * DIPS;
            let margins = setup.margins;
            let (mut width, mut height) = (side(setup.paper_width), side(setup.paper_height));
            if setup.orientation == jueony_editor_native::PageOrientation::Landscape {
                std::mem::swap(&mut width, &mut height);
            }
            for page in first..end.max(first) {
                let (mut left, mut right, mut top) = (side(margins.left), side(margins.right), side(margins.top) + side(margins.header));
                match binding {
                    Some(jueony_editor_native::PageBinding::Top) => top += side(margins.gutter),
                    // 맞쪽: the binding is on the right of even pages.
                    Some(jueony_editor_native::PageBinding::Facing) if page % 2 == 1 => {
                        std::mem::swap(&mut left, &mut right);
                        right += side(margins.gutter);
                    }
                    _ => left += side(margins.gutter),
                }
                areas.push([left, top, width - right, height - side(margins.bottom) - side(margins.footer)]);
            }
        }
        areas.truncate(count as usize);
        areas
    }

    /// PDF 책갈피: every outline paragraph's text with its page and place among `pages`.
    pub(crate) fn pdf_bookmarks(&self, pages: &[u32]) -> Vec<crate::pdf_finish::PdfBookmark> {
        let mut marks = Vec::new();
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                if text.trim().is_empty() {
                    continue;
                }
                let Some(level) = self.editor.paragraph_outline(self.version, paragraph).ok().and_then(|outline| outline.level) else { continue };
                let Ok(rect) = self.editor.caret_rect(self.version, TextPosition { paragraph, byte: 0 }) else { continue };
                let Some(page) = pages.iter().position(|page| *page == rect.page_index) else { continue };
                let title: String = text.trim().chars().map(|unit| if unit.is_control() { ' ' } else { unit }).take(200).collect();
                marks.push(crate::pdf_finish::PdfBookmark { level, title, page, top: rect.y * 0.75 });
            }
        }
        marks
    }
}
