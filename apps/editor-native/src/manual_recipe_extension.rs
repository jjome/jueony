//! NR-23 G088·N038: masked AI plan steps for the section, page, master-page,
//! table and object recipes. The model receives only the command name and the
//! slot number. The recorded values stay in the local recipe, and every step
//! is reviewed again on the current document before it is applied.
use super::*;

pub(super) fn owns(step: Step) -> bool {
    matches!(step,
        Step::SetSectionPageBorder { .. } | Step::SetSectionParityBackground { .. } | Step::CreateMasterLine { .. }
        | Step::SetCellFill { .. } | Step::SetCellPadding { .. } | Step::SetCellSize { .. }
        | Step::SetTableMargins { .. } | Step::ReplaceObjectText { .. })
        || round_two(step)
}

impl ApprovedManualReplay {
    /// The body caret after a replayed section split or merge. `None` keeps the caller's refresh.
    pub fn structure_caret(&self) -> Option<crate::TextPosition> {
        if !matches!(self.0.plan.steps[0], Step::InsertSectionBreak { .. } | Step::MergeSections { .. }) {
            return None;
        }
        self.0.recipe.structure_caret_after()
    }
}

/// 2차 명령: 기록된 대상(문단·구역·캐럿·표)에서만 재생한다.
fn round_two(step: Step) -> bool {
    matches!(step,
        Step::SetPageNumberPosition { .. } | Step::SetPageHide { .. } | Step::SetSectionGradient { .. }
        | Step::SetSectionPngBackground { .. } | Step::InsertSectionBreak { .. } | Step::MergeSections { .. }
        | Step::EditTableSpan { .. } | Step::ReplaceNestedCellText { .. } | Step::ReplaceEquationScript { .. }
        | Step::EditNestedTableSpan { .. } | Step::SetRectangleFill { .. }
        | Step::ResizeInlinePicture { .. })
}

fn round_two_step(command: &Command, target: &ManualTarget, slot: u8) -> Option<Step> {
    Some(match (command, target) {
        (Command::SetPageNumberPosition(_), ManualTarget::Alignment(_)) => Step::SetPageNumberPosition { slot },
        (Command::SetPageHide(_), ManualTarget::SectionPaper(_)) => Step::SetPageHide { slot },
        (Command::SetSectionGradient(_), ManualTarget::SectionPaper(_)) => Step::SetSectionGradient { slot },
        (Command::SetSectionPngBackground(_), ManualTarget::SectionPaper(_)) => Step::SetSectionPngBackground { slot },
        (Command::InsertSectionBreak(_), ManualTarget::MasterLine(_)) => Step::InsertSectionBreak { slot },
        (Command::MergeSections(_), ManualTarget::SectionPaper(_)) => Step::MergeSections { slot },
        (Command::EditTableSpan(_), ManualTarget::Table(_)) => Step::EditTableSpan { slot },
        (Command::ReplaceNestedCellText(_), ManualTarget::Alignment(_)) => Step::ReplaceNestedCellText { slot },
        (Command::ReplaceEquationScript(_), ManualTarget::Alignment(_)) => Step::ReplaceEquationScript { slot },
        (Command::EditNestedTableSpan(_), ManualTarget::Alignment(_)) => Step::EditNestedTableSpan { slot },
        (Command::SetRectangleFill(_), ManualTarget::Alignment(_)) => Step::SetRectangleFill { slot },
        (Command::ResizeInlinePicture(_), ManualTarget::Alignment(_)) => Step::ResizeInlinePicture { slot },
        _ => return None,
    })
}

fn same_target(recorded: RecordedTarget, target: &ManualTarget) -> bool {
    match (recorded, target) {
        (RecordedTarget::Paragraph(paragraph), ManualTarget::Alignment(current)) => paragraph == *current,
        (RecordedTarget::Section(section), ManualTarget::SectionPaper(current)) => section == *current,
        (RecordedTarget::Position(at), ManualTarget::MasterLine(current)) => at == *current,
        (RecordedTarget::Table(table), ManualTarget::Table(cell)) => table == cell.table,
        _ => false,
    }
}

/// Maps a stored recipe to its plan step when the current target can receive it.
///
/// Section recipes use the current section, a new master-page line uses the
/// caret's section, cell commands use the selected cell, and an object text
/// command uses the body paragraph that anchors the recorded object.
pub(super) fn step(recipe: &DocumentMacro, target: &ManualTarget, slot: u8) -> Option<Step> {
    Some(match (recipe.commands.as_slice(), target) {
        ([Command::SetSectionPageBorder(_)], ManualTarget::SectionPaper(_)) => Step::SetSectionPageBorder { slot },
        ([Command::SetSectionParityBackground(_)], ManualTarget::SectionPaper(_)) =>
            Step::SetSectionParityBackground { slot },
        ([Command::CreateMasterLine(_)], ManualTarget::MasterLine(_)) => Step::CreateMasterLine { slot },
        ([Command::SetCellFill(_)], ManualTarget::Table(_)) => Step::SetCellFill { slot },
        ([Command::SetCellPadding(_)], ManualTarget::Table(_)) => Step::SetCellPadding { slot },
        ([Command::SetCellSize(_)], ManualTarget::Table(_)) => Step::SetCellSize { slot },
        ([Command::SetTableMargins(_)], ManualTarget::Table(_)) => Step::SetTableMargins { slot },
        ([Command::ReplaceObjectText(_)], ManualTarget::Alignment(_)) => Step::ReplaceObjectText { slot },
        ([command], target) => return round_two_step(command, target, slot),
        _ => return None,
    })
}

enum Review {
    Border(SectionPageBorderProposal),
    Parity(SectionParityBackgroundProposal),
    Master(MasterLineCreationProposal),
    TableObject(TableObjectProposal),
    Structure(SectionStructureProposal),
    NestedObject(NestedObjectProposal),
}

fn review(
    prepared: &PreparedManualRequest, editor: &Jueony, context: &ManualContext,
) -> Result<Review, ManualModelError> {
    let recipe = &prepared.recipe;
    let (version, format) = (context.version, context.format);
    let proposal = match (prepared.plan.steps[0], &context.target) {
        (Step::SetSectionPageBorder { .. }, ManualTarget::SectionPaper(section)) =>
            recipe.preview_recorded_section_page_border(editor, version, *section).map(Review::Border),
        (Step::SetSectionParityBackground { .. }, ManualTarget::SectionPaper(section)) =>
            recipe.preview_recorded_section_parity_background(editor, version, *section).map(Review::Parity),
        (Step::CreateMasterLine { .. }, ManualTarget::MasterLine(at)) => recipe
            .preview_recorded_master_line_creation(editor, version, at.paragraph.section, format)
            .map(Review::Master),
        (
            Step::SetCellFill { .. } | Step::SetCellPadding { .. } | Step::SetCellSize { .. }
            | Step::SetTableMargins { .. },
            ManualTarget::Table(cell),
        ) => recipe.preview_recorded_table_object(editor, version, format, TableObjectTarget::Cell(*cell))
            .map(Review::TableObject),
        (Step::ReplaceObjectText { .. }, ManualTarget::Alignment(paragraph)) => {
            let (owner, _, _) = recipe.recorded_object_text_target().ok_or(ManualModelError::InvalidPlan)?;
            if owner.anchor != *paragraph {
                return Err(ManualModelError::ChangedContext);
            }
            recipe.preview_recorded_table_object(editor, version, format, TableObjectTarget::Object(owner))
                .map(Review::TableObject)
        }
        (step, target) if round_two(step) => {
            let recorded = recipe.recorded_extension_target().ok_or(ManualModelError::InvalidPlan)?;
            if !same_target(recorded, target) {
                return Err(ManualModelError::ChangedContext);
            }
            if recipe.section_structure_recording_label().is_some() {
                recipe.preview_recorded_section_structure(editor, version, format).map(Review::Structure)
            } else {
                recipe.preview_recorded_nested_object(editor, version, format).map(Review::NestedObject)
            }
        }
        _ => return Err(ManualModelError::InvalidPlan),
    };
    proposal.map_err(ManualModelError::Replay)
}

/// Confirms the stored recipe still matches the reviewed target and the exact document bytes.
pub(super) fn check(
    prepared: &PreparedManualRequest, editor: &Jueony, current: &ManualContext,
) -> Result<(), ManualModelError> {
    review(prepared, editor, current)?;
    if prepared.source_fingerprint != Some(document_fingerprint(editor, current)?) {
        return Err(ManualModelError::ChangedContext);
    }
    Ok(())
}

pub(super) fn review_text(
    prepared: &PreparedManualRequest, editor: &Jueony,
) -> Result<(String, String), ManualModelError> {
    Ok(match review(prepared, editor, &prepared.context)? {
        Review::Border(proposal) => proposal.review_text(),
        Review::Parity(proposal) => proposal.review_text(),
        Review::Master(proposal) => proposal.review_text(),
        Review::TableObject(proposal) => proposal.review_text(),
        Review::Structure(proposal) => proposal.review_text(),
        Review::NestedObject(proposal) => proposal.review_text(),
    })
}

/// Applies the approved step without writing a new workspace recording.
pub(super) fn apply(
    prepared: &PreparedManualRequest, editor: &mut Jueony, current: &ManualContext,
) -> Result<DocumentVersion, ManualModelError> {
    let version = current.version;
    let applied = match review(prepared, editor, current)? {
        Review::Border(proposal) => proposal.approve().apply(editor, version),
        Review::Parity(proposal) => proposal.approve().apply(editor, version),
        Review::Master(proposal) => {
            return proposal.approve()
                .apply(editor, version, None::<fn(&DocumentMacro) -> Result<(), ManualModelError>>)
                .map_err(ManualModelError::Replay)?;
        }
        Review::TableObject(proposal) => proposal.approve().apply(editor, version),
        Review::Structure(proposal) => proposal.approve().apply(editor, version),
        Review::NestedObject(proposal) => proposal.approve().apply(editor, version),
    };
    applied.map_err(ManualModelError::Replay)
}

/// Applies the approved step and publishes its recording in the same edit transaction.
pub(super) fn apply_and_save<P>(
    prepared: &PreparedManualRequest, editor: &mut Jueony, current: &ManualContext,
    publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
) -> Result<Result<DocumentVersion, P>, ManualModelError> {
    let version = current.version;
    let saved = match review(prepared, editor, current)? {
        Review::Border(proposal) => proposal.approve().record(editor, version, publish),
        Review::Parity(proposal) => proposal.approve().record(editor, version, publish),
        Review::Master(proposal) => proposal.approve().apply(editor, version, Some(publish)),
        Review::TableObject(proposal) => proposal.approve().record(editor, version, publish),
        Review::Structure(proposal) => proposal.approve().record(editor, version, publish),
        Review::NestedObject(proposal) => proposal.approve().record(editor, version, publish),
    };
    saved.map_err(ManualModelError::Replay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nr23_recipe_steps_send_only_the_command_and_slot() {
        let steps = [
            (Step::SetSectionPageBorder { slot: 1 }, "set_section_page_border"),
            (Step::SetSectionParityBackground { slot: 1 }, "set_section_parity_background"),
            (Step::CreateMasterLine { slot: 1 }, "create_master_line"),
            (Step::SetCellFill { slot: 1 }, "set_cell_fill"),
            (Step::SetCellPadding { slot: 1 }, "set_cell_padding"),
            (Step::SetCellSize { slot: 1 }, "set_cell_size"),
            (Step::SetTableMargins { slot: 1 }, "set_table_margins"),
            (Step::ReplaceObjectText { slot: 1 }, "replace_object_text"),
            (Step::SetPageNumberPosition { slot: 1 }, "set_page_number_position"),
            (Step::SetPageHide { slot: 1 }, "set_page_hide"),
            (Step::SetSectionGradient { slot: 1 }, "set_section_gradient"),
            (Step::SetSectionPngBackground { slot: 1 }, "set_section_png_background"),
            (Step::InsertSectionBreak { slot: 1 }, "insert_section_break"),
            (Step::MergeSections { slot: 1 }, "merge_sections"),
            (Step::EditTableSpan { slot: 1 }, "edit_table_span"),
            (Step::ReplaceNestedCellText { slot: 1 }, "replace_nested_cell_text"),
            (Step::ReplaceEquationScript { slot: 1 }, "replace_equation_script"),
            (Step::EditNestedTableSpan { slot: 1 }, "edit_nested_table_span"),
            (Step::SetRectangleFill { slot: 1 }, "set_rectangle_fill"),
            (Step::ResizeInlinePicture { slot: 1 }, "resize_inline_picture"),
        ];
        for (step, command) in steps {
            assert!(owns(step), "{command}");
            let wire = serde_json::to_string(&Plan { steps: [step] }).unwrap();
            assert_eq!(wire, format!(r#"{{"steps":[{{"command":"{command}","slot":1}}]}}"#));
            assert!(serde_json::from_str::<Plan>(&wire).ok() == Some(Plan { steps: [step] }), "{command}");
        }
        assert!(!owns(Step::SetCellBold { slot: 1 }));
        assert!(!owns(Step::SetSectionPageSetup { slot: 1 }));
    }

    #[test]
    fn nr23_round_two_steps_run_only_on_their_recorded_target() {
        let paragraph = Paragraph { section: 1, index: 2 };
        let at = crate::TextPosition { paragraph, byte: 3 };
        let table = crate::TableAddress { anchor: paragraph, control: 0 };
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        assert!(same_target(RecordedTarget::Paragraph(paragraph), &ManualTarget::Alignment(paragraph)));
        assert!(!same_target(RecordedTarget::Paragraph(paragraph), &ManualTarget::Alignment(Paragraph { index: 3, ..paragraph })));
        assert!(same_target(RecordedTarget::Section(1), &ManualTarget::SectionPaper(1)));
        assert!(!same_target(RecordedTarget::Section(1), &ManualTarget::SectionPaper(0)));
        assert!(same_target(RecordedTarget::Position(at), &ManualTarget::MasterLine(at)));
        assert!(!same_target(RecordedTarget::Position(at), &ManualTarget::MasterLine(crate::TextPosition { byte: 0, ..at })));
        assert!(same_target(RecordedTarget::Table(table), &ManualTarget::Table(cell)));
        assert!(!same_target(RecordedTarget::Table(table), &ManualTarget::SectionPaper(1)));
    }
}
