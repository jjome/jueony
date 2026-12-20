//! 문서 이력: adding and taking away kept versions without losing the others, and keeping the
//! versions of a document with a password behind that password.
//!
//! Hangul keeps the newest version whole and every older one as the difference from the version
//! after it, so each change here leaves the records of the untouched versions as they were
//! written and makes sure that every version that could be opened still can be.

use ::rhwp::model::doc_history::HistoryVersion;
use ::rhwp::model::document::Document;
use ::rhwp::model::hml_diff;
use ::rhwp::parser::{cfb_reader::decompress_stream_limited, detect_format, FileFormat};
use ::rhwp::password_crypto::{decrypt_hwp5_stream, encrypt_hwp5_stream};

use crate::DocumentFormat;

const STREAMS: &str = "/DocHistory/";
const PARTS: &str = "DocHistory/";
/// Where an HWPX with a password keeps its versions, encrypted as one file: the package encryption
/// leaves `DocHistory/` readable.
pub(super) const SEALED_PARTS: &str = "Scripts/JueonyHistory.dat";
const SEALED_MARK: &[u8] = b"JueonyHistory:1\n";
const LIMIT: usize = 256 * 1024 * 1024;

type Entry = (String, Vec<u8>);

/// The HWPML of each of `versions` (oldest first), worked back from the newest.
fn texts(document: &Document, versions: &[HistoryVersion]) -> Vec<Option<String>> {
    let mut found = vec![None; versions.len()];
    let mut newer = document.history_last_document();
    for index in (0..versions.len()).rev() {
        if index + 1 < versions.len() {
            newer = match (&newer, &versions[index].difference) {
                (Some(newer), Some(difference)) => hml_diff::apply(newer, difference),
                _ => None,
            };
        }
        found[index].clone_from(&newer);
    }
    found
}

/// Whether two HWPML texts hold the same document: their difference names only the root.
fn same(one: &str, other: &str) -> bool {
    one == other || hml_diff::difference(one, other).is_some_and(|difference| difference.matches("PATH=").count() == 1)
}

/// The difference that leads from `newer` back to `older`, checked by applying it.
fn step(newer: &str, older: &str) -> Option<String> {
    let difference = hml_diff::difference(newer, older)?;
    let back = hml_diff::apply(newer, &difference)?;
    same(&back, older).then_some(difference)
}

/// `document` with `version` kept as its newest one; None when an older version could not be kept
/// with it.
pub(super) fn keep(document: &Document, version: HistoryVersion) -> Option<Document> {
    let old = document.history_versions();
    let mut after = document.clone();
    after.keep_version(version);
    if old.iter().any(|version| version.file.is_none()) {
        let before = texts(document, &old);
        let mut versions = after.history_versions();
        let now = texts(&after, &versions);
        let newest = old.len() - 1;
        let chain = match (&before[newest], now.get(newest)) {
            (Some(before), Some(Some(now))) => same(before, now),
            _ => false,
        };
        let mut filled = false;
        for (index, text) in before.iter().enumerate() {
            let version = versions.get_mut(index)?;
            if version.file.is_some() {
                continue;
            }
            match (text, now.get(index)) {
                (Some(text), Some(Some(now))) if same(text, now) => {}
                // It no longer follows from the newest one, so it stays whole.
                (Some(text), _) => {
                    version.file = Some(text.clone().into_bytes());
                    filled = true;
                }
                // Another program may still work it out from the old newest version.
                (None, _) if !chain && document.history_last_document().is_some() => return None,
                (None, _) => {}
            }
        }
        if filled {
            let last = after.history_last_document();
            after.set_history_versions(&versions, last.as_deref());
        }
    }
    keep_untouched(document, &mut after);
    Some(after)
}

/// `document` without version `number`; None when there is no such version or the others could not
/// all stay.
pub(super) fn remove(document: &Document, number: u32) -> Option<Document> {
    let mut versions = document.history_versions();
    let index = versions.iter().position(|version| version.number == number)?;
    let mut last = document.history_last_document();
    if index > 0 {
        let found = texts(document, &versions);
        let older = found[index - 1].as_deref();
        let newest = index + 1 == versions.len();
        let link: Option<Option<String>> = if newest {
            older.map(|_| None)
        } else {
            match (found[index + 1].as_deref(), older) {
                (Some(newer), Some(older)) => step(newer, older).map(Some),
                _ => None,
            }
        };
        if link.is_none() && last.is_some() && versions[..index].iter().any(|version| version.file.is_none()) {
            return None;
        }
        if newest {
            last.clone_from(&found[index - 1]);
        }
        versions[index - 1].difference = link.flatten();
    }
    versions.remove(index);
    let mut after = document.clone();
    after.set_history_versions(&versions, last.as_deref());
    keep_untouched(document, &mut after);
    Some(after)
}

/// `document` with 저장할 때 자동 저장 of every version set to `on`; None when nothing changes.
pub(super) fn set_auto_save(document: &Document, on: bool) -> Option<Document> {
    let mut versions = document.history_versions();
    if versions.iter().all(|version| version.auto_save == on) {
        return None;
    }
    for version in &mut versions {
        version.auto_save = on;
    }
    let mut after = document.clone();
    after.set_history_versions(&versions, document.history_last_document().as_deref());
    keep_untouched(document, &mut after);
    Some(after)
}

/// Puts the records of the versions that did not change back as `before` had them, with what this
/// program does not read in them, and names the new ones after the same count.
fn keep_untouched(before: &Document, after: &mut Document) {
    let last = before.history_last_document() == after.history_last_document();
    untouched(&before.extra_streams, &mut after.extra_streams, STREAMS, last, |entry| Document { extra_streams: vec![entry], ..Default::default() });
    untouched(&before.hwpx_aux_entries, &mut after.hwpx_aux_entries, PARTS, last, |entry| Document { hwpx_aux_entries: vec![entry], ..Default::default() });
}

/// The stem, number and extension of a version's record, such as `VersionLog`, 3 and ``.
fn record_name<'a>(path: &'a str, folder: &str) -> Option<(&'a str, i64, &'a str)> {
    let name = path.strip_prefix(folder)?;
    let start = name.find(|ch: char| ch.is_ascii_digit())?;
    let end = name[start..].find(|ch: char| !ch.is_ascii_digit()).map_or(name.len(), |length| start + length);
    let (stem, number) = (&name[..start], name[start..end].parse().ok()?);
    stem.eq_ignore_ascii_case("versionlog").then_some((stem, number, &name[end..]))
}

fn untouched(before: &[Entry], after: &mut [Entry], folder: &str, same_last: bool, alone: fn(Entry) -> Document) {
    let read = |entry: &Entry| alone(entry.clone()).history_versions().pop();
    let old: Vec<(&Entry, HistoryVersion)> = before.iter().filter(|(path, _)| record_name(path, folder).is_some())
        .filter_map(|entry| Some((entry, read(entry)?))).collect();
    // A program may count its records from another number than its versions.
    let shift = old.first().and_then(|(entry, version)| {
        record_name(&entry.0, folder).map(|(_, number, _)| number - i64::from(version.number))
    }).unwrap_or(0);
    for entry in after.iter_mut() {
        if record_name(&entry.0, folder).is_none() {
            let name = entry.0.strip_prefix(folder).unwrap_or_default().to_ascii_lowercase();
            if same_last && name.starts_with("historylastdoc") {
                if let Some(kept) = before.iter().find(|(path, _)| path.eq_ignore_ascii_case(&entry.0)) {
                    entry.clone_from(kept);
                }
            }
            continue;
        }
        let Some(version) = read(entry) else { continue };
        if let Some((kept, _)) = old.iter().find(|(_, other)| *other == version) {
            entry.clone_from(kept);
            continue;
        }
        let renamed = record_name(&entry.0, folder).map(|(stem, _, extension)| {
            (i64::from(version.number) + shift, stem, extension)
        }).filter(|(number, _, _)| *number >= 0).map(|(number, stem, extension)| format!("{folder}{stem}{number}{extension}"));
        if let Some(path) = renamed.filter(|path| {
            !old.iter().any(|(kept, other)| kept.0 == *path && other.number != version.number)
        }) {
            entry.0 = path;
        }
    }
}

/// Whether an HWP record of the history can be read as it is, without a password.
fn readable(path: &str, data: &[u8]) -> bool {
    let name = path.strip_prefix(STREAMS).unwrap_or_default().to_ascii_lowercase();
    if name.starts_with("jueonyversion") {
        return matches!(detect_format(data), FileFormat::Hwp | FileFormat::Hwpx | FileFormat::Hml);
    }
    let records = |data: &[u8]| match data {
        [0x10 | 0x31, a, b, c, d, rest @ ..] => u32::from_le_bytes([*a, *b, *c, *d]) as usize <= rest.len(),
        [0xff, 0xfe, ..] | [0xef, 0xbb, 0xbf, ..] => true,
        _ => data.starts_with(b"<?xml") || data.starts_with(b"<HWPML"),
    };
    records(data) || decompress_stream_limited(data, LIMIT).is_ok_and(|plain| records(&plain))
}

/// `document` with its versions encrypted under `password`, to be written as `format`; None when it
/// keeps no versions.
pub(super) fn sealed(document: &Document, format: DocumentFormat, password: &[u8]) -> Option<Document> {
    match format {
        DocumentFormat::Hwp => {
            document.extra_streams.iter().any(|(path, _)| path.starts_with(STREAMS)).then(|| {
                let mut copy = document.clone();
                for (_, data) in copy.extra_streams.iter_mut().filter(|(path, _)| path.starts_with(STREAMS)) {
                    *data = encrypt_hwp5_stream(data, password);
                }
                copy
            })
        }
        DocumentFormat::Hwpx => {
            let parts: Vec<&Entry> = document.hwpx_aux_entries.iter().filter(|(path, _)| path.starts_with(PARTS)).collect();
            if parts.is_empty() {
                return None;
            }
            let packed = pack(&parts);
            let mut copy = document.clone();
            copy.hwpx_aux_entries.retain(|(path, _)| !path.starts_with(PARTS) && path != SEALED_PARTS);
            copy.hwpx_aux_entries.push((SEALED_PARTS.to_owned(), encrypt_hwp5_stream(&packed, password)));
            Some(copy)
        }
    }
}

/// Makes the versions of a document just opened with `password` readable, for both formats.
pub(super) fn unseal(document: &mut Document, password: &[u8]) {
    for (path, data) in document.extra_streams.iter_mut().filter(|(path, _)| path.starts_with(STREAMS)) {
        if !readable(path, data) {
            let plain = decrypt_hwp5_stream(data, password);
            if readable(path, &plain) {
                *data = plain;
            }
        }
    }
    if let Some(at) = document.hwpx_aux_entries.iter().position(|(path, _)| path == SEALED_PARTS) {
        if let Some(parts) = unpack(&decrypt_hwp5_stream(&document.hwpx_aux_entries[at].1, password)) {
            document.hwpx_aux_entries.remove(at);
            document.hwpx_aux_entries.extend(parts);
        }
    }
    if !document.history_versions().is_empty() {
        document.mirror_history();
    }
}

fn pack(parts: &[&Entry]) -> Vec<u8> {
    let mut out = SEALED_MARK.to_vec();
    for (path, data) in parts {
        for bytes in [path.as_bytes(), data.as_slice()] {
            out.extend((bytes.len() as u64).to_le_bytes());
            out.extend(bytes);
        }
    }
    out
}

fn unpack(packed: &[u8]) -> Option<Vec<Entry>> {
    fn take<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
        let all: &'a [u8] = *rest;
        let (length, after) = all.split_first_chunk::<8>()?;
        let length = usize::try_from(u64::from_le_bytes(*length)).ok()?;
        let bytes = after.get(..length)?;
        *rest = &after[length..];
        Some(bytes)
    }
    let mut rest = packed.strip_prefix(SEALED_MARK)?;
    let mut parts = Vec::new();
    while !rest.is_empty() {
        let path = String::from_utf8(take(&mut rest)?.to_vec()).ok().filter(|path| path.starts_with(PARTS))?;
        parts.push((path, take(&mut rest)?.to_vec()));
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hml(lines: &[&str]) -> String {
        let body: String = lines.iter().map(|line| format!("<P><TEXT><CHAR>{line}</CHAR></TEXT></P>")).collect();
        format!("<HWPML Version=\"2.91\"><HEAD SecCnt=\"1\"/><BODY><SECTION Id=\"0\">{body}</SECTION></BODY><TAIL/></HWPML>")
    }

    /// Versions 1 to 3 as Hangul keeps them: differences and the newest one whole.
    fn kept() -> (Document, [String; 3]) {
        let all = [hml(&["하나"]), hml(&["하나", "둘"]), hml(&["하나 고침", "둘", "셋"])];
        let versions: Vec<HistoryVersion> = (0..3).map(|index| HistoryVersion {
            number: index as u32 + 1, time: [2026, 12, 0, 21, 9, 0, index as u16, 0], author: "가온".into(),
            description: format!("{}판", index + 1),
            difference: all.get(index + 1).map(|newer| hml_diff::difference(newer, &all[index]).unwrap()), ..Default::default()
        }).collect();
        let mut document = Document::default();
        document.set_history_versions(&versions, Some(&all[2]));
        (document, all)
    }

    fn opened(document: &Document, number: u32) -> String {
        String::from_utf8(document.version_file(number).unwrap()).unwrap()
    }

    #[test]
    fn taking_one_version_away_leaves_the_others_readable() {
        for gone in 1..=3_u32 {
            let (document, all) = kept();
            let after = remove(&document, gone).unwrap();
            let left: Vec<u32> = after.history_versions().iter().map(|version| version.number).collect();
            assert_eq!(left, (1..=3).filter(|number| *number != gone).collect::<Vec<_>>());
            for number in left {
                assert!(same(&opened(&after, number), &all[number as usize - 1]), "{gone} {number}");
            }
        }
        assert!(remove(&kept().0, 9).is_none());
    }

    #[test]
    fn records_of_other_versions_stay_byte_for_byte() {
        let (mut document, _) = kept();
        // A record kind this program does not read.
        let path = "/DocHistory/VersionLog1";
        let entry = document.extra_streams.iter_mut().find(|(name, _)| name == path).unwrap();
        let mut plain = decompress_stream_limited(&entry.1, LIMIT).unwrap();
        plain.extend([0x7f, 2, 0, 0, 0, 1, 2]);
        entry.1 = plain;
        let before = entry.1.clone();
        let after = remove(&document, 3).unwrap();
        assert_eq!(after.extra_streams.iter().find(|(name, _)| name == path).unwrap().1, before);
    }

    #[test]
    fn a_version_whose_chain_is_broken_is_not_given_up() {
        let (document, _) = kept();
        let mut versions = document.history_versions();
        versions[0].difference = Some("<HMLDIFF><UPDATE PATH=\"HWPML[1]\"><UPDATE PATH=\"NONE[1]\"></UPDATE></UPDATE></HMLDIFF>".into());
        let mut broken = document.clone();
        broken.set_history_versions(&versions, document.history_last_document().as_deref());
        assert!(broken.version_file(1).is_none());
        assert!(remove(&broken, 2).is_none());
        assert!(remove(&broken, 1).is_some());
    }

    #[test]
    fn a_new_version_keeps_every_older_one_openable() {
        let (document, all) = kept();
        let after = keep(&document, HistoryVersion { author: "나래".into(), file: Some(b"PK".to_vec()), ..Default::default() }).unwrap();
        assert_eq!(after.history_versions().iter().map(|version| version.number).collect::<Vec<_>>(), [1, 2, 3, 4]);
        for number in 1..=3_u32 {
            assert!(same(&opened(&after, number), &all[number as usize - 1]), "{number}");
        }
    }

    #[test]
    fn records_counted_from_zero_keep_their_count() {
        let (mut document, _) = kept();
        for (path, _) in document.extra_streams.iter_mut() {
            if let Some((_, number, _)) = record_name(&path.clone(), STREAMS) {
                *path = format!("{STREAMS}VersionLog{}", number - 1);
            }
        }
        let after = remove(&document, 2).unwrap();
        let names: Vec<&str> = after.extra_streams.iter().map(|(path, _)| path.as_str()).filter(|path| path.contains("VersionLog")).collect();
        assert_eq!(names, ["/DocHistory/VersionLog0", "/DocHistory/VersionLog2"]);
    }

    #[test]
    fn versions_of_a_document_with_a_password_need_it() {
        let (document, _) = kept();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let closed = sealed(&document, format, b"password").unwrap();
            let mut file = Document::default();
            match format {
                DocumentFormat::Hwp => file.extra_streams = closed.extra_streams,
                DocumentFormat::Hwpx => {
                    assert!(closed.hwpx_aux_entries.iter().all(|(path, _)| path == SEALED_PARTS));
                    file.hwpx_aux_entries = closed.hwpx_aux_entries;
                }
            }
            let mut wrong = file.clone();
            unseal(&mut wrong, b"another");
            assert!(wrong.history_last_document().is_none_or(|text| !text.contains("HWPML")));
            unseal(&mut file, b"password");
            assert_eq!(file.history_versions(), document.history_versions());
            assert_eq!(file.history_last_document(), document.history_last_document());
        }
        assert!(sealed(&Document::default(), DocumentFormat::Hwp, b"password").is_none());
    }
}
