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

    // NR-23 2차: G088 쪽·구역 구조와 N038 표·중첩 셀 명령.

    pub(crate) fn set_section_page_gradient_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        parity: Option<crate::BackgroundParity>, gradient: crate::PageGradient, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_section_page_gradient(doc, section, parity, gradient)
        }, publish)
    }

    pub(crate) fn set_section_png_background_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        bytes: &[u8], sha256: [u8; 32], publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_section_png_background(doc, section, bytes, sha256)
        }, publish)
    }

    pub(crate) fn set_page_hide_flags_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, page: u32,
        target: &E::PageHideTarget, flags: crate::PageHideFlags, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_page_hide_flags(doc, page, target, flags)
        }, publish)
    }

    #[cfg(windows)]
    pub(crate) fn set_page_number_placement_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, anchor: Paragraph,
        previous: Option<crate::PageNumberPlacement>, position: crate::PageNumberLocation,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.set_page_number_placement(doc, anchor, previous, position)
        }, publish)
    }

    pub(crate) fn insert_section_break_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<EditReceipt, P>, DocumentError> {
        if !self.paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
            return Err(DocumentError::InvalidRange);
        }
        let mut caret = None;
        let published = self.publish_recorded_edit(document, version, |engine, doc| {
            caret = Some(engine.insert_section_break(doc, at)?);
            Ok(true)
        }, publish)?;
        let caret = caret.ok_or(DocumentError::EngineFailure)?;
        Ok(published.map(|version| EditReceipt { version, caret }))
    }

    pub(crate) fn merge_section_boundary_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, right_section: usize,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<EditReceipt, P>, DocumentError> {
        let mut caret = None;
        let published = self.publish_recorded_edit(document, version, |engine, doc| {
            caret = Some(engine.merge_section_boundary(doc, right_section)?);
            Ok(true)
        }, publish)?;
        let caret = caret.ok_or(DocumentError::EngineFailure)?;
        Ok(published.map(|version| EditReceipt { version, caret }))
    }

    pub(crate) fn edit_table_span_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, table: TableAddress,
        edit: crate::model::TableSpanEdit, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.edit_table_span(doc, table, edit)?;
            Ok(true)
        }, publish)
    }

    /// NR-23 3차: merges or splits cells of one nested table and publishes its recording in the same edit.
    pub(crate) fn edit_nested_table_span_with_recording<P>(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            engine.edit_nested_table_span(doc, path, edit)?;
            Ok(true)
        }, publish)
    }

    /// Replaces one verified nested-cell match and publishes its recording in the same edit.
    pub(crate) fn replace_nested_cell_match_with_recording<P>(
        &self, document: &mut EngineDocument<E>, found: crate::NestedCellTextMatch, needle: &str, replacement: &str,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let version = found.version;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.nested_cell_text(document, found.address())?;
        if needle.is_empty() || needle == replacement || current.get(found.bytes()) != Some(needle) {
            return Err(DocumentError::InvalidRange);
        }
        self.publish_recorded_edit(document, version, |engine, doc| {
            Ok(engine.replace_nested_cell_matches(doc, std::slice::from_ref(&found), replacement)? != 0)
        }, publish)
    }
}

impl Editing<crate::adapters::RhwpWrap> {
    #[cfg(windows)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn replace_inline_equation_script_with_recording<P>(
        &self, document: &mut EngineDocument<crate::adapters::RhwpWrap>, version: DocumentVersion, format: DocumentFormat,
        page: u32, owner: BodyObjectAddress, original: &str, script: Option<&str>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |engine, doc| {
            crate::contracts::DocumentApprovals::replace_inline_equation_script(engine, doc, format, page, owner, original, script)
        }, publish)
    }

    /// NR-23 3차: the plain fill of one direct body rectangle, `None` when it has no fill.
    pub(crate) fn body_rectangle_fill(
        &self, document: &EngineDocument<crate::adapters::RhwpWrap>, owner: BodyObjectAddress,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        crate::adapters::RhwpWrap::body_rectangle_fill(document.document(), owner)
    }

    /// Sets or clears a direct body rectangle's plain fill without rewriting its vertices or transform.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_body_rectangle_fill_with_recording<P>(
        &self, document: &mut EngineDocument<crate::adapters::RhwpWrap>, version: DocumentVersion, format: DocumentFormat,
        owner: BodyObjectAddress, expected: Option<[u8; 3]>, fill: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        self.publish_recorded_edit(document, version, |_, doc| {
            crate::adapters::RhwpWrap::set_body_rectangle_fill(doc, format, owner, expected, fill)
        }, publish)
    }
}

// R04: the wrapper addresses, picture formats and error translations of these edits live in
// `adapters/recipe_engine_calls.rs`; this service only orders checks, history and publication.
impl Editing<crate::adapters::RhwpWrap> {
    /// NR-23 3차: the stored extension, embedded-byte digest and size of one inline PNG, JPEG, BMP or TIFF picture.
    pub(crate) fn inline_picture(
        &self, document: &EngineDocument<crate::adapters::RhwpWrap>, owner: BodyObjectAddress,
    ) -> Result<(&'static str, [u8; 32], (PageLength, PageLength)), DocumentError> {
        crate::adapters::RhwpWrap::inline_picture(document.document(), owner)
    }

    /// The direct pictures anchored in one body paragraph, in control order.
    pub(crate) fn body_pictures(
        &self, document: &EngineDocument<crate::adapters::RhwpWrap>, paragraph: Paragraph,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        crate::adapters::RhwpWrap::body_pictures(document.document(), paragraph)
    }

    /// Resizes one inline picture of any supported format as one undoable edit published with its recording.
    pub(crate) fn resize_inline_picture_with_recording<P>(
        &self, document: &mut EngineDocument<crate::adapters::RhwpWrap>, version: DocumentVersion, owner: BodyObjectAddress,
        size: (PageLength, PageLength), publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let (_, _, current) = self.inline_picture(document, owner)?;
        self.publish_recorded_edit(document, version, |_, doc| {
            if current == size {
                return Ok(false);
            }
            crate::adapters::RhwpWrap::resize_inline_picture(doc, owner, size)?;
            Ok(true)
        }, publish)
    }
}

impl Editing<crate::adapters::RhwpWrap> {
    /// NR-23 4차: inserts a PNG, JPEG, BMP or TIFF as one undoable inline picture.
    pub(crate) fn insert_inline_picture(
        &self, document: &mut EngineDocument<crate::adapters::RhwpWrap>, version: DocumentVersion, at: TextPosition,
        size: (PageLength, PageLength), bytes: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |_, doc| {
            crate::adapters::RhwpWrap::insert_inline_picture(doc, at, size, bytes)
        }).map(|(version, ())| version)
    }
}
