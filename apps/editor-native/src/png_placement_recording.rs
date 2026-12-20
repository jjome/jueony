use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{BodyObjectAddress, DocumentFormat, DocumentVersion, Jueony, Paragraph};

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct PngPlacementChange {
    anchor: Paragraph,
    control: usize,
    hwpx: bool,
    fingerprint: [u8; 32],
}

pub struct PngPlacementProposal {
    editor: Arc<()>,
    version: DocumentVersion,
    change: PngPlacementChange,
    size: (u32, u32),
}

impl PngPlacementProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, owner: BodyObjectAddress, format: DocumentFormat,
    ) -> Result<Self, ReplayError> {
        let changed = || ReplayError::ChangedInlinePng;
        if owner.is_inner() {
            return Err(changed());
        }
        let layout = editor.page_layout(version, 0..1).map_err(|_| changed())?;
        let [page] = layout.pages.as_slice() else { return Err(changed()) };
        let [selected] = page.pictures.as_slice() else { return Err(changed()) };
        if layout.total_pages != 1 || selected.inline || selected.owner != Some(owner) {
            return Err(changed());
        }
        let bounds = || [selected.bounds.x, selected.bounds.y, selected.bounds.width, selected.bounds.height];
        if !bounds().into_iter().all(f64::is_finite) || selected.bounds.width <= 0.0 || selected.bounds.height <= 0.0 {
            return Err(changed());
        }

        let original = editor.encode_document(version, format).map_err(|_| changed())?;
        let text = editor.paragraph(version, owner.anchor).map_err(|_| changed())?;
        // The adapter checks the saved picture against what was shown, then proves the inline
        // placement on a same-format shadow copy that is saved and reopened.
        let proof = editor.prove_inline_png_placement(
            &original, format, owner, &selected.png, bounds(), text,
        ).ok_or_else(changed)?;
        let size = proof.size;
        let mut digest = Sha256::new();
        digest.update((proof.anchor_byte as u64).to_le_bytes());
        digest.update(size.0.to_le_bytes());
        digest.update(size.1.to_le_bytes());
        digest.update(Sha256::digest(text.as_bytes()));
        // The proof required the stored PNG to equal the shown bytes.
        digest.update(Sha256::digest(&selected.png));
        for coordinate in bounds() { digest.update(coordinate.to_bits().to_le_bytes()); }

        let change = PngPlacementChange { anchor: owner.anchor, control: owner.control,
            hwpx: format == DocumentFormat::Hwpx, fingerprint: digest.finalize().into() };
        Ok(Self { editor: editor.host_identity(), version, change, size })
    }

    pub fn review(&self) -> (String, String) {
        let anchor = self.change.anchor;
        let (width, height) = self.size;
        let location = format!("구역 {} · 문단 {} · 그림 {}\r\n너비 {width} × 높이 {height} HWPUNIT",
            anchor.section + 1, anchor.index + 1, self.change.control + 1);
        (format!("{location}\r\n떠 있는 PNG"), format!("{location}\r\n기존 본문 위치에서 글자처럼 배치"))
    }

    pub fn approve(self) -> ApprovedPngPlacement { ApprovedPngPlacement(self) }
}

pub struct ApprovedPngPlacement(PngPlacementProposal);

impl ApprovedPngPlacement {
    pub fn apply<P>(
        self, editor: &mut Jueony, version: DocumentVersion, owner: BodyObjectAddress, format: DocumentFormat,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        let proposal = self.0;
        check_approval(&proposal.editor, proposal.version, editor, version)?;
        let change = proposal.change;
        if (owner.anchor, owner.control, format == DocumentFormat::Hwpx) != (change.anchor, change.control, change.hwpx) {
            return Err(ReplayError::ChangedInlinePng);
        }
        #[cfg(windows)]
        let _source = crate::macro_recipe::hold_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let result = if let Some(publish) = publish {
            let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::MakePngInline(change)] };
            editor.record_body_png_inline(version, owner, || publish(&recipe))
        } else {
            editor.make_body_png_inline(version, owner).map(Ok)
        };
        result.map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_recorded_png_placement(
        &self, editor: &Jueony, version: DocumentVersion, owner: BodyObjectAddress, format: DocumentFormat,
    ) -> Result<PngPlacementProposal, ReplayError> {
        let [Command::MakePngInline(change)] = self.commands.as_slice() else { return Err(ReplayError::ChangedInlinePng) };
        if !self.variables.is_empty() || (owner.anchor, owner.control, format == DocumentFormat::Hwpx)
            != (change.anchor, change.control, change.hwpx)
        {
            return Err(ReplayError::ChangedInlinePng);
        }
        let proposal = PngPlacementProposal::preview(editor, version, owner, format)?;
        if proposal.change != *change { return Err(ReplayError::ChangedInlinePng); }
        Ok(proposal)
    }
}
