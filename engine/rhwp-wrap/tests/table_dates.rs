use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, TableDateFillError,
    TableDateStep, TextPosition,
};

const ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample(seed: &str) -> (Document, CellParagraph) {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: ANCHOR, byte: 0 },
        rows: 4,
        columns: 2,
    }).unwrap();
    let table = document.tables_in_paragraph(ANCHOR).unwrap()[0];
    let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, seed).unwrap();
    (document, paragraph)
}

#[test]
fn date_series_cross_leap_day_month_end_and_year_boundaries() {
    for (date, step, expected) in [
        ("2024-02-28", TableDateStep::Days(1), ["2024-02-29", "2024-03-01", "2024-03-02"]),
        ("2024-01-31", TableDateStep::Months(1), ["2024-02-29", "2024-03-31", "2024-04-30"]),
        ("2024-02-29", TableDateStep::Years(-1), ["2023-02-28", "2022-02-28", "2021-02-28"]),
        ("2024.02.28", TableDateStep::Days(1), ["2024.02.29", "2024.03.01", "2024.03.02"]),
        ("2024.01.31", TableDateStep::Months(1), ["2024.02.29", "2024.03.31", "2024.04.30"]),
        ("2024.02.29", TableDateStep::Years(-1), ["2023.02.28", "2022.02.28", "2021.02.28"]),
        ("2024년 02월 28일", TableDateStep::Days(1), ["2024년 02월 29일", "2024년 03월 01일", "2024년 03월 02일"]),
        ("2024년 01월 31일", TableDateStep::Months(1), ["2024년 02월 29일", "2024년 03월 31일", "2024년 04월 30일"]),
        ("2024년 02월 29일", TableDateStep::Years(-1), ["2023년 02월 28일", "2022년 02월 28일", "2021년 02월 28일"]),
        ("2024년 02월 28일 (수)", TableDateStep::Days(1), ["2024년 02월 29일 (목)", "2024년 03월 01일 (금)", "2024년 03월 02일 (토)"]),
        ("2024년 02월 22일 (목)", TableDateStep::Days(7), ["2024년 02월 29일 (목)", "2024년 03월 07일 (목)", "2024년 03월 14일 (목)"]),
        ("2024년 01월 31일 (수)", TableDateStep::Months(1), ["2024년 02월 29일 (목)", "2024년 03월 31일 (일)", "2024년 04월 30일 (화)"]),
        ("2024년 02월 29일 (목)", TableDateStep::Years(-1), ["2023년 02월 28일 (화)", "2022년 02월 28일 (월)", "2021년 02월 28일 (일)"]),
        ("0001년 01월 01일 (월)", TableDateStep::Days(1), ["0001년 01월 02일 (화)", "0001년 01월 03일 (수)", "0001년 01월 04일 (목)"]),
        // One-digit Korean months and days are accepted. Every value keeps the seed's month and day widths.
        ("2024년 2월 29일", TableDateStep::Days(1), ["2024년 3월 01일", "2024년 3월 02일", "2024년 3월 03일"]),
        ("2024년 02월 9일", TableDateStep::Days(1), ["2024년 02월 10일", "2024년 02월 11일", "2024년 02월 12일"]),
        ("2024년 1월 3일 (수)", TableDateStep::Days(7), ["2024년 1월 10일 (수)", "2024년 1월 17일 (수)", "2024년 1월 24일 (수)"]),
    ] {
        let (mut document, seed) = sample(date);
        let checkpoint = document.checkpoint().unwrap();
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        assert_eq!(document.preview_table_dates(seed, (3, 0), step).unwrap(), expected);
        assert_eq!(document.fill_table_dates(seed, (3, 0), step), Ok(3));
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let table = reopened.tables_in_paragraph(ANCHOR).unwrap()[0];
            assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, ..seed }).unwrap(), date);
            for (index, value) in expected.iter().enumerate() {
                let target = CellParagraph { table, row: index as u16 + 1, ..seed };
                assert_eq!(reopened.cell_paragraph_text(target).unwrap(), *value);
                assert_eq!(reopened.cell_paragraph_text(CellParagraph { column: 1, ..target }).unwrap(), "");
            }
        }
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }
}

#[test]
fn date_fill_restores_earlier_targets_when_a_later_cell_is_merged() {
    let (mut document, seed) = sample("2024-02-28");
    document.merge_table_cells(seed.table, (3, 0), (3, 1)).unwrap();
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(
        document.fill_table_dates(seed, (3, 0), TableDateStep::Days(1)),
        Err(TableDateFillError::Edit(EditDocumentError::UnsupportedContent)),
    );
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
}

#[test]
fn n010_straight_date_fill_rejects_a_protected_seed_in_both_formats() {
    use rhwp::{DocumentCore, model::control::Control, serializer::{serialize_hwp, serialize_hwpx}};

    let (source, seed) = sample("2024-02-28");
    let bytes = source.encode(DocumentFormat::Hwp).unwrap();
    let mut model = DocumentCore::from_bytes(&bytes).unwrap().document().clone();
    let Control::Table(table) = &mut model.sections[0].paragraphs[0].controls[seed.table.control]
        else { panic!("date fixture table") };
    let seed_index = table.cell_index_at(0, 0).unwrap();
    table.cells[seed_index].set_cell_protect(true);
    for format in FORMATS {
        let bytes = match format {
            DocumentFormat::Hwp => serialize_hwp(&model).unwrap(),
            DocumentFormat::Hwpx => serialize_hwpx(&model).unwrap(),
        };
        let parsed = DocumentCore::from_bytes(&bytes).unwrap();
        let Control::Table(table) = &parsed.document().sections[0].paragraphs[0].controls[seed.table.control]
            else { panic!("saved date fixture table") };
        assert!(table.cells[table.cell_index_at(0, 0).unwrap()].cell_protect());
        assert!((1..4).all(|row| !table.cells[table.cell_index_at(row, 0).unwrap()].cell_protect()));
        let mut document = open_document(&bytes).unwrap();
        let seed = CellParagraph { table: document.tables_in_paragraph(ANCHOR).unwrap()[0], ..seed };
        let before = document.encode(format).unwrap();
        let step = TableDateStep::Days(1);
        let error = TableDateFillError::Edit(EditDocumentError::UnsupportedContent);
        assert_eq!(document.preview_table_dates(seed, (3, 0), step), Err(error));
        assert_eq!(document.fill_table_dates(seed, (3, 0), step), Err(error));
        assert_eq!(document.encode(format).unwrap(), before);
    }
}

#[test]
fn invalid_date_and_out_of_range_series_are_rejected() {
    for date in [
        "1900-02-29", "9999-12-31", "1900.02.29", "9999.12.31", "2024.01-31", "2024-01.31", "2024.1.31",
        "1900년 02월 29일", "9999년 12월 31일", "2024년02월 29일", "2024년 2월 30일", "2023년 2월 29일",
        "2024년 002월 29일", "2024년 2월 9일 (목)", "2024년 02월 ２９일", "2024년  02월 29일", "2024년 02월 29일 ",
        "2024년 02월 29일 (금)", "2024년 02월 29일 (목요일)", "2024년 02월 29일(목)",
        "2024년 02월 29일  (목)", "2024년 02월 29일 (목) ", "2024년 02월 29일 （목）",
        "2024년 02월 29일 ()", "2024-02-29 (목)", "2024.02.29 (목)", "9999년 12월 31일 (금)",
    ] {
        let (mut document, seed) = sample(date);
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        assert_eq!(document.preview_table_dates(seed, (1, 0), TableDateStep::Days(1)), Err(TableDateFillError::InvalidDate));
        assert_eq!(document.fill_table_dates(seed, (1, 0), TableDateStep::Days(1)), Err(TableDateFillError::InvalidDate));
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }
}
