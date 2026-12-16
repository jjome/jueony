//! A section's stored HWP records after 고치기, with only what the edit changed written again.
//!
//! Hangul's own HWP sections do not always come back byte for byte from the engine's model
//! (it writes line segments the engine drops, say), so writing such a section again from the
//! model could lose what the engine does not hold. 고치기 changes one control: its paragraph's
//! own records (PARA_HEADER, PARA_TEXT, PARA_CHAR_SHAPE, PARA_LINE_SEG, PARA_RANGE_TAG) and
//! the control's records are written from the model, and only where the engine's writer gives
//! back exactly what was stored for the unedited model. Every other record stays as stored.

use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::parser::body_text::parse_body_text_section;
use ::rhwp::parser::{record::Record, tags};
use ::rhwp::serializer::body_text::serialize_paragraph_list;
use ::rhwp::serializer::record_writer::write_records;

/// A body paragraph's records: its own, then each control's with what hangs below it.
struct Parts {
    own: Vec<Record>,
    controls: Vec<Vec<Record>>,
}

fn same(left: &[Record], right: &[Record]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| a.tag_id == b.tag_id && a.level == b.level && a.data == b.data)
}

/// Whether a PARA_HEADER marks the last paragraph of its list (the top bit of its count).
fn marked_last(header: &Record) -> Option<bool> {
    Some(header.data.get(3)? & 0x80 != 0)
}

/// Splits one level-0 paragraph's records. Its own records come first; from the first control
/// on, every level-1 record must start a control.
fn parts(records: &[Record]) -> Option<Parts> {
    let (header, rest) = records.split_first()?;
    if header.level != 0 || header.tag_id != tags::HWPTAG_PARA_HEADER || rest.iter().any(|record| record.level == 0) {
        return None;
    }
    let first = rest.iter().position(|record| record.level == 1 && record.tag_id == tags::HWPTAG_CTRL_HEADER).unwrap_or(rest.len());
    let own = &records[..=first];
    if own[1..].iter().any(|record| record.level != 1) {
        return None;
    }
    let mut controls: Vec<Vec<Record>> = Vec::new();
    for record in &rest[first..] {
        match (record.level, record.tag_id) {
            (1, tags::HWPTAG_CTRL_HEADER) => controls.push(vec![record.clone()]),
            (1, _) => return None,
            _ => controls.last_mut()?.push(record.clone()),
        }
    }
    Some(Parts { own: own.to_vec(), controls })
}

/// The records the engine writes for `paragraph`, marked last or not as the stored one was.
fn written(paragraph: &Paragraph, last: bool) -> Option<Parts> {
    let mut records = Vec::new();
    serialize_paragraph_list(std::slice::from_ref(paragraph), 0, &mut records);
    // A list of one is written as its last paragraph.
    let mark = records.first_mut()?.data.get_mut(3)?;
    *mark = (*mark & 0x7f) | if last { 0x80 } else { 0 };
    parts(&records)
}

/// `stored` with the body paragraphs that differ between `before` and `after` written again.
/// `gone` names a control (paragraph, index) that `after` no longer has. `None` when a changed
/// record is one the engine cannot write as stored, or when the result does not read back as
/// `after`.
pub(super) fn rewrite_changed(stored: &[u8], before: &[Paragraph], after: &[Paragraph], gone: Option<(usize, usize)>) -> Option<Vec<u8>> {
    rewrite(stored, before, after, gone, None)
}

/// As [`rewrite_changed`] after an edit that put a new control in: `added` names it (paragraph,
/// index in `after`), and its records are written from the model.
pub(super) fn rewrite_added(stored: &[u8], before: &[Paragraph], after: &[Paragraph], added: (usize, usize)) -> Option<Vec<u8>> {
    rewrite(stored, before, after, None, Some(added))
}

fn rewrite(stored: &[u8], before: &[Paragraph], after: &[Paragraph], gone: Option<(usize, usize)>, added: Option<(usize, usize)>) -> Option<Vec<u8>> {
    let records = Record::read_all(stored).ok()?;
    if write_records(&records) != stored || before.len() != after.len() {
        return None;
    }
    let starts: Vec<usize> = records.iter().enumerate().filter(|(_, record)| record.level == 0).map(|(index, _)| index).collect();
    if starts.first() != Some(&0) || starts.len() != before.len() {
        return None;
    }
    let mut out: Vec<Record> = Vec::with_capacity(records.len());
    // What was written anew: the paragraph, whether its own records were, and which controls.
    let mut rewritten: Vec<(usize, bool, Vec<usize>)> = Vec::new();
    for (index, &start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).copied().unwrap_or(records.len());
        let stored = &records[start..end];
        let removed = gone.filter(|(paragraph, _)| *paragraph == index).map(|(_, control)| control);
        let put = added.filter(|(paragraph, _)| *paragraph == index).map(|(_, control)| control);
        if removed.is_none() && put.is_none() && record_digest(&before[index]) == record_digest(&after[index]) {
            out.extend_from_slice(stored);
            continue;
        }
        let stored = parts(stored)?;
        let last = marked_last(&stored.own[0])?;
        let (old, new) = (written(&before[index], last)?, written(&after[index], last)?);
        if stored.controls.len() != old.controls.len()
            || old.controls.len() + usize::from(put.is_some()) != new.controls.len() + usize::from(removed.is_some())
        {
            return None;
        }
        // The control that goes must be one the engine held whole.
        if let Some(removed) = removed {
            if !same(old.controls.get(removed)?, &stored.controls[removed]) {
                return None;
            }
        }
        let own = !same(&old.own, &new.own);
        if own && !same(&old.own, &stored.own) {
            return None;
        }
        out.extend_from_slice(if own { &new.own } else { &stored.own });
        let mut changed = Vec::new();
        for (control, records) in new.controls.iter().enumerate() {
            // The new control has no stored records: it is written as the model has it.
            if put == Some(control) {
                out.extend_from_slice(records);
                changed.push(control);
                continue;
            }
            let from = control + usize::from(removed.is_some_and(|removed| control >= removed))
                - usize::from(put.is_some_and(|put| control > put));
            if same(records, &old.controls[from]) {
                out.extend_from_slice(&stored.controls[from]);
            } else if same(&old.controls[from], &stored.controls[from]) {
                out.extend_from_slice(records);
                changed.push(control);
            } else {
                return None;
            }
        }
        if own || !changed.is_empty() || removed.is_some() || put.is_some() {
            rewritten.push((index, own, changed));
        }
    }
    for record in &mut out {
        record.size = record.data.len() as u32;
    }
    let raw = write_records(&out);
    // Read back: what was written anew must be what the model holds.
    let read = parse_body_text_section(&raw).ok()?;
    if read.paragraphs.len() != after.len() {
        return None;
    }
    // A paragraph that opening changes after reading (an empty 누름틀's guide text leaves the
    // text) cannot be compared this way: only those that read back as the model before the edit.
    let base = parse_body_text_section(stored).ok()?;
    for (index, own, changed) in rewritten {
        let (paragraph, wanted) = (&read.paragraphs[index], &after[index]);
        let last = index + 1 == after.len();
        let (was, old) = (written(base.paragraphs.get(index)?, last)?, written(&before[index], last)?);
        if base.paragraphs[index].text != before[index].text || !same(&was.own, &old.own)
            || was.controls.len() != old.controls.len() || was.controls.iter().zip(&old.controls).any(|(a, b)| !same(a, b))
        {
            continue;
        }
        let (got, new) = (written(paragraph, last)?, written(wanted, last)?);
        if paragraph.text != wanted.text || got.controls.len() != new.controls.len()
            || (own && !same(&got.own, &new.own))
            || changed.into_iter().any(|control| !same(&got.controls[control], &new.controls[control]))
        {
            return None;
        }
    }
    Some(raw)
}
