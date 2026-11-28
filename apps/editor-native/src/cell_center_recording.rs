use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, ParagraphAlignment};
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellCenterChange {
    target: CellParagraph,
    hwpx: bool,
    fingerprint: [u8; 32],
    before: ParagraphAlignment,
}

impl CellCenterChange {
    pub(super) fn valid(&self) -> bool {
        self.target.paragraph == 0 && self.target.row < 2 && self.target.column < 2
            && self.before != ParagraphAlignment::Center
    }

    fn capture(editor: &Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat) -> Result<Self, ReplayError> {
        let before = editor.cell_alignment(version, target).map_err(document_error).map_err(ReplayError::Recipe)?;
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        let change = Self { target, hwpx: format == DocumentFormat::Hwpx, fingerprint: Sha256::digest(bytes).into(), before };
        change.valid().then_some(change).ok_or(ReplayError::ChangedCellCenter)
    }
}

pub struct CellCenterProposal {
    identity: Arc<()>,
    version: DocumentVersion,
    change: CellCenterChange,
}

impl CellCenterProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat, saved: Option<&DocumentMacro>,
    ) -> Result<Self, ReplayError> {
        let change = CellCenterChange::capture(editor, version, cell, format)?;
        if let Some(saved) = saved {
            if !saved.variables.is_empty()
                || !matches!(saved.commands.as_slice(), [Command::CenterTableCell(previous)] if previous == &change)
            {
                return Err(ReplayError::ChangedCellCenter);
            }
        }
        Ok(Self { identity: editor.host_identity(), version, change })
    }

    /// Apply after the caller revalidates the directly selected cell and its reviewed layout.
    pub fn apply_confirmed<P>(
        self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.identity, self.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        if self.change != CellCenterChange::capture(editor, version, cell, format)? {
            return Err(ReplayError::ChangedCellCenter);
        }
        let changed = if let Some(publish) = publish {
            let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::CenterTableCell(self.change)] };
            editor.center_table_cell_with_recording(version, cell, || publish(&recipe))
        } else {
            editor.set_cell_alignment(version, cell, ParagraphAlignment::Center).map(Ok)
        };
        changed.map_err(document_error).map_err(ReplayError::Recipe)
    }
}

#[cfg(all(test, windows))]
#[test]
fn n038_cell_center_recording_replays_only_the_reviewed_cell_in_both_formats() {
    use crate::{CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition, open};

    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let table = seed.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
    let target = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
    let neighbor = CellParagraph { column: 1, ..target };
    let initial = seed.replace_cell_text(ReplaceCellText {
        version: table.version, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement: "한🙂",
    }).unwrap().version;
    let initial = seed.replace_cell_text(ReplaceCellText {
        version: initial, range: CellTextRange { paragraph: neighbor, bytes: 0..0 }, replacement: "이웃",
    }).unwrap().version;
    let scratch = tempfile::tempdir().unwrap();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let source = scratch.path().join(format!("source.{extension}"));
        let bytes = seed.encode_document(initial, format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let current = editor.open_file(source.clone()).unwrap();
        let before = editor.cell_alignment(current, target).unwrap();
        let unchanged = editor.cell_alignment(current, neighbor).unwrap();
        let preview = |editor: &Jueony| CellCenterProposal::preview(editor, current, target, format, None).unwrap();
        drop(preview(&editor));
        assert!(editor.undo(current).is_err());
        let refused = preview(&editor).apply_confirmed(&mut editor, current, target, format, Some(|_: &DocumentMacro| Err("locked"))).unwrap();
        assert_eq!(refused, Err("locked"));
        assert_eq!(editor.cell_alignment(current, target), Ok(before));
        assert!(editor.undo(current).is_err());
        let mut serialized = None;
        let edited = preview(&editor).apply_confirmed(&mut editor, current, target, format, Some(|recipe: &DocumentMacro| {
            assert_eq!(recipe.recording_schema(), 31);
            serialized = Some(serde_json::to_vec(recipe).unwrap());
            Ok::<(), ()>(())
        })).unwrap().unwrap();
        let recipe: DocumentMacro = serde_json::from_slice(&serialized.unwrap()).unwrap();
        assert_eq!(editor.cell_alignment(edited, target), Ok(ParagraphAlignment::Center));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.cell_alignment(undone, target), Ok(before));
        assert!(editor.undo(undone).is_err());

        let mut replay = open();
        let current = replay.open_document(&bytes).unwrap();
        assert!(CellCenterProposal::preview(&replay, current, neighbor, format, Some(&recipe)).is_err());
        let recorded = CellCenterProposal::preview(&replay, current, target, format, Some(&recipe)).unwrap();
        assert!(recorded.apply_confirmed(&mut replay, current, neighbor, format, None::<fn(&DocumentMacro) -> Result<(), ()>>).is_err());
        assert!(replay.undo(current).is_err());
        let recorded = CellCenterProposal::preview(&replay, current, target, format, Some(&recipe)).unwrap();
        let changed = recorded.apply_confirmed(&mut replay, current, target, format,
            None::<fn(&DocumentMacro) -> Result<(), ()>>).unwrap().unwrap();
        assert!(CellCenterProposal::preview(&replay, changed, target, format, Some(&recipe)).is_err());
        let copy = scratch.path().join(format!("copy.{extension}"));
        replay.save_new_file(changed, copy.clone()).unwrap();
        let reopened = editor.open_file(copy).unwrap();
        assert_eq!(editor.cell_alignment(reopened, target), Ok(ParagraphAlignment::Center));
        assert_eq!(editor.cell_alignment(reopened, neighbor), Ok(unchanged));
        assert_eq!(editor.cell_paragraph(reopened, target), Ok("한🙂"));
        let undone = replay.undo(changed).unwrap();
        assert_eq!(replay.cell_alignment(undone, target), Ok(before));
        assert!(replay.undo(undone).is_err());
        let alternative = if before == ParagraphAlignment::Right { ParagraphAlignment::Left } else { ParagraphAlignment::Right };
        let differently_aligned = replay.set_cell_alignment(undone, target, alternative).unwrap();
        assert!(CellCenterProposal::preview(&replay, differently_aligned, target, format, Some(&recipe)).is_err());
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}
