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
        self.valid_for(ParagraphAlignment::Center)
    }

    fn valid_for(&self, alignment: ParagraphAlignment) -> bool {
        self.target.paragraph == 0 && self.target.row < 2 && self.target.column < 2 && self.before != alignment
    }

    fn capture(editor: &Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat) -> Result<Self, ReplayError> {
        let before = editor.cell_alignment(version, target).map_err(document_error).map_err(ReplayError::Recipe)?;
        let bytes = editor.encode_document(version, format).map_err(document_error).map_err(ReplayError::Recipe)?;
        Ok(Self { target, hwpx: format == DocumentFormat::Hwpx, fingerprint: Sha256::digest(bytes).into(), before })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellSideAlignmentChange {
    source: CellCenterChange,
    alignment: ParagraphAlignment,
}

impl CellSideAlignmentChange {
    pub(super) fn valid(&self) -> bool {
        matches!(self.alignment, ParagraphAlignment::Left | ParagraphAlignment::Right)
            && self.source.valid_for(self.alignment)
    }

    #[cfg(windows)]
    pub(super) fn exchange_label(&self) -> Option<&'static str> {
        match self.alignment {
            ParagraphAlignment::Left => Some("표 셀 왼쪽 정렬"),
            ParagraphAlignment::Right => Some("표 셀 오른쪽 정렬"),
            _ => None,
        }
    }
}

pub struct CellAlignmentProposal {
    identity: Arc<()>,
    version: DocumentVersion,
    change: CellCenterChange,
    alignment: ParagraphAlignment,
}

impl CellAlignmentProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat, saved: Option<&DocumentMacro>,
    ) -> Result<Self, ReplayError> {
        Self::preview_alignment(editor, version, cell, format, ParagraphAlignment::Center, saved)
    }

    pub fn preview_alignment(
        editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
        alignment: ParagraphAlignment, saved: Option<&DocumentMacro>,
    ) -> Result<Self, ReplayError> {
        if !matches!(alignment, ParagraphAlignment::Left | ParagraphAlignment::Center | ParagraphAlignment::Right) {
            return Err(ReplayError::ChangedCellCenter);
        }
        let change = CellCenterChange::capture(editor, version, cell, format)?;
        if !change.valid_for(alignment) {
            return Err(ReplayError::ChangedCellCenter);
        }
        let proposal = Self { identity: editor.host_identity(), version, change, alignment };
        if saved.is_some_and(|saved| saved != &proposal.recording()) {
            return Err(ReplayError::ChangedCellCenter);
        }
        Ok(proposal)
    }

    fn recording(&self) -> DocumentMacro {
        let command = if self.alignment == ParagraphAlignment::Center {
            Command::CenterTableCell(self.change.clone())
        } else {
            Command::AlignTableCell(CellSideAlignmentChange { source: self.change.clone(), alignment: self.alignment })
        };
        DocumentMacro { variables: BTreeMap::new(), commands: vec![command] }
    }

    #[cfg(windows)]
    pub(super) fn review_text(&self, text: &str) -> (String, String) {
        let cell = self.change.target;
        let describe = |alignment| {
            let label = match alignment {
                ParagraphAlignment::Left => "왼쪽",
                ParagraphAlignment::Center => "가운데",
                ParagraphAlignment::Right => "오른쪽",
                ParagraphAlignment::Justify => "양쪽",
                ParagraphAlignment::Distribute => "배분",
                ParagraphAlignment::Split => "나눔",
            };
            format!("구역 {} · 문단 {} · 2행 × 2열 표 {} · 셀 {}행 {}열\n가로 정렬 {label}\n{text}",
                cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
                u32::from(cell.row) + 1, u32::from(cell.column) + 1)
        };
        (describe(self.change.before), describe(self.alignment))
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
            let recipe = self.recording();
            editor.align_table_cell_with_recording(version, cell, self.alignment, || publish(&recipe))
        } else {
            editor.set_cell_alignment(version, cell, self.alignment).map(Ok)
        };
        changed.map_err(document_error).map_err(ReplayError::Recipe)
    }
}

#[cfg(windows)]
impl DocumentMacro {
    pub(super) fn preview_recorded_cell_alignment(
        &self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<CellAlignmentProposal, ReplayError> {
        let alignment = match self.commands.as_slice() {
            [Command::CenterTableCell(_)] => ParagraphAlignment::Center,
            [Command::AlignTableCell(change)] => change.alignment,
            _ => return Err(ReplayError::ChangedCellCenter),
        };
        CellAlignmentProposal::preview_alignment(editor, version, cell, format, alignment, Some(self))
    }
}

#[cfg(all(test, windows))]
#[test]
fn n038_cell_center_recording_replays_only_the_reviewed_cell_in_both_formats() {
    use super::CellCenterProposal;
    use crate::{
        CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition, macro_store::MacroStore, open,
        workspaces::{WorkspaceCommand, WorkspaceStore},
    };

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
    let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "셀 정렬 교환" }).unwrap();
    let workspace = workspaces.state().active_workspace().unwrap();
    let receiver_path = scratch.path().join("receiver");
    std::fs::create_dir(&receiver_path).unwrap();
    let sender = MacroStore::open(scratch.path()).unwrap();
    let receiver = MacroStore::open(&receiver_path).unwrap();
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
        let fingerprint: [u8; 32] = Sha256::digest(editor.encode_document(current, format).unwrap()).into();
        let legacy_shape = serde_json::json!({"variables": {}, "commands": [{
            "kind": "center_table_cell", "target": target, "hwpx": format == DocumentFormat::Hwpx,
            "fingerprint": fingerprint, "before": before,
        }]});
        let mut serialized = None;
        let edited = preview(&editor).apply_confirmed(&mut editor, current, target, format, Some(|recipe: &DocumentMacro| {
            assert_eq!(recipe.recording_schema(), 31);
            assert_eq!(serde_json::to_value(recipe).unwrap(), legacy_shape);
            serialized = Some(serde_json::to_vec(recipe).unwrap());
            Ok::<(), ()>(())
        })).unwrap().unwrap();
        let recipe: DocumentMacro = serde_json::from_slice(&serialized.unwrap()).unwrap();
        assert_eq!(editor.cell_alignment(edited, target), Ok(ParagraphAlignment::Center));
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.cell_alignment(undone, target), Ok(before));
        assert!(editor.undo(undone).is_err());

        let exchange = |suffix, recipe: &DocumentMacro, label| {
            let name = format!("{extension}-{suffix}");
            let json = scratch.path().join(format!("{name}.json"));
            sender.save_recording(workspace, &name, recipe).unwrap();
            let definition = receiver.save(workspace, &name, "전", "후").unwrap();
            sender.export_manual_recording(workspace, &name, recipe, &json).unwrap();
            let reviewed = MacroStore::preview_manual_import(&json, workspace).unwrap();
            assert_eq!(reviewed.label(), label);
            receiver.import_manual_recording_for_reviewed_definition(&json, workspace, &reviewed, &definition).unwrap();
            let loaded = receiver.load_recording(workspace, &name).unwrap().unwrap();
            assert_eq!(&loaded, recipe);
            loaded
        };
        let recipe = exchange("center", &recipe, "표 셀 가운데 정렬");

        let mut aligned = open();
        for (alignment, suffix, label) in [
            (ParagraphAlignment::Left, "left", "표 셀 왼쪽 정렬"),
            (ParagraphAlignment::Right, "right", "표 셀 오른쪽 정렬"),
        ] {
            let current = aligned.open_document(&bytes).unwrap();
            let version = if before == alignment {
                aligned.set_cell_alignment(current, target, ParagraphAlignment::Center).unwrap()
            } else {
                current
            };
            let input = aligned.encode_document(version, format).unwrap();
            let version = aligned.open_document(&input).unwrap();
            let mut side = None;
            let proposal = CellAlignmentProposal::preview_alignment(&aligned, version, target, format, alignment, None).unwrap();
            let changed = proposal.apply_confirmed(&mut aligned, version, target, format, Some(|recipe: &DocumentMacro| {
                side = Some(recipe.clone());
                Ok::<(), ()>(())
            })).unwrap().unwrap();
            assert_eq!(aligned.cell_alignment(changed, target), Ok(alignment));
            let loaded = exchange(suffix, &side.unwrap(), label);
            let prior = aligned.open_document(&input).unwrap();
            assert!(loaded.preview_recorded_cell_alignment(&aligned, prior, neighbor, format).is_err());
            let reviewed = loaded.preview_recorded_cell_alignment(&aligned, prior, target, format).unwrap();
            let replayed = reviewed.apply_confirmed(&mut aligned, prior, target, format,
                None::<fn(&DocumentMacro) -> Result<(), ()>>).unwrap().unwrap();
            assert_eq!(aligned.cell_alignment(replayed, target), Ok(alignment));
            assert_eq!(aligned.cell_alignment(replayed, neighbor), Ok(unchanged));
        }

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

#[cfg(all(test, windows))]
#[test]
fn n038_cell_side_alignment_records_exact_before_and_target_in_both_formats() {
    use crate::{CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition, open};

    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let table = editor.insert_table_with_width(blank, TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 },
        2, 2, PageLength(24000)).unwrap();
    let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
    let neighbor = CellParagraph { column: 1, ..cell };
    let mut seed = table.version;
    for (paragraph, replacement) in [(cell, "한🙂"), (neighbor, "이웃")] {
        seed = editor.replace_cell_text(ReplaceCellText {
            version: seed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    seed = editor.set_cell_alignment(seed, cell, ParagraphAlignment::Center).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = editor.encode_document(seed, format).unwrap();
        for (tag, target, opposite) in [("left", ParagraphAlignment::Left, ParagraphAlignment::Right),
            ("right", ParagraphAlignment::Right, ParagraphAlignment::Left)] {
            let source = scratch.path().join(format!("{tag}-source.{ext}"));
            let replay_source = scratch.path().join(format!("{tag}-replay.{ext}"));
            for path in [&source, &replay_source] { std::fs::write(path, &bytes).unwrap(); }

            let mut record = open();
            let current = record.open_file(source.clone()).unwrap();
            let before_neighbor = record.cell_alignment(current, neighbor).unwrap();
            let preview = |record: &Jueony| CellAlignmentProposal::preview_alignment(record, current, cell, format, target, None).unwrap();
            let refused = preview(&record)
                .apply_confirmed(&mut record, current, cell, format, Some(|_: &DocumentMacro| Err("locked"))).unwrap();
            assert_eq!(refused, Err("locked"));
            assert_eq!(record.cell_alignment(current, cell), Ok(ParagraphAlignment::Center));
            assert!(record.undo(current).is_err());
            let mut stored = None;
            let edited = preview(&record).apply_confirmed(&mut record, current, cell, format, Some(|recipe: &DocumentMacro| {
                assert_eq!(recipe.recording_schema(), 32);
                assert!(recipe.is_valid_recording());
                let [Command::AlignTableCell(change)] = recipe.commands.as_slice() else { panic!("explicit direction") };
                assert_eq!(change.source.before, ParagraphAlignment::Center);
                assert_eq!(change.alignment, target);
                stored = Some(serde_json::to_vec(recipe).unwrap());
                Ok::<(), ()>(())
            })).unwrap().unwrap();
            assert_eq!(record.cell_alignment(edited, cell), Ok(target));
            let undone = record.undo(edited).unwrap();
            assert_eq!(record.cell_alignment(undone, cell), Ok(ParagraphAlignment::Center));
            assert!(record.undo(undone).is_err());

            let stored = stored.unwrap();
            let recipe: DocumentMacro = serde_json::from_slice(&stored).unwrap();
            assert_eq!(serde_json::to_vec(&recipe).unwrap(), stored);
            let mut tampered: serde_json::Value = serde_json::from_slice(&stored).unwrap();
            tampered["commands"][0]["alignment"] = serde_json::json!("center");
            let invalid: DocumentMacro = serde_json::from_value(tampered).unwrap();
            assert!(!invalid.is_valid_recording());
            let mut replay = open();
            let current = replay.open_file(replay_source.clone()).unwrap();
            assert!(CellAlignmentProposal::preview_alignment(&replay, current, cell, format, opposite, Some(&recipe)).is_err());
            assert!(CellAlignmentProposal::preview_alignment(&replay, current, neighbor, format, target, Some(&recipe)).is_err());
            let stale = CellAlignmentProposal::preview_alignment(&replay, current, cell, format, target, Some(&recipe)).unwrap();
            let changed_nearby = replay.set_cell_alignment(current, cell, opposite).unwrap();
            let no_publish = None::<fn(&DocumentMacro) -> Result<(), ()>>;
            assert!(stale.apply_confirmed(&mut replay, changed_nearby, cell, format, no_publish).is_err());
            assert!(CellAlignmentProposal::preview_alignment(&replay, changed_nearby, cell, format, target, Some(&recipe)).is_err());
            let reverted = replay.undo(changed_nearby).unwrap();
            let approved = CellAlignmentProposal::preview_alignment(&replay, reverted, cell, format, target, Some(&recipe)).unwrap();
            let applied = approved.apply_confirmed(&mut replay, reverted, cell, format, no_publish).unwrap().unwrap();
            let copy = scratch.path().join(format!("{tag}-confirmed.{ext}"));
            replay.save_new_file(applied, copy.clone()).unwrap();
            let reopened = editor.open_file(copy).unwrap();
            assert_eq!(editor.cell_alignment(reopened, cell), Ok(target));
            assert_eq!(editor.cell_alignment(reopened, neighbor), Ok(before_neighbor));
            assert_eq!(editor.cell_paragraph(reopened, cell), Ok("한🙂"));
            assert_eq!(editor.cell_paragraph(reopened, neighbor), Ok("이웃"));
            let undone = replay.undo(applied).unwrap();
            assert_eq!(replay.cell_alignment(undone, cell), Ok(ParagraphAlignment::Center));
            assert!(replay.undo(undone).is_err());
            for path in [&source, &replay_source] { assert_eq!(std::fs::read(path).unwrap(), bytes); }

            let stale_path = scratch.path().join(format!("{tag}-stale.{ext}"));
            let retired = scratch.path().join(format!("{tag}-previous.{ext}"));
            std::fs::write(&stale_path, &bytes).unwrap();
            let current = replay.open_file(stale_path.clone()).unwrap();
            let approved = CellAlignmentProposal::preview_alignment(&replay, current, cell, format, target, Some(&recipe)).unwrap();
            std::fs::rename(&stale_path, &retired).unwrap();
            std::fs::write(&stale_path, &bytes).unwrap();
            assert_eq!(approved.apply_confirmed(&mut replay, current, cell, format,
                Some(|_: &DocumentMacro| -> Result<(), ()> { panic!("stale source must not publish") })),
                Err(ReplayError::Recipe(crate::macro_recipe::MacroRecipeError::ChangedSource)));
            assert_eq!(replay.cell_alignment(current, cell), Ok(ParagraphAlignment::Center));
            assert!(replay.undo(current).is_err());
            assert_eq!(std::fs::read(stale_path).unwrap(), bytes);
            assert_eq!(std::fs::read(retired).unwrap(), bytes);
        }
    }
}
