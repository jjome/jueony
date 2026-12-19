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
    pub(crate) shape: ParagraphShape,
}

impl Preview {
    pub(crate) fn paragraph_shape_target(&self) -> Result<ParagraphShapeTarget, DocumentError> {
        if self.cell_focus.is_some() {
            return Err(DocumentError::Unsupported);
        }
        let paragraph = self.caret.paragraph;
        let shape = ParagraphShape {
            alignment: self.editor.paragraph_alignment(self.version, paragraph)?,
            geometry: self.editor.paragraph_geometry(self.version, paragraph)?,
            line_spacing: self.editor.body_percent_line_spacing(self.version, paragraph).unwrap_or(160),
            breaking: self.editor.paragraph_breaking(self.version, paragraph).ok(),
            options: self.editor.paragraph_options(self.version, paragraph).ok(),
        };
        Ok(ParagraphShapeTarget { version: self.version, paragraph, shape })
    }

    pub(crate) fn apply_paragraph_shape(&mut self, target: &ParagraphShapeTarget, after: &ParagraphShape) {
        if target.version != self.version {
            return self.show_notice("문서가 바뀌어 문단 모양을 적용하지 않았습니다.");
        }
        let before = target.shape;
        if self.apply_block_paragraph_shape(&before, after) {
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
            self.show_notice("일부 문단 모양은 이 문단에 적용할 수 없습니다.");
        }
    }
}
