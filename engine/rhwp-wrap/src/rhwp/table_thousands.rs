//! 자릿점 넣기·빼기 (Hangul 2024 표 레이아웃 → 1,000 단위 구분 쉼표) on the cells of a block.
//!
//! Measured in Hangul 2024 (`TableInsertComma`, `TableDeleteComma` on a cell block):
//! - A number is a run of at least three characters made of digits, `,` and `.`; anything else
//!   (letters, spaces, signs, `원`, full-width `，` and `．`) ends it, and each paragraph is read
//!   on its own. Shorter runs such as `,1` or `1.` stay as they are.
//! - In a number every comma but a last character goes, and every dot but the first and a last
//!   character goes: `1,,234` → `1234`, `12345.67.8901` → `12345.678901`, `1,234,` → `1234,`.
//! - 자릿점 넣기 then puts a comma after every three digits of the whole part, the digits before
//!   the first dot: `1,2345` → `12,345`, `0012345` → `0,012,345`, `.12345` stays.
//! - Digits are the decimal digits of every script (full-width and Arabic-Indic ones count) and
//!   the Latin-1 superscripts; circled numbers, `⁴` and Roman numerals do not.
//! - A cell block is needed: with only a caret, or a text selection in one cell, Hangul does
//!   nothing. One block is one undo step.
//!
//! Fields and controls end a number, and the text of a field is left alone (Hangul skips the
//! digits of its date codes). Every comma that stays or goes keeps the shape of its characters;
//! a new comma is typed after the digit before it.

use ::rhwp::{DocumentCore, model::paragraph::Paragraph};

use super::{body_table, EngineDocument};
use crate::{EditDocumentError, TableAddress, ThousandsSeparators};

/// One change to a paragraph, by the character index of the original text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SeparatorEdit {
    Remove(usize),
    /// Put a comma before this character.
    CommaBefore(usize),
}

/// A digit to Hangul: a decimal digit of any common script, or a Latin-1 superscript.
fn is_digit(ch: char) -> bool {
    const ZEROS: [u32; 37] = [
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66, 0xDE6, 0xE50,
        0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40,
        0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    ];
    let code = u32::from(ch);
    matches!(ch, '\u{b2}' | '\u{b3}' | '\u{b9}') || ZEROS.iter().any(|&zero| code.wrapping_sub(zero) < 10)
}

fn is_number_part(ch: char) -> bool {
    ch == ',' || ch == '.' || is_digit(ch)
}

/// The changes for one paragraph. `usable[i]` says character `i` may belong to a number (it is
/// not inside a field), and `joined[i]` that no control sits between characters `i - 1` and `i`.
fn separator_edits(text: &[char], usable: &[bool], joined: &[bool], change: ThousandsSeparators) -> Vec<SeparatorEdit> {
    let mut edits = Vec::new();
    let mut start = 0;
    while start < text.len() {
        if !usable[start] || !is_number_part(text[start]) {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < text.len() && usable[end] && joined[end] && is_number_part(text[end]) {
            end += 1;
        }
        if end - start >= 3 {
            number_edits(text, start, end, change, &mut edits);
        }
        start = end;
    }
    edits
}

fn number_edits(text: &[char], start: usize, end: usize, change: ThousandsSeparators, edits: &mut Vec<SeparatorEdit>) {
    let last = end - 1;
    let first_dot = (start..end).find(|&at| text[at] == '.');
    let mut keep: Vec<bool> = (start..end).map(|at| match text[at] {
        ',' => at == last,
        '.' => Some(at) == first_dot || at == last,
        _ => true,
    }).collect();
    let mut commas = Vec::new();
    if change == ThousandsSeparators::Insert {
        // The whole part: the kept digits before the first kept character that is not a digit.
        let whole: Vec<usize> = (start..end).filter(|&at| keep[at - start])
            .take_while(|&at| is_digit(text[at])).collect();
        for (place, pair) in whole.windows(2).enumerate() {
            if (whole.len() - place - 1) % 3 != 0 {
                continue;
            }
            // Only commas lie between two digits of the whole part; the first one can stay.
            match (pair[0] + 1..pair[1]).find(|&at| text[at] == ',') {
                Some(at) => keep[at - start] = true,
                None => commas.push(SeparatorEdit::CommaBefore(pair[1])),
            }
        }
    }
    edits.extend((start..end).filter(|&at| !keep[at - start]).map(SeparatorEdit::Remove));
    edits.extend(commas);
}

/// The text after `edits`.
fn edited_text(text: &[char], edits: &[SeparatorEdit]) -> String {
    let mut out = String::with_capacity(text.len() + edits.len());
    for (at, &ch) in text.iter().enumerate() {
        if edits.contains(&SeparatorEdit::CommaBefore(at)) {
            out.push(',');
        }
        if !edits.contains(&SeparatorEdit::Remove(at)) {
            out.push(ch);
        }
    }
    out
}

/// The changes for a stored paragraph, or None when its controls cannot be placed.
fn paragraph_edits(paragraph: &Paragraph, change: ThousandsSeparators) -> Option<Vec<SeparatorEdit>> {
    let text: Vec<char> = paragraph.text.chars().collect();
    let joined = if paragraph.char_offsets.len() == text.len() {
        // A gap in the stored offsets holds a control (eight code units each).
        let mut text_units = 0u32;
        let mut before = None;
        let mut joined = Vec::with_capacity(text.len());
        for (ch, &offset) in text.iter().zip(&paragraph.char_offsets) {
            let controls = offset.checked_sub(text_units)?;
            joined.push(before.map_or(true, |before| before == controls));
            before = Some(controls);
            text_units += ch.len_utf16() as u32;
        }
        joined
    } else if paragraph.controls.is_empty() && paragraph.field_ranges.is_empty() {
        vec![true; text.len()]
    } else {
        return None;
    };
    let usable: Vec<bool> = (0..text.len()).map(|at| {
        !paragraph.field_ranges.iter().any(|field| (field.start_char_idx..field.end_char_idx).contains(&at))
    }).collect();
    Some(separator_edits(&text, &usable, &joined, change))
}

/// The text of `text` after 자릿점 넣기 or 빼기, as in a paragraph without controls.
#[cfg(test)]
fn changed(text: &str, change: ThousandsSeparators) -> String {
    let chars: Vec<char> = text.chars().collect();
    let all = vec![true; chars.len()];
    edited_text(&chars, &separator_edits(&chars, &all, &all, change))
}

impl EngineDocument {
    /// Inserts or removes thousands separators in every cell that meets rows `rows` and columns
    /// `columns` (inclusive) of a top-level table, as one edit. Returns the cells that changed.
    pub(crate) fn change_table_thousands_separators(
        &mut self, address: TableAddress, rows: (u16, u16), columns: (u16, u16), change: ThousandsSeparators,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if rows.0 > rows.1 || columns.0 > columns.1 || rows.1 >= table.row_count || columns.1 >= table.col_count {
            return Err(InvalidRange);
        }
        // (cell index, paragraph index, edits, text after)
        let mut plan = Vec::new();
        for (index, cell) in table.cells.iter().enumerate() {
            let last_row = cell.row.saturating_add(cell.row_span.max(1) - 1);
            let last_column = cell.col.saturating_add(cell.col_span.max(1) - 1);
            if cell.row > rows.1 || last_row < rows.0 || cell.col > columns.1 || last_column < columns.0 {
                continue;
            }
            for (number, paragraph) in cell.paragraphs.iter().enumerate() {
                let edits = paragraph_edits(paragraph, change).ok_or(UnsupportedContent)?;
                if edits.is_empty() {
                    continue;
                }
                let text: Vec<char> = paragraph.text.chars().collect();
                let after = edited_text(&text, &edits);
                plan.push((index, number, edits, after));
            }
        }
        if plan.is_empty() {
            return Ok(0);
        }
        let mut cells: Vec<usize> = plan.iter().map(|(cell, ..)| *cell).collect();
        cells.dedup();
        let (section, anchor, control) = (address.anchor.section, address.anchor.paragraph, address.control);
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditFailed)?;
            let update = (|| {
                for (cell, number, edits, _) in &plan {
                    let mut edits = edits.clone();
                    // From the end back, so that earlier indices still hold.
                    edits.sort_by_key(|edit| std::cmp::Reverse(match *edit {
                        SeparatorEdit::Remove(at) => (at, 1),
                        SeparatorEdit::CommaBefore(at) => (at, 0),
                    }));
                    for edit in edits {
                        match edit {
                            SeparatorEdit::Remove(at) => core.delete_text_in_cell_native(
                                section, anchor, control, *cell, *number, at, 1),
                            SeparatorEdit::CommaBefore(at) => core.insert_text_in_cell_native(
                                section, anchor, control, *cell, *number, at, ","),
                        }.map_err(|_| EditFailed)?;
                    }
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditFailed);
            update.and(end.map(|_| ()))?;
            verify(core, address, &plan)
        })?;
        Ok(cells.len())
    }
}

fn verify(
    core: &DocumentCore, address: TableAddress, plan: &[(usize, usize, Vec<SeparatorEdit>, String)],
) -> Result<(), EditDocumentError> {
    let table = body_table(core, address).ok_or(EditDocumentError::EditFailed)?;
    for (cell, number, _, after) in plan {
        let paragraph = table.cells.get(*cell).and_then(|cell| cell.paragraphs.get(*number));
        if paragraph.map(|paragraph| &paragraph.text) != Some(after) {
            return Err(EditDocumentError::EditFailed);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::changed;
    use crate::ThousandsSeparators::{Insert, Remove};
    use crate::{
        BodyParagraph, CellParagraph, CellTextRange, DocumentFormat, NewDocument, PageLength, TextPosition,
        ThousandsSeparators, new_document, open_document,
    };

    /// Hangul 2024's 자릿점 넣기 on a whole-table block (measured through COM, 12-14).
    #[test]
    fn insert_matches_hangul() {
        for (before, after) in [
            ("1234567", "1,234,567"), ("-1234.5678", "-1,234.5678"), ("12,345", "12,345"),
            ("abc 12345 def", "abc 12,345 def"), ("0012345", "0,012,345"), ("1234567890123", "1,234,567,890,123"),
            ("１２３４５６７", "１,２３４,５６７"), ("1 234 567", "1 234 567"), ("1234.5678", "1,234.5678"),
            ("가나다", "가나다"), ("200", "200"), ("1234", "1,234"), ("+1234567", "+1,234,567"),
            ("1234567원", "1,234,567원"), ("$1234567", "$1,234,567"), ("abc12345", "abc12,345"),
            ("12345abc", "12,345abc"), (".12345", ".12345"), ("1234-5678", "1,234-5,678"),
            ("2013년 10월 9일", "2,013년 10월 9일"), ("12345.67.8901", "12,345.678901"), ("1,2345", "12,345"),
            ("3.14159265", "3.14159265"), ("12345 67890", "12,345 67,890"), ("", ""), ("12345/67890", "12,345/67,890"),
            ("1234567,89", "123,456,789"), ("12345678.0", "12,345,678.0"), (",12345", "12,345"), ("123,", "123,"),
            ("12345,", "12,345,"), ("1.234.567", "1.234567"), ("12345.", "12,345."), ("1.2.3", "1.23"), ("a,b", "a,b"),
            ("1, 2345", "1, 2,345"), ("12345,,678", "12,345,678"), ("1234567.1234567", "1,234,567.1234567"),
            ("12345 .5", "12,345 .5"), ("1.5e12345", "1.5e12,345"),
            ("123456789012345678901234567890", "123,456,789,012,345,678,901,234,567,890"),
            ("１２３４５．６７", "１２,３４５．６７"), ("12345，678", "12,345，678"), ("a,12345", "a12,345"),
            ("0.12345", "0.12345"), ("-.12345", "-.12345"), ("12,34", "1,234"), ("1,234,567", "1,234,567"),
            ("١٢٣٤٥", "١٢,٣٤٥"), ("1234567 ", "1,234,567 "), ("x1234567y", "x1,234,567y"),
            ("12345.67,890", "12,345.67890"), ("1,23,45.6,7", "12,345.67"), ("₩12345", "₩12,345"), ("1234,5", "12,345"),
            (",,1", "1"), (",1.", "1."), (",1,2", "12"), (".,1", ".1"), ("1,.", "1."), (",1a", ",1a"), (",12", "12"),
            ("a,12", "a12"), (",1 2", ",1 2"), (",.", ",."), (",..", ".."), ("..,1", ".1"), (",1.5", "1.5"),
            ("1..2", "1.2"), ("1.,2", "1.2"), ("..5", ".5"), ("1.", "1."), (".", "."), ("1,2", "12"), ("12,3", "123"),
            ("1.2.3,4", "1.234"), ("²³⁴⁵", "²³⁴⁵"), ("①②③④", "①②③④"), ("12³45", "12,³45"), ("Ⅻ1234", "Ⅻ1,234"),
            ("1.2", "1.2"), ("..1234", ".1234"), ("1234..5", "1,234.5"),
        ] {
            assert_eq!(changed(before, Insert), after, "{before}");
            // A second 자릿점 넣기 changes nothing.
            assert_eq!(changed(after, Insert), after, "{before} twice");
        }
    }

    /// Hangul 2024's 자릿점 빼기 on a whole-table block (measured through COM, 12-14).
    #[test]
    fn remove_matches_hangul() {
        for (before, after) in [
            ("12,345", "12345"), ("1,234,567", "1234567"), ("abc 1,234 def", "abc 1234 def"), ("1,2345", "12345"),
            ("1234,567", "1234567"), ("a,b", "a,b"), ("1, 234", "1, 234"), ("가,나", "가,나"),
            ("-1,234.567,8", "-1234.5678"), ("12,34,567", "1234567"), (",123", "123"), ("123,", "123,"),
            ("1,234.5678", "1234.5678"), ("12,345원", "12345원"), ("0,012,345", "0012345"),
            ("1,234,567,890,123", "1234567890123"), ("１,２３４", "１２３４"), ("1，234", "1，234"),
            ("12,345 67,890", "12345 67890"), ("2,013년", "2013년"), ("1,23", "123"), ("1,2", "12"), (",", ","),
            ("1,,234", "1234"), ("12345", "12345"), ("$1,234", "$1234"), ("(1,234)", "(1234)"), ("1,234,56", "123456"),
            ("a,1", "a,1"), ("1,a", "1,a"), (",,12", "12"), ("1.234,567", "1.234567"), ("12,345.67,89", "12345.6789"),
            ("x,123", "x123"), (" ,123", " 123"), ("１，２３４", "１，２３４"), ("가,123", "가123"), ("1,234,", "1234,"),
            (".,123", ".123"), ("-,123", "-123"), ("1 ,234", "1 234"), ("12,3a", "123a"), ("1,234.5", "1234.5"),
            ("1;234", "1;234"), ("1,２３４", "1２３４"), ("１,234", "１234"), ("a,,b", "a,,b"), (",a", ",a"),
            (",.5", ".5"), (",1", ",1"), ("9,", "9,"), ("1.2,3", "1.23"), ("x,y,1", "x,y,1"),
            ("1,23,456,7890", "1234567890"), ("(,5)", "(,5)"), ("1..2", "1.2"), ("..5", ".5"), ("12³45", "12³45"),
            ("1234..5", "1234.5"), ("1.2.3,4", "1.234"), (",,1", "1"), (",1.", "1."), (",1,2", "12"), (".,1", ".1"),
            ("1,.", "1."), (",1a", ",1a"), (",12", "12"), ("a,12", "a12"), (",1 2", ",1 2"), (",.", ",."), (",..", ".."),
            ("..,1", ".1"), (",1.5", "1.5"), ("1.,2", "1.2"), ("1.", "1."), (".", "."), ("12,3", "123"), ("²³⁴⁵", "²³⁴⁵"),
            ("①②③④", "①②③④"), ("Ⅻ1234", "Ⅻ1234"), ("1.2", "1.2"), ("..1234", ".1234"),
        ] {
            assert_eq!(changed(before, Remove), after, "{before}");
        }
    }

    /// A block changes the cells it covers, each paragraph on its own, and keeps the rest.
    #[test]
    fn a_block_changes_its_cells_in_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(30000))
            .unwrap().table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for ((row, column), text) in [((0, 0), "1234567"), ((0, 1), "abc 12345 def"), ((1, 0), "1,2345"), ((1, 1), "9999")] {
            doc.replace_cell_text(CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, text).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            // Rows 0..=1 of the first column only.
            assert_eq!(copy.change_table_thousands_separators(table, (0, 1), (0, 0), ThousandsSeparators::Insert), Ok(2));
            let read = |copy: &crate::Document| [(0, 0), (0, 1), (1, 0), (1, 1)]
                .map(|(row, column)| copy.cell_paragraph_text(cell(row, column)).unwrap().to_owned());
            assert_eq!(read(&copy), ["1,234,567", "abc 12345 def", "12,345", "9999"], "{format:?}");
            assert_eq!(copy.change_table_thousands_separators(table, (0, 1), (0, 0), ThousandsSeparators::Insert), Ok(0));
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(read(&reopened), ["1,234,567", "abc 12345 def", "12,345", "9999"], "{format:?}");
            assert_eq!(copy.change_table_thousands_separators(table, (0, 1), (0, 1), ThousandsSeparators::Remove), Ok(2));
            assert_eq!(read(&copy), ["1234567", "abc 12345 def", "12345", "9999"], "{format:?}");
            assert_eq!(copy.change_table_thousands_separators(table, (0, 2), (0, 1), ThousandsSeparators::Insert),
                Err(crate::EditDocumentError::InvalidRange));
        }
    }
}
