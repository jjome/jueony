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
}
