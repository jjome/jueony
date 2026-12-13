use std::collections::BTreeMap;

use ::rhwp::model::{control::{Control, FieldType}, document::Section, paragraph::Paragraph, raw_provenance::section_model_digest};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_fill::resolve_fill_cell;
use super::table_calculation::parse_table_number;
use super::table_rows::simple_grid_page;
use super::{body_table, EngineDocument};
use crate::{CellParagraph, EditDocumentError, TableAddress, TableCalculationError, TableNumberFormat, TablePrecision};

struct FormulaFillPlan {
    cells: Vec<(CellParagraph, String)>,
    grid_page: Option<u32>,
}

const HWP_SUM_COPY_LIMIT: usize = crate::VerifiedHwpSumCopy::MAX_SOURCE_BYTES;

fn hwp_sum_field_records(body: &[u8], command: &str, displayed: u8) -> Option<(Vec<u8>, Vec<u8>)> {
    use ::rhwp::parser::{record::Record, tags};
    let records = Record::read_all(body).ok()?;
    let mut formulas = records.iter().filter(|record| record.tag_id == tags::HWPTAG_CTRL_HEADER
        && record.data.starts_with(&tags::FIELD_FORMULA.to_le_bytes()));
    let formula = &formulas.next()?.data;
    let command_bytes: Vec<_> = command.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let command_end = 11 + command_bytes.len();
    if formulas.next().is_some() || u16::from_le_bytes(formula.get(9..11)?.try_into().ok()?) as usize != command_bytes.len() / 2
        || formula.get(11..command_end)? != command_bytes
    {
        return None;
    }
    let mut paragraphs = records.iter().filter(|record| record.tag_id == tags::HWPTAG_PARA_TEXT
        && record.data.starts_with(&[3, 0, b'u', b'm', b'f', b'%']));
    let text = &paragraphs.next()?.data;
    let end = text.get(18..34)?;
    if paragraphs.next().is_some() || text.get(16..18)? != [displayed, 0]
        || end[..6] != [4, 0, b'u', b'm', b'f', *formula.get(8)?] || end[14..] != [4, 0]
    {
        return None;
    }
    Some(([&formula[..9], &formula[command_end..]].concat(), [&text[..16], &text[18..]].concat()))
}

fn verify_hwp_sum_copy(original: &[u8], candidate: &[u8], old: &str, new: &str) -> Option<()> {
    use ::rhwp::parser::cfb_reader::CfbReader;
    const SECTION: &str = "/BodyText/Section0";
    if original.len().max(candidate.len()) > HWP_SUM_COPY_LIMIT { return None; }
    let mut before = CfbReader::open(original).ok()?;
    let mut after = CfbReader::open(candidate).ok()?;
    let mut streams = before.list_streams();
    let mut saved = after.list_streams();
    streams.sort_unstable();
    saved.sort_unstable();
    if streams != saved || streams.iter().any(|name| name.to_ascii_lowercase().contains("sign"))
        || streams.iter().filter(|name| name.starts_with("/BodyText/")).map(String::as_str).ne([SECTION])
    {
        return None;
    }
    let flags = |reader: &mut CfbReader| {
        let header = reader.read_file_header().ok()?;
        let flags = u32::from_le_bytes(header.get(36..40)?.try_into().ok()?);
        (flags & !1 == 0).then_some(flags & 1 != 0)
    };
    let before_compressed = flags(&mut before)?;
    let after_compressed = flags(&mut after)?;
    let mut expected = before.read_body_text_section_limited(0, before_compressed, HWP_SUM_COPY_LIMIT).ok()?;
    let actual = after.read_body_text_section_limited(0, after_compressed, HWP_SUM_COPY_LIMIT).ok()?;
    match (old.as_bytes(), new.as_bytes()) {
        ([old], [new]) if old.is_ascii_digit() && new.is_ascii_digit() => {
            verify_equal_width_sum_body(&mut expected, &actual, *old, *new)?;
        }
        _ if is_one_digit_sum(old) && is_two_digit_sum(new)
            || is_two_digit_sum(old) && (is_one_digit_sum(new) || is_two_digit_sum(new)) => {
            verify_sum_body_with_two_digit_value(&expected, &actual, old, new)?;
        }
        _ => return None,
    }
    for path in streams.iter().filter(|path| path.as_str() != SECTION) {
        if before.read_stream_raw_limited(path, HWP_SUM_COPY_LIMIT).ok()? != after.read_stream_raw_limited(path, HWP_SUM_COPY_LIMIT).ok()? {
            return None;
        }
    }
    Some(())
}

fn verify_equal_width_sum_body(expected: &mut [u8], actual: &[u8], old: u8, new: u8) -> Option<()> {
    let command = |digit| format!("=SUM(A1:A2)??%.0f;;{}", char::from(digit));
    if hwp_sum_field_records(expected, &command(old), old)? != hwp_sum_field_records(actual, &command(new), new)? {
        return None;
    }
    let substitute = |body: &mut [u8], needle: &[u8], digit| {
        let mut offsets = body.windows(needle.len()).enumerate().filter_map(|(offset, bytes)| (bytes == needle).then_some(offset));
        let offset = offsets.next()?;
        if offsets.next().is_some() || body[offset + digit] != old { return None; }
        body[offset + digit] = new;
        Some(())
    };
    let command_bytes: Vec<_> = command(old).encode_utf16().flat_map(u16::to_le_bytes).collect();
    substitute(expected, &command_bytes, command_bytes.len() - 2)?;
    substitute(expected, &[old, 0, 4, 0, b'u', b'm', b'f', 8], 0)?;
    (&*expected == actual).then_some(())
}

fn is_two_digit_sum(value: &str) -> bool {
    matches!(value.as_bytes(), [b'1'..=b'9', ones] if ones.is_ascii_digit())
}

fn is_one_digit_sum(value: &str) -> bool {
    matches!(value.as_bytes(), [digit] if digit.is_ascii_digit())
}

fn verify_sum_body_with_two_digit_value(original: &[u8], candidate: &[u8], old: &str, new: &str) -> Option<()> {
    use ::rhwp::parser::{record::Record, tags};

    let encode = |records: &[Record]| -> Option<Vec<u8>> {
        let mut body = Vec::new();
        for record in records {
            let size = u32::try_from(record.data.len()).ok()?;
            let header = u32::from(record.tag_id) | (u32::from(record.level) << 10) | (size.min(0xfff) << 20);
            body.extend_from_slice(&header.to_le_bytes());
            if size >= 0xfff { body.extend_from_slice(&size.to_le_bytes()); }
            body.extend_from_slice(&record.data);
        }
        Some(body)
    };
    let mut records = Record::read_all(original).ok()?;
    if encode(&records)? != original { return None; }
    let utf16 = |value: &str| value.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
    let old_command = utf16(&format!("=SUM(A1:A2)??%.0f;;{old}"));
    let new_command = utf16(&format!("=SUM(A1:A2)??%.0f;;{new}"));
    let old_display = utf16(old);
    let new_display = utf16(new);
    let mut command = None;
    let mut display = None;
    for (index, record) in records.iter_mut().enumerate() {
        let data = &mut record.data;
        if record.tag_id == tags::HWPTAG_CTRL_HEADER && data.starts_with(&tags::FIELD_FORMULA.to_le_bytes()) {
            let end = 11 + old_command.len();
            if command.replace(index).is_some()
                || data.get(9..11)? != (old_command.len() as u16 / 2).to_le_bytes()
                || data.get(11..end)? != old_command.as_slice()
            { return None; }
            data.splice(9..end, (new_command.len() as u16 / 2).to_le_bytes().into_iter().chain(new_command.iter().copied()));
        } else if record.tag_id == tags::HWPTAG_PARA_TEXT && data.starts_with(&[3, 0, b'u', b'm', b'f', b'%']) {
            let end = 16 + old_display.len();
            if display.replace(index).is_some() || data.get(16..end)? != old_display.as_slice()
                || data.get(end..end + 6)? != [4, 0, b'u', b'm', b'f', 8]
                || data.get(end + 14..end + 16)? != [4, 0]
            { return None; }
            data.splice(16..end, new_display.iter().copied());
        }
    }
    let owner = |child: usize| {
        let level = records[child].level;
        let index = records[..child].iter().rposition(|record| record.level < level)?;
        let header = &records[index];
        (header.tag_id == tags::HWPTAG_PARA_HEADER && header.level + 1 == level).then_some(index)
    };
    let header = owner(display?)?;
    if owner(command?)? != header { return None; }
    let header = &mut records[header];
    let old_units = u32::try_from(old_display.len() / 2).ok()?;
    let new_units = u32::try_from(new_display.len() / 2).ok()?;
    let old_count = 17 + old_units;
    if header.level != 2 || header.data.len() != 24 || header.data.get(..4)? != (0x8000_0000 | old_count).to_le_bytes() {
        return None;
    }
    let count = u32::from_le_bytes(header.data[..4].try_into().ok()?);
    let new_count = (count & 0x7fff_ffff).checked_sub(old_units)?.checked_add(new_units)?;
    header.data[..4].copy_from_slice(&((count & 0x8000_0000) | new_count).to_le_bytes());
    (encode(&records)? == candidate).then_some(())
}

fn fixed_value_style(paragraph: &Paragraph) -> Option<(u8, u16, u32)> {
    let font = paragraph.char_shapes.first().map_or(0, |shape| shape.char_shape_id);
    (!paragraph.text.chars().any(char::is_control)
        && paragraph.char_shapes.iter().all(|shape| shape.char_shape_id == font))
        .then_some((paragraph.style_id, paragraph.para_shape_id, font))
}

#[cfg(test)]
mod stored_sum_probe {
    use super::*;
    use crate::{BodyParagraph, CellTextRange, DocumentFormat, NewDocument, PageRange};
    use ::rhwp::model::raw_provenance::record_digest;

    fn hwp_sum_records(bytes: &[u8], command: &str, displayed: &str) -> (Vec<u8>, Vec<u8>) {
        use ::rhwp::parser::{cfb_reader::CfbReader, record::Record, tags};
        let mut reader = CfbReader::open(bytes).unwrap();
        let header = reader.read_file_header().unwrap();
        let section = reader.read_body_text_section(0, header[36] & 1 != 0, false).unwrap();
        let records = Record::read_all(&section).unwrap();
        let formulas = records.iter().filter(|record| record.tag_id == tags::HWPTAG_CTRL_HEADER
            && record.data.starts_with(&tags::FIELD_FORMULA.to_le_bytes())).collect::<Vec<_>>();
        let [formula] = formulas.as_slice() else { panic!("expected one raw formula control") };
        let command_bytes = command.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        let command_end = 11 + command_bytes.len();
        assert_eq!(u16::from_le_bytes(formula.data[9..11].try_into().unwrap()) as usize,
            command_bytes.len() / 2);
        assert_eq!(&formula.data[11..command_end], command_bytes);
        let control = [&formula.data[..9], &formula.data[command_end..]].concat();
        let begin = [0x03, 0x00, b'u', b'm', b'f', b'%'];
        let paragraphs = records.iter().filter(|record| record.tag_id == tags::HWPTAG_PARA_TEXT
            && record.data.starts_with(&begin)).collect::<Vec<_>>();
        let [paragraph] = paragraphs.as_slice() else { panic!("expected one formula text record") };
        let displayed = displayed.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        let text_end = 16 + displayed.len();
        assert_eq!(&paragraph.data[16..text_end], displayed);
        let end = &paragraph.data[text_end..text_end + 16];
        assert_eq!(&end[..6], &[0x04, 0x00, b'u', b'm', b'f', formula.data[8]]);
        assert_eq!(&end[14..], &[0x04, 0x00]);
        let markers = [&paragraph.data[..16], &paragraph.data[text_end..]].concat();
        (control, markers)
    }

    #[test]
    fn n009_stored_sum_accepts_one_direct_cell_without_widening_the_grammar() {
        for expression in ["=SUM(A2)", "=SUM(AA12)", "=SUM(A1:A2)"] {
            assert!(direct_sum_reference(expression), "{expression}");
        }
        for expression in ["=SUM(A0)", "=SUM(A2,A3)", "=SUM(A2+1)", "=SUM(A3:A2)", "=SUM(Sheet1!A2)"] {
            assert!(!direct_sum_reference(expression), "{expression}");
        }
    }

    #[test]
    #[ignore = "requires a local HWP path list in JUEONY_N009_HWP_INPUTS"]
    fn n009_refresh_stored_sum_witness_corpus() {
        use ::rhwp::model::control::FieldType;
        let list = std::env::var_os("JUEONY_N009_HWP_INPUTS").expect("path list required");
        let mut opened = 0;
        let mut failed = 0;
        let mut formulas = 0;
        for path in std::fs::read_to_string(list).unwrap().lines().filter(|line| !line.is_empty()) {
            let bytes = std::fs::read(path).unwrap();
            let core = match ::rhwp::DocumentCore::from_bytes(&bytes) {
                Ok(core) => core,
                Err(error) => {
                    println!("unreadable {path}: {error}");
                    failed += 1;
                    continue;
                }
            };
            opened += 1;
            for entry in core.collect_all_fields() {
                if entry.field.field_type == FieldType::Formula {
                    formulas += 1;
                    println!("FORMULA {path}: pages={} location={:?} field_id={} properties={:#x} extra={:#x}",
                        core.page_count(), entry.location, entry.field.field_id,
                        entry.field.properties, entry.field.extra_properties);
                }
            }
        }
        assert!(opened > 0);
        println!("HWP corpus: opened={opened}, unreadable={failed}, formula_fields={formulas}");
    }

    #[test]
    fn n009_refresh_stored_sum_witness() {
        stored_sum_witness(false, None);
    }

    #[test]
    #[ignore = "strict candidate gate; run explicitly with the pinned Windows engine"]
    fn n009_hwp_sum_exact_same_width_candidate() {
        stored_sum_witness(true, None);
    }

    #[test]
    #[ignore = "writes only synthetic files into the specified disposable proof directory"]
    fn n009_hwp_sum_write_bound_source_proof() {
        let folder = std::env::var_os("JUEONY_N009_BOUND_SUM_PROOF").expect("disposable proof directory");
        stored_sum_witness(true, Some(std::path::Path::new(&folder)));
    }

    fn single_digit(text: &str) -> Option<u8> {
        match text.as_bytes() {
            [digit] if digit.is_ascii_digit() => Some(*digit),
            _ => None,
        }
    }

    // Test-only oracle for the same one-digit direct-SUM record shape.
    fn candidate_from_stored_hwp(original: &[u8]) -> Option<Vec<u8>> {
        let mut document = EngineDocument::open(original).ok()?;
        if document.opened_format != Some(DocumentFormat::Hwp) || document.core.page_count() != 1 {
            return None;
        }
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let addresses = document.tables_in_paragraph(anchor).ok()?;
        let [table] = addresses.as_slice() else { return None; };
        let target = CellParagraph { table: *table, row: 0, column: 1, paragraph: 0 };
        let model = body_table(&document.core, *table)?;
        if (model.row_count, model.col_count, model.cells.len()) != (2, 3, 6)
            || model.caption.is_some() || model.common.size_protect
            || model.cells.iter().any(|cell| (cell.row_span, cell.col_span) != (1, 1)
                || cell.cell_protect() || cell.is_header)
        {
            return None;
        }
        let (index, field, displayed) = document.stored_formula_field(target)?;
        let (sum, precision) = ("=SUM(A1:A2)", "%.0f");
        let old = single_digit(displayed)?;
        let command = format!("{sum}??{precision};;{displayed}");
        if field.command != command || document.stored_table_formula(target) != Some(sum)
            || document.encode(DocumentFormat::Hwp).ok()? != original
        {
            return None;
        }
        let id = field.field_id;
        let preview = document.core.preview_table_formula_field(0, 0, table.control, index, id, &command, sum, precision).ok()?;
        let preview: serde_json::Value = serde_json::from_str(&preview).ok()?;
        let calculated = preview["value"].as_str()?;
        let new = single_digit(calculated)?;
        if new == old || preview["dependentChanges"] != serde_json::json!([]) {
            return None;
        }
        let mut expected = document.layout(PageRange(0..1)).ok()?;
        let [page] = expected.pages.as_mut_slice() else { return None; };
        let owner = page.table_cells.iter().find(|cell| (cell.table, cell.row, cell.column) == (*table, 0, 1))?.bounds;
        let mut cached_result = page.text.iter_mut().filter(|run| {
            let x = run.bounds.x + run.bounds.width / 2.0;
            let y = run.bounds.y + run.bounds.height / 2.0;
            run.text == displayed && x >= owner.x && x < owner.x + owner.width
                && y >= owner.y && y < owner.y + owner.height
        });
        let result = cached_result.next()?;
        if cached_result.next().is_some() {
            return None;
        }
        result.text = calculated.into();
        let displayed = displayed.to_owned();
        document.core.update_table_formula_field(0, 0, table.control, index, id, &command, sum, precision).ok()?;
        if document.layout(PageRange(0..1)).ok()? != expected {
            return None;
        }
        let candidate = document.encode(DocumentFormat::Hwp).ok()?;
        let updated_command = format!("{sum}??{precision};;{calculated}");
        if !compare_hwp_sum_copy(original, &candidate, Some((old, new))).is_empty()
            || hwp_sum_records(original, &command, &displayed) != hwp_sum_records(&candidate, &updated_command, calculated)
        {
            return None;
        }
        let reopened = EngineDocument::open(&candidate).ok()?;
        if reopened.stored_table_formula(target) != Some(sum) || reopened.layout(PageRange(0..1)).ok()? != expected {
            return None;
        }
        Some(candidate)
    }

    #[test]
    #[ignore = "consumes source.hwp from the disposable bound-source proof directory"]
    fn n009_hwp_input_cfbs_generate_and_reopen_verified_candidate() {
        use std::io::Write;
        let folder = std::env::var_os("JUEONY_N009_BOUND_SUM_PROOF").expect("disposable proof directory");
        let folder = std::path::Path::new(&folder);
        let source = folder.join("source.hwp");
        let input = std::fs::read(&source).unwrap();
        let candidate = candidate_from_stored_hwp(&input).expect("stored HWP must satisfy the exact 3 -> 9 proof");
        assert!(candidate_from_stored_hwp(&candidate).is_none());
        assert!(candidate_from_stored_hwp(b"invalid HWP").is_none());
        assert_eq!(candidate, std::fs::read(folder.join("candidate.hwp")).unwrap());
        let output = folder.join("candidate-from-source.hwp");
        let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(&output).unwrap();
        file.write_all(&candidate).unwrap();
        drop(file);
        let stored = std::fs::read(output).unwrap();
        assert_eq!(stored, candidate);
        assert!(EngineDocument::open(&stored).is_ok());
        assert_eq!(std::fs::read(source).unwrap(), input);
    }

    // Compare the decompressed body byte-for-byte after constructing the two
    // expected substitutions. Every other CFB stream is compared as stored.
    fn compare_hwp_sum_copy(original: &[u8], copy: &[u8], digits: Option<(u8, u8)>) -> Vec<String> {
        use ::rhwp::parser::cfb_reader::CfbReader;
        let mut before = CfbReader::open(original).unwrap();
        let mut after = CfbReader::open(copy).unwrap();
        let mut streams = before.list_streams();
        streams.sort();
        let plain_unsigned = |reader: &mut CfbReader| {
            let header = reader.read_file_header().unwrap();
            let flags = u32::from_le_bytes(header[36..40].try_into().unwrap());
            flags & !1 == 0
        };
        if !plain_unsigned(&mut before) || !plain_unsigned(&mut after)
            || streams.iter().any(|name| name.to_ascii_lowercase().contains("sign"))
        {
            return vec!["unsupported HWP flags or signature stream".into()];
        }
        let mut written = after.list_streams();
        written.sort();
        let section = "/BodyText/Section0";
        if written != streams || streams.iter().filter(|name| name.starts_with("/BodyText/")).count() != 1
            || !streams.iter().any(|name| name == section)
        {
            return vec!["unexpected CFB stream set or body section".into()];
        }
        let body = |reader: &mut CfbReader| {
            let header = reader.read_file_header().unwrap();
            reader.read_body_text_section(0, header[36] & 1 != 0, false).unwrap()
        };
        let mut expected = body(&mut before);
        if let Some((old, new)) = digits {
            let substitute = |data: &mut [u8], needle: &[u8], digit: usize| {
                let mut offsets = data.windows(needle.len()).enumerate()
                    .filter_map(|(offset, bytes)| (bytes == needle).then_some(offset));
                let Some(offset) = offsets.next() else { return false; };
                if offsets.next().is_some() || data[offset + digit] != old { return false; }
                data[offset + digit] = new;
                true
            };
            let command = format!("=SUM(A1:A2)??%.0f;;{}", char::from(old)).encode_utf16()
                .flat_map(u16::to_le_bytes).collect::<Vec<_>>();
            // ASCII digit followed by the verified extended FORMULA end slot.
            if !substitute(&mut expected, &command, command.len() - 2)
                || !substitute(&mut expected, &[old, 0, 4, 0, b'u', b'm', b'f', 8], 0)
            {
                return vec!["missing or ambiguous raw field substitution".into()];
            }
        }
        let actual = body(&mut after);
        let mut differences = Vec::new();
        let mut compare = |path: &str, expected: &[u8], actual: &[u8]| {
            let first = expected.iter().zip(actual).position(|(left, right)| left != right);
            if first.is_some() || expected.len() != actual.len() {
                differences.push(format!(
                    "{path} digits={digits:?}: first difference {first:?}, expected {} bytes, got {}",
                    expected.len(), actual.len()
                ));
            }
        };
        compare(section, &expected, &actual);
        for path in streams.iter().filter(|path| path.as_str() != section) {
            let expected = before.read_stream_raw(path).unwrap();
            let actual = after.read_stream_raw(path).unwrap();
            compare(path, &expected, &actual);
        }
        differences
    }

    fn seeded_sum(first: &str, second: &str) -> (EngineDocument, TableAddress) {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.create_table_native(0, 0, 0, 2, 3).unwrap();
        let table = seed.tables_in_paragraph(anchor).unwrap()[0];
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for (row, column, value) in [(0, 0, first), (1, 0, second), (0, 2, "이웃🙂")] {
            seed.replace_cell_text(CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, value).unwrap();
        }
        let sum = "=SUM(A1:A2)";
        seed.fill_table_formulas(cell(0, 1), (0, 1), sum,
            TableNumberFormat { precision: TablePrecision::Integer, group_thousands: false }).unwrap();
        (seed, table)
    }

    /// The bound HWP sum copy (계산식 채우기's HWP proof) in Hangul 2024's Ctrl+N,T table, which
    /// splits at a page edge with 제목 줄 자동 반복 and no title cell (12-13), proves the same
    /// result, cells and page as in the table set not to split, and the copy keeps both settings.
    #[test]
    fn n009_bound_hwp_sum_copy_takes_a_table_split_like_hanguls() {
        use ::rhwp::model::table::TablePageBreak;
        let format = DocumentFormat::Hwp;
        let results: Vec<_> = [true, false].into_iter().map(|hangul| {
            let (mut seed, table) = seeded_sum("4", "5");
            if hangul {
                let section = &mut seed.core.document_mut().sections[0];
                section.raw_stream = None;
                let Control::Table(model) = &mut section.paragraphs[0].controls[table.control] else { panic!("table") };
                super::super::table_creation::split_at_page_edge_like_hangul(model);
            }
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let mut scratch = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            scratch.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, "8").unwrap();
            let bytes = scratch.encode(format).unwrap();
            let source = EngineDocument::open(&bytes).unwrap();
            let copy = source.prepare_bound_hwp_sum_copy(&bytes, cell(0, 1))
                .unwrap_or_else(|| panic!("Hangul {hangul}: no verified copy"));
            assert_eq!(source.encode(format).unwrap(), bytes);
            let reopened = EngineDocument::open(&copy.bytes).unwrap();
            let parts = reopened.stored_formula_parts(cell(0, 1)).map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()));
            let model = body_table(&reopened.core, table).unwrap();
            let settings = (model.page_break, model.repeat_header);
            let texts: Vec<_> = [(0, 0), (1, 0), (0, 2)].into_iter()
                .map(|(row, column)| reopened.cell_paragraph_text(cell(row, column)).unwrap().to_owned()).collect();
            ((copy.stored.clone(), copy.calculated.clone(), parts, texts, reopened.layout(PageRange(0..1)).unwrap()), settings)
        }).collect();
        let [(hangul, hangul_settings), (plain, plain_settings)] = results.as_slice() else { unreachable!() };
        assert_eq!((hangul.0.as_str(), hangul.1.as_str()), ("9", "12"));
        assert_eq!(hangul, plain);
        assert_eq!(*hangul_settings, (TablePageBreak::RowBreak, true));
        assert_eq!(*plain_settings, (TablePageBreak::None, false));
    }

    #[test]
    fn n009_bound_hwp_sum_copy_verifies_two_digit_results() {
        let format = DocumentFormat::Hwp;
        for (seed_operand, operand, stored, expected) in [
            ("5", "8", "9", Some("12")),
            ("5", "9", "9", Some("13")),
            ("4", "8", "8", Some("12")),
            ("5", "96", "9", None),
            ("8", "9", "12", Some("13")),
            ("8", "5", "12", Some("9")),
        ] {
            let (seed, table) = seeded_sum("4", seed_operand);
            let original = seed.encode(format).unwrap();
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let mut scratch = EngineDocument::open(&original).unwrap();
            scratch.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, operand).unwrap();
            let bytes = scratch.encode(format).unwrap();
            let source = EngineDocument::open(&bytes).unwrap();
            let target = cell(0, 1);
            assert_eq!(source.stored_formula_parts(target), Some(("=SUM(A1:A2)", "%.0f", stored)));
            let candidate = source.prepare_bound_hwp_sum_copy(&bytes, target);
            assert_eq!(candidate.as_ref().map(|copy| copy.calculated.as_str()), expected);
            if let Some(copy) = candidate {
                assert_eq!(copy.stored, stored);
                let reopened = EngineDocument::open(&copy.bytes).unwrap();
                assert_eq!(reopened.stored_formula_parts(target), Some(("=SUM(A1:A2)", "%.0f", expected.unwrap())));
                assert_eq!(reopened.cell_paragraph_text(cell(0, 2)), Ok("이웃🙂"));
                assert!(source.prepare_bound_hwp_sum_copy(&original, target).is_none());
                let mut tampered = reopened;
                tampered.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, "7").unwrap();
                assert!(verify_hwp_sum_copy(&bytes, &tampered.encode(format).unwrap(), stored, expected.unwrap()).is_none());
            }
            assert_eq!(source.encode(format).unwrap(), bytes);
        }
    }

    #[test]
    #[ignore = "strict one-digit HWP CFB oracle; run with the pinned Windows engine"]
    fn n009_hwp_dynamic_single_digit_cfb_oracle() {
        let format = DocumentFormat::Hwp;
        let (seed, table) = seeded_sum("2", "2");
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let mut source = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
        let replace = |doc: &mut EngineDocument, paragraph, bytes, text| {
            doc.replace_cell_text(CellTextRange { paragraph, bytes }, text).unwrap();
        };
        replace(&mut source, cell(1, 0), 0..1, "5");
        let input = source.encode(format).unwrap();
        let bytes = candidate_from_stored_hwp(&input).unwrap();
        let mut saved = EngineDocument::open(&bytes).unwrap();
        assert_eq!(saved.stored_formula_parts(cell(0, 1)), Some(("=SUM(A1:A2)", "%.0f", "7")));
        replace(&mut saved, cell(1, 0), 0..1, "6");
        assert!(!compare_hwp_sum_copy(&input, &saved.encode(format).unwrap(), Some((b'4', b'7'))).is_empty());
        replace(&mut source, cell(1, 0), 0..1, "9");
        assert!(candidate_from_stored_hwp(&source.encode(format).unwrap()).is_none());

        let mut duplicate = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
        duplicate.fill_table_formulas(cell(1, 1), (1, 1), "=SUM(A1:A2)",
            TableNumberFormat { precision: TablePrecision::Integer, group_thousands: false }).unwrap();
        let duplicate = duplicate.encode(format).unwrap();
        assert_eq!(compare_hwp_sum_copy(&duplicate, &duplicate, Some((b'4', b'7'))),
            ["missing or ambiguous raw field substitution"]);
    }

    fn stored_sum_witness(exact_hwp: bool, proof_directory: Option<&std::path::Path>) {
        let (seed, table) = seeded_sum("1", "2");
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        let sum = "=SUM(A1:A2)";
        let read = |document: &EngineDocument| {
            let model = body_table(&document.core, table).unwrap();
            let index = model.cell_index_at(0, 1).unwrap();
            let paragraph = &model.cells[index].paragraphs[0];
            let [Control::Field(field)] = paragraph.controls.as_slice() else { panic!("formula field missing") };
            let others = model.cells.iter().enumerate().filter(|(i, _)| *i != index)
                .map(|(_, cell)| record_digest(cell)).collect::<Vec<_>>();
            (index, field.field_id, field.field_type, field.command.clone(), paragraph.text.clone(), others)
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            if exact_hwp && format != DocumentFormat::Hwp { continue; }
            let (reference, calculated) = if exact_hwp { ("8", "9") } else { ("20", "21") };
            let mut document = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            assert_eq!(document.stored_table_formula(cell(0, 1)), Some(sum));
            document.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, reference).unwrap();
            // Start from stored bytes with a stale cached result, as the product would.
            let original = document.encode(format).unwrap();
            let mut document = EngineDocument::open(&original).unwrap();
            let before = read(&document);
            assert_eq!(before.4, "3");
            assert_eq!(document.core.page_count(), 1);
            let grid = document.layout(PageRange(0..1)).unwrap().pages.remove(0).table_cells;
            let checkpoint = document.checkpoint().unwrap();
            let preview = document.core.preview_table_formula_field(0, 0, table.control, before.0, before.1,
                &before.3, sum, "%.0f").unwrap();
            let preview: serde_json::Value = serde_json::from_str(&preview).unwrap();
            assert_eq!(preview["value"], calculated);
            assert_eq!(preview["dependentChanges"], serde_json::json!([]));
            assert_eq!(read(&document), before);
            let mut raw_differences = Vec::new();
            let raw_original = if format == DocumentFormat::Hwp {
                let records = hwp_sum_records(&original, &before.3, &before.4);
                let noop = document.encode(format).unwrap();
                assert_eq!(hwp_sum_records(&noop, &before.3, &before.4), records);
                if exact_hwp { raw_differences.extend(compare_hwp_sum_copy(&original, &noop, None)); }
                assert!(document.preview_stored_sum_refresh(cell(0, 1)).is_none());
                let approved = crate::StoredSumRefresh {
                    field_id: before.1, expression: sum.to_owned(), command: before.3.clone(),
                    stored: before.4.clone(), calculated: calculated.into(),
                    replacement_format: None,
                };
                assert_eq!(document.apply_stored_sum_refresh(cell(0, 1), &approved),
                    Err(EditDocumentError::UnsupportedContent));
                assert_eq!(document.encode(format).unwrap(), noop);
                Some(records)
            } else {
                assert_eq!(document.preview_stored_sum_refresh(cell(0, 1)).unwrap().calculated, calculated);
                None
            };
            assert!(document.core.update_table_formula_field(0, 0, table.control, before.0, before.1,
                "stale", sum, "%.0f").is_err());
            assert_eq!(read(&document), before);
            document.atomic_edit(|core| {
                core.update_table_formula_field(0, 0, table.control, before.0, before.1,
                    &before.3, sum, "%.0f").map_err(|_| EditDocumentError::EditFailed)?;
                if core.page_count() != 1 { return Err(EditDocumentError::UnsupportedContent); }
                Ok(())
            }).unwrap();
            let after = read(&document);
            assert_eq!((after.0, after.1, after.2), (before.0, before.1, before.2));
            assert_eq!(after.3, format!("=SUM(A1:A2)??%.0f;;{calculated}"));
            assert_eq!(after.4, calculated);
            assert_eq!(after.5, before.5);
            assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0).table_cells, grid);
            let updated = document.encode(format).unwrap();
            if exact_hwp { raw_differences.extend(compare_hwp_sum_copy(&original, &updated, Some((b'3', b'9')))); }
            if let Some(records) = raw_original {
                assert_eq!(hwp_sum_records(&updated, &after.3, &after.4), records);
                assert_eq!(hwp_sum_records(&original, &before.3, &before.4), records);
                println!("HWP raw CTRL_HEADER outside command and full begin/end slots retained");
            }
            let reopened = EngineDocument::open(&updated).unwrap();
            let saved = read(&reopened);
            if format == DocumentFormat::Hwp {
                let metadata = |source: &EngineDocument| {
                    let model = body_table(&source.core, table).unwrap();
                    let paragraph = &model.cells[before.0].paragraphs[0];
                    let [Control::Field(field)] = paragraph.controls.as_slice() else {
                        panic!("formula field missing");
                    };
                    (field.field_id, field.ctrl_id, field.properties, field.extra_properties,
                        field.instance_id, field.memo_index)
                };
                assert_eq!(metadata(&reopened), metadata(&document));
                println!("synthetic HWP field metadata retained: {:?}", metadata(&reopened));
            }
            assert_eq!((&saved.2, &saved.3, &saved.4), (&after.2, &after.3, &after.4));
            assert_eq!(reopened.stored_table_formula(cell(0, 1)), Some(sum));
            assert_eq!(reopened.core.page_count(), 1);
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages.remove(0).table_cells, grid);
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(read(&document), before);
            assert!(raw_differences.is_empty(), "{}", raw_differences.join("\n"));
            if let Some(folder) = proof_directory {
                use sha2::{Digest, Sha256};
                use std::io::Write;
                assert!(exact_hwp && format == DocumentFormat::Hwp);
                let write_new = |name, bytes: &[u8]| {
                    std::fs::OpenOptions::new().create_new(true).write(true)
                        .open(folder.join(name)).unwrap().write_all(bytes).unwrap();
                };
                let digest = |bytes: &[u8]| -> [u8; 32] { Sha256::digest(bytes).into() };
                let seal = serde_json::json!({
                    "source_sha256": digest(&original),
                    "candidate_sha256": digest(&updated),
                    "source_field": before.3,
                    "candidate_field": after.3
                });
                write_new("source.hwp", &original);
                write_new("candidate.hwp", &updated);
                write_new("cfb-proof.json", &serde_json::to_vec(&seal).unwrap());
            }
            println!("{format:?}: seed-generated field, stored 3 -> {calculated}, stale command, other cells, reopen, checkpoint");
        }
    }
}

impl EngineDocument {
    fn stored_formula_plan(&self, source: CellParagraph, edit: Option<(&str, &str)>) -> Option<(usize, crate::StoredSumRefresh)> {
        if self.opened_format != Some(crate::DocumentFormat::Hwpx) || self.core.page_count() != 1 {
            return None;
        }
        let (index, field, text) = self.stored_formula_field(source)?;
        let (expression, tail) = field.command.rsplit_once("??")?;
        let (format, stored) = tail.split_once(";;")?;
        if stored != text || !(direct_sum_reference(expression)
            || direct_aggregate_reference(expression, "=AVERAGE("))
        {
            return None;
        }
        let (expression, format) = edit.unwrap_or((expression, format));
        if edit.is_some() && (!matches!(format, "%.0f" | "%.1f" | "%.2f" | "%.0f," | "%.1f," | "%.2f,")
            || !(direct_sum_reference(expression) || direct_aggregate_reference(expression, "=AVERAGE("))
            || field.parameters.is_empty()
            || field.raw_parameters_xml.as_deref() != Some(field.parameters.render_xml("parameters").as_str()))
        {
            return None;
        }
        let anchor = source.table.anchor;
        let response = self.core.preview_table_formula_field(anchor.section, anchor.paragraph, source.table.control,
            index, field.field_id, &field.command, expression, format).ok()?;
        let plan: serde_json::Value = serde_json::from_str(&response).ok()?;
        if !plan["dependentChanges"].as_array()?.is_empty() { return None; }
        Some((index, crate::StoredSumRefresh {
            field_id: field.field_id, expression: expression.to_owned(), command: field.command.clone(),
            stored: stored.to_owned(), calculated: plan["value"].as_str()?.to_owned(),
            replacement_format: edit.map(|(_, format)| format.to_owned()),
        }))
    }

    pub(crate) fn preview_stored_sum_refresh(&self, source: CellParagraph) -> Option<crate::StoredSumRefresh> {
        self.preview_stored_direct_formula_refresh(source).filter(|plan| direct_sum_reference(&plan.expression))
    }

    pub(crate) fn preview_stored_direct_formula_refresh(&self, source: CellParagraph) -> Option<crate::StoredSumRefresh> {
        self.preview_stored_formula_plan(source, None)
    }

    pub(crate) fn preview_stored_direct_formula_edit(
        &self, source: CellParagraph, expression: &str, format: &str,
    ) -> Option<crate::StoredSumRefresh> {
        self.preview_stored_formula_plan(source, Some((expression, format)))
    }

    fn preview_stored_formula_plan(&self, source: CellParagraph, edit: Option<(&str, &str)>) -> Option<crate::StoredSumRefresh> {
        let (_, plan) = self.stored_formula_plan(source, edit)?;
        let bytes = self.encode(crate::DocumentFormat::Hwpx).ok()?;
        let reopened = Self::open(&bytes).ok()?;
        (reopened.stored_formula_plan(source, edit)?.1 == plan).then_some(plan)
    }

    pub(crate) fn apply_stored_sum_refresh(
        &mut self, source: CellParagraph, approved: &crate::StoredSumRefresh,
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let edit = approved.replacement_format.as_deref().map(|format| (approved.expression.as_str(), format));
        let (index, current) = self.stored_formula_plan(source, edit).ok_or(UnsupportedContent)?;
        if &current != approved || self.preview_stored_formula_plan(source, edit).as_ref() != Some(approved) {
            return Err(InvalidRange);
        }
        let (_, tail) = current.command.rsplit_once("??").ok_or(EditFailed)?;
        let (original_format, _) = tail.split_once(";;").ok_or(EditFailed)?;
        let format = current.replacement_format.as_deref().unwrap_or(original_format);
        let expected_command = format!("{}??{format};;{}", current.expression, current.calculated);
        if current.command == expected_command { return Ok(false); }
        let anchor = source.table.anchor;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let originally_without_rows = body_table(&self.core, source.table)
            .and_then(|table| table.cells.get(index))
            .and_then(|cell| cell.paragraphs.first())
            .is_some_and(|paragraph| paragraph.serializable_line_segs().is_empty());
        let mut expected = copy_section_model(section);
        let mask = [(source, String::new())];
        if !raw_section_can_rebuild(section, &expected) { return Err(UnsupportedContent); }
        mask_targets(&mut expected, source.table, &mask).ok_or(EditFailed)?;
        let expected = section_model_digest(&expected);
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        fn grid(core: &::rhwp::DocumentCore) -> Result<Vec<(f64, f64, f64, f64)>, EditDocumentError> {
            use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
            fn scan(node: &RenderNode, bounds: &mut Vec<(f64, f64, f64, f64)>) {
                if node.visible && matches!(node.node_type, RenderNodeType::Table(_) | RenderNodeType::TableCell(_)) {
                    let rect = &node.bbox;
                    bounds.push((rect.x, rect.y, rect.width, rect.height));
                }
                for child in &node.children { scan(child, bounds); }
            }
            let mut bounds = Vec::new();
            scan(&core.build_page_render_tree(0).map_err(|_| EditFailed)?.root, &mut bounds);
            Ok(bounds)
        }
        let before_grid = grid(&self.core)?;
        self.atomic_edit(|core| {
            core.update_table_formula_field(anchor.section, anchor.paragraph, source.table.control, index,
                current.field_id, &current.command, &current.expression, format).map_err(|_| EditFailed)?;
            let table = body_table(core, source.table).ok_or(EditFailed)?;
            let paragraph = table.cells.get(index).and_then(|cell| cell.paragraphs.first()).ok_or(EditFailed)?;
            let [Control::Field(field)] = paragraph.controls.as_slice() else { return Err(EditFailed); };
            if field.field_id != current.field_id || paragraph.text != current.calculated
                || field.command != expected_command
            {
                return Err(EditFailed);
            }
            let document = core.document();
            let mut section = copy_section_model(&document.sections[anchor.section]);
            mask_targets(&mut section, source.table, &mask).ok_or(EditFailed)?;
            if section_model_digest(&section) != expected || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources || core.page_count() != 1
            {
                return Err(EditFailed);
            }
            if grid(core)? != before_grid {
                return Err(EditFailed);
            }
            if edit.is_some() || current.expression.starts_with("=AVERAGE(") {
                // An edit and an AVERAGE refresh are proved by a same-format HWPX save.
                let output = core.export_hwpx_native_with_report().map_err(|_| EditFailed)?;
                if !output.content_loss().is_empty() { return Err(EditFailed); }
                let saved = Self::open(&output.into_bytes()).map_err(|_| EditFailed)?;
                let saved_model = saved.core.document();
                let mut expected_saved = copy_section_model(&core.document().sections[anchor.section]);
                // Every field update invalidates its XML cache, an edited formula as well as a
                // refreshed AVERAGE result. The HWPX writer emits the typed parameters, which
                // reopening caches again.
                let Control::Table(table) = &mut expected_saved.paragraphs[anchor.paragraph].controls[source.table.control]
                    else { return Err(EditFailed); };
                let paragraph = &mut table.cells[index].paragraphs[0];
                let [Control::Field(field)] = paragraph.controls.as_mut_slice()
                    else { return Err(EditFailed); };
                if field.raw_parameters_xml.is_some() || field.parameters.is_empty() { return Err(EditFailed); }
                field.raw_parameters_xml = Some(field.parameters.render_xml("parameters"));
                // Updating the field reflows the result. HWPX omits its generated row
                // when the source cell carried no row cache. Require identical paint
                // before accepting this difference in the saved target paragraph.
                if originally_without_rows && matches!(paragraph.line_segs.as_slice(), [row]
                    if row.tag & ::rhwp::model::paragraph::LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0)
                    && body_table(&saved.core, source.table).and_then(|table| table.cells.get(index))
                        .and_then(|cell| cell.paragraphs.first()).is_some_and(|p| p.line_segs.is_empty())
                {
                    if core.render_page_svg_native(0).map_err(|_| EditFailed)?
                        != saved.core.render_page_svg_native(0).map_err(|_| EditFailed)?
                    {
                        return Err(EditFailed);
                    }
                    paragraph.line_segs.clear();
                }
                if saved.stored_formula_parts_with_id(source)
                    != Some((current.field_id, current.expression.as_str(), format, current.calculated.as_str()))
                    || saved_model.sections.get(anchor.section).map(section_model_digest)
                        != Some(section_model_digest(&expected_saved))
                    || other_section_state(saved_model, anchor.section) != neighbors
                    || document_resource_state(saved_model) != resources || saved.core.page_count() != 1
                    || grid(&saved.core)? != before_grid
                {
                    return Err(EditFailed);
                }
            }
            Ok(true)
        })
    }
    fn stored_formula_field(&self, source: CellParagraph) -> Option<(usize, &::rhwp::model::control::Field, &str)> {
        use ::rhwp::model::control::FieldType;
        let table = body_table(&self.core, source.table)?;
        let index = table.cell_index_at(source.row, source.column)?;
        let cell = table.cells.get(index)?;
        if source.paragraph != 0 || (cell.row, cell.col, cell.row_span, cell.col_span)
            != (source.row, source.column, 1, 1) || cell.cell_protect() || table.common.locked {
            return None;
        }
        let [paragraph] = cell.paragraphs.as_slice() else { return None };
        let [Control::Field(field)] = paragraph.controls.as_slice() else { return None };
        if field.field_type != FieldType::Formula { return None; }
        Some((index, field, &paragraph.text))
    }

    pub(crate) fn stored_formula_parts(&self, source: CellParagraph) -> Option<(&str, &str, &str)> {
        self.stored_formula_parts_with_id(source).map(|(_, expression, format, stored)| (expression, format, stored))
    }

    fn stored_formula_parts_with_id(&self, source: CellParagraph) -> Option<(u32, &str, &str, &str)> {
        let (_, field, text) = self.stored_formula_field(source)?;
        let (expression, tail) = field.command.rsplit_once("??")?;
        let (format, stored) = tail.split_once(";;")?;
        (stored == text && expression.starts_with('=')).then_some((field.field_id, expression, format, stored))
    }

    pub(super) fn comparison_stored_sum(&self, source: CellParagraph) -> Option<crate::ComparisonStoredSum<'_>> {
        let (field_id, expression, precision, value) = self.stored_formula_parts_with_id(source)?;
        let supported_precision = matches!(precision, "%.0f" | "%.1f" | "%.2f" | "%.0f," | "%.1f," | "%.2f,");
        let numeric_value = !value.is_empty() && value.len() <= 64 && value.bytes().any(|byte| byte.is_ascii_digit())
            && value.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b','));
        (supported_precision && numeric_value && expression.len() <= 64 && direct_sum_reference(expression))
            .then_some(crate::ComparisonStoredSum { field_id, expression, precision, value })
    }

    pub(crate) fn prepare_bound_hwp_sum_copy(&self, original: &[u8], target: CellParagraph) -> Option<crate::VerifiedHwpSumCopy> {
        use crate::{BodyParagraph, DocumentFormat, PageRange};
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        if original.len() > HWP_SUM_COPY_LIMIT || self.opened_format != Some(DocumentFormat::Hwp)
            || target.table.anchor != anchor || (target.row, target.column, target.paragraph) != (0, 1, 0)
            || self.encode(DocumentFormat::Hwp).ok()? != original
        {
            return None;
        }
        let mut staged = Self::open(original).ok()?;
        if staged.opened_format != Some(DocumentFormat::Hwp) || staged.core.page_count() != 1
            || staged.tables_in_paragraph(anchor).ok()?.as_slice() != [target.table]
        {
            return None;
        }
        let table = body_table(&staged.core, target.table)?;
        if (table.row_count, table.col_count, table.cells.len()) != (2, 3, 6)
            || table.caption.is_some() || table.common.size_protect
            || table.cells.iter().any(|cell| (cell.row_span, cell.col_span) != (1, 1) || cell.cell_protect() || cell.is_header)
        {
            return None;
        }
        let (index, field, displayed) = staged.stored_formula_field(target)?;
        let (sum, precision) = ("=SUM(A1:A2)", "%.0f");
        let one_digit_source = is_one_digit_sum(displayed);
        if !one_digit_source && !is_two_digit_sum(displayed) { return None; }
        let command = format!("{sum}??{precision};;{displayed}");
        if field.command != command || staged.stored_table_formula(target) != Some(sum) { return None; }
        let id = field.field_id;
        let changes = staged.core.preview_table_formula_field(0, 0, target.table.control, index, id, &command, sum, precision).ok()?;
        let changes: serde_json::Value = serde_json::from_str(&changes).ok()?;
        let calculated = changes["value"].as_str()?;
        let two_digit_result = is_two_digit_sum(calculated);
        let changes_width = displayed.len() != calculated.len();
        let has_two_digit_value = !one_digit_source || two_digit_result;
        if !(two_digit_result || is_one_digit_sum(calculated)) || calculated == displayed
            || changes["dependentChanges"] != serde_json::json!([])
        { return None; }
        if has_two_digit_value {
            let paragraph = &table.cells.get(index)?.paragraphs[0];
            let original_count = if one_digit_source { 18 } else { 19 };
            if paragraph.char_count != original_count || !paragraph.char_count_msb { return None; }
        }
        let mut expected = staged.layout(PageRange(0..1)).ok()?;
        let [page] = expected.pages.as_mut_slice() else { return None; };
        let owner = page.table_cells.iter().find(|cell| (cell.table, cell.row, cell.column) == (target.table, 0, 1))?.bounds;
        let mut matching = page.text.iter_mut().enumerate().filter(|(_, run)| {
            let x = run.bounds.x + run.bounds.width / 2.0;
            let y = run.bounds.y + run.bounds.height / 2.0;
            run.text == displayed && x >= owner.x && x < owner.x + owner.width && y >= owner.y && y < owner.y + owner.height
        });
        let (run_index, result) = matching.next()?;
        if matching.next().is_some() { return None; }
        let old_bounds = result.bounds;
        result.text = calculated.into();
        let stored = displayed.to_owned();
        staged.core.update_table_formula_field(0, 0, target.table.control, index, id, &command, sum, precision).ok()?;
        let live = staged.layout(PageRange(0..1)).ok()?;
        if changes_width {
            let bounds = live.pages.first()?.text.get(run_index)?.bounds;
            let expected_width = if one_digit_source { old_bounds.width * 2.0 } else { old_bounds.width / 2.0 };
            if old_bounds.width <= 0.0 || bounds.width != expected_width
                || bounds.x < owner.x || bounds.x + bounds.width > owner.x + owner.width
                || bounds.y < owner.y || bounds.y + bounds.height > owner.y + owner.height
            { return None; }
            expected.pages[0].text[run_index].bounds.width = bounds.width;
        }
        if live != expected { return None; }
        let bytes = staged.encode(DocumentFormat::Hwp).ok()?;
        verify_hwp_sum_copy(original, &bytes, &stored, calculated)?;
        let reopened = Self::open(&bytes).ok()?;
        if reopened.stored_formula_parts(target) != Some((sum, precision, calculated))
            || reopened.layout(PageRange(0..1)).ok()? != expected
        {
            return None;
        }
        if has_two_digit_value {
            let (cell, field, _) = reopened.stored_formula_field(target)?;
            let paragraph = body_table(&reopened.core, target.table)?.cells.get(cell)?.paragraphs.first()?;
            let result_count = if two_digit_result { 19 } else { 18 };
            if field.field_id != id || paragraph.char_count != result_count || !paragraph.char_count_msb { return None; }
        }
        Some(crate::VerifiedHwpSumCopy { bytes, stored, calculated: calculated.to_owned() })
    }

    pub(crate) fn stored_table_formula(&self, source: CellParagraph) -> Option<&str> {
        let (index, field, text) = self.stored_formula_field(source)?;
        let (expression, tail) = field.command.rsplit_once("??")?;
        let (format, stored) = tail.split_once(";;")?;
        if stored != text || !direct_sum_reference(expression) {
            return None;
        }
        let anchor = source.table.anchor;
        self.core.preview_table_formula_field(anchor.section, anchor.paragraph, source.table.control,
            index, field.field_id, &field.command, expression, format).ok()?;
        Some(expression)
    }
    pub(crate) fn fill_table_formulas(
        &mut self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
    ) -> Result<usize, TableCalculationError> {
        use TableCalculationError::{Edit, InvalidTarget};

        let FormulaFillPlan { cells: plan, grid_page } = self.formula_fill_plan(first, through, template)?;
        let page_count = self.core.page_count();
        let address = first.table;
        let anchor = address.anchor;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let mut outside = copy_section_model(section);
        if !raw_section_can_rebuild(section, &outside) {
            return Err(Edit(EditDocumentError::UnsupportedContent));
        }
        mask_targets(&mut outside, address, &plan).ok_or(InvalidTarget)?;
        let outside = section_model_digest(&outside);
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        let native_format = match (format.precision, format.group_thousands) {
            (TablePrecision::Integer, false) => "%.0f",
            (TablePrecision::Integer, true) => "%.0f,",
            (TablePrecision::OneDecimal, false) => "%.1f",
            (TablePrecision::OneDecimal, true) => "%.1f,",
            (TablePrecision::TwoDecimals, false) => "%.2f",
            (TablePrecision::TwoDecimals, true) => "%.2f,",
            (TablePrecision::General, false) => "%g",
            (TablePrecision::General, true) => "%g,",
        };

        self.atomic_edit(|core| {
            for (target, formula) in &plan {
                let cell = resolve_fill_cell(core, *target)?;
                let expected = cell.paragraph.text.clone();
                core.insert_table_formula_field(
                    anchor.section, anchor.paragraph, address.control, cell.index, &expected, formula, native_format,
                ).map_err(|_| EditDocumentError::EditFailed)?;
            }
            let document = core.document();
            let mut section = copy_section_model(&document.sections[anchor.section]);
            mask_targets(&mut section, address, &plan).ok_or(EditDocumentError::EditFailed)?;
            if section_model_digest(&section) != outside
                || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some(page) = grid_page {
                let table = body_table(core, address).ok_or(EditDocumentError::EditFailed)?;
                if core.page_count() != page_count || simple_grid_page(core, address, table.row_count, table.col_count)? != Some(page) {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(plan.len())
        }).map_err(Edit)
    }
    pub(crate) fn preview_table_formulas(
        &self, first: CellParagraph, through: (u16, u16), template: &str,
    ) -> Result<Vec<String>, TableCalculationError> {
        self.formula_fill_plan(first, through, template)?.cells.into_iter().map(|(target, formula)| {
            resolve_fill_cell(&self.core, target).map_err(TableCalculationError::Edit)?;
            Ok(formula)
        }).collect()
    }

    pub(crate) fn preview_table_formula_values(
        &self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
    ) -> Result<Vec<String>, TableCalculationError> {
        let (_, values) = self.table_formula_value_plan(first, through, template, format)?;
        Ok(values.into_iter().map(|(_, value)| value).collect())
    }

    pub(crate) fn fill_table_formula_values(
        &mut self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
        approved: &[String],
    ) -> Result<usize, TableCalculationError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        use TableCalculationError::{Edit, InvalidTarget};

        let (page, plan) = self.table_formula_value_plan(first, through, template, format)?;
        if !plan.iter().map(|(_, value)| value).eq(approved) {
            return Err(InvalidTarget);
        }
        let address = first.table;
        let section_index = address.anchor.section;
        let page_count = self.core.page_count();
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut outside = copy_section_model(section);
        if !raw_section_can_rebuild(section, &outside) {
            return Err(Edit(UnsupportedContent));
        }
        mask_targets(&mut outside, address, &plan).ok_or(InvalidTarget)?;
        let outside = section_model_digest(&outside);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let styles = plan.iter().map(|(cell, _)| {
            fixed_value_style(resolve_fill_cell(&self.core, *cell)?.paragraph).ok_or(UnsupportedContent)
        }).collect::<Result<Vec<_>, _>>().map_err(Edit)?;

        self.apply_table_fill_checked(address, &plan, |core| {
            let document = core.document();
            let table = body_table(core, address).ok_or(EditFailed)?;
            let mut section = copy_section_model(&document.sections[section_index]);
            mask_targets(&mut section, address, &plan).ok_or(EditFailed)?;
            if section_model_digest(&section) != outside || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources || core.page_count() != page_count
                || simple_grid_page(core, address, table.row_count, table.col_count)? != Some(page)
            {
                return Err(EditFailed);
            }
            for ((cell, value), style) in plan.iter().zip(styles) {
                let paragraph = resolve_fill_cell(core, *cell)?.paragraph;
                if paragraph.text != *value || fixed_value_style(paragraph) != Some(style) {
                    return Err(EditFailed);
                }
            }
            Ok(())
        }).map_err(Edit)
    }

    fn table_formula_value_plan(
        &self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
    ) -> Result<(u32, Vec<(CellParagraph, String)>), TableCalculationError> {
        use TableCalculationError::{Edit, InvalidFormula, InvalidTarget};
        let table = body_table(&self.core, first.table).ok_or(InvalidTarget)?;
        if table.cells.iter().flat_map(|cell| &cell.paragraphs).flat_map(|paragraph| &paragraph.controls)
            .any(|control| matches!(control, Control::Field(field) if field.field_type == FieldType::Formula))
        {
            return Err(Edit(EditDocumentError::UnsupportedContent));
        }
        let FormulaFillPlan { cells, grid_page } = self.formula_fill_plan(first, through, template)?;
        let page = match grid_page {
            Some(page) => page,
            None => self.flat_fill_grid_page(first.table).map_err(Edit)?,
        };
        let mut prior_values = BTreeMap::new();
        let mut values = Vec::with_capacity(cells.len());
        for (cell, formula) in cells {
            let paragraph = resolve_fill_cell(&self.core, cell).map_err(Edit)?.paragraph;
            fixed_value_style(paragraph).ok_or(Edit(EditDocumentError::UnsupportedContent))?;
            let self_reference = std::cell::Cell::new(false);
            let value = self.preview_table_calculation_with(cell, &formula, format, |row, col| {
                if (row, col) == (cell.row, cell.column) { self_reference.set(true); }
                prior_values.get(&(row, col)).copied()
            })?;
            if self_reference.get() { return Err(InvalidFormula); }
            prior_values.insert((cell.row, cell.column), parse_table_number(&value).ok_or(InvalidFormula)?);
            values.push((cell, value));
        }
        Ok((page, values))
    }

    fn formula_fill_plan(
        &self, first: CellParagraph, through: (u16, u16), template: &str,
    ) -> Result<FormulaFillPlan, TableCalculationError> {
        use TableCalculationError::{InvalidFormula, InvalidTarget};

        let table = body_table(&self.core, first.table).ok_or(InvalidTarget)?;
        let rows = i32::from(table.row_count);
        let columns = i32::from(table.col_count);
        let dr = i32::from(through.0) - i32::from(first.row);
        let dc = i32::from(through.1) - i32::from(first.column);
        if first.paragraph != 0 || !(1..=200).contains(&(i64::from(rows) * i64::from(columns)))
            || first.row >= table.row_count || through.0 >= table.row_count
            || first.column >= table.col_count || through.1 >= table.col_count
        {
            return Err(InvalidTarget);
        }
        // The pinned engine inspects reverse dependencies across the entire
        // table before writing a stored formula. It cannot inspect a nested
        // table control as an ordinary formula field, even outside the range.
        if table.cells.iter().flat_map(|cell| &cell.paragraphs)
            .flat_map(|paragraph| &paragraph.controls)
            .any(|control| matches!(control, Control::Table(_)))
        {
            return Err(TableCalculationError::Edit(EditDocumentError::UnsupportedContent));
        }
        let grid_page = (dr != 0 && dc != 0)
            .then(|| self.flat_fill_grid_page(first.table)).transpose().map_err(TableCalculationError::Edit)?;
        let mut cells = Vec::new();
        for row in 0..=dr.abs() {
            for column in 0..=dc.abs() {
                let row_offset = dr.signum() * row;
                let column_offset = dc.signum() * column;
                let target = CellParagraph {
                    row: (i32::from(first.row) + row_offset) as u16,
                    column: (i32::from(first.column) + column_offset) as u16,
                    ..first
                };
                let formula = shift_references(template, row_offset, column_offset, rows, columns)
                    .ok_or(InvalidFormula)?;
                cells.push((target, formula));
            }
        }
        Ok(FormulaFillPlan { cells, grid_page })
    }
}

fn direct_sum_reference(expression: &str) -> bool {
    direct_aggregate_reference(expression, "=SUM(")
}

fn direct_aggregate_reference(expression: &str, prefix: &str) -> bool {
    let Some(reference) = expression.strip_prefix(prefix)
        .and_then(|range| range.strip_suffix(')'))
    else { return false };
    let address = |cell: &str| {
        let boundary = cell.bytes().take_while(u8::is_ascii_uppercase).count();
        let (column, row) = cell.split_at(boundary);
        if column.is_empty() || row.is_empty() || !row.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let column = column.bytes().try_fold(0u16, |number, byte| {
            number.checked_mul(26)?.checked_add(u16::from(byte - b'A' + 1))
        })?;
        Some((row.parse::<u16>().ok().filter(|&row| row != 0)?, column))
    };
    match reference.split_once(':') {
        Some((first, last)) => matches!((address(first), address(last)),
            (Some((r1, c1)), Some((r2, c2))) if r1 <= r2 && c1 <= c2),
        None => address(reference).is_some(),
    }
}

fn mask_targets(section: &mut Section, address: TableAddress, plan: &[(CellParagraph, String)]) -> Option<()> {
    let paragraph = section.paragraphs.get_mut(address.anchor.paragraph)?;
    let Control::Table(table) = paragraph.controls.get_mut(address.control)? else { return None; };
    for (target, _) in plan {
        let index = table.cell_index_at(target.row, target.column)?;
        let cell = table.cells.get_mut(index)?;
        if (cell.row, cell.col) == (target.row, target.column) {
            *cell.paragraphs.first_mut()? = Default::default();
        }
    }
    Some(())
}

// The stored formula parser accepts resolved A1 references. Dollar markers
// belong to the fill template and are consumed when each formula is resolved.
fn shift_references(template: &str, dr: i32, dc: i32, rows: i32, columns: i32) -> Option<String> {
    let template = template.trim();
    if !template.starts_with('=') || !template.is_ascii() || template.len() > 512 {
        return None;
    }
    let mut output = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let absolute_column = bytes[i] == b'$';
        if absolute_column || bytes[i].is_ascii_alphabetic() {
            i += usize::from(absolute_column);
            let letters = i;
            while bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
                i += 1;
            }
            if i == letters {
                return None;
            }
            let column_end = i;
            let absolute_row = bytes.get(i) == Some(&b'$');
            i += usize::from(absolute_row);
            let digits = i;
            while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            // Function names may end in digits, for example LOG10.
            let is_function = bytes.get(i) == Some(&b'(') && !absolute_row && !absolute_column;
            if i == digits || is_function {
                if absolute_column || absolute_row {
                    return None;
                }
                output.push_str(&template[start..i]);
                continue;
            }
            let column = bytes[letters..column_end].iter().try_fold(0_i32, |value, letter| {
                value.checked_mul(26)?.checked_add(i32::from(letter.to_ascii_uppercase() - b'A' + 1))
            })?;
            let row = template[digits..i].parse::<i32>().ok()?;
            if !(1..=rows).contains(&row) || !(1..=columns).contains(&column) {
                return None;
            }
            let row = row + if absolute_row { 0 } else { dr };
            let column = column + if absolute_column { 0 } else { dc };
            if !(1..=rows).contains(&row) || !(1..=columns).contains(&column) {
                return None;
            }
            if column > 26 {
                output.push(char::from(b'A' + ((column - 1) / 26 - 1) as u8));
            }
            output.push(char::from(b'A' + ((column - 1) % 26) as u8));
            output.push_str(&row.to_string());
        } else {
            if !matches!(bytes[i], b'=' | b'0'..=b'9' | b'.' | b'+' | b'-' | b'*' | b'/' | b'(' | b')' | b',' | b':' | b' ' | b'\t') {
                return None;
            }
            output.push(char::from(bytes[i]));
            i += 1;
        }
    }
    Some(output)
}
