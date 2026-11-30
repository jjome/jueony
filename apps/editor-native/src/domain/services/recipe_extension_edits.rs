//! NR-23 G088·N038: edits that publish their workspace recording before the
//! document version and history are committed. Every method restores the
//! engine checkpoint when the edit or the publication fails.
use super::*;

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn set_section_page_border_policy_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        settings: crate::SectionPageBorderPolicy, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_section_page_border_policy(doc, section, settings)
        }, publish)
    }

    pub(crate) fn set_section_parity_background_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        parity: crate::BackgroundParity, color: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_section_parity_background(doc, section, parity, color)
        }, publish)
    }

    pub(crate) fn set_cell_fill_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph,
        color: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| engine.set_cell_fill(doc, cell, color), publish)
    }

    pub(crate) fn set_table_cell_padding_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph,
        padding: Option<[i16; 4]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let current = self.table_cell_padding(document, cell)?;
        let unchanged = current.custom.then_some(current.stored) == padding;
        self.publish_recorded_edit(document, version, |engine, doc| {
            if unchanged {
                return Ok(false);
            }
            engine.set_table_cell_padding(doc, cell, padding)?;
            Ok(true)
        }, publish)
    }

    pub(crate) fn set_table_cell_size_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, cell: CellParagraph,
        size: (PageLength, PageLength), publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let unchanged = self.table_cell_size(document, cell)? == size;
        self.publish_recorded_edit(document, version, |engine, doc| {
            if unchanged {
                return Ok(false);
            }
            engine.set_table_cell_size(doc, cell, size)?;
            Ok(true)
        }, publish)
    }

    /// `inner` selects the default cell padding; otherwise the outer table margin is changed.
    pub(crate) fn set_table_margins_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress,
        inner: bool, margins: [i16; 4], publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let current = if inner {
            self.table_default_padding(document, table)?
        } else {
            self.table_outer_margin(document, table)?
        };
        let unchanged = current == margins;
        self.publish_recorded_edit(document, version, |engine, doc| {
            if unchanged {
                return Ok(false);
            }
            if inner {
                engine.set_table_default_padding(doc, table, margins)?;
            } else {
                engine.set_table_outer_margin(doc, table, margins)?;
            }
            Ok(true)
        }, publish)
    }

    pub(crate) fn replace_body_object_text_with_recording<P>(
        &self, document: &mut EngineDocument<E>, request: ReplaceBodyObjectText<'_>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let version = request.version;
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.replace_body_object_text(doc, request)
        }, publish)
    }
}
