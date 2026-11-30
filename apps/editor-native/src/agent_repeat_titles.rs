use jueony_editor_native::{CellParagraph, CellTextPosition, DocumentFormat, DocumentVersion, Jueony, TablePageBreak, TablePagination};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct RepeatTitlesContext {
    pub(crate) tab: u64,
    pub(crate) version: DocumentVersion,
    pub(crate) page: u32,
    pub(crate) cell: CellParagraph,
    pub(crate) byte: u32,
    pub(crate) format: DocumentFormat,
}

pub(crate) struct RepeatTitlesTarget {
    seal: SplitPrimaryTarget,
    context: RepeatTitlesContext,
    before: TablePagination,
    assignment: Option<TablePagination>,
}

pub(crate) struct RepeatTitlesReview(RepeatTitlesTarget);
pub(crate) struct ApprovedRepeatTitles(RepeatTitlesTarget);

impl RepeatTitlesTarget {
    pub(crate) fn capture(editor: &Jueony, context: RepeatTitlesContext) -> Result<Self, AgentEditError> {
        Self::capture_target(editor, context, None)
    }

    pub(crate) fn capture_assignment(
        editor: &Jueony, context: RepeatTitlesContext, after: TablePagination,
    ) -> Result<Self, AgentEditError> {
        let target = Self::capture_target(editor, context, Some(after))?;
        target.preflight(editor, context)?;
        Ok(target)
    }

    pub(crate) fn is_assignment(&self) -> bool { self.assignment.is_some() }

    fn capture_target(editor: &Jueony, context: RepeatTitlesContext, assignment: Option<TablePagination>) -> Result<Self, AgentEditError> {
        let RepeatTitlesContext { version, page, cell, format, .. } = context;
        let before = editor.table_pagination(version, cell.table).map_err(document_error)?;
        if (assignment.is_none() && (before.page_break != TablePageBreak::Row || !matches!(before.header_rows, 1 | 2)))
            || editor.cell_caret_rect(version, CellTextPosition { paragraph: cell, byte: context.byte as usize })
                .ok().is_none_or(|caret| caret.page_index != page)
        {
            return Err(AgentEditError::ProtectedRange);
        }
        let layout = editor.page_layout(version, 0..page.saturating_add(1)).map_err(document_error)?;
        let origin = layout.pages.iter().find(|p| {
            p.table_cells.iter().any(|region| region.table == cell.table)
        }).ok_or(AgentEditError::ProtectedRange)?;
        if origin.index != page || !origin.table_cells.iter().any(|region| {
            region.table == cell.table && (region.row, region.column) == (cell.row, cell.column)
        }) || origin.merged_cells.iter().any(|region| region.table == cell.table) {
            return Err(AgentEditError::ProtectedRange);
        }
        editor.cell_paragraph(version, cell).map_err(document_error)?;
        if let Some(after) = assignment {
            editor.check_document_edit_policy(version).map_err(document_error)?;
            if after == before || (after.repeat_header && (after.header_rows == 0 || after.page_break != TablePageBreak::Row)) {
                return Err(AgentEditError::InvalidRange);
            }
            editor.verify_table_title_layout(version, cell.table, page).map_err(document_error)?;
        }
        let seal = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        Ok(Self { seal, context, before, assignment })
    }

    pub(crate) fn verify(&self, editor: &Jueony, live: RepeatTitlesContext) -> Result<(), AgentEditError> {
        if self.context != live {
            return Err(AgentEditError::ChangedContext);
        }
        self.seal.verify(editor, live.version, live.page, Some(live.cell), live.format)?;
        if editor.table_pagination(live.version, live.cell.table).map_err(document_error)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        if self.is_assignment() {
            editor.check_document_edit_policy(live.version).map_err(document_error)?;
        }
        Ok(())
    }

    fn after(&self) -> TablePagination {
        self.assignment.unwrap_or(TablePagination { repeat_header: !self.before.repeat_header, ..self.before })
    }

    pub(crate) fn propose(self, editor: &Jueony, live: RepeatTitlesContext)
        -> Result<(RepeatTitlesReview, AgentReviewText), AgentEditError>
    {
        self.verify(editor, live)?;
        if !self.is_assignment() {
            self.preflight(editor, live)?;
        }
        let after = self.after();
        let state = |enabled| if enabled { "반복 켜짐" } else { "반복 꺼짐" };
        let describe = |settings: TablePagination| {
            let mode = match settings.page_break {
                TablePageBreak::None => "나누지 않음",
                TablePageBreak::Cell => "셀 단위 나눔",
                TablePageBreak::Row => "행 단위 나눔",
            };
            format!("연속 제목행 {}개 · {} · {mode}", settings.header_rows, state(settings.repeat_header))
        };
        let text = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열 · {}", u64::from(live.page) + 1,
                u32::from(live.cell.row) + 1, u32::from(live.cell.column) + 1, describe(self.before)),
            after: if self.is_assignment() { describe(after) } else {
                format!("제목행 수와 행 단위 나눔을 유지하고 {}으로 변경합니다.", state(after.repeat_header))
            },
            changed: 1,
        };
        Ok((RepeatTitlesReview(self), text))
    }

    fn preflight(&self, editor: &Jueony, live: RepeatTitlesContext) -> Result<(), AgentEditError> {
        let after = self.after();
        let table = live.cell.table;
        // The pagination port checks the full raw table, its section and resources.
        preflight_document(editor, live.version, live.format,
            |copy, version| {
                let edited = copy.set_table_pagination(version, table, after).map_err(document_error)?;
                if self.is_assignment() {
                    copy.verify_table_title_layout(edited, table, live.page).map_err(|_| AgentEditError::PreflightReadback)?;
                }
                Ok(edited)
            },
            |copy, edited, path| copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, reopened, saved| {
                verify_copy(before, version, reopened, saved)?;
                if before.table_pagination(version, table).map_err(document_error)?
                    != reopened.table_pagination(saved, table).map_err(document_error)?
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                if self.is_assignment() {
                    reopened.verify_table_title_layout(saved, table, live.page)
                        .map_err(|_| AgentEditError::PreflightReadback)?;
                }
                Ok(())
            },
        )
    }
}

impl RepeatTitlesReview {
    pub(crate) fn approve(self) -> ApprovedRepeatTitles { ApprovedRepeatTitles(self.0) }

    /// Each title row and page break setting of the table that changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        let target = &self.0;
        let (before, after) = (target.before, target.after());
        let location = format!("{}쪽 · {}행 {}열", u64::from(target.context.page) + 1,
            u32::from(target.context.cell.row) + 1, u32::from(target.context.cell.column) + 1);
        let repeat = |enabled| format!("제목 반복 {}", if enabled { "켜짐" } else { "꺼짐" });
        let page_break = |mode: TablePageBreak| format!("쪽 나눔 {}", match mode {
            TablePageBreak::None => "나누지 않음",
            TablePageBreak::Cell => "셀 단위",
            TablePageBreak::Row => "행 단위",
        });
        [
            (before.header_rows != after.header_rows)
                .then(|| (format!("제목행 {}개", before.header_rows), format!("제목행 {}개", after.header_rows))),
            (before.repeat_header != after.repeat_header)
                .then(|| (repeat(before.repeat_header), repeat(after.repeat_header))),
            (before.page_break != after.page_break)
                .then(|| (page_break(before.page_break), page_break(after.page_break))),
        ].into_iter().flatten()
            .map(|(old, new)| StructureUnit::replace(StructureKind::Table, &location, &old, &new))
            .collect()
    }
}

impl ApprovedRepeatTitles {
    pub(crate) fn is_assignment(&self) -> bool { self.0.is_assignment() }

    pub(crate) fn apply(self, editor: &mut Jueony, live: RepeatTitlesContext) -> Result<DocumentVersion, AgentEditError> {
        self.0.verify(editor, live)?;
        editor.set_table_pagination(live.version, live.cell.table, self.0.after()).map_err(document_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentError, Paragraph, open};

    #[test]
    fn a006_repeat_only_approval_preserves_title_owners_and_body() {
        check_repeat_transition(true, &[(DocumentFormat::Hwp, "hwp", 1), (DocumentFormat::Hwpx, "hwpx", 2)]);
    }

    #[test]
    fn a006_enable_repeat_preserves_original_rows_and_page_order() {
        check_repeat_transition(false, &[
            (DocumentFormat::Hwp, "hwp", 1), (DocumentFormat::Hwp, "hwp", 2),
            (DocumentFormat::Hwpx, "hwpx", 1), (DocumentFormat::Hwpx, "hwpx", 2),
        ]);
    }

    fn check_repeat_transition(initially_enabled: bool, cases: &[(DocumentFormat, &str, u16)]) {
        use rhwp_wrap as wrap;

        let mut fixture = wrap::new_document(wrap::NewDocument::default()).unwrap();
        let first = wrap::BodyParagraph { section: 0, paragraph: 0 };
        let start = wrap::TextPosition { paragraph: first, byte: 0 };
        for _ in 0..35 {
            fixture.apply(wrap::DocumentEdit::SplitParagraph { at: start }).unwrap();
            fixture.apply(wrap::DocumentEdit::ReplaceText {
                range: wrap::TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문",
            }).unwrap();
        }
        // Insert exactly as in the G043 row-break fixture, after the last body line.
        let bottom = wrap::BodyParagraph { section: 0, paragraph: 35 };
        fixture.apply(wrap::DocumentEdit::ReplaceText {
            range: wrap::TextRange { paragraph: bottom, bytes: 0..0 }, replacement: "본문",
        }).unwrap();
        fixture.apply(wrap::DocumentEdit::InsertTable {
            at: wrap::TextPosition { paragraph: bottom, byte: "본문".len() }, rows: 12, columns: 2,
        }).unwrap();
        let address = wrap::BodyParagraph { section: 0, paragraph: 36 };
        let table = fixture.tables_in_paragraph(address).unwrap()[0];
        for (row, word) in [(0, "첫제목"), (1, "둘째제목"), (11, "마지막자료")] {
            fixture.replace_cell_text(wrap::CellTextRange {
                paragraph: wrap::CellParagraph { table, row, column: 0, paragraph: 0 }, bytes: 0..0,
            }, word).unwrap();
        }
        let fixture = fixture.encode(wrap::DocumentFormat::Hwpx).unwrap();
        let mut editor = open();
        let seed = editor.open_document(&fixture).unwrap();
        let table = editor.tables(seed, Paragraph { section: 0, index: 36 }).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let merged = editor.open_document(include_bytes!("../tests/fixtures/split-merged-heading.hwpx")).unwrap();
        let merged_table = editor.tables(merged, Paragraph { section: 0, index: 36 }).unwrap()[0];
        assert!(RepeatTitlesTarget::capture(&editor, RepeatTitlesContext {
            tab: 1, version: merged, page: 0, byte: 0, format: DocumentFormat::Hwpx,
            cell: CellParagraph { table: merged_table, row: 0, column: 0, paragraph: 0 },
        }).is_err());
        let scratch = tempfile::tempdir().unwrap();
        for &(format, ext, titles) in cases {
            let before = TablePagination { page_break: TablePageBreak::Row, header_rows: titles, repeat_header: initially_enabled };
            let seeded = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
            let seeded = editor.set_table_pagination(seeded, table, before).unwrap();
            let bytes = editor.encode_document(seeded, format).unwrap();
            let input = scratch.path().join(format!("source-{titles}.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            let version = editor.open_file(input.clone()).unwrap();
            let context = RepeatTitlesContext { tab: 1, version, page: 0, byte: 0, cell, format };
            if !initially_enabled {
                for settings in [
                    TablePagination { page_break: TablePageBreak::Cell, ..before },
                    TablePagination { header_rows: 3, ..before },
                ] {
                    let candidate = editor.open_document(&bytes).unwrap();
                    let candidate = editor.set_table_pagination(candidate, table, settings).unwrap();
                    assert!(matches!(RepeatTitlesTarget::capture(&editor, RepeatTitlesContext { version: candidate, ..context }),
                        Err(AgentEditError::ProtectedRange)));
                }
            }
            let seen = editor.page_layout(version, 0..2).unwrap();
            assert_eq!(seen.total_pages, 2);
            assert_eq!(seen.pages[1].text.iter().any(|run| run.text == "첫제목"), initially_enabled);
            assert!(RepeatTitlesTarget::capture(&editor, RepeatTitlesContext { page: 1, ..context }).is_err());
            let propose = |editor: &Jueony| RepeatTitlesTarget::capture(editor, context).unwrap()
                .propose(editor, context).unwrap().0;
            drop(propose(&editor));
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(propose(&editor).approve().apply(&mut editor, RepeatTitlesContext { tab: 2, ..context }),
                Err(AgentEditError::ChangedContext));
            let stale = propose(&editor).approve();
            let changed = propose(&editor).approve().apply(&mut editor, context).unwrap();
            assert_eq!(changed.revision, version.revision + 1);
            assert_eq!(stale.apply(&mut editor, RepeatTitlesContext { version: changed, ..context }),
                Err(AgentEditError::ChangedContext));

            let output = scratch.path().join(format!("copy-{titles}.{ext}"));
            editor.save_new_file(changed, output.clone()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(output).unwrap();
            assert_eq!(reader.table_pagination(saved, table), Ok(TablePagination { repeat_header: !initially_enabled, ..before }));
            let after = reader.page_layout(saved, 0..2).unwrap();
            assert_eq!(after.total_pages, 2);
            assert!(after.pages[0].text.iter().any(|run| run.text == "첫제목"));
            assert_eq!(after.pages[1].text.iter().filter(|run| run.text == "첫제목").count(), usize::from(!initially_enabled));
            assert_eq!(after.pages[1].text.iter().filter(|run| run.text == "둘째제목").count(), usize::from(!initially_enabled && titles == 2));
            let body_order = |pages: &[jueony_editor_native::DocumentPage]| {
                pages.iter().flat_map(|page| &page.text)
                    .filter(|run| run.text != "첫제목" && run.text != "둘째제목")
                    .map(|run| run.text.clone()).collect::<Vec<_>>()
            };
            assert_eq!(body_order(&seen.pages), body_order(&after.pages));
            assert_eq!(after.pages[0], seen.pages[0]);
            let source = reader.open_document(&bytes).unwrap();
            for row in 0..12 {
                for column in 0..2 {
                    let addr = CellParagraph { row, column, ..cell };
                    assert_eq!(reader.cell_paragraph(saved, addr), reader.cell_paragraph(source, addr));
                    assert!(reader.cell_paragraph(saved, addr).is_ok());
                }
            }
            assert_eq!(reader.cell_paragraph(saved, CellParagraph { row: 12, ..cell }), Err(DocumentError::InvalidRange));
            assert_eq!(reader.cell_paragraph(saved, CellParagraph { row: 11, ..cell }), Ok("마지막자료"));
            let undone = editor.undo(changed).unwrap();
            assert_eq!(editor.table_pagination(undone, table), Ok(before));
            assert_eq!(editor.page_layout(undone, 0..2).unwrap(), seen);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }
}
