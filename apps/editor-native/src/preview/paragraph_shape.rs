//! Reading and applying the 문단 모양 (paragraph shape) of the caret's body paragraph.

use super::*;
use jueony_editor_native::{ParagraphBreaking, ParagraphGeometry, ParagraphOptions};

/// The paragraph shape shown and edited by the 문단 모양 dialog. Lengths are in paragraph units
/// (200 per point); line spacing is a percentage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ParagraphShape {
    pub(crate) alignment: ParagraphAlignment,
    pub(crate) geometry: ParagraphGeometry,
    pub(crate) line_spacing: i32,
    /// 줄 나눔 기준, when the engine can change it for this paragraph.
    pub(crate) breaking: Option<ParagraphBreaking>,
    /// 확장 settings, when the engine can change them for this paragraph.
    pub(crate) options: Option<ParagraphOptions>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ParagraphShapeTarget {
    version: DocumentVersion,
    paragraph: Paragraph,
    /// Whether it is no single body paragraph: a cell, an F5 block, a text box or several paragraphs.
    pub(crate) story: bool,
    pub(crate) shape: ParagraphShape,
}

impl Preview {
    pub(crate) fn paragraph_shape_target(&self) -> Result<ParagraphShapeTarget, DocumentError> {
        let paragraph = self.caret.paragraph;
        if let Some(target) = self.story_format_target() {
            let look = self.look_at(&target)?;
            let shape = ParagraphShape {
                alignment: look.alignment, geometry: look.geometry, line_spacing: look.line_spacing,
                breaking: Some(look.breaking), options: Some(look.options),
            };
            return Ok(ParagraphShapeTarget { version: self.version, paragraph, story: true, shape });
        }
        if self.cell_focus.is_some() {
            return Err(DocumentError::Unsupported);
        }
        let shape = ParagraphShape {
            alignment: self.editor.paragraph_alignment(self.version, paragraph)?,
            geometry: self.editor.paragraph_geometry(self.version, paragraph)?,
            line_spacing: self.editor.body_percent_line_spacing(self.version, paragraph).unwrap_or(160),
            breaking: self.editor.paragraph_breaking(self.version, paragraph).ok(),
            options: self.editor.paragraph_options(self.version, paragraph).ok(),
        };
        Ok(ParagraphShapeTarget { version: self.version, paragraph, story: false, shape })
    }

    /// Whether the caret's body paragraph is written from right to left; none where that cannot be read.
    pub(crate) fn paragraph_rtl(&self) -> Option<bool> {
        if self.cell_focus.is_some() || self.story_format_target().is_some() {
            return None;
        }
        self.editor.paragraph_rtl(self.version, self.caret.paragraph).ok()
    }

    /// 오른쪽에서 왼쪽 (or back) for the caret's body paragraph, as one undo step.
    pub(crate) fn set_paragraph_rtl(&mut self, rtl: bool) {
        if self.paragraph_rtl().is_none() {
            return self.show_notice("문단 방향은 본문의 한 문단에 캐럿을 놓고 바꾸세요.");
        }
        match self.editor.set_paragraph_rtl(self.version, self.caret.paragraph, rtl) {
            Ok(version) if version == self.version => {}
            Ok(version) => {
                self.refresh_formatted_body(version);
                self.show_notice(if rtl { "문단 방향: 오른쪽에서 왼쪽" } else { "문단 방향: 왼쪽에서 오른쪽" });
            }
            Err(_) => self.show_notice("이 문단의 방향은 바꿀 수 없습니다."),
        }
    }

    pub(crate) fn apply_paragraph_shape(&mut self, target: &ParagraphShapeTarget, after: &ParagraphShape) {
        if target.version != self.version {
            return self.show_notice("문서가 바뀌어 문단 모양을 적용하지 않았습니다.");
        }
        let before = target.shape;
        if target.story {
            // 확장 and 줄 나눔 too; over a block the plainer way is for what that one refuses.
            self.apply_story_paragraph_shape(&before, after, None, None, None);
            if self.version == target.version && self.notice.is_some() {
                self.apply_block_paragraph_shape(&before, after);
            }
            return;
        }
        let mut version = self.version;
        let mut failed = false;
        if after.alignment != before.alignment {
            match self.editor.set_paragraph_alignment(version, target.paragraph, after.alignment) {
                Ok(next) => version = next,
                Err(_) => failed = true,
            }
        }
        if after.geometry != before.geometry {
            match self.editor.set_paragraph_geometry(version, target.paragraph, after.geometry) {
                Ok(next) => version = next,
                Err(_) => failed = true,
            }
        }
        if after.line_spacing != before.line_spacing {
            match self.editor.set_body_percent_line_spacing(version, target.paragraph, after.line_spacing) {
                Ok(next) => version = next,
                Err(_) => failed = true,
            }
        }
        if let Some(breaking) = after.breaking.filter(|breaking| Some(*breaking) != before.breaking) {
            match self.editor.set_paragraph_breaking(version, target.paragraph, breaking) {
                Ok(next) => version = next,
                Err(_) => failed = true,
            }
        }
        if let Some(options) = after.options.filter(|options| Some(*options) != before.options) {
            match self.editor.set_paragraph_options(version, target.paragraph, options) {
                Ok(next) => version = next,
                Err(_) => failed = true,
            }
        }
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        if failed {
            // What the one-paragraph edits refuse goes through the edit every story uses.
            self.apply_story_paragraph_shape(&before, after, None, None, None);
            return;
        }
    }
}
