use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{BodyObjectAddress, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength, Paragraph, RectangleSelection};
use sha2::{Digest, Sha256};
use std::sync::Arc;

type Size = (PageLength, PageLength);

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct RectangleSize {
    anchor: Paragraph,
    control: usize,
    hwpx: bool,
    before: Size,
    after: Size,
    source_digest: [u8; 32],
}

impl RectangleSize {
    pub(super) fn valid(&self) -> bool {
        self.anchor.section == 0
            && self.before.0.0 != 0 && self.before.1.0 != 0
            && self.after.0.0 != 0 && self.after.1.0 != 0
            && self.before.0 != self.after.0 && self.before.1 != self.after.1
    }

    fn format(&self) -> DocumentFormat {
        if self.hwpx { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }
    }

    fn owner(&self) -> BodyObjectAddress {
        BodyObjectAddress { anchor: self.anchor, control: self.control }
    }
}

fn replay_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

pub struct RectangleSizeProposal {
    owner: Arc<()>,
    selection: RectangleSelection,
    change: RectangleSize,
}

impl RectangleSizeProposal {
    pub fn preview(
        editor: &Jueony, selection: RectangleSelection, format: DocumentFormat, after: Size,
    ) -> Result<Self, ReplayError> {
        if selection.page != 0 || selection.owner.anchor.section != 0
            || editor.section_page_setup(selection.version, 1).is_ok()
            || editor.rectangle_selection(selection.version, 0, selection.owner).ok() != Some(selection)
        {
            return Err(ReplayError::ChangedRectangle);
        }
        let bytes = editor.encode_document(selection.version, format).map_err(replay_error)?;
        let change = RectangleSize {
            anchor: selection.owner.anchor, control: selection.owner.control, hwpx: format == DocumentFormat::Hwpx,
            before: selection.size(), after, source_digest: Sha256::digest(&bytes).into(),
        };
        if !change.valid() {
            return Err(ReplayError::ChangedRectangle);
        }
        let mut copy = crate::open();
        let version = copy.open_document(&bytes).map_err(replay_error)?;
        let checked = copy.rectangle_selection(version, 0, selection.owner).map_err(replay_error)?;
        if checked.size() != change.before {
            return Err(ReplayError::ChangedRectangle);
        }
        // The B178 port checks exact direct ownership, non-rotation, layout and
        // same-format reopen before committing both extents.
        copy.resize_rectangle(checked, after).map_err(replay_error)?;
        Ok(Self { owner: editor.host_identity(), selection, change })
    }

    pub fn review(&self) -> (Size, Size) { (self.change.before, self.change.after) }

    pub fn approve(self) -> ApprovedRectangleSize { ApprovedRectangleSize(self) }
}

pub struct ApprovedRectangleSize(RectangleSizeProposal);

impl ApprovedRectangleSize {
    fn check(&self, editor: &Jueony, current: RectangleSelection) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.selection.version, editor, current.version)?;
        crate::macro_recipe::check_bound_source(editor, current.version).map_err(ReplayError::Recipe)?;
        if current != self.0.selection {
            return Err(ReplayError::ChangedRectangle);
        }
        let change = &self.0.change;
        let bytes = editor.encode_document(current.version, change.format()).map_err(replay_error)?;
        if <[u8; 32]>::from(Sha256::digest(bytes)) != change.source_digest {
            return Err(ReplayError::ChangedRectangle);
        }
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, current: RectangleSelection) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, current)?;
        editor.resize_rectangle(current, self.0.change.after).map_err(replay_error)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, current: RectangleSelection, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, current)?;
        let change = self.0.change;
        let after = change.after;
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::ResizeRectangleSize(change)] };
        editor.resize_rectangle_with_recording(current, after, || publish(&recipe)).map_err(replay_error)
    }
}

impl DocumentMacro {
    pub fn is_rectangle_size_recording(&self) -> bool {
        matches!(self.commands.as_slice(), [Command::ResizeRectangleSize(_)])
    }

    pub fn preview_recorded_rectangle_size(
        &self, editor: &Jueony, selection: RectangleSelection, format: DocumentFormat,
    ) -> Result<RectangleSizeProposal, ReplayError> {
        let [Command::ResizeRectangleSize(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedRectangle);
        };
        if !self.variables.is_empty() || format != change.format() || selection.owner != change.owner() {
            return Err(ReplayError::ChangedRectangle);
        }
        let proposal = RectangleSizeProposal::preview(editor, selection, format, change.after)?;
        if &proposal.change != change {
            return Err(ReplayError::ChangedRectangle);
        }
        Ok(proposal)
    }
}
