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
    let malformed = TablePagination { page_break: TablePageBreak::Row, header_rows: 0, repeat_header: true };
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
