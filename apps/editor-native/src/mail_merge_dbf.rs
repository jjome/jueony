//! 메일 머지 만들기 › DBF 파일: records from a dBASE III Plus or dBASE IV table (*.dbf). The
//! header gives the record count and sizes, then 32-byte field descriptors end with 0x0D; each
//! record starts with a flag byte, `*` for a deleted record, which the merge leaves out.
//!
//! Text is read as UTF-8 when every non-ASCII value is valid UTF-8, else in the code page the
//! header's language driver byte names, else in the 코드 종류 chosen in the dialog.

use crate::mail_merge_data::Record;

/// 코드 종류, in Hangul's order.
pub(crate) const DBF_CODES: [&str; 5] = ["한글(KS)", "한글(KSSM)", "중국(GB)", "중국(BIG5)", "일본(SJIS)"];
const CODE_PAGES: [u32; 5] = [949, 1361, 936, 950, 932];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DbfError {
    /// Not a dBASE III/IV table.
    NotDbf,
    /// The header or a record runs past the end of the file.
    Truncated,
    NoFields,
    /// Every record is deleted, or there are none.
    NoRecords,
}

impl DbfError {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::NotDbf => "DBF 파일이 아닙니다. dBASE III Plus 또는 dBASE IV 형식만 읽습니다.",
            Self::Truncated => "DBF 파일이 중간에 끊겨 있습니다.",
            Self::NoFields => "DBF 파일에 필드가 없습니다.",
            Self::NoRecords => "DBF 파일에 지워지지 않은 레코드가 없습니다.",
        }
    }
}

struct Field {
    name: Vec<u8>,
    kind: u8,
    offset: usize,
    length: usize,
}

/// The code page a dBASE language driver id names, for those Hangul's 코드 종류 and Windows read.
fn driver_code_page(driver: u8) -> Option<u32> {
    Some(match driver {
        0x01 => 437,
        0x02 => 850,
        0x03 | 0x57 | 0x58 | 0x59 => 1252,
        0x13 | 0x7B => 932,
        0x4D | 0x7A => 936,
        0x4E | 0x79 => 949,
        0x4F | 0x78 => 950,
        0x50 | 0x7C => 874,
        0xC8 => 1250,
        0xC9 => 1251,
        0xCA => 1254,
        0xCB => 1253,
        _ => return None,
    })
}

fn read_u16(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

/// The fields a header describes, laid out from offset 1 (after the deletion flag).
fn fields(bytes: &[u8], header_length: usize, record_length: usize) -> Result<Vec<Field>, DbfError> {
    let mut descriptors = Vec::new();
    let mut at = 32;
    while at < header_length && bytes.get(at).is_some_and(|byte| *byte != 0x0D) {
        let descriptor = bytes.get(at..at + 32).ok_or(DbfError::Truncated)?;
        let name_end = descriptor[..11].iter().position(|byte| *byte == 0).unwrap_or(11);
        descriptors.push((descriptor[..name_end].to_vec(), descriptor[11], descriptor[16], descriptor[17]));
        at += 32;
    }
    if descriptors.is_empty() {
        return Err(DbfError::NoFields);
    }
    // Clipper and FoxPro keep a long character field's high length byte in the decimal count.
    let plain: usize = descriptors.iter().map(|(_, _, length, _)| usize::from(*length)).sum();
    let wide = plain + 1 != record_length;
    let mut offset = 1;
    let mut found = Vec::new();
    for (name, kind, length, decimals) in descriptors {
        let mut length = usize::from(length);
        if wide && kind == b'C' {
            length |= usize::from(decimals) << 8;
        }
        found.push(Field { name, kind, offset, length });
        offset += length;
    }
    if offset > record_length {
        return Err(DbfError::NotDbf);
    }
    Ok(found)
}

/// The raw bytes of a value: text without its padding, numbers without their spaces.
fn raw_value<'a>(record: &'a [u8], field: &Field) -> &'a [u8] {
    let bytes = &record[field.offset..field.offset + field.length];
    if field.kind == b'I' {
        return bytes;
    }
    let end = bytes.iter().rposition(|byte| *byte != b' ' && *byte != 0).map_or(0, |last| last + 1);
    let bytes = &bytes[..end];
    if field.kind == b'C' {
        bytes
    } else {
        let start = bytes.iter().position(|byte| *byte != b' ').unwrap_or(bytes.len());
        &bytes[start..]
    }
}

fn value_text(raw: &[u8], field: &Field, code_page: Option<u32>) -> String {
    match field.kind {
        // A memo's text lives in a separate .dbt file; the table holds only its block number.
        b'M' | b'G' | b'B' if field.length == 10 => String::new(),
        // Visual FoxPro's 4-byte integer.
        b'I' if field.length == 4 => {
            let raw = raw_padded(raw, 4);
            i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]).to_string()
        }
        _ => decode(raw, code_page),
    }
}

fn raw_padded(raw: &[u8], length: usize) -> Vec<u8> {
    let mut padded = raw.to_vec();
    padded.resize(length, 0);
    padded
}

/// Text in UTF-8 (`None`) or a Windows code page; bytes the code page lacks become U+FFFD.
fn decode(raw: &[u8], code_page: Option<u32>) -> String {
    if raw.is_ascii() {
        return String::from_utf8_lossy(raw).into_owned();
    }
    let Some(code_page) = code_page else { return String::from_utf8_lossy(raw).into_owned() };
    let Ok(count) = i32::try_from(raw.len()) else { return String::new() };
    let length = unsafe { MultiByteToWideChar(code_page, 0, raw.as_ptr(), count, std::ptr::null_mut(), 0) };
    let Ok(size) = usize::try_from(length) else { return String::from_utf8_lossy(raw).into_owned() };
    if size == 0 {
        return String::from_utf8_lossy(raw).into_owned();
    }
    let mut units = vec![0u16; size];
    let written = unsafe { MultiByteToWideChar(code_page, 0, raw.as_ptr(), count, units.as_mut_ptr(), length) };
    units.truncate(usize::try_from(written).unwrap_or(0));
    String::from_utf16_lossy(&units)
}

/// The records of a DBF table; `code` indexes [`DBF_CODES`], used when neither UTF-8 nor the
/// header names the code. Field names come from the header, values in field order.
pub(crate) fn read(bytes: &[u8], code: usize) -> Result<Vec<Record>, DbfError> {
    if bytes.len() < 32 {
        return Err(DbfError::NotDbf);
    }
    let version = bytes[0];
    // dBASE III/IV (with or without memo), dBASE V and FoxPro.
    if !matches!(version & 0x07, 3 | 4 | 5) && !matches!(version, 0x30 | 0x31 | 0x32) {
        return Err(DbfError::NotDbf);
    }
    let month = bytes[2];
    let day = bytes[3];
    if month > 12 || day > 31 {
        return Err(DbfError::NotDbf);
    }
    let count = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let header_length = read_u16(bytes, 8);
    let record_length = read_u16(bytes, 10);
    if header_length < 33 || record_length == 0 {
        return Err(DbfError::NotDbf);
    }
    if bytes.len() < header_length {
        return Err(DbfError::Truncated);
    }
    let fields = fields(bytes, header_length, record_length)?;
    let mut rows: Vec<Vec<&[u8]>> = Vec::new();
    for index in 0..count {
        let start = header_length + index * record_length;
        // Some writers stop short of the count; the end-of-file mark (0x1A) ends the table.
        if bytes.get(start).is_none_or(|flag| *flag == 0x1A) {
            break;
        }
        let record = bytes.get(start..start + record_length).ok_or(DbfError::Truncated)?;
        if record[0] == b'*' {
            continue;
        }
        rows.push(fields.iter().map(|field| raw_value(record, field)).collect());
    }
    let utf8 = rows.iter().flatten().filter(|raw| !raw.is_ascii()).all(|raw| std::str::from_utf8(raw).is_ok())
        && fields.iter().all(|field| std::str::from_utf8(&field.name).is_ok());
    let code_page = if utf8 {
        None
    } else {
        Some(driver_code_page(bytes[29]).unwrap_or(CODE_PAGES[code.min(CODE_PAGES.len() - 1)]))
    };
    let names: Vec<String> = fields.iter().map(|field| decode(&field.name, code_page).trim().to_owned()).collect();
    let records: Vec<Record> = rows.iter()
        .map(|row| names.iter().cloned().zip(row.iter().zip(&fields).map(|(raw, field)| value_text(raw, field, code_page))).collect())
        .filter(|record: &Record| record.iter().any(|(_, value)| !value.trim().is_empty()))
        .collect();
    if records.is_empty() {
        return Err(DbfError::NoRecords);
    }
    Ok(records)
}

windows::core::link!("kernel32.dll" "system" fn MultiByteToWideChar(
    code_page: u32, flags: u32, source: *const u8, source_length: i32, target: *mut u16, target_length: i32,
) -> i32);

#[cfg(test)]
pub(crate) mod tests {
    use super::{DbfError, read};

    /// A dBASE table: `fields` are (name bytes, type, length); each row is (deleted, values).
    pub(crate) fn table(version: u8, driver: u8, fields: &[(&[u8], u8, u8)], rows: &[(bool, Vec<Vec<u8>>)]) -> Vec<u8> {
        let header_length = 32 + 32 * fields.len() + 1;
        let record_length = 1 + fields.iter().map(|field| usize::from(field.2)).sum::<usize>();
        let mut bytes = vec![0u8; 32];
        bytes[0] = version;
        bytes[1..4].copy_from_slice(&[126, 12, 12]);
        bytes[4..8].copy_from_slice(&u32::try_from(rows.len()).unwrap().to_le_bytes());
        bytes[8..10].copy_from_slice(&u16::try_from(header_length).unwrap().to_le_bytes());
        bytes[10..12].copy_from_slice(&u16::try_from(record_length).unwrap().to_le_bytes());
        bytes[29] = driver;
        for (name, kind, length) in fields {
            let mut descriptor = [0u8; 32];
            descriptor[..name.len()].copy_from_slice(name);
            descriptor[11] = *kind;
            descriptor[16] = *length;
            bytes.extend_from_slice(&descriptor);
        }
        bytes.push(0x0D);
        for (deleted, values) in rows {
            bytes.push(if *deleted { b'*' } else { b' ' });
            for ((_, kind, length), value) in fields.iter().zip(values) {
                let mut cell = vec![b' '; usize::from(*length)];
                if *kind == b'N' {
                    let at = cell.len() - value.len();
                    cell[at..].copy_from_slice(value);
                } else {
                    cell[..value.len()].copy_from_slice(value);
                }
                bytes.extend_from_slice(&cell);
            }
        }
        bytes.push(0x1A);
        bytes
    }

    fn korean(text: &str) -> Vec<u8> {
        crate::text_import::encode(text, 3).expect("code page 949")
    }

    fn pairs(record: &[(String, String)]) -> Vec<(&str, &str)> {
        record.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect()
    }

    #[test]
    fn a_dbase_iii_table_in_code_page_949_skips_deleted_records() {
        let fields: [(&[u8], u8, u8); 3] = [(b"NAME", b'C', 10), (b"CITY", b'C', 12), (b"AGE", b'N', 3)];
        let rows = vec![
            (false, vec![korean("김철수"), korean("서울"), b"42".to_vec()]),
            (true, vec![korean("지운이"), korean("부산"), b"7".to_vec()]),
            (false, vec![korean("이영희"), korean("대전 유성"), b"9".to_vec()]),
        ];
        // No language driver: the chosen 한글(KS) reads the text.
        let records = read(&table(0x03, 0, &fields, &rows), 0).unwrap();
        assert_eq!(records.len(), 2, "the deleted record is left out");
        assert_eq!(pairs(&records[0]), vec![("NAME", "김철수"), ("CITY", "서울"), ("AGE", "42")]);
        assert_eq!(pairs(&records[1]), vec![("NAME", "이영희"), ("CITY", "대전 유성"), ("AGE", "9")]);
        // The header's driver byte (0x79, Korean) wins over a wrong choice in the dialog.
        let records = read(&table(0x03, 0x79, &fields, &rows), 4).unwrap();
        assert_eq!(records[0][0].1, "김철수");
    }

    #[test]
    fn a_dbase_iv_table_in_utf8_with_korean_field_names() {
        let fields: [(&[u8], u8, u8); 2] = [("이름".as_bytes(), b'C', 12), (b"JOINED", b'D', 8)];
        let rows = vec![(false, vec!["박민수".as_bytes().to_vec(), b"20261212".to_vec()])];
        let records = read(&table(0x8B, 0, &fields, &rows), 0).unwrap();
        assert_eq!(pairs(&records[0]), vec![("이름", "박민수"), ("JOINED", "20261212")]);
    }

    #[test]
    fn broken_and_empty_tables_are_refused() {
        let fields: [(&[u8], u8, u8); 1] = [(b"NAME", b'C', 8)];
        let rows = vec![(true, vec![b"gone".to_vec()])];
        assert_eq!(read(&table(0x03, 0, &fields, &rows), 0), Err(DbfError::NoRecords));
        let whole = table(0x03, 0, &fields, &[(false, vec![b"kept".to_vec()])]);
        assert_eq!(read(&whole[..whole.len() - 4], 0), Err(DbfError::Truncated));
        assert_eq!(read(b"name,city\r\n", 0), Err(DbfError::NotDbf));
        let mut wrong = whole.clone();
        wrong[0] = 0x02;
        assert_eq!(read(&wrong, 0), Err(DbfError::NotDbf), "dBASE II");
        assert_eq!(read(&table(0x03, 0, &[], &[]), 0), Err(DbfError::NoFields));
        // A table whose count runs past its records stops at the end-of-file mark.
        let mut short = whole;
        short[4] = 5;
        assert_eq!(read(&short, 0).unwrap().len(), 1);
    }
}
