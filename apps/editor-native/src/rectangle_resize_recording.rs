use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{BodyObjectAddress, DocumentFormat, DocumentVersion, Jueony, PageLength, Paragraph, RectangleAxis, RectangleSelection};
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct RectangleResize {
    page: u32,
    anchor: Paragraph,
    control: usize,
    hwpx: bool,
    source_digest: [u8; 32],
    before: (PageLength, PageLength),
    axis: RectangleAxis,
    extent: PageLength,
}

impl RectangleResize {
    fn owner(&self) -> BodyObjectAddress {
        BodyObjectAddress { anchor: self.anchor, control: self.control }
    }

    pub(super) fn valid(&self) -> bool {
        let existing = match self.axis {
            RectangleAxis::Width => self.before.0,
            RectangleAxis::Height => self.before.1,
        };
        self.before.0.0 != 0 && self.before.1.0 != 0 && self.extent.0 != 0 && self.extent != existing
    }

    fn capture(
        editor: &Jueony, selection: RectangleSelection, format: DocumentFormat, axis: RectangleAxis, extent: PageLength,
    ) -> Result<Self, ReplayError> {
        let current = editor.rectangle_selection(selection.version, selection.page, selection.owner)
            .map_err(|_| ReplayError::ChangedRectangle)?;
        if current != selection {
            return Err(ReplayError::ChangedRectangle);
        }
        let bytes = editor.encode_document(selection.version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        let change = Self {
            page: selection.page, anchor: selection.owner.anchor, control: selection.owner.control,
            hwpx: format == DocumentFormat::Hwpx, source_digest: Sha256::digest(bytes).into(),
            before: selection.size(), axis, extent,
        };
        if !change.valid() {
            return Err(ReplayError::ChangedRectangle);
        }
        Ok(change)
    }

    fn format(&self) -> DocumentFormat {
        if self.hwpx { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }
    }
}

pub struct RectangleResizeProposal {
    owner: Arc<()>,
    selection: RectangleSelection,
    change: RectangleResize,
}

impl RectangleResizeProposal {
    pub fn preview(
        editor: &Jueony, selection: RectangleSelection, format: DocumentFormat, axis: RectangleAxis, extent: PageLength,
    ) -> Result<Self, ReplayError> {
        let change = RectangleResize::capture(editor, selection, format, axis, extent)?;
        let mut scratch = crate::open();
        let bytes = editor.encode_document(selection.version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        let version = scratch.open_document(&bytes).map_err(document_error).map_err(ReplayError::Recipe)?;
        let checked = scratch.rectangle_selection(version, selection.page, selection.owner)
            .map_err(|_| ReplayError::ChangedRectangle)?;
        if checked.size() != selection.size() {
            return Err(ReplayError::ChangedRectangle);
        }
        scratch.resize_rectangle_axis(checked, axis, extent).map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok(Self { owner: editor.host_identity(), selection, change })
    }

    pub fn review(&self) -> (RectangleAxis, PageLength, PageLength) {
        let before = match self.change.axis {
            RectangleAxis::Width => self.change.before.0,
            RectangleAxis::Height => self.change.before.1,
        };
        (self.change.axis, before, self.change.extent)
    }

    pub fn approve(self) -> ApprovedRectangleResize { ApprovedRectangleResize(self) }
}

pub struct ApprovedRectangleResize(RectangleResizeProposal);

impl ApprovedRectangleResize {
    pub fn apply(
        self, editor: &mut Jueony, current: RectangleSelection,
    ) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, current)?;
        editor.resize_rectangle_axis(current, self.0.change.axis, self.0.change.extent)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, current: RectangleSelection, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, current)?;
        let change = self.0.change;
        let (axis, extent) = (change.axis, change.extent);
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::ResizeRectangleAxis(change)] };
        editor.resize_rectangle_axis_with_recording(current, axis, extent, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    fn check(&self, editor: &Jueony, current: RectangleSelection) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.selection.version, editor, current.version)?;
        let change = &self.0.change;
        if current != self.0.selection || RectangleResize::capture(editor, current, change.format(), change.axis, change.extent)? != *change {
            return Err(ReplayError::ChangedRectangle);
        }
        Ok(())
    }
}

impl DocumentMacro {
    pub fn preview_recorded_rectangle_resize(
        &self, editor: &Jueony, selection: RectangleSelection, format: DocumentFormat,
    ) -> Result<RectangleResizeProposal, ReplayError> {
        let [Command::ResizeRectangleAxis(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedRectangle);
        };
        if !self.variables.is_empty() || selection.page != change.page || selection.owner != change.owner()
            || format != change.format()
        {
            return Err(ReplayError::ChangedRectangle);
        }
        let proposal = RectangleResizeProposal::preview(editor, selection, format, change.axis, change.extent)?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedRectangle);
        }
        Ok(proposal)
    }
}
