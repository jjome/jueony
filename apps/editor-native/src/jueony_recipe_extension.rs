//! NR-23 G088·N038: document port entries that commit an approved edit only
//! after its workspace recording has been published.
use super::*;

impl Jueony {
    pub(crate) fn set_section_page_border_policy_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionPageBorderPolicy,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_page_border_policy_with_recording(version, section, settings, publish)
    }

    pub(crate) fn set_section_parity_background_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, parity: crate::BackgroundParity,
        color: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_parity_background_with_recording(version, section, parity, color, publish)
    }

    pub(crate) fn set_cell_fill_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, color: Option<[u8; 3]>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_cell_fill_with_recording(version, cell, color, publish)
    }

    pub(crate) fn set_table_cell_padding_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, padding: Option<[i16; 4]>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_table_cell_padding_with_recording(version, cell, padding, publish)
    }

    pub(crate) fn set_table_cell_size_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_table_cell_size_with_recording(version, cell, size, publish)
    }

    /// `inner` selects the default cell padding; otherwise the outer table margin is changed.
    pub(crate) fn set_table_margins_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, inner: bool, margins: [i16; 4],
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_table_margins_with_recording(version, table, inner, margins, publish)
    }

    pub(crate) fn replace_body_object_text_with_recording<P>(
        &mut self, request: ReplaceBodyObjectText<'_>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.replace_body_object_text_with_recording(request, publish)
    }

    // NR-23 2차: G088 쪽·구역 구조와 N038 표·중첩 셀·수식 명령.

    pub(crate) fn set_section_page_gradient_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>,
        gradient: crate::PageGradient, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_page_gradient_with_recording(version, section, parity, gradient, publish)
    }

    pub(crate) fn set_section_png_background_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, bytes: &[u8], sha256: [u8; 32],
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_section_png_background_with_recording(version, section, bytes, sha256, publish)
    }

    /// Applies one approved page hide setting and publishes its recording in the same edit.
    pub(crate) fn set_page_hide_flags_with_recording<P>(
        &mut self, version: DocumentVersion, page: u32, approved: PageHidePreview, flags: crate::PageHideFlags,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        if !Arc::ptr_eq(&approved.owner, &self.identity) || approved.version != version {
            return Err(DocumentError::StaleVersion);
        }
        if approved.page != page {
            return Err(DocumentError::InvalidRange);
        }
        if self.page_hide_source(version)? != approved.source {
            return Err(DocumentError::StaleVersion);
        }
        self.host.set_page_hide_flags_with_recording(version, page, &approved.target, flags, publish)
    }

    #[cfg(windows)]
    pub(crate) fn set_page_number_placement_with_recording<P>(
        &mut self, version: DocumentVersion, anchor: Paragraph, previous: Option<crate::PageNumberPlacement>,
        position: crate::PageNumberLocation, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_page_number_placement_with_recording(version, anchor, previous, position, publish)
    }

    /// The fingerprint a reviewed section split at this caret is bound to.
    pub(crate) fn section_break_fingerprint(&self, version: DocumentVersion, at: TextPosition) -> Result<[u8; 32], DocumentError> {
        self.host.section_break_fingerprint(version, at)
    }

    /// The fingerprint a reviewed merge of `right` into the preceding section is bound to.
    pub(crate) fn section_merge_fingerprint(&self, version: DocumentVersion, right: usize) -> Result<[u8; 32], DocumentError> {
        self.host.section_merge_fingerprint(version, right)
    }

    /// Splits the section only while the reviewed fingerprint still matches.
    pub(crate) fn insert_section_break_with_recording<P>(
        &mut self, version: DocumentVersion, at: TextPosition, expected: [u8; 32], publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<EditReceipt, P>, DocumentError> {
        if self.host.section_break_fingerprint(version, at)? != expected {
            return Err(DocumentError::StaleVersion);
        }
        self.host.insert_section_break_with_recording(version, at, publish)
    }

    /// Merges the sections only while the reviewed fingerprint still matches.
    pub(crate) fn merge_section_boundary_with_recording<P>(
        &mut self, version: DocumentVersion, right: usize, expected: [u8; 32], publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<EditReceipt, P>, DocumentError> {
        if self.host.section_merge_fingerprint(version, right)? != expected {
            return Err(DocumentError::StaleVersion);
        }
        self.host.merge_section_boundary_with_recording(version, right, publish)
    }

    pub(crate) fn edit_table_span_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, edit: crate::model::TableSpanEdit,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.edit_table_span_with_recording(version, table, edit, publish)
    }

    pub(crate) fn edit_nested_table_span_with_recording<P>(
        &mut self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath,
        edit: crate::model::TableSpanEdit, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.edit_nested_table_span_with_recording(version, path, edit, publish)
    }

    pub(crate) fn replace_nested_cell_match_with_recording<P>(
        &mut self, found: crate::NestedCellTextMatch, needle: &str, replacement: &str,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.replace_nested_cell_match_with_recording(found, needle, replacement, publish)
    }

    #[cfg(windows)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn replace_inline_equation_script_with_recording<P>(
        &mut self, version: DocumentVersion, format: DocumentFormat, page: u32, owner: BodyObjectAddress,
        original: &str, script: Option<&str>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.replace_inline_equation_script_with_recording(version, format, page, owner, original, script, publish)
    }

    /// NR-23 3차: the plain fill of one direct body rectangle; gradients, images and patterns are unsupported.
    pub fn body_rectangle_fill(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.host.body_rectangle_fill(version, owner)
    }

    /// Sets or clears the reviewed rectangle fill only while `expected` is still current.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_body_rectangle_fill_with_recording<P>(
        &mut self, version: DocumentVersion, format: DocumentFormat, owner: BodyObjectAddress,
        expected: Option<[u8; 3]>, fill: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.set_body_rectangle_fill_with_recording(version, format, owner, expected, fill, publish)
    }

    /// NR-23 3차: the stored extension (`png`, `jpg`, `bmp` or `tif`), embedded-byte digest and size of one inline picture.
    pub(crate) fn inline_picture(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<(&'static str, [u8; 32], (PageLength, PageLength)), DocumentError> {
        self.host.inline_picture(version, owner)
    }

    /// The size of one inline PNG, JPEG or BMP picture.
    pub fn inline_picture_size(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        self.host.inline_picture(version, owner).map(|(_, _, size)| size)
    }

    /// The direct pictures anchored in one body paragraph, in control order.
    pub fn body_pictures(&self, version: DocumentVersion, paragraph: Paragraph) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        self.host.body_pictures(version, paragraph)
    }

    /// NR-23 4차: inserts a PNG, JPEG, BMP or TIFF as an inline picture at `at`, as one undoable edit.
    pub fn insert_inline_picture(
        &mut self, version: DocumentVersion, at: TextPosition, width: PageLength, height: PageLength, bytes: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.insert_inline_picture(version, at, (width, height), bytes)
    }

    /// The pixel size of a PNG, JPEG, BMP or TIFF file, checked as an inline picture insertion checks it.
    pub fn inline_picture_pixels(bytes: &[u8]) -> Result<(u32, u32), DocumentError> {
        use rhwp_wrap::PictureError::*;
        rhwp_wrap::PictureImageFormat::measure(bytes).map(|(_, width, height)| (width, height)).map_err(|error| match error {
            ImageLimit => DocumentError::ImageLimit,
            InvalidPng | ImageLoadFailed => DocumentError::InvalidImage,
            _ => DocumentError::Unsupported,
        })
    }

    /// Resizes one inline picture of any supported format only after its recording is published.
    pub(crate) fn resize_inline_picture_with_recording<P>(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.host.resize_inline_picture_with_recording(version, owner, size, publish)
    }
}
