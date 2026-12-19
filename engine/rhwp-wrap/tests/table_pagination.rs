use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    DocumentEdit, DocumentFormat, NewDocument, PageRange, TableAddress, TablePageBreak,
    TablePagination, TableStructureError, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> (Document, TableAddress) {
    sample_rows(12)
}

fn sample_rows(rows: u16) -> (Document, TableAddress) {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "본문",
    }).unwrap();
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: FIRST, byte: "본문".len() },
        rows,
        columns: 2,
    }).unwrap();
    let table = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
    for (row, marker) in [(0, "첫제목"), (1, "둘째제목"), (2, "처음데이터"), (rows - 1, "마지막데이터")] {
        let paragraph = CellParagraph { table, row, column: 0, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, marker).unwrap();
    }
    (document, table)
}

#[test]
fn repeated_heading_insertion_only_accepts_the_first_body_boundary() {
    let (mut document, table) = sample_rows(4);
    let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, options).unwrap();
    for format in FORMATS {
        let input = document.encode(format).unwrap();
        let mut copy = open_document(&input).unwrap();
        let before = copy.encode(format).unwrap();
        for index in [0, 1, 3, 4] {
            assert_eq!(copy.insert_table_row(table, index), Err(TableStructureError::UnsupportedContent));
        }
        assert!(copy.encode(format).unwrap() == before, "{format:?}");
        assert_eq!(copy.insert_table_row(table, 2).unwrap().rows, 5, "{format:?}");
        let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.table_pagination(table).unwrap(), options);
        for (row, text) in [(0, "첫제목"), (1, "둘째제목"), (2, ""), (3, "처음데이터"), (4, "마지막데이터")] {
            let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
            assert_eq!(reopened.cell_paragraph_text(cell).unwrap(), text);
        }
        assert_eq!(reopened.layout(PageRange(0..0)).unwrap().total_pages, 1);
    }
}

#[test]
fn repeated_heading_deletion_keeps_a_body_row_and_preserves_the_heading() {
    let (mut document, table) = sample_rows(4);
    let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, options).unwrap();
    for format in FORMATS {
        let mut copy = open_document(&document.encode(format).unwrap()).unwrap();
        let before = copy.encode(format).unwrap();
        for (index, by_row) in [(1, true), (3, true), (0, false)] {
            assert!(!copy.can_delete_table_strip(table, index, by_row));
        }
        assert!(copy.encode(format).unwrap() == before);
        assert_eq!(copy.delete_table_strip(table, 2, true).unwrap(), (3, 2), "{format:?}");
        let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
        assert!(!reopened.can_delete_table_strip(table, 2, true));
        assert_eq!(reopened.table_pagination(table).unwrap(), options);
        assert_eq!(reopened.layout(PageRange(0..0)).unwrap().total_pages, 1);
        for (row, text) in [(0, "첫제목"), (1, "둘째제목"), (2, "마지막데이터")] {
            assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, row, column: 0, paragraph: 0 }).unwrap(), text);
        }
    }
}

#[test]
fn page_modes_and_heading_rows_survive_both_formats() {
    let (mut document, table) = sample();
    // Every row a title leaves nothing to repeat it over; repeating with no title row is kept, as
    // Hangul 2024 makes new tables (12-13).
    let malformed = TablePagination { page_break: TablePageBreak::Row, header_rows: 12, repeat_header: true };
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.set_table_pagination(table, malformed), Err(TableStructureError::UnsupportedContent));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);

    for page_break in [TablePageBreak::Row, TablePageBreak::Cell, TablePageBreak::None] {
        let options = TablePagination { page_break, header_rows: 2, repeat_header: true };
        document.set_table_pagination(table, options).unwrap();
        assert_eq!(document.table_pagination(table).unwrap(), options);
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let table = reopened.tables_in_paragraph(table.anchor).unwrap()[0];
            assert_eq!(reopened.table_pagination(table).unwrap(), options);
            assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, row: 11, column: 0, paragraph: 0 }).unwrap(), "마지막데이터");
        }
    }
}

#[test]
fn page_break_only_preserves_the_loaded_headings_and_rejects_a_merged_table() {
    let (mut document, table) = sample_rows(4);
    let headings = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, headings).unwrap();
    let (mut merged, merged_table) = sample_rows(4);
    merged.merge_table_cells(merged_table, (3, 0), (3, 1)).unwrap();

    for format in FORMATS {
        let mut loaded = open_document(&document.encode(format).unwrap()).unwrap();
        let before = loaded.encode(format).unwrap();
        loaded.set_table_page_break(table, TablePageBreak::Row).unwrap();
        assert_eq!(loaded.encode(format).unwrap(), before, "{format:?}");

        for page_break in [TablePageBreak::Cell, TablePageBreak::None, TablePageBreak::Row] {
            loaded.set_table_page_break(table, page_break).unwrap();
            loaded = open_document(&loaded.encode(format).unwrap()).unwrap();
            assert_eq!(loaded.table_pagination(table).unwrap(), TablePagination { page_break, ..headings });
            for (row, text) in [(0, "첫제목"), (1, "둘째제목"), (2, "처음데이터"), (3, "마지막데이터")] {
                let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
                assert_eq!(loaded.cell_paragraph_text(cell).unwrap(), text);
            }
        }

        let mut unsupported = open_document(&merged.encode(format).unwrap()).unwrap();
        let before = unsupported.encode(format).unwrap();
        assert_eq!(
            unsupported.set_table_page_break(merged_table, TablePageBreak::Row),
            Err(TableStructureError::UnsupportedContent),
        );
        assert_eq!(unsupported.encode(format).unwrap(), before, "{format:?}");
    }
}

#[test]
fn row_break_repeats_both_heading_rows_on_continuation_page() {
    let (mut document, table) = sample();
    let options = TablePagination { page_break: TablePageBreak::Cell, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, options).unwrap();
    document.set_table_page_break(table, TablePageBreak::Row).unwrap();
    move_table_near_page_end(&mut document);
    for format in FORMATS {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let layout = reopened.layout(PageRange(0..2)).unwrap();
        assert_eq!(layout.total_pages, 2);
        for page in &layout.pages {
            assert!(page.text.iter().any(|run| run.text == "첫제목"), "page {}", page.index);
            assert!(page.text.iter().any(|run| run.text == "둘째제목"), "page {}", page.index);
        }
        assert!(layout.pages[0].text.iter().any(|run| run.text == "처음데이터"));
        assert!(layout.pages[1].text.iter().any(|run| run.text == "마지막데이터"));
    }
}

fn move_table_near_page_end(document: &mut Document) {
    for _ in 0..35 {
        document.apply(DocumentEdit::SplitParagraph {
            at: TextPosition { paragraph: FIRST, byte: 0 },
        }).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: "본문",
        }).unwrap();
    }
}

#[test]
fn n007_two_page_last_title_wrong_scope_preserves_both_fragments() {
    let (source, heading) = two_page_empty_title_fixture();
    for format in FORMATS {
        let original = source.encode(format).unwrap();
        let mut opened = open_document(&original).unwrap();
        let before_bytes = opened.encode(format).unwrap();
        let before = opened.layout(PageRange(0..2)).unwrap();
        assert_eq!(before.total_pages, 2, "{format:?}");
        let pages = opened.project_table_cells(PageRange(0..2)).unwrap();
        let table = two_page_fixture_owner(&opened, &pages, heading);
        assert_eq!(opened.table_pagination(table), Ok(heading));
        for column in 0..2 {
            assert_eq!(opened.cell_paragraph_text(CellParagraph { table, row: 1, column, paragraph: 0 }), Ok(""));
        }
        for (page, body) in before.pages.iter().zip(["처음데이터", "마지막데이터"]) {
            assert!(page.text.iter().any(|run| run.text == "첫제목"), "{format:?} page {}", page.index);
            assert!(page.text.iter().any(|run| run.text == body), "{format:?} page {}", page.index);
            assert!(page.merged_cells.is_empty());
        }
        assert_eq!(opened.delete_empty_last_title_row(table, 2), Err(rhwp_wrap::EditDocumentError::UnsupportedContent));
        let wrong_section = TableAddress { anchor: BodyParagraph { section: 1, ..table.anchor }, ..table };
        let wrong_control = TableAddress { control: table.control + 1, ..table };
        assert!(opened.delete_empty_last_title_row(wrong_section, 1).is_err());
        assert!(opened.delete_empty_last_title_row(wrong_control, 1).is_err());
        assert_eq!(opened.table_pagination(table), Ok(heading));
        assert_eq!(opened.layout(PageRange(0..2)).unwrap(), before);
        assert_eq!(opened.encode(format).unwrap(), before_bytes);
        assert_eq!(open_document(&original).unwrap().layout(PageRange(0..2)).unwrap(), before);
    }
}

#[test]
fn n007_two_page_last_empty_title_seals_and_restores_both_formats() {
    let (source, heading) = two_page_empty_title_fixture();
    let fixture_directory = std::env::var_os("JUEONY_N007_TWO_PAGE_FIXTURES").map(std::path::PathBuf::from);
    if let Some(directory) = &fixture_directory {
        assert!(directory.is_absolute(), "use an absolute disposable fixture directory");
        assert!(std::fs::read_dir(directory).unwrap().next().is_none(), "fixture directory must be empty");
    }
    for format in FORMATS {
        let bytes = source.encode(format).unwrap();
        if let Some(directory) = &fixture_directory {
            use std::io::Write;
            let ext = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
            let (occupied, _) = two_page_title_fixture(false);
            let occupied_bytes = occupied.encode(format).unwrap();
            for (name, data) in [("blank", &bytes), ("occupied", &occupied_bytes)] {
                std::fs::OpenOptions::new().write(true).create_new(true)
                    .open(directory.join(format!("{name}.{ext}"))).unwrap().write_all(data).unwrap();
            }
        }
        let mut document = open_document(&bytes).unwrap();
        let pages = document.project_table_cells(PageRange(0..2)).unwrap();
        let table = two_page_fixture_owner(&document, &pages, heading);
        let original = document.encode(format).unwrap();
        let before = document.layout(PageRange(0..2)).unwrap();
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.delete_empty_last_title_row(table, 1), Ok((11, 2)), "{format:?}");
        let edited = document.encode(format).unwrap();
        let after = document.layout(PageRange(0..2)).unwrap();
        let redo = document.checkpoint().unwrap();
        let saved = open_document(&edited).unwrap();
        assert_eq!(saved.layout(PageRange(0..2)).unwrap(), after);
        assert_eq!(after.total_pages, 2);
        assert_eq!(saved.table_pagination(table), Ok(TablePagination { header_rows: 1, ..heading }));
        for (row, value) in [(0, "첫제목"), (1, "처음데이터"), (10, "마지막데이터")] {
            assert_eq!(saved.cell_paragraph_text(CellParagraph {
                table, row, column: 0, paragraph: 0,
            }), Ok(value));
        }
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
        assert_eq!(document.layout(PageRange(0..2)).unwrap(), before);
        document.restore_checkpoint(&redo).unwrap();
        assert_eq!(document.encode(format).unwrap(), edited);
        assert_eq!(document.layout(PageRange(0..2)).unwrap(), after);
        assert_eq!(source.encode(format).unwrap(), bytes);
    }
}

#[test]
fn n007_two_page_boundary_insert_hwp_reopens_and_restores() {
    verify_two_page_boundary_insert(DocumentFormat::Hwp);
}

#[test]
fn n007_two_page_boundary_insert_hwpx_reopens_and_restores() {
    verify_two_page_boundary_insert(DocumentFormat::Hwpx);
}

fn verify_two_page_boundary_insert(format: DocumentFormat) {
    use rhwp::{DocumentCore, model::control::Control, serializer::{serialize_hwp, serialize_hwpx}};
    let table_shape = |bytes: &[u8], address: TableAddress| {
        let core = DocumentCore::from_bytes(bytes).unwrap();
        let Control::Table(table) = &core.document().sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else { panic!("direct table") };
        (table.common.height, table.get_raw_row_heights())
    };
    let (source, heading) = two_page_empty_title_fixture();
    let original = source.encode(format).unwrap();
    let mut seed = open_document(&original).unwrap();
    let projected = seed.project_table_cells(PageRange(0..2)).unwrap();
    let address = two_page_fixture_owner(&seed, &projected, heading);
    seed.delete_empty_last_title_row(address, 1).unwrap();
    let input = seed.encode(format).unwrap();
    let export = std::env::var_os("JUEONY_N007_TWO_PAGE_INSERT_FIXTURES").map(std::path::PathBuf::from);
    let export_fixture = |name: &str, bytes: &[u8]| {
        if let Some(directory) = &export {
            use std::io::Write;
            assert!(directory.is_absolute());
            let ext = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
            std::fs::OpenOptions::new().write(true).create_new(true)
                .open(directory.join(format!("{name}.{ext}"))).unwrap().write_all(bytes).unwrap();
        }
    };
    export_fixture("insert", &input);
    let (outer_height, mut expected_heights) = table_shape(&input, address);
    assert_eq!(expected_heights.len(), 11);
    assert_eq!(outer_height % 11, 0);
    expected_heights.insert(1, expected_heights[1]);
    let mut opened = open_document(&input).unwrap();
    let before = opened.layout(PageRange(0..2)).unwrap();
    let before_bytes = opened.encode(format).unwrap();
    let wrong = TableAddress { control: address.control + 1, ..address };
    assert!(opened.insert_last_repeated_title_row(wrong).is_err());
    assert_eq!(opened.encode(format).unwrap(), before_bytes);
    let undo = opened.checkpoint().unwrap();
    let receipt = opened.insert_last_repeated_title_row(address).unwrap();
    assert_eq!((receipt.table, receipt.inserted_row, receipt.rows, receipt.columns), (address, 1, 12, 2));
    let edited = opened.encode(format).unwrap();
    let layout = opened.layout(PageRange(0..2)).unwrap();
    let redo = opened.checkpoint().unwrap();
    let saved = open_document(&edited).unwrap();
    let pages = saved.project_table_cells(PageRange(0..2)).unwrap();
    assert_eq!(two_page_fixture_owner(&saved, &pages, heading), address);
    assert_eq!(saved.layout(PageRange(0..2)).unwrap(), layout);
    assert_eq!(table_shape(&edited, address), (outer_height + outer_height / 11, expected_heights));
    opened.restore_checkpoint(&undo).unwrap();
    assert_eq!(opened.encode(format).unwrap(), before_bytes);
    assert_eq!(opened.layout(PageRange(0..2)).unwrap(), before);
    opened.restore_checkpoint(&redo).unwrap();
    assert_eq!(opened.encode(format).unwrap(), edited);
    assert_eq!(opened.layout(PageRange(0..2)).unwrap(), layout);
    assert_eq!(source.encode(format).unwrap(), original);

    {
        // Menu 1850 can also append after two existing repeated titles.
        let (_, _, _, two_title_input, address, heading) = two_page_first_body_insert_seed(format);
        let mut two_titles = open_document(&two_title_input).unwrap();
        let before = two_titles.encode(format).unwrap();
        let undo = two_titles.checkpoint().unwrap();
        let receipt = two_titles.insert_last_repeated_title_row(address).unwrap();
        assert_eq!((receipt.table, receipt.inserted_row, receipt.rows, receipt.columns), (address, 2, 12, 2));
        let output = two_titles.encode(format).unwrap();
        let layout = two_titles.layout(PageRange(0..2)).unwrap();
        let reopened = open_document(&output).unwrap();
        assert_eq!(reopened.layout(PageRange(0..2)).unwrap(), layout);
        let pages = reopened.project_table_cells(PageRange(0..2)).unwrap();
        assert_eq!(direct_two_page_owner(&reopened, &pages, TablePagination { header_rows: 3, ..heading }), address);
        for column in 0..2 {
            assert_eq!(reopened.cell_paragraph_text(CellParagraph { table: address, row: 2, column, paragraph: 0 }), Ok(""));
        }
        assert_eq!(reopened.cell_paragraph_text(CellParagraph { table: address, row: 3, column: 0, paragraph: 0 }), Ok("가🙂"));
        let (old_outer, mut heights) = table_shape(&two_title_input, address);
        assert_eq!(old_outer % 11, 0);
        heights.insert(2, heights[2]);
        assert_eq!(table_shape(&output, address), (old_outer + old_outer / 11, heights));
        let redo = two_titles.checkpoint().unwrap();
        two_titles.restore_checkpoint(&undo).unwrap();
        assert_eq!(two_titles.encode(format).unwrap(), before);
        two_titles.restore_checkpoint(&redo).unwrap();
        assert_eq!(two_titles.encode(format).unwrap(), output);
    }

    for protected in [true, false] {
        let mut model = DocumentCore::from_bytes(&input).unwrap().document().clone();
        let Control::Table(table) = &mut model.sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else { panic!("direct table") };
        if protected {
            table.cells[2].set_cell_protect(true);
        } else {
            // A different first title height is a proof boundary, even though
            // the native operation would take its template from the body.
            table.cells[0].height += 1;
            table.cells[1].height += 1;
        }
        let rejected = match format {
            DocumentFormat::Hwp => serialize_hwp(&model).unwrap(),
            DocumentFormat::Hwpx => serialize_hwpx(&model).unwrap(),
        };
        export_fixture(if protected { "protected-insert" } else { "height-mismatch" }, &rejected);
        let mut rejected = open_document(&rejected).unwrap();
        let before = rejected.encode(format).unwrap();
        let layout = rejected.layout(PageRange(0..2)).unwrap();
        assert_eq!(layout.total_pages, 2);
        assert_eq!(rejected.insert_last_repeated_title_row(address), Err(TableStructureError::UnsupportedContent));
        assert_eq!(rejected.encode(format).unwrap(), before);
        assert_eq!(rejected.layout(PageRange(0..2)).unwrap(), layout);
    }
}

fn two_page_empty_title_fixture() -> (Document, TablePagination) {
    two_page_title_fixture(true)
}

fn two_page_title_fixture(blank: bool) -> (Document, TablePagination) {
    two_page_fixture_with_blank(blank.then_some((1, "둘째제목")))
}

fn two_page_fixture_with_blank(blank: Option<(u16, &str)>) -> (Document, TablePagination) {
    let (mut source, table) = sample();
    let heading = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    source.set_table_pagination(table, TablePagination { page_break: TablePageBreak::Cell, ..heading }).unwrap();
    source.set_table_page_break(table, TablePageBreak::Row).unwrap();
    if let Some((row, text)) = blank {
        source.replace_cell_text(CellTextRange {
            paragraph: CellParagraph { table, row, column: 0, paragraph: 0 },
            bytes: 0..text.len(),
        }, "").unwrap();
    }
    move_table_near_page_end(&mut source);
    (source, heading)
}

fn two_page_fixture_owner(
    opened: &Document, pages: &[rhwp_wrap::TableCellPage], heading: TablePagination,
) -> TableAddress {
    let table = direct_two_page_owner(opened, pages, heading);
    for (row, column, value) in [(0, 0, "첫제목"), (1, 0, ""), (1, 1, ""),
        (2, 0, "처음데이터"), (11, 0, "마지막데이터")]
    {
        assert_eq!(opened.cell_paragraph_text(CellParagraph { table, row, column, paragraph: 0 }), Ok(value));
    }
    table
}

fn direct_two_page_owner(
    opened: &Document, pages: &[rhwp_wrap::TableCellPage], heading: TablePagination,
) -> TableAddress {
    assert_eq!(pages.len(), 2);
    assert_eq!((pages[0].index, pages[1].index), (0, 1));
    let owner = &pages[0].cells.first().expect("first page table cell").owner;
    let table = TableAddress { anchor: owner.anchor, control: owner.control };
    assert_eq!(table.anchor.section, 0);
    assert!(owner.ancestors.is_empty());
    for page in pages {
        assert!(!page.cells.is_empty());
        assert!(page.cells.iter().all(|cell| &cell.owner == owner), "page {} table ownership", page.index);
    }
    assert_eq!(opened.tables_in_paragraph(table.anchor).unwrap(), [table]);
    assert_eq!(opened.table_pagination(table), Ok(heading));
    table
}

#[test]
fn n007_two_page_title_projection_distinguishes_source_and_body_owners() {
    let (source, heading) = two_page_empty_title_fixture();
    for format in FORMATS {
        let bytes = source.encode(format).unwrap();
        let opened = open_document(&bytes).unwrap();
        let pages = opened.project_table_cells(PageRange(0..2)).unwrap();
        let table = two_page_fixture_owner(&opened, &pages, heading);
        let mut body = std::collections::BTreeMap::new();
        let mut title = [None; 2];
        for page in &pages {
            let mut seen = std::collections::BTreeSet::new();
            for (index, cell) in page.cells.iter().enumerate() {
                assert_eq!((cell.owner.anchor, cell.owner.control), (table.anchor, table.control));
                assert!(cell.owner.ancestors.is_empty());
                let (row, column) = (cell.rows.start, cell.columns.start);
                assert_eq!((cell.rows.end, cell.columns.end), (row + 1, column + 1));
                assert!(row < 12 && column < 2 && seen.insert((row, column)));
                assert_eq!(cell.model_cell, (row * 2 + column) as usize);
                let r = cell.bounds;
                assert!([r.x, r.y, r.width, r.height].into_iter().all(f64::is_finite));
                assert!(r.width > 0.0 && r.height > 0.0);
                assert!(page.cells[..index].iter().all(|prior| {
                    let s = prior.bounds;
                    r.x.max(s.x) + 0.01 >= (r.x + r.width).min(s.x + s.width)
                        || r.y.max(s.y) + 0.01 >= (r.y + r.height).min(s.y + s.height)
                }), "{format:?} page {} overlapping cells", page.index);
                if (row, column) == (0, 0) {
                    assert_eq!(cell.repeated_title.is_some(), page.index == 1);
                    assert_eq!(cell.text.is_empty(), page.index == 1);
                    title[page.index as usize] = Some(cell.model_cell);
                } else if row >= 2 {
                    assert!(!cell.page_fragment && cell.repeated_title.is_none(), "{format:?} split body cell {row}/{column}");
                    assert!(body.insert((row, column), (page.index, r.height)).is_none());
                }
            }
            assert!(seen.contains(&(0, 0)));
            println!("{format:?} page {} empty-title cells projected={}", page.index,
                seen.iter().filter(|&&(row, _)| row == 1).count());
        }
        assert_eq!(title, [Some(0), Some(0)]);
        let mut previous = 0;
        for row in 2..12 {
            let (page, height) = body[&(row, 0)];
            let (other_page, other_height) = body[&(row, 1)];
            assert_eq!(page, other_page);
            assert!((height - other_height).abs() < 0.01 && page >= previous);
            previous = page;
        }
        assert_eq!((body[&(2, 0)].0, previous), (0, 1));
    }
}

#[test]
#[ignore = "diagnostic only: exercises native deletion on a disposable two-page HWP"]
fn n007_two_page_native_last_title_delete_hwp_trial() {
    two_page_native_delete_trial(DocumentFormat::Hwp, false);
}

#[test]
#[ignore = "diagnostic only: exercises native deletion on a disposable two-page HWPX"]
fn n007_two_page_native_last_title_delete_hwpx_trial() {
    two_page_native_delete_trial(DocumentFormat::Hwpx, false);
}

#[test]
fn n007_two_page_first_empty_body_delete_hwp_reopens_and_restores() {
    two_page_native_delete_trial(DocumentFormat::Hwp, true);
}

#[test]
fn n007_two_page_first_empty_body_delete_hwpx_reopens_and_restores() {
    two_page_native_delete_trial(DocumentFormat::Hwpx, true);
}

fn two_page_native_delete_trial(format: DocumentFormat, first_body: bool) {
    use rhwp::{DocumentCore, model::{control::Control, raw_provenance::record_digest, table::Table}};

    fn read_table(core: &DocumentCore, address: TableAddress) -> &Table {
        let Control::Table(table) = &core.document().sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else { panic!("table owner") };
        table
    }
    let render = |core: &DocumentCore| {
        (0..core.page_count()).map(|page| record_digest(&core.build_page_render_tree(page).unwrap().root))
            .collect::<Vec<_>>()
    };
    let seal = |core: &DocumentCore| {
        let output = match format {
            DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
            DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
        }.unwrap();
        assert!(output.content_loss().is_empty());
        output.into_bytes()
    };
    let (removed, headings_after, blank) = if first_body { (2, 2, "처음데이터") } else { (1, 1, "둘째제목") };
    let (source, heading) = two_page_fixture_with_blank(Some((removed, blank)));
    let original = source.encode(format).unwrap();
    if first_body {
        if let Some(directory) = std::env::var_os("JUEONY_N007_TWO_PAGE_FIRST_BODY_FIXTURES") {
            use std::io::Write;
            let directory = std::path::PathBuf::from(directory);
            let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
            let occupied = two_page_title_fixture(false).0.encode(format).unwrap();
            for (name, bytes) in [("blank", &original), ("occupied", &occupied)] {
                std::fs::OpenOptions::new().write(true).create_new(true)
                    .open(directory.join(format!("{name}.{ext}"))).unwrap().write_all(bytes).unwrap();
            }
        }
    }
    let untouched = open_document(&original).unwrap();
    let pages = untouched.project_table_cells(PageRange(0..2)).unwrap();
    let address = direct_two_page_owner(&untouched, &pages, heading);
    let public_bytes = if first_body {
        let occupied = two_page_title_fixture(false).0.encode(format).unwrap();
        for (bytes, row) in [(&occupied, 2), (&original, 1), (&original, 3)] {
            let mut guarded = open_document(bytes).unwrap();
            let projected = guarded.project_table_cells(PageRange(0..2)).unwrap();
            let table = direct_two_page_owner(&guarded, &projected, heading);
            let before = guarded.encode(format).unwrap();
            let layout = guarded.layout(PageRange(0..2)).unwrap();
            assert!(guarded.delete_repeated_first_body_row(table, row).is_err());
            assert_eq!(guarded.encode(format).unwrap(), before);
            assert_eq!(guarded.layout(PageRange(0..2)).unwrap(), layout);
        }
        let mut edited = open_document(&original).unwrap();
        let baseline = edited.encode(format).unwrap();
        let before_layout = edited.layout(PageRange(0..2)).unwrap();
        let undo = edited.checkpoint().unwrap();
        assert_eq!(edited.delete_repeated_first_body_row(address, removed), Ok((11, 2)));
        assert_eq!(edited.table_pagination(address), Ok(heading));
        let edited_layout = edited.layout(PageRange(0..2)).unwrap();
        let output = edited.encode(format).unwrap();
        let reopened = open_document(&output).unwrap();
        assert_eq!(reopened.layout(PageRange(0..2)).unwrap(), edited_layout);
        assert_eq!(direct_two_page_owner(&reopened, &reopened.project_table_cells(PageRange(0..2)).unwrap(), heading), address);
        let redo = edited.checkpoint().unwrap();
        edited.restore_checkpoint(&undo).unwrap();
        assert_eq!(edited.encode(format).unwrap(), baseline);
        assert_eq!(edited.layout(PageRange(0..2)).unwrap(), before_layout);
        edited.restore_checkpoint(&redo).unwrap();
        assert_eq!(edited.encode(format).unwrap(), output);
        assert_eq!(edited.layout(PageRange(0..2)).unwrap(), edited_layout);
        Some(output)
    } else {
        None
    };
    let mut trial = DocumentCore::from_bytes(&original).unwrap();
    assert_eq!(trial.document().sections.len(), 1);
    let baseline = seal(&trial);
    let before_render = render(&trial);
    let prior = read_table(&trial, address).clone();
    assert_eq!((prior.row_count, prior.col_count), (12, 2));
    assert_eq!(prior.cells.len(), 24);
    let mut expected = prior.clone();
    expected.delete_row(removed).unwrap();
    let start = usize::from(removed) * 2;
    assert!(prior.cells[start..start + 2].iter().all(|cell| cell.is_header != first_body
        && cell.paragraphs.iter().all(|paragraph| paragraph.text.is_empty())));
    for (old, shifted) in prior.cells[..start].iter().chain(&prior.cells[start + 2..]).zip(&expected.cells) {
        let mut old = old.clone();
        if old.row > removed { old.row -= 1; }
        assert_eq!(record_digest(&old), record_digest(shifted));
    }
    let expected_heights = expected.get_raw_row_heights();
    let prior_heights = prior.get_raw_row_heights();
    assert_eq!(expected_heights, prior_heights.iter().copied().enumerate()
        .filter_map(|(row, height)| (row != usize::from(removed)).then_some(height)).collect::<Vec<_>>());
    if first_body { assert!(prior_heights.iter().all(|&height| height > 0 && height == prior_heights[0])); }
    let height_sum = prior_heights.iter().copied().map(u64::from).sum::<u64>();
    let scaled_removed = u64::from(prior_heights[usize::from(removed)]) * u64::from(prior.common.height);
    assert!(height_sum > 0 && scaled_removed % height_sum == 0);
    assert_eq!(u64::from(prior.common.height) - u64::from(expected.common.height), scaled_removed / height_sum);
    let blank_projection = pages.iter().map(|page| {
        page.cells.iter().filter(|cell| cell.rows.start == u32::from(removed) && (start..start + 2).contains(&cell.model_cell))
            .count()
    }).collect::<Vec<_>>();
    println!("{format:?}: row={removed} blank cells by page={blank_projection:?}; heights={prior_heights:?} -> {expected_heights:?}");
    if first_body { assert_eq!(blank_projection, [2, 0], "blank body belongs only to the first page"); }

    let checkpoint = trial.save_snapshot_native();
    let result = trial.delete_table_row_native(address.anchor.section, address.anchor.paragraph, address.control, removed);
    if let Err(error) = result {
        trial.restore_snapshot_native(checkpoint).unwrap();
        assert_eq!(seal(&trial), baseline);
        assert_eq!(render(&trial), before_render);
        panic!("{format:?}: native first edit failed: {error:?}");
    }
    let live_render = render(&trial);
    let live = read_table(&trial, address);
    let live_model_equal = record_digest(live) == record_digest(&expected);
    let live_heights = live.get_raw_row_heights();
    let edited_bytes = seal(&trial);
    let edited_checkpoint = trial.save_snapshot_native();
    trial.restore_snapshot_native(checkpoint).unwrap();
    let undo_exact = seal(&trial) == baseline && render(&trial) == before_render;
    trial.restore_snapshot_native(edited_checkpoint).unwrap();
    let redo_exact = seal(&trial) == edited_bytes && render(&trial) == live_render;
    let reopened_core = DocumentCore::from_bytes(&edited_bytes).unwrap();
    if let Some(bytes) = public_bytes {
        let published = DocumentCore::from_bytes(&bytes).unwrap();
        assert_eq!(render(&published), render(&reopened_core));
        assert_eq!(record_digest(read_table(&published, address)), record_digest(read_table(&reopened_core, address)));
    }
    let reopened = open_document(&edited_bytes).unwrap();
    let saved = reopened.layout(PageRange(0..2)).unwrap();
    let saved_pages = reopened.project_table_cells(PageRange(0..2)).unwrap();
    let render_equal = render(&reopened_core) == live_render;
    println!("{format:?}: live_model={live_model_equal} strict_tree={render_equal} undo={undo_exact} redo={redo_exact} pages={}", saved.total_pages);
    assert!(undo_exact && redo_exact, "{format:?}: native checkpoints");
    assert_eq!(source.encode(format).unwrap(), original);
    assert_eq!(live_heights, expected_heights);
    assert!(live_model_equal, "{format:?}: live table differs from exact expected model");
    assert_eq!(saved.total_pages, 2);
    assert!(render_equal, "{format:?}: live and sealed render trees differ");
    assert_eq!(saved_pages.len(), 2);
    let owner = &saved_pages[0].cells[0].owner;
    let saved_address = TableAddress { anchor: owner.anchor, control: owner.control };
    assert_eq!(saved_address, address);
    assert_eq!(reopened.table_pagination(saved_address), Ok(TablePagination { header_rows: headings_after, ..heading }));
    let stored = read_table(&reopened_core, saved_address);
    assert_eq!(stored.get_raw_row_heights(), expected_heights);
    assert_eq!((stored.row_count, stored.col_count, stored.common.height), (11, 2, expected.common.height));
    assert!(stored.repeat_header && stored.cells.iter().all(|cell| cell.is_header == (cell.row < headings_after)));
    let mut body = std::collections::BTreeSet::new();
    for page in &saved_pages {
        assert!(page.cells.iter().all(|cell| &cell.owner == owner));
        let title = page.cells.iter().find(|cell| cell.model_cell == 0).unwrap();
        assert_eq!((title.rows.start, title.columns.start), (0, 0));
        assert_eq!(title.repeated_title.is_some(), page.index == 1);
        if first_body {
            let second = page.cells.iter().find(|cell| cell.model_cell == 2).unwrap();
            assert_eq!((second.rows.start, second.columns.start), (1, 0));
            assert_eq!(second.repeated_title.is_some(), page.index == 1);
        }
        for cell in page.cells.iter().filter(|cell| cell.rows.start >= u32::from(headings_after)) {
            assert!(!cell.page_fragment && cell.repeated_title.is_none());
            assert!(body.insert((cell.rows.start, cell.columns.start)));
        }
    }
    assert!(body.into_iter().eq((u32::from(headings_after)..11).flat_map(|row| [(row, 0), (row, 1)])));
    for (row, value) in [(0, "첫제목"), (1, if first_body { "둘째제목" } else { "처음데이터" }), (10, "마지막데이터")] {
        assert_eq!(reopened.cell_paragraph_text(CellParagraph {
            table: saved_address, row, column: 0, paragraph: 0,
        }), Ok(value));
    }
}

#[test]
fn n007_two_page_first_body_insert_hwp_reopens_and_restores() {
    two_page_first_body_insert_reopens_and_restores(DocumentFormat::Hwp);
}

#[test]
fn n007_two_page_first_body_insert_hwpx_reopens_and_restores() {
    two_page_first_body_insert_reopens_and_restores(DocumentFormat::Hwpx);
}

fn two_page_first_body_insert_reopens_and_restores(format: DocumentFormat) {
    use rhwp::{
        model::{control::Control, raw_provenance::record_digest, table::{Cell, Table}},
        serializer::{serialize_hwp, serialize_hwpx},
        DocumentCore,
    };

    fn read_table(core: &DocumentCore, address: TableAddress) -> &Table {
        let Control::Table(table) = &core.document().sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else {
            panic!("direct table owner");
        };
        table
    }

    const FIRST_BODY: u16 = 2;
    let (source, original, seed, seed_bytes, address, heading) = two_page_first_body_insert_seed(format);
    let export = std::env::var_os("JUEONY_N007_TWO_PAGE_FIRST_BODY_INSERT_FIXTURES").map(std::path::PathBuf::from);
    let write_fixture = |name: &str, bytes: &[u8]| {
        if let Some(directory) = &export {
            use std::io::Write;
            let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
            std::fs::OpenOptions::new().write(true).create_new(true)
                .open(directory.join(format!("{name}.{ext}"))).unwrap().write_all(bytes).unwrap();
        }
    };
    write_fixture("insert", &seed_bytes);
    let mut public = open_document(&seed_bytes).unwrap();
    let before_pages = public.project_table_cells(PageRange(0..2)).unwrap();
    assert_eq!(direct_two_page_owner(&public, &before_pages, heading), address);
    let first_band = |pages: &[rhwp_wrap::TableCellPage], row: u16| {
        pages.iter().map(|page| page.cells.iter().filter(|cell| cell.rows.start == u32::from(row)).count())
            .collect::<Vec<_>>()
    };
    assert_eq!(first_band(&before_pages, FIRST_BODY), [2, 0]);
    assert_eq!(first_band(&before_pages, 10), [0, 2]);
    let before_bytes = public.encode(format).unwrap();
    let before_layout = public.layout(PageRange(0..2)).unwrap();
    let wrong_owner = TableAddress { control: address.control + 1, ..address };
    for (target, row, expected) in [
        (wrong_owner, FIRST_BODY, TableStructureError::TableNotFound),
        (address, 1, TableStructureError::UnsupportedContent),
        (address, 10, TableStructureError::UnsupportedContent),
    ] {
        assert_eq!(public.insert_repeated_first_body_row(target, row), Err(expected));
        assert_eq!(public.encode(format).unwrap(), before_bytes);
        assert_eq!(public.layout(PageRange(0..2)).unwrap(), before_layout);
    }
    let checkpoint = public.checkpoint().unwrap();
    let receipt = public.insert_repeated_first_body_row(address, FIRST_BODY).unwrap();
    assert_eq!((receipt.table, receipt.inserted_row, receipt.rows, receipt.columns), (address, FIRST_BODY, 12, 2));
    let public_bytes = public.encode(format).unwrap();
    let public_layout = public.layout(PageRange(0..2)).unwrap();
    let public_reopened = open_document(&public_bytes).unwrap();
    assert_eq!(public_reopened.layout(PageRange(0..2)).unwrap(), public_layout);
    let redo = public.checkpoint().unwrap();
    public.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(public.encode(format).unwrap(), before_bytes);
    assert_eq!(public.layout(PageRange(0..2)).unwrap(), before_layout);
    public.restore_checkpoint(&redo).unwrap();
    assert_eq!(public.encode(format).unwrap(), public_bytes);
    assert_eq!(public.layout(PageRange(0..2)).unwrap(), public_layout);

    for variant in ["protected body", "inexact height", "merged title/body"] {
        let mut model = DocumentCore::from_bytes(&seed_bytes).unwrap().document().clone();
        let Control::Table(table) = &mut model.sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else {
            panic!("negative control table owner");
        };
        match variant {
            "protected body" => table.cells[usize::from(FIRST_BODY) * 2].set_cell_protect(true),
            "inexact height" => {
                table.cells[0].height += 1;
                table.cells[1].height += 1;
            }
            "merged title/body" => table.merge_cells(1, 1, FIRST_BODY, 1).unwrap(),
            _ => unreachable!(),
        }
        let bytes = match format {
            DocumentFormat::Hwp => serialize_hwp(&model).unwrap(),
            DocumentFormat::Hwpx => serialize_hwpx(&model).unwrap(),
        };
        let raw = DocumentCore::from_bytes(&bytes).unwrap();
        let model = read_table(&raw, address);
        match variant {
            "protected body" => assert!(model.cells[usize::from(FIRST_BODY) * 2].cell_protect()),
            "inexact height" => assert_ne!(model.get_raw_row_heights()[0], model.get_raw_row_heights()[1]),
            "merged title/body" => assert_eq!(model.cell_index_at(1, 1).unwrap(), model.cell_index_at(FIRST_BODY, 1).unwrap()),
            _ => unreachable!(),
        }
        let mut rejected = open_document(&bytes).unwrap();
        let before = rejected.encode(format).unwrap();
        let layout = rejected.layout(PageRange(0..2)).unwrap();
        assert_eq!(layout.total_pages, 2, "{format:?}: {variant}");
        assert_eq!(rejected.insert_repeated_first_body_row(address, FIRST_BODY),
            Err(TableStructureError::UnsupportedContent), "{format:?}: {variant}");
        assert_eq!(rejected.encode(format).unwrap(), before, "{format:?}: {variant}");
        assert_eq!(rejected.layout(PageRange(0..2)).unwrap(), layout, "{format:?}: {variant}");
        if variant == "protected body" {
            write_fixture("protected-insert", &bytes);
        }
    }

    let seal = |core: &DocumentCore| {
        let output = match format {
            DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
            DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
        }.unwrap();
        assert!(output.content_loss().is_empty());
        output.into_bytes()
    };
    let render = |core: &DocumentCore| {
        (0..core.page_count()).map(|page| record_digest(&core.build_page_render_tree(page).unwrap().root))
            .collect::<Vec<_>>()
    };
    let mut trial = DocumentCore::from_bytes(&seed_bytes).unwrap();
    let before = read_table(&trial, address).clone();
    let before_heights = before.get_raw_row_heights();
    assert_eq!((before.row_count, before.col_count, before.cells.len()), (11, 2, 22));
    assert_eq!(before_heights.len(), 11);
    assert!(before_heights[0] > 0 && before_heights.iter().all(|height| *height == before_heights[0]));
    assert_eq!(before.common.height % 11, 0);
    let added_height = before.common.height / 11;
    let mut expected_heights = before_heights.clone();
    expected_heights.insert(usize::from(FIRST_BODY), before_heights[usize::from(FIRST_BODY)]);
    let baseline = seal(&trial);
    let baseline_render = render(&trial);
    let undo = trial.save_snapshot_native();

    let anchor = address.anchor;
    trial.insert_table_row_native(anchor.section, anchor.paragraph, address.control, FIRST_BODY, false).unwrap();
    let inserted = read_table(&trial, address);
    assert_eq!((inserted.row_count, inserted.col_count, inserted.cells.len()), (12, 2, 24));
    assert_eq!(inserted.common.height, before.common.height + added_height, "{format:?}: proportional outer height");
    assert_eq!(inserted.common.width, before.common.width);
    assert_eq!(inserted.get_raw_row_heights(), expected_heights);
    for source_cell in &before.cells {
        let mut expected = source_cell.clone();
        expected.row += u16::from(expected.row >= FIRST_BODY);
        let survivor = &inserted.cells[inserted.cell_index_at(expected.row, expected.col).unwrap()];
        assert_eq!(record_digest(survivor), record_digest(&expected), "{format:?}: survivor {}/{}", expected.row, expected.col);
    }
    for column in 0..2 {
        let old = &before.cells[before.cell_index_at(FIRST_BODY, column).unwrap()];
        let new = &inserted.cells[inserted.cell_index_at(FIRST_BODY, column).unwrap()];
        let expected = Cell::new_from_template(column, FIRST_BODY, old.width, before_heights[usize::from(FIRST_BODY)], old);
        assert!(!new.is_header && new.paragraphs.iter().all(|para| para.text.is_empty()));
        assert_eq!(record_digest(new), record_digest(&expected), "{format:?}: inserted body cell {column}");
    }

    let edited = seal(&trial);
    let live_render = render(&trial);
    let redo = trial.save_snapshot_native();
    trial.restore_snapshot_native(undo).unwrap();
    assert_eq!(seal(&trial), baseline);
    assert_eq!(render(&trial), baseline_render);
    trial.restore_snapshot_native(redo).unwrap();
    assert_eq!(seal(&trial), edited);
    assert_eq!(render(&trial), live_render);
    assert_eq!(source.encode(format).unwrap(), original);
    assert_eq!(seed.encode(format).unwrap(), seed_bytes);

    let reloaded_core = DocumentCore::from_bytes(&edited).unwrap();
    let published_core = DocumentCore::from_bytes(&public_bytes).unwrap();
    assert_eq!(render(&published_core), live_render, "{format:?}: public render signature");
    assert_eq!(record_digest(read_table(&published_core, address)), record_digest(read_table(&reloaded_core, address)),
        "{format:?}: public table signature");
    let reopened = open_document(&edited).unwrap();
    let pages = reopened.project_table_cells(PageRange(0..2)).unwrap();
    assert_eq!(direct_two_page_owner(&reopened, &pages, heading), address);
    assert_eq!(reopened.layout(PageRange(0..2)).unwrap().total_pages, 2);
    assert_eq!(first_band(&pages, FIRST_BODY), [2, 0]);
    assert_eq!(render(&reloaded_core), live_render, "{format:?}: sealed render tree");
    let reloaded = read_table(&reloaded_core, address);
    assert_eq!((reloaded.row_count, reloaded.col_count), (12, 2));
    assert_eq!(reloaded.common.height, before.common.height + added_height);
    assert_eq!(reloaded.get_raw_row_heights(), expected_heights);
    assert!(reloaded.repeat_header && reloaded.cells.iter().all(|cell| cell.is_header == (cell.row < FIRST_BODY)));
    let mut body = std::collections::BTreeSet::new();
    for page in &pages {
        for row in 0..u32::from(FIRST_BODY) {
            let titles = page.cells.iter().filter(|cell| cell.rows.start == row).collect::<Vec<_>>();
            assert_eq!(titles.len(), 2);
            for column in 0..2 {
                let title = titles.iter().find(|cell| cell.columns.start == column).expect("canonical title column");
                assert_eq!(title.model_cell, (row * 2 + column) as usize);
                assert_eq!(title.rows, row..row + 1);
                assert_eq!(title.columns, column..column + 1);
                assert!(!title.page_fragment && title.bounds.width > 0.0 && title.bounds.height > 0.0);
                // Only the populated left cell has a continuation glyph-run rectangle.
                assert_eq!(title.repeated_title.is_some(), page.index == 1 && column == 0);
            }
        }
        for cell in page.cells.iter().filter(|cell| cell.rows.start >= u32::from(FIRST_BODY)) {
            assert!(!cell.page_fragment && cell.repeated_title.is_none());
            assert!(body.insert((cell.rows.start, cell.columns.start)));
        }
    }
    assert!(body.into_iter().eq((u32::from(FIRST_BODY)..12).flat_map(|row| [(row, 0), (row, 1)])));
    for (column, text) in [(0, "가🙂"), (1, "나😀")] {
        let target = CellParagraph { table: address, row: FIRST_BODY, column, paragraph: 0 };
        assert_eq!(reopened.cell_paragraph_text(target), Ok(""));
        let moved = CellParagraph { row: FIRST_BODY + 1, ..target };
        assert_eq!(reopened.cell_paragraph_text(moved), Ok(text));
        let cell = &reloaded.cells[reloaded.cell_index_at(moved.row, column).unwrap()];
        let [paragraph] = cell.paragraphs.as_slice() else { panic!("first body has one paragraph"); };
        assert!(!paragraph.char_shapes.is_empty());
        assert!(paragraph.char_shapes.iter().all(|shape| {
            reloaded_core.document().doc_info.char_shapes[shape.char_shape_id as usize].bold == (column == 0)
        }), "{format:?}: styled survivor in column {column}");
    }
    println!("{format:?}: first body before={before_heights:?}, after={expected_heights:?}, added outer height={added_height}, pages=2, title/body owner exact");
}

fn two_page_first_body_insert_seed(format: DocumentFormat) -> (Document, Vec<u8>, Document, Vec<u8>, TableAddress, TablePagination) {
    const FIRST_BODY: u16 = 2;
    let (mut source, seed_address) = sample();
    assert_eq!(source.layout(PageRange(0..1)).unwrap().total_pages, 1);
    let heading = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    source.set_table_pagination(seed_address, TablePagination { page_break: TablePageBreak::Cell, ..heading }).unwrap();
    source.set_table_page_break(seed_address, TablePageBreak::Row).unwrap();
    let first = CellParagraph { table: seed_address, row: FIRST_BODY, column: 0, paragraph: 0 };
    source.replace_cell_text(CellTextRange { paragraph: first, bytes: 0.."처음데이터".len() }, "").unwrap();
    for (column, text) in [(0, "가🙂"), (1, "나😀")] {
        let target = CellParagraph { row: FIRST_BODY + 1, column, ..first };
        source.replace_cell_text(CellTextRange { paragraph: target, bytes: 0..0 }, text).unwrap();
        if column == 0 {
            assert!(source.set_cell_bold(target, true).unwrap());
        }
    }
    move_table_near_page_end(&mut source);
    let original = source.encode(format).unwrap();
    let mut seed = open_document(&original).unwrap();
    let address = direct_two_page_owner(&seed, &seed.project_table_cells(PageRange(0..2)).unwrap(), heading);
    assert_eq!(seed.delete_repeated_first_body_row(address, FIRST_BODY), Ok((11, 2)));
    let seed_bytes = seed.encode(format).unwrap();
    (source, original, seed, seed_bytes, address, heading)
}

#[test]
fn n007_two_page_first_body_insert_before_later_horizontal_span_hwp() {
    two_page_first_body_insert_before_later_horizontal_span(DocumentFormat::Hwp, false);
}

#[test]
fn n007_two_page_first_body_insert_before_later_horizontal_span_hwpx() {
    two_page_first_body_insert_before_later_horizontal_span(DocumentFormat::Hwpx, false);
}

#[test]
fn n007_two_page_first_empty_body_delete_with_later_span_hwp() {
    two_page_first_body_insert_before_later_horizontal_span(DocumentFormat::Hwp, true);
}

#[test]
fn n007_two_page_first_empty_body_delete_with_later_span_hwpx() {
    two_page_first_body_insert_before_later_horizontal_span(DocumentFormat::Hwpx, true);
}

fn two_page_first_body_insert_before_later_horizontal_span(format: DocumentFormat, inverse_trial: bool) {
    use rhwp::{
        DocumentCore,
        model::{control::Control, raw_provenance::record_digest, table::Table},
        serializer::{serialize_hwp, serialize_hwpx},
    };

    fn table(core: &DocumentCore, address: TableAddress) -> &Table {
        let Control::Table(table) = &core.document().sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else {
            panic!("direct table owner");
        };
        table
    }

    const INSERT: u16 = 2;
    const MERGED: u16 = 10;
    let (_, _, _, flat, address, heading) = two_page_first_body_insert_seed(format);
    let flat_core = DocumentCore::from_bytes(&flat).unwrap();
    let heights = table(&flat_core, address).get_raw_row_heights();
    let serialized_merge = |row, col, last, right, protected| {
        let mut model = flat_core.document().clone();
        let Control::Table(table) = &mut model.sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else {
            panic!("direct table owner");
        };
        table.merge_cells(row, col, last, right).unwrap();
        if protected {
            let index = table.cell_index_at(row, col).unwrap();
            table.cells[index].set_cell_protect(true);
        }
        match format {
            DocumentFormat::Hwp => serialize_hwp(&model).unwrap(),
            DocumentFormat::Hwpx => serialize_hwpx(&model).unwrap(),
        }
    };
    let original = serialized_merge(MERGED, 0, MERGED, 1, false);
    let crossing = serialized_merge(1, 1, INSERT, 1, false);
    let protected = serialized_merge(MERGED, 0, MERGED, 1, true);
    if let Some(directory) = std::env::var_os("JUEONY_N007_TWO_PAGE_BODY_SPAN_FIXTURES") {
        use std::io::Write;
        let directory = std::path::PathBuf::from(directory);
        let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        for (name, bytes) in [("insert", &original), ("crossing-span", &crossing), ("protected-insert", &protected)] {
            std::fs::OpenOptions::new().write(true).create_new(true)
                .open(directory.join(format!("{name}.{ext}"))).unwrap().write_all(bytes).unwrap();
        }
    }
    for (name, bytes) in [("protected span", &protected), ("crossing title/body", &crossing)] {
        let raw = DocumentCore::from_bytes(bytes).unwrap();
        assert_eq!(raw.page_count(), 2, "{format:?} {name}");
        let grid = table(&raw, address);
        assert_eq!(grid.cells.iter().filter(|cell| (cell.row_span, cell.col_span) != (1, 1)).count(), 1);
        if name == "crossing title/body" {
            let index = grid.cell_index_at(1, 1).unwrap();
            assert_eq!(grid.cell_index_at(INSERT, 1), Some(index));
            assert_eq!((grid.cells[index].row_span, grid.cells[index].col_span), (2, 1));
        } else {
            assert!(grid.cells[grid.cell_index_at(MERGED, 0).unwrap()].cell_protect());
        }
        let mut opened = open_document(bytes).unwrap();
        let baseline = opened.encode(format).unwrap();
        let layout = opened.layout(PageRange(0..2)).unwrap();
        assert_eq!(opened.insert_repeated_first_body_row(address, INSERT), Err(TableStructureError::UnsupportedContent), "{format:?} {name}");
        if inverse_trial {
            assert!(opened.delete_repeated_first_body_row(address, INSERT).is_err(), "{format:?} {name}");
        }
        assert_eq!(opened.encode(format).unwrap(), baseline);
        assert_eq!(opened.layout(PageRange(0..2)).unwrap(), layout);
    }

    let seal = |core: &DocumentCore| {
        let output = match format {
            DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
            DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
        }.unwrap();
        assert!(output.content_loss().is_empty());
        output.into_bytes()
    };
    let render = |core: &DocumentCore| {
        (0..core.page_count()).map(|page| record_digest(&core.build_page_render_tree(page).unwrap().root))
            .collect::<Vec<_>>()
    };
    let projected_span = |opened: &Document, row: u16, row_count: u16| {
        let pages = opened.project_table_cells(PageRange(0..2)).unwrap();
        assert_eq!(direct_two_page_owner(opened, &pages, heading), address);
        let row = u32::from(row);
        let mut logical_body = std::collections::BTreeSet::new();
        let mut span = None;
        for page in &pages {
            for cell in &page.cells {
                assert!(!cell.page_fragment);
                if cell.rows.start < u32::from(INSERT) {
                    assert_eq!(cell.repeated_title.is_some(), page.index == 1 && cell.columns.start == 0);
                    continue;
                }
                assert!(cell.repeated_title.is_none());
                assert_eq!(cell.rows.end, cell.rows.start + 1);
                for column in cell.columns.clone() {
                    assert!(logical_body.insert((cell.rows.start, column)));
                }
                if cell.rows.start == row {
                    assert_eq!(page.index, 1);
                    assert_eq!(cell.columns, 0..2);
                    assert!(span.replace((cell.bounds.width, cell.bounds.height)).is_none());
                } else {
                    assert_eq!(cell.columns.end, cell.columns.start + 1);
                }
                if cell.rows.start == u32::from(INSERT) {
                    assert_eq!(page.index, 0);
                }
            }
        }
        assert!(logical_body.into_iter().eq((u32::from(INSERT)..u32::from(row_count))
            .flat_map(|row| [(row, 0), (row, 1)])));
        span.expect("one intact, canonical span on the continuation")
    };

    let mut trial = DocumentCore::from_bytes(&original).unwrap();
    let before = table(&trial, address).clone();
    assert_eq!((before.row_count, before.col_count, before.cells.len()), (11, 2, 21));
    assert_eq!(before.get_raw_row_heights(), heights);
    assert_eq!(before.common.height, table(&flat_core, address).common.height);
    let old_span = &before.cells[before.cell_index_at(MERGED, 0).unwrap()];
    assert_eq!((old_span.row, old_span.col, old_span.row_span, old_span.col_span), (MERGED, 0, 1, 2));
    assert!(old_span.paragraphs.iter().any(|p| p.text == "마지막데이터"));
    let before_bounds = projected_span(&open_document(&original).unwrap(), MERGED, 11);
    let mut public = open_document(&original).unwrap();
    let public_baseline = public.encode(format).unwrap();
    let public_before = public.layout(PageRange(0..2)).unwrap();
    let wrong_owner = TableAddress { control: address.control + 1, ..address };
    assert_eq!(public.insert_repeated_first_body_row(wrong_owner, INSERT), Err(TableStructureError::TableNotFound));
    assert_eq!(public.encode(format).unwrap(), public_baseline);
    assert_eq!(public.layout(PageRange(0..2)).unwrap(), public_before);
    let public_undo = public.checkpoint().unwrap();
    let receipt = public.insert_repeated_first_body_row(address, INSERT).unwrap();
    assert_eq!((receipt.table, receipt.inserted_row, receipt.rows, receipt.columns), (address, INSERT, 12, 2));
    let public_bytes = public.encode(format).unwrap();
    let public_layout = public.layout(PageRange(0..2)).unwrap();
    assert_eq!(open_document(&public_bytes).unwrap().layout(PageRange(0..2)).unwrap(), public_layout);
    let public_redo = public.checkpoint().unwrap();
    public.restore_checkpoint(&public_undo).unwrap();
    assert_eq!(public.encode(format).unwrap(), public_baseline);
    assert_eq!(public.layout(PageRange(0..2)).unwrap(), public_before);
    public.restore_checkpoint(&public_redo).unwrap();
    assert_eq!(public.encode(format).unwrap(), public_bytes);
    assert_eq!(public.layout(PageRange(0..2)).unwrap(), public_layout);
    if inverse_trial {
        let export = std::env::var_os("JUEONY_N007_TWO_PAGE_BODY_SPAN_DELETE_FIXTURES").map(std::path::PathBuf::from);
        let write_fixture = |name: &str, bytes: &[u8]| {
            if let Some(directory) = &export {
                use std::io::Write;
                let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
                std::fs::OpenOptions::new().write(true).create_new(true)
                    .open(directory.join(format!("{name}.{ext}"))).unwrap().write_all(bytes).unwrap();
            }
        };
        let inserted = DocumentCore::from_bytes(&public_bytes).unwrap();
        let inserted_table = table(&inserted, address).clone();
        assert_eq!((inserted_table.row_count, inserted_table.col_count), (12, 2));
        let first = usize::from(INSERT) * 2;
        for (column, cell) in inserted_table.cells[first..first + 2].iter().enumerate() {
            assert_eq!((cell.row, usize::from(cell.col), cell.row_span, cell.col_span), (INSERT, column, 1, 1));
            assert!(!cell.is_header && !cell.cell_protect() && !cell.editable_in_form());
            let [paragraph] = cell.paragraphs.as_slice() else { panic!("one blank paragraph"); };
            assert!(paragraph.text.is_empty() && paragraph.controls.is_empty() && paragraph.control_mask == 0);
        }
        for protected_row in [INSERT, MERGED + 1] {
            let mut model = inserted.document().clone();
            let Control::Table(grid) = &mut model.sections[address.anchor.section]
                .paragraphs[address.anchor.paragraph].controls[address.control] else { panic!("table owner"); };
            let index = grid.cell_index_at(protected_row, 0).unwrap();
            grid.cells[index].set_cell_protect(true);
            let bytes = match format {
                DocumentFormat::Hwp => serialize_hwp(&model).unwrap(),
                DocumentFormat::Hwpx => serialize_hwpx(&model).unwrap(),
            };
            let raw = DocumentCore::from_bytes(&bytes).unwrap();
            assert_eq!(raw.page_count(), 2);
            assert!(table(&raw, address).cells[index].cell_protect());
            let mut guarded = open_document(&bytes).unwrap();
            let baseline = guarded.encode(format).unwrap();
            let layout = guarded.layout(PageRange(0..2)).unwrap();
            assert!(guarded.delete_repeated_first_body_row(address, INSERT).is_err());
            assert_eq!(guarded.encode(format).unwrap(), baseline);
            assert_eq!(guarded.layout(PageRange(0..2)).unwrap(), layout);
            if protected_row == MERGED + 1 {
                write_fixture("protected-delete", &bytes);
            }
        }
        let mut occupied = open_document(&original).unwrap();
        let occupied_baseline = occupied.encode(format).unwrap();
        let occupied_layout = occupied.layout(PageRange(0..2)).unwrap();
        assert!(occupied.delete_repeated_first_body_row(address, INSERT).is_err());
        assert_eq!(occupied.encode(format).unwrap(), occupied_baseline);
        assert_eq!(occupied.layout(PageRange(0..2)).unwrap(), occupied_layout);

        let mut deletion = open_document(&public_bytes).unwrap();
        let deletion_baseline = deletion.encode(format).unwrap();
        for (target, row) in [(wrong_owner, INSERT), (address, INSERT - 1), (address, INSERT + 1)] {
            assert!(deletion.delete_repeated_first_body_row(target, row).is_err());
            assert_eq!(deletion.encode(format).unwrap(), deletion_baseline);
            assert_eq!(deletion.layout(PageRange(0..2)).unwrap(), public_layout);
        }
        let undo_public = deletion.checkpoint().unwrap();
        assert_eq!(deletion.delete_repeated_first_body_row(address, INSERT), Ok((11, 2)));
        let deleted_bytes = deletion.encode(format).unwrap();
        let deleted_layout = deletion.layout(PageRange(0..2)).unwrap();
        assert_eq!(open_document(&deleted_bytes).unwrap().layout(PageRange(0..2)).unwrap(), deleted_layout);
        let redo_public = deletion.checkpoint().unwrap();
        deletion.restore_checkpoint(&undo_public).unwrap();
        assert_eq!(deletion.encode(format).unwrap(), deletion_baseline);
        assert_eq!(deletion.layout(PageRange(0..2)).unwrap(), public_layout);
        deletion.restore_checkpoint(&redo_public).unwrap();
        assert_eq!(deletion.encode(format).unwrap(), deleted_bytes);
        assert_eq!(deletion.layout(PageRange(0..2)).unwrap(), deleted_layout);

        let mut scratch = inserted;
        let baseline = seal(&scratch);
        let baseline_render = render(&scratch);
        let undo = scratch.save_snapshot_native();
        let anchor = address.anchor;
        if let Err(error) = scratch.delete_table_row_native(anchor.section, anchor.paragraph, address.control, INSERT) {
            scratch.restore_snapshot_native(undo).unwrap();
            assert_eq!(seal(&scratch), baseline);
            assert_eq!(render(&scratch), baseline_render);
            panic!("{format:?}: native inverse rejected and restored: {error:?}");
        }
        let live_tree = render(&scratch);
        let removed = seal(&scratch);
        let redo = scratch.save_snapshot_native();
        scratch.restore_snapshot_native(undo).unwrap();
        assert_eq!(seal(&scratch), baseline);
        assert_eq!(render(&scratch), baseline_render);
        scratch.restore_snapshot_native(redo).unwrap();
        assert_eq!(seal(&scratch), removed);
        assert_eq!(render(&scratch), live_tree);
        let saved = DocumentCore::from_bytes(&removed).unwrap();
        assert_eq!(saved.page_count(), 2);
        assert_eq!(render(&saved), live_tree);
        let published = DocumentCore::from_bytes(&deleted_bytes).unwrap();
        assert_eq!(render(&published), live_tree);
        assert_eq!(record_digest(table(&published, address)), record_digest(table(&saved, address)));
        let reopened = open_document(&removed).unwrap();
        let bounds = projected_span(&reopened, MERGED, 11);
        assert!((bounds.0 - before_bounds.0).abs() < 0.02 && (bounds.1 - before_bounds.1).abs() < 0.02);
        for grid in [table(&scratch, address), table(&saved, address)] {
            assert_eq!((grid.row_count, grid.col_count, grid.cells.len()), (11, 2, 21));
            assert_eq!(grid.get_raw_row_heights(), heights);
            assert_eq!((grid.common.width, grid.common.height), (before.common.width, before.common.height));
            assert!(grid.repeat_header && grid.cells.iter().all(|cell| cell.is_header == (cell.row < INSERT)));
            assert_eq!(grid.cell_index_at(MERGED, 0), grid.cell_index_at(MERGED, 1));
            let span = &grid.cells[grid.cell_index_at(MERGED, 0).unwrap()];
            assert_eq!((span.row, span.col, span.row_span, span.col_span, span.width, span.height),
                (MERGED, 0, 1, 2, old_span.width, old_span.height));
            assert!(span.paragraphs.iter().map(|p| &p.text).eq(old_span.paragraphs.iter().map(|p| &p.text)));
        }
        let live = table(&scratch, address);
        for cell in inserted_table.cells[..first].iter().chain(&inserted_table.cells[first + 2..]) {
            let mut expected = cell.clone();
            expected.row -= u16::from(expected.row > INSERT);
            let survivor = &live.cells[live.cell_index_at(expected.row, expected.col).unwrap()];
            assert_eq!(record_digest(survivor), record_digest(&expected), "{format:?}: survivor {}/{}", expected.row, expected.col);
        }
        assert_eq!(public.encode(format).unwrap(), public_bytes);
        assert_eq!(public.layout(PageRange(0..2)).unwrap(), public_layout);
        write_fixture("delete", &public_bytes);
        write_fixture("occupied", &original);
        write_fixture("crossing-span", &crossing);
        println!("{format:?}: 12→11 rows, two pages, continuation span {bounds:?}; strict reopen, Undo and Redo");
        return;
    }
    let baseline = seal(&trial);
    let before_render = render(&trial);
    let undo = trial.save_snapshot_native();
    let anchor = address.anchor;
    let result = trial.insert_table_row_native(anchor.section, anchor.paragraph, address.control, INSERT, false);
    if let Err(error) = result {
        trial.restore_snapshot_native(undo).unwrap();
        assert_eq!(seal(&trial), baseline);
        assert_eq!(render(&trial), before_render);
        panic!("{format:?}: native insertion failed and the checkpoint restored: {error:?}");
    }

    let live_render = render(&trial);
    let edited = seal(&trial);
    let redo = trial.save_snapshot_native();
    trial.restore_snapshot_native(undo).unwrap();
    assert_eq!(seal(&trial), baseline);
    assert_eq!(render(&trial), before_render);
    trial.restore_snapshot_native(redo).unwrap();
    assert_eq!(seal(&trial), edited);
    assert_eq!(render(&trial), live_render);
    let saved = DocumentCore::from_bytes(&edited).unwrap();
    assert_eq!(saved.page_count(), 2);
    assert_eq!(render(&saved), live_render, "{format:?}: sealed render tree");
    let published = DocumentCore::from_bytes(&public_bytes).unwrap();
    assert_eq!(render(&published), live_render);
    assert_eq!(record_digest(table(&published, address)), record_digest(table(&saved, address)));
    let reopened = open_document(&edited).unwrap();
    let after_bounds = projected_span(&reopened, MERGED + 1, 12);
    println!("{format:?}: continuation span before={before_bounds:?} after={after_bounds:?}");
    assert!((after_bounds.0 - before_bounds.0).abs() < 0.02 && (after_bounds.1 - before_bounds.1).abs() < 0.02);

    let live = table(&trial, address);
    let stored = table(&saved, address);
    let mut expected_heights = heights.clone();
    expected_heights.insert(usize::from(INSERT), heights[usize::from(INSERT)]);
    assert_eq!(before.common.height % u32::from(before.row_count), 0);
    let added = before.common.height / u32::from(before.row_count);
    for grid in [live, stored] {
        assert_eq!((grid.row_count, grid.col_count, grid.cells.len()), (12, 2, 23));
        assert_eq!(grid.get_raw_row_heights(), expected_heights);
        assert_eq!((grid.common.width, grid.common.height), (before.common.width, before.common.height + added));
        assert!(grid.repeat_header && grid.cells.iter().all(|cell| cell.is_header == (cell.row < INSERT)));
        assert_eq!(grid.cell_index_at(MERGED + 1, 0), grid.cell_index_at(MERGED + 1, 1));
        let span = &grid.cells[grid.cell_index_at(MERGED + 1, 0).unwrap()];
        assert_eq!((span.row, span.col, span.row_span, span.col_span, span.width, span.height),
            (MERGED + 1, 0, 1, 2, old_span.width, old_span.height));
        assert!(span.paragraphs.iter().map(|p| &p.text).eq(old_span.paragraphs.iter().map(|p| &p.text)));
        for column in 0..2 {
            let blank = &grid.cells[grid.cell_index_at(INSERT, column).unwrap()];
            assert_eq!((blank.row_span, blank.col_span), (1, 1));
            assert!(!blank.is_header && blank.paragraphs.iter().all(|p| p.text.is_empty()));
        }
    }
    for cell in &before.cells {
        let mut expected = cell.clone();
        expected.row += u16::from(expected.row >= INSERT);
        let survivor = &live.cells[live.cell_index_at(expected.row, expected.col).unwrap()];
        assert_eq!(record_digest(survivor), record_digest(&expected), "{format:?}: survivor {}/{}", expected.row, expected.col);
    }
    let untouched = DocumentCore::from_bytes(&original).unwrap();
    assert_eq!(seal(&untouched), baseline);
    assert_eq!(render(&untouched), before_render);
}

#[test]
fn n007_two_page_leading_title_insert_hwp() {
    two_page_leading_title_trial(DocumentFormat::Hwp, true);
}

#[test]
fn n007_two_page_leading_title_insert_hwpx() {
    two_page_leading_title_trial(DocumentFormat::Hwpx, true);
}

#[test]
fn n007_two_page_leading_title_delete_hwp() {
    two_page_leading_title_trial(DocumentFormat::Hwp, false);
}

#[test]
fn n007_two_page_leading_title_delete_hwpx() {
    two_page_leading_title_trial(DocumentFormat::Hwpx, false);
}

fn two_page_leading_title_trial(format: DocumentFormat, inserting: bool) {
    use rhwp::{DocumentCore, model::{control::Control, raw_provenance::record_digest, table::Table},
        serializer::{serialize_hwp, serialize_hwpx}};

    fn table(core: &DocumentCore, address: TableAddress) -> &Table {
        let Control::Table(table) = &core.document().sections[address.anchor.section]
            .paragraphs[address.anchor.paragraph].controls[address.control] else { panic!("direct table owner"); };
        table
    }

    let blank = if inserting { (2, "처음데이터") } else { (0, "첫제목") };
    let (source, headings) = two_page_fixture_with_blank(Some(blank));
    let original = source.encode(format).unwrap();
    let mut seed = open_document(&original).unwrap();
    let address = direct_two_page_owner(&seed, &seed.project_table_cells(PageRange(0..2)).unwrap(), headings);
    let input = if inserting {
        assert_eq!(seed.delete_repeated_first_body_row(address, 2), Ok((11, 2)));
        seed.encode(format).unwrap()
    } else {
        original.clone()
    };
    if let Some(directory) = std::env::var_os("JUEONY_N007_LEADING_TITLE_FIXTURES") {
        use std::io::Write;
        let name = if inserting { "leading-insert" } else { "leading-delete" };
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let path = std::path::PathBuf::from(directory).join(format!("{name}.{extension}"));
        std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap().write_all(&input).unwrap();
    }
    let mut opened = open_document(&input).unwrap();
    assert_eq!(direct_two_page_owner(&opened, &opened.project_table_cells(PageRange(0..2)).unwrap(), headings), address);
    let before_layout = opened.layout(PageRange(0..2)).unwrap();
    let before_bytes = opened.encode(format).unwrap();
    let wrong = TableAddress { control: address.control + 1, ..address };
    if inserting {
        assert!(opened.insert_first_repeated_title_row(wrong).is_err());
    } else {
        assert!(opened.delete_empty_first_title_row(wrong, 0).is_err());
        assert!(opened.delete_empty_first_title_row(address, 1).is_err());
        let occupied = two_page_title_fixture(false).0.encode(format).unwrap();
        let mut occupied = open_document(&occupied).unwrap();
        let pages = occupied.project_table_cells(PageRange(0..2)).unwrap();
        let occupied_owner = direct_two_page_owner(&occupied, &pages, headings);
        let bytes = occupied.encode(format).unwrap();
        assert!(occupied.delete_empty_first_title_row(occupied_owner, 0).is_err());
        assert_eq!(occupied.encode(format).unwrap(), bytes);
    }
    assert_eq!(opened.encode(format).unwrap(), before_bytes);
    assert_eq!(opened.layout(PageRange(0..2)).unwrap(), before_layout);
    let mut protected_model = DocumentCore::from_bytes(&input).unwrap().document().clone();
    let Control::Table(protected_table) = &mut protected_model.sections[address.anchor.section]
        .paragraphs[address.anchor.paragraph].controls[address.control] else { panic!("protected table owner"); };
    protected_table.cells[0].set_cell_protect(true);
    let protected = match format {
        DocumentFormat::Hwp => serialize_hwp(&protected_model).unwrap(),
        DocumentFormat::Hwpx => serialize_hwpx(&protected_model).unwrap(),
    };
    let raw = DocumentCore::from_bytes(&protected).unwrap();
    assert_eq!(raw.page_count(), 2);
    assert!(table(&raw, address).cells[0].cell_protect());
    let mut protected = open_document(&protected).unwrap();
    let protected_bytes = protected.encode(format).unwrap();
    let protected_layout = protected.layout(PageRange(0..2)).unwrap();
    if inserting {
        assert!(protected.insert_first_repeated_title_row(address).is_err());
    } else {
        assert!(protected.delete_empty_first_title_row(address, 0).is_err());
    }
    assert_eq!(protected.encode(format).unwrap(), protected_bytes);
    assert_eq!(protected.layout(PageRange(0..2)).unwrap(), protected_layout);

    let public_undo = opened.checkpoint().unwrap();
    if inserting {
        let receipt = opened.insert_first_repeated_title_row(address).unwrap();
        assert_eq!((receipt.table, receipt.inserted_row, receipt.rows, receipt.columns), (address, 0, 12, 2));
    } else {
        assert_eq!(opened.delete_empty_first_title_row(address, 0), Ok((11, 2)));
    }
    let public_bytes = opened.encode(format).unwrap();
    let public_layout = opened.layout(PageRange(0..2)).unwrap();
    let mut readback = open_document(&public_bytes).unwrap();
    assert_eq!(readback.layout(PageRange(0..2)).unwrap(), public_layout);
    if inserting {
        assert!(readback.insert_first_repeated_title_row(address).is_err());
        assert_eq!(readback.layout(PageRange(0..2)).unwrap(), public_layout);
        assert_eq!(readback.delete_empty_first_title_row(address, 0), Ok((11, 2)));
        assert_eq!(readback.table_pagination(address), Ok(headings));
        let reversed = readback.encode(format).unwrap();
        let reopened = open_document(&reversed).unwrap();
        assert_eq!(reopened.layout(PageRange(0..2)).unwrap(), readback.layout(PageRange(0..2)).unwrap());
        let pages = reopened.project_table_cells(PageRange(0..2)).unwrap();
        assert_eq!(direct_two_page_owner(&reopened, &pages, headings), address);
    }
    let public_redo = opened.checkpoint().unwrap();
    opened.restore_checkpoint(&public_undo).unwrap();
    assert_eq!(opened.encode(format).unwrap(), before_bytes);
    assert_eq!(opened.layout(PageRange(0..2)).unwrap(), before_layout);
    opened.restore_checkpoint(&public_redo).unwrap();
    assert_eq!(opened.encode(format).unwrap(), public_bytes);
    assert_eq!(opened.layout(PageRange(0..2)).unwrap(), public_layout);

    let seal = |core: &DocumentCore| {
        let output = match format {
            DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
            DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
        }.unwrap();
        assert!(output.content_loss().is_empty());
        output.into_bytes()
    };
    let render = |core: &DocumentCore| (0..core.page_count())
        .map(|page| record_digest(&core.build_page_render_tree(page).unwrap().root)).collect::<Vec<_>>();
    let mut scratch = DocumentCore::from_bytes(&input).unwrap();
    let old = table(&scratch, address).clone();
    assert_eq!((old.row_count, old.col_count), (if inserting { 11 } else { 12 }, 2));
    let mut heights = old.get_raw_row_heights();
    let raw_band = heights[0];
    assert!(raw_band > 0 && heights.iter().all(|&height| height == raw_band));
    assert_eq!(old.common.height % u32::from(old.row_count), 0);
    let band = old.common.height / u32::from(old.row_count);
    let (rows, title_count, outer_height) = if inserting {
        heights.insert(0, raw_band);
        (12, 3, old.common.height + band)
    } else {
        assert!(old.cells[..2].iter().all(|cell| cell.row == 0 && cell.is_header && !cell.cell_protect()
            && cell.paragraphs.len() == 1 && cell.paragraphs[0].text.is_empty()));
        heights.remove(0);
        (11, 1, old.common.height - band)
    };
    let baseline = seal(&scratch);
    let baseline_render = render(&scratch);
    let undo = scratch.save_snapshot_native();
    let anchor = address.anchor;
    let result = if inserting {
        scratch.insert_table_row_native(anchor.section, anchor.paragraph, address.control, 0, false).map(|_| ())
    } else {
        scratch.delete_table_row_native(anchor.section, anchor.paragraph, address.control, 0).map(|_| ())
    };
    if let Err(error) = result {
        scratch.restore_snapshot_native(undo).unwrap();
        assert_eq!(seal(&scratch), baseline);
        assert_eq!(render(&scratch), baseline_render);
        panic!("{format:?}: index-zero native edit rejected and restored: {error:?}");
    }
    let live = table(&scratch, address);
    let old_start = if inserting { 0 } else { 2 };
    let new_start = if inserting { 2 } else { 0 };
    assert_eq!((live.row_count, live.col_count, live.cells.len()), (rows, 2, usize::from(rows) * 2));
    for (source, actual) in old.cells[old_start..].iter().zip(&live.cells[new_start..]) {
        let mut expected = source.clone();
        expected.row = if inserting { expected.row + 1 } else { expected.row - 1 };
        assert_eq!(record_digest(actual), record_digest(&expected), "{format:?}: survivor {}/{}", expected.row, expected.col);
    }

    let edited = seal(&scratch);
    let edited_render = render(&scratch);
    let redo = scratch.save_snapshot_native();
    scratch.restore_snapshot_native(undo).unwrap();
    assert_eq!(seal(&scratch), baseline);
    assert_eq!(render(&scratch), baseline_render);
    scratch.restore_snapshot_native(redo).unwrap();
    assert_eq!(seal(&scratch), edited);
    assert_eq!(render(&scratch), edited_render);
    let saved = DocumentCore::from_bytes(&edited).unwrap();
    assert_eq!(saved.page_count(), 2);
    assert_eq!(render(&saved), edited_render);
    let published = DocumentCore::from_bytes(&public_bytes).unwrap();
    assert_eq!(render(&published), edited_render);
    assert_eq!(record_digest(table(&published, address)), record_digest(table(&saved, address)));
    for grid in [table(&scratch, address), table(&saved, address)] {
        assert_eq!((grid.row_count, grid.col_count), (rows, 2));
        assert_eq!((grid.common.width, grid.common.height), (old.common.width, outer_height));
        assert_eq!(grid.get_raw_row_heights(), heights);
        assert!(grid.repeat_header && grid.cells.iter().all(|cell| cell.is_header == (cell.row < title_count)));
        if inserting {
            assert!(grid.cells[..2].iter().all(|cell| cell.paragraphs.len() == 1
                && cell.paragraphs[0].text.is_empty() && cell.paragraphs[0].controls.is_empty()));
        }
    }
    let reopened = open_document(&edited).unwrap();
    let pages = reopened.project_table_cells(PageRange(0..2)).unwrap();
    assert_eq!(direct_two_page_owner(&reopened, &pages, TablePagination { header_rows: title_count, ..headings }), address);
    let mut body = std::collections::BTreeSet::new();
    for page in &pages {
        for cell in &page.cells {
            let row = cell.rows.start;
            let column = cell.columns.start;
            assert!(!cell.page_fragment && cell.rows.end == row + 1 && cell.columns.end == column + 1);
            assert_eq!(cell.model_cell, (row * 2 + column) as usize);
            if row < u32::from(title_count) {
                assert_eq!(cell.repeated_title.is_some(), page.index == 1 && column == 0 && (!inserting || row > 0));
            } else {
                assert!(cell.repeated_title.is_none() && body.insert((row, column)));
            }
        }
        for row in 0..u32::from(title_count) {
            assert_eq!(page.cells.iter().filter(|cell| cell.rows.start == row).count(), 2);
        }
    }
    assert!(body.into_iter().eq((u32::from(title_count)..u32::from(rows)).flat_map(|row| [(row, 0), (row, 1)])));
    assert_eq!(source.encode(format).unwrap(), original);
    assert_eq!(opened.encode(format).unwrap(), public_bytes);
    println!("{format:?}: index 0, {}→{title_count} titles, heights {heights:?}, outer {outer_height}, exact reopen/Undo/Redo",
        headings.header_rows);
}
