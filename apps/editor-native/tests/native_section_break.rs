use jueony_editor_native::{open, DocumentError, DocumentFormat, Paragraph, TextPosition};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

#[test]
fn section_break_has_one_history_entry_and_preserves_an_existing_page_break_in_both_formats() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: "앞🙂뒤",
    }).unwrap();
    let page = fixture.insert_page_break(rhwp_wrap::TextPosition {
        paragraph: first, byte: "앞🙂뒤".len(),
    }).unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: page, bytes: 0..0 },
        replacement: "기존 쪽이웃 구역",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition {
        paragraph: page, byte: "기존 쪽".len(),
    }).unwrap();

    let mut neighbor_setup = fixture.section_page_setup(1).unwrap();
    neighbor_setup.paper_width.0 += 100;
    fixture.set_section_page_setup(1, neighbor_setup).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let target = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph: target, byte: "앞🙂".len() };
    let next = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    for (engine_format, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let input_path = scratch.path().join(format!("split-input.{extension}"));
        let input = fixture.encode(engine_format).unwrap();
        std::fs::write(&input_path, &input).unwrap();
        let version = editor.open_file(input_path.clone()).unwrap();
        let before = editor.encode_document(version, format).unwrap();
        let old_layout = editor.page_layout(version, 0..3).unwrap();
        let section_setup = editor.section_page_setup(version, 0).unwrap();
        let neighbor_setup = editor.section_page_setup(version, 1).unwrap();
        assert_ne!(section_setup, neighbor_setup);
        let invalid = TextPosition { byte: "앞".len() + 1, ..at };
        assert_eq!(editor.insert_section_break(version, invalid), Err(DocumentError::InvalidRange));
        assert_eq!(editor.encode_document(version, format).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let _cancelled = editor.preview_section_break(version, at).unwrap();
        drop(_cancelled);
        assert_eq!(editor.encode_document(version, format).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let review = editor.preview_section_break(version, at).unwrap();
        assert_eq!(editor.apply_section_break(review, version, TextPosition { byte: "앞".len(), ..at }),
            Err(DocumentError::StaleVersion));
        let review = editor.preview_section_break(version, at).unwrap();
        assert_eq!(open().apply_section_break(review, version, at), Err(DocumentError::StaleVersion));

        let target_copy = editor.open_document(&before).unwrap();
        let stale = editor.preview_section_break(target_copy, at).unwrap();
        let start = TextPosition { byte: 0, ..at };
        let revised = editor.paste_body(target_copy, start, start, "!").unwrap().version;
        let revised_bytes = editor.encode_document(revised, format).unwrap();
        assert_eq!(editor.apply_section_break(stale, target_copy, at), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(revised, format).unwrap(), revised_bytes);

        let bookmarked = editor.open_document(&before).unwrap();
        let bookmarked = editor.add_body_bookmark(bookmarked, start, "보호").unwrap().version;

        let table = editor.open_document(&before).unwrap();
        let table = editor.insert_table(table, start, 1, 1).unwrap();
        let note = editor.open_document(&before).unwrap();
        let note = editor.add_body_note(note, start, jueony_editor_native::note_editing::BodyNoteKind::Footnote).unwrap().version;
        // Like Hangul 2024, a section break may split a paragraph that holds a note.
        let note_review = editor.preview_section_break(note, at).unwrap();
        assert_eq!(editor.apply_section_break(note_review, note, at).unwrap().caret, next);
        let columns = editor.open_document(&before).unwrap();
        let columns = editor.set_section_columns(columns, 0, 2, jueony_editor_native::PageLength(1200)).unwrap();
        let head = editor.open_document(&before).unwrap();

        // A bookmark, a table, columns or a break at the paragraph's start: each splits, keeps its
        // content through a reopen, and one undo gives the bytes back.
        for (label, held, at) in [
            ("bookmark", bookmarked, at), ("table", table, at), ("columns", columns, at), ("start", head, start),
        ] {
            let bytes = editor.encode_document(held, format).unwrap();
            let split = editor.insert_section_break(held, at).unwrap();
            assert_eq!(split.caret, next, "{format:?} {label}");
            let wire = editor.encode_document(split.version, format).unwrap();
            let again = editor.open_document(&wire).unwrap();
            let text = editor.paragraph(again, next.paragraph).unwrap().to_owned();
            assert_eq!(text, if label == "start" { "앞🙂뒤" } else { "뒤" }, "{format:?} {label}");
            match label {
                "table" => {
                    let pages = editor.page_layout(again, 0..1).unwrap().total_pages;
                    let cells = |version, pages| -> usize {
                        editor.page_layout(version, 0..pages).unwrap().pages.iter().map(|page| page.table_cells.len()).sum()
                    };
                    assert_eq!(cells(again, pages), 1, "{format:?}");
                }
                "columns" => assert_eq!(
                    editor.section_columns(again, 0), Ok((2, jueony_editor_native::PageLength(1200))), "{format:?}"
                ),
                _ => {}
            }
            let undone = editor.undo(split.version).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), bytes, "{format:?} {label}");
        }
        let review = editor.preview_section_break(version, at).unwrap();
        let edit = editor.apply_section_break(review, version, at).unwrap();
        assert_eq!(edit.caret, next);
        assert_eq!(edit.version.revision, version.revision + 1);
        assert_eq!(editor.insert_section_break(version, at), Err(DocumentError::StaleVersion));
        let edited = editor.encode_document(edit.version, format).unwrap();
        let undone = editor.undo(edit.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.page_layout(undone, 0..3).unwrap(), old_layout);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), edited);
        assert_eq!(redone.revision, version.revision + 3);

        let path = scratch.path().join(match format {
            DocumentFormat::Hwp => "approved-copy.hwp",
            DocumentFormat::Hwpx => "approved-copy.hwpx",
        });
        editor.save_new_file(redone, path.clone()).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), edited);
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), section_setup);
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), section_setup);
        assert_eq!(editor.section_page_setup(reopened, 2).unwrap(), neighbor_setup);
        assert_eq!(editor.caret_rect(reopened, next).unwrap().page_index, 1);
        let existing = TextPosition { paragraph: Paragraph { section: 1, index: 1 }, byte: 0 };
        assert_eq!(editor.caret_rect(reopened, existing).unwrap().page_index, 2);
        let result = editor.page_layout(reopened, 0..4).unwrap();
        assert_eq!(result.total_pages, 4);
        for (section, index, text) in [(0, 0, "앞🙂"), (1, 0, "뒤"), (1, 1, "기존 쪽"), (2, 0, "이웃 구역")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }), Ok(text));
        }
        assert_eq!(std::fs::read(&input_path).unwrap(), input);
        for (old, new) in [(1, 2), (2, 3)] {
            let mut expected = old_layout.pages[old].clone();
            expected.index = new as u32;
            assert_eq!(result.pages[new], expected);
        }
    }
}


#[test]
fn approved_section_break_applies_reviewed_settings_as_one_edit_in_both_formats() {
    use jueony_editor_native::{PageBorderInclusion, PageLength, PageOrientation, SectionBreakSettings};
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞🙂뒤이웃",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: "앞🙂뒤".len() }).unwrap();
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let original = editor.section_page_setup(source, 0).unwrap();
        let border = editor.section_page_border_policy(source, 0).unwrap();
        let old_layout = editor.page_layout(source, 0..2).unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "앞🙂".len() };
        let mut paper = original;
        paper.orientation = PageOrientation::Landscape;
        paper.margins.top = PageLength(original.margins.top.0 + 700);
        let inclusion = PageBorderInclusion { header: !border.both.header, footer: !border.both.footer };
        let settings = SectionBreakSettings { paper: Some(paper), border_inclusion: Some(inclusion) };
        let mut invalid = paper;
        invalid.paper_width = PageLength(1);
        assert!(matches!(editor.preview_section_break_with_settings(source, at, format,
            SectionBreakSettings { paper: Some(invalid), ..settings }), Err(DocumentError::InvalidPageGeometry)));
        let cancelled = editor.preview_section_break_with_settings(source, at, format, settings).unwrap();
        assert_eq!(cancelled.settings(), settings);
        drop(cancelled);
        assert_eq!(editor.encode_document(source, format).unwrap(), before);
        assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
        let stale = editor.preview_section_break_with_settings(source, at, format, settings).unwrap();
        assert_eq!(editor.apply_section_break(stale, source, TextPosition { byte: "앞".len(), ..at }), Err(DocumentError::StaleVersion));

        let approval = editor.preview_section_break_with_settings(source, at, format, settings).unwrap();
        let edited = editor.apply_section_break(approval, source, at).unwrap();
        assert_eq!(edited.version.revision, source.revision + 1);
        assert_eq!(edited.caret, TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 });
        let saved = editor.encode_document(edited.version, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(original));
        assert_eq!(editor.section_page_setup(reopened, 1), Ok(paper));
        assert_eq!(editor.section_page_setup(reopened, 2), Ok(original));
        assert_eq!(editor.section_page_border_policy(reopened, 0), Ok(border));
        assert_eq!(editor.section_page_border_policy(reopened, 2), Ok(border));
        assert_eq!(editor.section_page_border_policy(reopened, 1), Ok(jueony_editor_native::SectionPageBorderPolicy {
            both: inclusion, odd: inclusion, even: inclusion, ..border
        }));
        assert_eq!(editor.paragraph(reopened, at.paragraph), Ok("앞🙂"));
        assert_eq!(editor.paragraph(reopened, edited.caret.paragraph), Ok("뒤"));
        let mut neighbor = old_layout.pages[1].clone();
        neighbor.index = 2;
        assert_eq!(editor.page_layout(reopened, 0..3).unwrap().pages[2], neighbor);
        let undone = editor.undo(edited.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
        println!("{format:?}: configured split and one-step Undo/Redo passed");
    }
}

#[cfg(windows)]
#[test]
fn g088_middle_section_paper_recording_preserves_both_neighbors() {
    use jueony_editor_native::{
        PageLength, macro_replay::{ReplayError, SectionPageSetupProposal},
        macro_store::MacroStore, workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
    };

    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let middle = BodyParagraph { section: 1, paragraph: 0 };
    let lines = ["앞 구역 🙂", "가운데 구역", "뒤 구역"];
    let text = lines.concat();
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: &text,
    }).unwrap();
    for (paragraph, text) in [(first, lines[0]), (middle, lines[1])] {
        fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph, byte: text.len() }).unwrap();
    }
    let mut last_paper = fixture.section_page_setup(2).unwrap();
    last_paper.margins.right.0 += 300;
    fixture.set_section_page_setup(2, last_paper).unwrap();

    for (wire, format, ext) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(dir.path()).unwrap();
        let mut create = |name| {
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
                else { panic!("create workspace") };
            workspace
        };
        let workspace = create("중간 구역 업무");
        let other = create("도움 합성 업무");
        let store = MacroStore::open(dir.path()).unwrap();
        let definition = store.save(workspace, "구역 용지", "전", "후").unwrap();
        store.save(other, definition.name(), "별도 전", "별도 후").unwrap();

        let source = dir.path().join(format!("source.{ext}"));
        let twin = dir.path().join(format!("twin.{ext}"));
        let bytes = fixture.encode(wire).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        std::fs::write(&twin, &bytes).unwrap();
        let mut editor = open();
        let original = editor.open_file(source.clone()).unwrap();
        let original_bytes = editor.encode_document(original, format).unwrap();
        let original_pages = editor.page_layout(original, 0..3).unwrap();
        assert_eq!(original_pages.total_pages, 3);
        let before = [0, 1, 2].map(|index| editor.section_page_setup(original, index).unwrap());
        assert_eq!(before[0], before[1]);
        assert_ne!(before[1], before[2]);
        let mut after = before[1];
        after.margins.left = PageLength(after.margins.left.0 + 700);

        let proposed = SectionPageSetupProposal::preview(&editor, original, 1, after).unwrap();
        assert_eq!(proposed.review().section, 1);
        assert_eq!(proposed.approve().record(&mut editor, original, |_| Err("게시 실패")), Ok(Err("게시 실패")));
        assert!(store.load_recording(workspace, definition.name()).unwrap().is_none());
        assert_eq!(editor.encode_document(original, format).unwrap(), original_bytes);
        assert_eq!(editor.undo(original), Err(DocumentError::HistoryUnavailable));

        let approved = SectionPageSetupProposal::preview(&editor, original, 1, after).unwrap().approve();
        let changed = approved.record(&mut editor, original, |recipe| {
            store.save_reviewed_recording(&definition, None, recipe)
        }).unwrap().unwrap();
        assert_eq!(changed.revision, original.revision + 1);
        let path = dir.path().join(format!("macro-definitions-{}.recordings.json", workspace.get()));
        let recording = std::fs::read(&path).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&recording).unwrap();
        assert_eq!(json["schema"], 2);
        assert!(store.load_recording(other, definition.name()).unwrap().is_none());
        let recipe = store.load_recording(workspace, definition.name()).unwrap().unwrap();

        let target = editor.open_file(twin.clone()).unwrap();
        assert!(matches!(recipe.preview_recorded_section(&editor, target, 0), Err(ReplayError::ChangedSectionPageSetup)));
        let stale = recipe.preview_recorded_section(&editor, target, 1).unwrap().approve();
        let replay = recipe.preview_recorded_section(&editor, target, 1).unwrap().approve();
        let updated = replay.apply(&mut editor, target).unwrap();
        assert_eq!(updated.revision, target.revision + 1);
        assert!(stale.apply(&mut editor, updated).is_err());
        let output = dir.path().join(format!("copy.{ext}"));
        editor.save_new_file(updated, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let actual = [0, 1, 2].map(|index| editor.section_page_setup(reopened, index).unwrap());
        assert_eq!(actual, [before[0], after, before[2]]);
        let after_pages = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(after_pages.total_pages, 3);
        for neighbor in [0, 2] {
            assert_eq!(after_pages.pages[neighbor], original_pages.pages[neighbor]);
        }
        for (section, text) in lines.into_iter().enumerate() {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index: 0 }), Ok(text));
        }
        let undo = editor.undo(updated).unwrap();
        assert_eq!(editor.encode_document(undo, format).unwrap(), original_bytes);
        assert_eq!(editor.undo(undo), Err(DocumentError::HistoryUnavailable));
        let mut remap = open();
        let version = remap.open_file(twin.clone()).unwrap();
        assert!(matches!(recipe.preview_section_paper_at_selected_section(&remap, version, 2),
            Err(ReplayError::ChangedSectionPageSetup)));
        let (recorded, selected) = recipe.preview_section_paper_at_selected_section(&remap, version, 0).unwrap();
        assert_eq!((recorded, selected.review().section), (1, 0));
        let applied = selected.approve().apply(&mut remap, version).unwrap();
        let bytes_after = remap.encode_document(applied, format).unwrap();
        let reopened = remap.open_document(&bytes_after).unwrap();
        let new_setup = [0, 1, 2].map(|index| remap.section_page_setup(reopened, index).unwrap());
        assert_eq!(new_setup, [after, before[1], before[2]]);
        let remapped_pages = remap.page_layout(reopened, 0..3).unwrap();
        assert_eq!(remapped_pages.total_pages, 3);
        for neighbor in [1, 2] {
            assert_eq!(remapped_pages.pages[neighbor], original_pages.pages[neighbor]);
        }
        let undone = remap.undo(applied).unwrap();
        assert_eq!(remap.encode_document(undone, format).unwrap(), original_bytes);
        assert_eq!(std::fs::read(twin).unwrap(), bytes);
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        assert_eq!(std::fs::read(path).unwrap(), recording);
    }
}
