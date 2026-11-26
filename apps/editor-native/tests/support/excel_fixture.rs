use std::io::{Cursor, Write};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

pub fn fixture(target: &str, second_name: &str, amount: &str) -> Vec<u8> {
    fixture_with_text(target, second_name, amount, "미선택")
}

pub fn fixture_with_text(target: &str, second_name: &str, amount: &str, text: &str) -> Vec<u8> {
    package(target, second_name, amount, text, "")
}

pub fn ranked_fixture(previous_sheet: &str) -> Vec<u8> {
    package("worksheets/current.xml", previous_sheet, "48000", "CITE-48000 EXCEL-FIRST", r#"
      <row r="2"><c r="C2" t="inlineStr"><is><t>둘째 CITE-48000</t></is></c></row>
      <row r="10"><c r="C10" t="inlineStr"><is><t>열째 CITE-48000</t></is></c></row>
    "#)
}

pub fn budget_cell_fixture() -> Vec<u8> {
    package("worksheets/current.xml", "이전", "12000000", "제목", r#"
      <row r="2"><c r="B2"><v>11000000</v></c><c r="C2"><v>14500000</v></c></row>
    "#)
}

pub fn repeated_cells(count: usize) -> Vec<u8> {
    let rows = (2..count + 2).map(|row| format!(
        r#"<row r="{row}"><c r="C{row}" t="inlineStr"><is><t>SYNTHETIC-{row:06}</t></is></c></row>"#
    )).collect::<String>();
    package("worksheets/current.xml", "이전", "48000", "제목", &rows)
}

fn package(target: &str, second_name: &str, amount: &str, text: &str, rows: &str) -> Vec<u8> {
    let workbook = format!(r#"<workbook xmlns="{NS}" xmlns:r="{REL}"><sheets>
      <sheet name="현행" sheetId="1" r:id="rId1"/><sheet name="{second_name}" sheetId="2" r:id="rId2"/>
      <sheet name="숨김" sheetId="3" r:id="rId4" state="hidden"/>
      <sheet name="매우 숨김" sheetId="4" r:id="rId5" state="veryHidden"/>
    </sheets></workbook>"#);
    let relationships = format!(r#"<Relationships xmlns="{PACKAGE_REL}">
      <Relationship Id="rId1" Type="{REL}/worksheet" Target="{target}"/>
      <Relationship Id="rId2" Type="{REL}/worksheet" Target="/xl/worksheets/older.xml"/>
      <Relationship Id="rId3" Type="{REL}/sharedStrings" Target="sharedStrings.xml"/>
      <Relationship Id="rId4" Type="{REL}/worksheet" Target="worksheets/hidden.xml"/>
      <Relationship Id="rId5" Type="{REL}/worksheet" Target="worksheets/very-hidden.xml"/>
    </Relationships>"#);
    let shared = format!(r#"<sst xmlns="{NS}"><si><r><t xml:space="preserve">근거 </t></r><r><t>&amp; 😀</t></r></si></sst>"#);
    let current = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="1">
      <c r="A1" t="s"><v>0</v></c><c r="B1"><v>{amount}</v></c><c r="C1" t="inlineStr"><is><t>{text}</t></is></c>
      <c r="D1"><f>B1*3</f><v>144000</v></c><c r="E1"/><c r="F1" t="b"><v>1</v></c>
    </row>{rows}</sheetData></worksheet>"#);
    let older = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="1"><c r="B1"><v>36000</v></c></row></sheetData></worksheet>"#);
    let hidden = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="1"><c r="B1" t="inlineStr"><is><t>HIDDEN-ONLY {amount} {text}</t></is></c></row></sheetData></worksheet>"#);
    let root = format!(r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="root" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#);
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
      <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
      <Default Extension="xml" ContentType="application/xml"/>
      <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
      <Override PartName="/xl/worksheets/current.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
      <Override PartName="/xl/worksheets/older.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
      <Override PartName="/xl/worksheets/hidden.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
      <Override PartName="/xl/worksheets/very-hidden.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
      <Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>
    </Types>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let option = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (path, text) in [
        ("[Content_Types].xml", types), ("_rels/.rels", root.as_str()),
        ("xl/workbook.xml", workbook.as_str()), ("xl/_rels/workbook.xml.rels", relationships.as_str()),
        ("xl/sharedStrings.xml", shared.as_str()), ("xl/worksheets/current.xml", current.as_str()),
        ("xl/worksheets/older.xml", older.as_str()),
        ("xl/worksheets/hidden.xml", hidden.as_str()), ("xl/worksheets/very-hidden.xml", hidden.as_str()),
    ] {
        zip.start_file(path, option).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub fn date_style_fixture(epoch: &str) -> Vec<u8> {
    let root = format!(r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="r" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#);
    let book = format!(r#"<workbook xmlns="{NS}" xmlns:r="{REL}"><workbookPr date1904="{epoch}"/><sheets><sheet name="일정" sheetId="1" r:id="r1"/></sheets></workbook>"#);
    let links = format!(r#"<Relationships xmlns="{PACKAGE_REL}">
        <Relationship Id="r1" Type="{REL}/worksheet" Target="worksheets/sheet.xml"/>
        <Relationship Id="r2" Type="{REL}/styles" Target="styles.xml"/>
    </Relationships>"#);
    let styles = format!(r#"<styleSheet xmlns="{NS}">
        <numFmts count="1"><numFmt numFmtId="164" formatCode="yyyy년 m월 d일"/></numFmts>
        <cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/>
            <xf numFmtId="164"/><xf numFmtId="14" applyNumberFormat="0"/></cellXfs>
    </styleSheet>"#);
    let sheet = format!(r#"<worksheet xmlns="{NS}"><sheetData><row r="12">
        <c r="A12" s="1"><v>61</v></c><c r="B12"><v>61</v></c><c r="C12" s="2"><v>61</v></c>
        <c r="D12" s="3"><v>61</v></c><c r="E12" s="1"><v>60</v></c>
        <c r="F12" s="1"><v>0</v></c><c r="G12" s="1"><v>61.5</v></c>
        <c r="H12" s="1"><v>59</v></c>
    </row></sheetData></worksheet>"#);
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
        <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
        <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
        <Override PartName="/xl/worksheets/sheet.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
        <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
    </Types>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (part, contents) in [
        ("[Content_Types].xml", types), ("_rels/.rels", &root),
        ("xl/workbook.xml", &book), ("xl/_rels/workbook.xml.rels", &links),
        ("xl/styles.xml", &styles), ("xl/worksheets/sheet.xml", &sheet),
    ] {
        zip.start_file(part, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
