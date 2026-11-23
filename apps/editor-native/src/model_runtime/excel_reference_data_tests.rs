use std::{fs, io::{Cursor, Write}};
use sha2::Digest;

use super::*;
use crate::{
    reference_transfer::ReferenceTransferError,
    temporary_references::{ExcelReference, TemporaryReferenceError},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

fn fixture(target: &str, second_name: &str, amount: &str) -> Vec<u8> {
    let workbook = format!(r#"<workbook xmlns="{NS}" xmlns:r="{REL}"><sheets>
      <sheet name="현행" sheetId="1" r:id="rId1"/><sheet name="{second_name}" sheetId="2" r:id="rId2"/>
    </sheets></workbook>"#);
    let relationships = format!(r#"<Relationships xmlns="{PACKAGE_REL}">
      <Relationship Id="rId1" Type="{REL}/worksheet" Target="{target}"/>
      <Relationship Id="rId2" Type="{REL}/worksheet" Target="/xl/worksheets/older.xml"/>
      <Relationship Id="rId3" Type="{REL}/sharedStrings" Target="sharedStrings.xml"/>
    </Relationships>"#);
    let shared = format!(r#"<sst xmlns="{NS}"><si><r><t xml:space="preserve">근거 </t></r><r><t>&amp; 😀</t></r></si></sst>"#);
    let current = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="1">
      <c r="A1" t="s"><v>0</v></c><c r="B1"><v>{amount}</v></c><c r="C1" t="inlineStr"><is><t>미선택</t></is></c>
      <c r="D1"><f>B1*3</f><v>144000</v></c><c r="E1"/><c r="F1" t="b"><v>1</v></c>
    </row></sheetData></worksheet>"#);
    let older = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="1"><c r="B1"><v>36000</v></c></row></sheetData></worksheet>"#);
    let root = format!(r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="root" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#);
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
      <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
      <Default Extension="xml" ContentType="application/xml"/>
      <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
      <Override PartName="/xl/worksheets/current.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
      <Override PartName="/xl/worksheets/older.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
      <Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>
    </Types>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let option = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (path, text) in [
        ("[Content_Types].xml", types), ("_rels/.rels", root.as_str()),
        ("xl/workbook.xml", workbook.as_str()), ("xl/_rels/workbook.xml.rels", relationships.as_str()),
        ("xl/sharedStrings.xml", shared.as_str()), ("xl/worksheets/current.xml", current.as_str()),
        ("xl/worksheets/older.xml", older.as_str()),
    ] {
        zip.start_file(path, option).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn excel_reference_reads_exact_sheets_and_approves_only_one_stored_cell_value() {
    use serde_json::{Value, json};

    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("예산.xlsx");
    let original = fixture("worksheets/current.xml", "이전", "48000.00");
    fs::write(&path, &original).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let mut book = ExcelReference::attach(&mut store, &path).unwrap();
    assert_eq!(book.sheet_names(&mut store).unwrap(), ["이전", "현행"]);
    let current = book.cite_cell(&mut store, "현행", "b1").unwrap().unwrap();
    let prior = book.cite_cell(&mut store, "이전", "B1").unwrap().unwrap();
    let shared = book.cite_cell(&mut store, "현행", "A1").unwrap().unwrap();
    assert_eq!((current.sheet(), current.cell(), current.bytes()), ("현행", "B1", 0..8));
    assert_eq!(book.read_citation(&mut store, &current).unwrap(), "48000.00");
    assert_eq!(book.read_citation(&mut store, &prior).unwrap(), "36000");
    assert_eq!(book.read_citation(&mut store, &shared).unwrap(), "근거 & 😀");
    assert_eq!(shared.bytes(), 0.."근거 & 😀".len());
    assert!(book.cite_cell(&mut store, "현행", "D1").unwrap().is_none());
    assert!(book.cite_cell(&mut store, "현행", "E1").unwrap().is_none());
    assert!(book.cite_cell(&mut store, "현행", "Z1").unwrap().is_none());
    assert!(matches!(book.cite_cell(&mut store, "없는 시트", "B1"), Err(TemporaryReferenceError::UnknownExcelSheet)));
    assert!(matches!(book.cite_cell(&mut store, "현행", "XFE1"), Err(TemporaryReferenceError::InvalidExcelCell)));
    assert_eq!(book.load_citation(&mut store, &current).unwrap(), original);

    let model = ModelSelection::gemini("gemini-excel-synthetic".into()).unwrap();
    let review = book.capture_review(&mut store, &model, &current).unwrap();
    assert_eq!((review.model(), review.destination(), review.label(), review.excerpt()),
        (&model, model.destination().as_str(), "예산.xlsx", "48000.00"));
    assert_eq!(review.citation(), &current);
    let payload = book.consume_approval(&mut store, &model, review.approve()).unwrap().encode(&model).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&payload).unwrap(), json!({
        "type": "jueony_reference_data", "citations": [{
            "label": "예산.xlsx", "location": {"kind": "excel_cell", "sheet": "현행", "cell": "B1"},
            "bytes": {"start": 0, "end": 8}, "excerpt": "48000.00",
        }]
    }));

    let approve = book.capture_review(&mut store, &model, &current).unwrap().approve();
    let changed_model = ModelSelection::gemini("gemini-changed".into()).unwrap();
    assert!(matches!(book.consume_approval(&mut store, &changed_model, approve),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::ModelChanged))));
    let approve = book.capture_review(&mut store, &model, &current).unwrap().approve();
    store.apply(WorkspaceCommand::CreateThread { workspace, title: "타 채팅" }).unwrap();
    assert!(matches!(book.consume_approval(&mut store, &model, approve), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchThread { workspace, thread }).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(book.read_citation(&mut store, &current), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

    let approve = book.capture_review(&mut store, &model, &current).unwrap().approve();
    let replacement = fixture("worksheets/current.xml", "과거", "48000.00");
    let original_sha = sha2::Sha256::digest(&original);
    let replacement_sha = sha2::Sha256::digest(&replacement);
    assert_ne!(original_sha, replacement_sha);
    fs::write(&path, &replacement).unwrap();
    assert!(matches!(book.consume_approval(&mut store, &model, approve), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(book.load_citation(&mut store, &current), Err(TemporaryReferenceError::SourceChanged)));
    assert_eq!(sha2::Sha256::digest(fs::read(path).unwrap()), replacement_sha);
    book.close();
    assert!(matches!(book.sheet_names(&mut store), Err(TemporaryReferenceError::Closed)));
}

#[test]
fn excel_reference_rejects_bad_zip_missing_and_ambiguous_worksheets() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("잘못된.xlsx");
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    for bytes in [
        b"PK\x03\x04 broken".to_vec(),
        fixture("worksheets/absent.xml", "이전", "48000.00"),
        fixture("https://example.invalid/external.xml", "이전", "48000.00"),
        fixture("worksheets/current.xml", "현행", "48000.00"),
        fixture("worksheets/current.xml", "이전", "malformed number"),
    ] {
        fs::write(&path, &bytes).unwrap();
        let hash = sha2::Sha256::digest(&bytes);
        assert!(matches!(ExcelReference::attach(&mut store, &path), Err(TemporaryReferenceError::InvalidExcelDocument)));
        assert_eq!(sha2::Sha256::digest(fs::read(&path).unwrap()), hash);
    }
}
