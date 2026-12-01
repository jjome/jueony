use super::*;
use std::cmp::Reverse;

const MAX_TERMS: usize = 32;
const PER_DOCUMENT_LIMIT: usize = 6;
const MAX_EXCERPT_BYTES: usize = 600;
const MIN_PASSAGE_SCORE: u32 = 64;
const EDITION_SCORE_BAND: u32 = 128;

#[derive(Clone, Copy, Default)]
struct Edition {
    date: Option<(u16, u8, u8)>,
    superseded: bool,
    revision: Option<u32>,
}

impl Edition {
    fn read(&mut self, line: &str) -> bool {
        let mut found = false;
        for field in line.split('|') {
            let Some((key, value)) = field.split_once(':') else { continue };
            let value = value.trim();
            match key.trim().to_ascii_lowercase().as_str() {
                "작성일" | "발행일" | "개정일" | "수정일" | "published" | "revised" | "last modified" => {
                    if let Some(value) = date(value) {
                        found = true;
                        self.date = self.date.max(Some(value));
                    }
                }
                "버전" | "개정 번호" | "version" | "revision" => {
                    let version = value.trim_start_matches(['v', 'V']).trim();
                    if let Ok(number) = version.parse::<u32>() {
                        found = true;
                        self.revision = self.revision.max(Some(number));
                    }
                }
                "상태" | "status" => {
                    found = true;
                    self.superseded |= matches!(value.to_ascii_lowercase().as_str(),
                        "superseded" | "obsolete" | "폐기" | "구본" | "대체됨");
                }
                _ => {}
            }
        }
        found
    }
}

fn date(value: &str) -> Option<(u16, u8, u8)> {
    if !value.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '/' | ' ' | '년' | '월' | '일')) {
        return None;
    }
    let mut fields = value.split(|c: char| !c.is_ascii_digit()).filter(|field| !field.is_empty());
    let year_text = fields.next()?;
    if year_text.len() != 4 { return None }
    let year: u16 = year_text.parse().ok()?;
    let month: u8 = fields.next()?.parse().ok()?;
    let day: u8 = fields.next()?.parse().ok()?;
    let max_day = match month {
        2 => if year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100)) { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    (year > 0 && day > 0 && day <= max_day && fields.next().is_none()).then_some((year, month, day))
}

fn calendar_question(question: &str) -> bool {
    question.split(|ch: char| !ch.is_alphanumeric()).any(|word| {
        ["예정일", "완료일", "착수일", "제출일", "마감일", "시작일", "종료일", "시행일", "기한"]
            .iter().any(|cue| word.starts_with(cue))
    })
}

fn contains_calendar_value(text: &str) -> bool {
    text.split(|ch: char| !ch.is_ascii_digit() && !matches!(ch, '-' | '.' | '/'))
        .any(|word| date(word).is_some())
        || text.split(|ch: char| !ch.is_alphanumeric())
            .any(|word| ["월요일", "화요일", "수요일", "목요일", "금요일", "토요일", "일요일"]
                .iter().any(|day| word.starts_with(day)))
}

fn terms(text: &str) -> impl Iterator<Item = (&str, usize)> {
    let tokens = text.split(|c: char| !c.is_alphanumeric());
    tokens.filter_map(move |word| {
        let offset = word.as_ptr() as usize - text.as_ptr() as usize;
        let stem = ["으로부터", "에서의", "까지의", "에게", "에서", "으로", "까지", "부터",
            "에는", "하였던", "되는", "하는", "했던", "하고", "이며", "이다", "는", "은", "을", "를", "과", "와", "의", "에", "이", "가",
            "도", "로"]
            .iter().find_map(|ending| {
                let base = word.strip_suffix(ending)?;
                (base.chars().take(2).count() == 2).then_some(base)
            }).unwrap_or(word);
        let stem = stem.strip_suffix(['년', '월', '일'])
            .filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
            .unwrap_or(stem);
        let stem = stem.strip_suffix('일')
            .filter(|base| base.chars().count() >= 2 && base.chars().all(|ch| ('가'..='힣').contains(&ch)))
            .unwrap_or(stem);
        (stem.chars().take(2).count() == 2).then_some((stem, offset))
    })
}

fn quantity_unit(word: &str) -> Option<&str> {
    let digits = word.strip_suffix(['명', '원', '일', '회'])?;
    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(word)
}

fn source_quantity(word: &str) -> Option<&str> {
    quantity_unit(word).or_else(|| ["입니다", "이다", "이며", "부터", "까지", "은", "는", "을", "를"]
        .iter().find_map(|ending| quantity_unit(word.strip_suffix(ending)?)))
}

fn has_quantity_value(text: &str, query: &[String], rates: u32) -> bool {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter_map(source_quantity)
        .any(|unit| !query.iter().enumerate()
            .any(|(i, term)| rates & (1 << i) != 0 && term == unit))
}

fn rate_unit(word: &str) -> Option<&str> {
    quantity_unit(word.strip_suffix("당")?)
}

fn query_terms(query: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    terms(query).map(|(word, _)| rate_unit(word).unwrap_or(word).to_lowercase())
        .filter(|word| {
            !matches!(word.as_str(), "현재" | "최신" | "최신본" | "현행" | "이전" | "구본" | "초안" | "어떤" |
                "어느" | "알려" | "주세" | "주세요" | "얼마" | "얼마인가요" | "언제" |
                "언제인가요" | "언제였나요" | "무엇" | "가요" | "몇회" | "해당" | "올해" | "확정된" | "시행" | "항목" | "금액" | "총액" | "절차" | "사용하" | "알려주")
                && seen.insert(word.clone())
        }).take(MAX_TERMS).collect()
}

fn matches_term(word: &str, term: &str) -> bool {
    if word == term || word.eq_ignore_ascii_case(term) {
        return true;
    }
    // Recognize inflected and compound Korean words without substring matching Latin identifiers.
    let korean = |value: &str| value.chars().all(|c| ('가'..='힣').contains(&c));
    korean(word) && korean(term) && (word.starts_with(term) || word.ends_with(term))
}

fn mask(text: &str, query: &[String], rates: u32) -> u32 {
    let lexical = terms(text).fold(0, |bits, (word, _)| {
        let matched = query.iter().position(|term| word.eq_ignore_ascii_case(term))
            .or_else(|| query.iter().enumerate().filter(|(_, term)| matches_term(word, term))
                .max_by_key(|(_, term)| term.len()).map(|(i, _)| i));
        matched.map_or(bits, |i| bits | 1 << i)
    });
    if rates == 0 { return lexical }
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter_map(|word| rate_unit(word).or_else(|| source_quantity(word)))
        .fold(lexical, |bits, unit| {
            query.iter().position(|term| term == unit).map_or(bits, |i| bits | ((1 << i) & rates))
        })
}

type Row = (usize, usize, usize, u16);

fn table_row(location: DocumentSourceLocation) -> Option<Row> {
    let DocumentSourceLocation::Cell(cell) = location else { return None };
    Some((cell.table.anchor.section, cell.table.anchor.index, cell.table.control, cell.row))
}

/// Whether a question asks for an earlier edition.
fn historical(question: &str) -> bool {
    terms(question).any(|(word, _)| matches!(word, "이전" | "구본" | "초안" | "종전"))
}

/// N036: the blocks of one attached document that passage ranking may cite for `question`. As in
/// [`ReferenceIndex::find_question`], labelled edition lines among its first body blocks are
/// metadata rather than passages, and a known superseded edition offers nothing unless the
/// question asks for an earlier one. Blank blocks are not passages.
pub(super) fn rankable_blocks(blocks: &[TextBlock], question: &str) -> Vec<usize> {
    let mut edition = Edition::default();
    let metadata: Vec<bool> = blocks.iter().enumerate()
        .map(|(i, block)| i < 16 && table_row(block.location).is_none() && edition.read(&block.text))
        .collect();
    if edition.superseded && !historical(question) {
        return Vec::new();
    }
    (0..blocks.len()).filter(|&i| !metadata[i] && !blocks[i].text.trim().is_empty()).collect()
}

fn excerpt(text: &str, query: &[String]) -> Range<usize> {
    if text.len() <= MAX_EXCERPT_BYTES {
        return 0..text.len();
    }
    let anchor = terms(text).find(|(word, _)| query.iter().any(|term| matches_term(word, term)))
        .map_or(0, |(_, offset)| offset);
    let start = text.floor_char_boundary(anchor.saturating_sub(MAX_EXCERPT_BYTES / 3));
    start..text.floor_char_boundary(start + MAX_EXCERPT_BYTES)
}

impl ReferenceIndex {
    /// Searches only explicitly selected sources and returns original text ranges.
    /// Publication and revision dates are read from labelled document fields.
    pub fn find_question(
        &self, workspace: WorkspaceId, selected: &[ReferenceId], question: &str,
    ) -> Result<ReferenceMatches, ReferenceError> {
        self.require_workspace(workspace)?;
        if question.trim().is_empty() || question.len() > 4096 {
            return Err(ReferenceError::InvalidQuery);
        }
        let calendar = calendar_question(question);
        let query = query_terms(question);
        let rates = terms(question).filter_map(|(word, _)| rate_unit(word)).fold(0, |bits, unit| {
            query.iter().position(|term| term == unit).map_or(bits, |i| bits | 1 << i)
        });
        let historical = historical(question);
        let mut selected_ids = HashSet::new();
        let mut docs = Vec::new();
        let mut frequency = vec![0u32; query.len()];
        for &id in selected.iter().filter(|&&id| selected_ids.insert(id)) {
            let item = self.references.get(&id).ok_or(ReferenceError::UnknownReference)?;
            let mut edition = Edition::default();
            let mut rows = BTreeMap::new();
            let mut coverage = 0;
            let blocks: Vec<_> = item.blocks.iter().enumerate().map(|(i, block)| {
                let metadata = i < 16 && table_row(block.location).is_none() && edition.read(&block.text);
                let bits = if metadata { 0 } else { mask(&block.text, &query, rates) };
                if let Some(row) = table_row(block.location) {
                    *rows.entry(row).or_insert(0) |= bits;
                }
                coverage |= bits;
                (metadata, bits)
            }).collect();
            for (i, frequency) in frequency.iter_mut().enumerate() {
                *frequency += u32::from(coverage & (1 << i) != 0);
            }
            docs.push((id, item, edition, coverage, blocks, rows));
        }
        let weight = |bits: u32| frequency.iter().enumerate().filter(|(i, _)| bits & (1 << i) != 0)
            .map(|(_, n)| (1024 / (*n + 1).pow(2)).max(1)).sum::<u32>();

        // Terms shared by a majority of the selected sources give weak evidence
        // of the requested detail, even when several match a title.
        let distinctive = frequency.iter().enumerate()
            .filter(|(_, count)| **count <= (docs.len() as u32).div_ceil(2).max(2))
            .fold(0, |bits, (i, _)| bits | 1 << i);
        let requested_detail = 1 << query.len().saturating_sub(1);
        let minimum_coverage = if rates == 0 { (query.len() * 3).div_ceil(4).max(2) }
            else { query.len().div_ceil(2).max(3) };
        let mut ranked = Vec::new();
        for (id, item, edition, coverage, blocks, rows) in docs {
            // Keep the selected corpus's term weights, but never cite a known
            // superseded edition in a current or unqualified answer.
            if edition.superseded && !historical {
                continue;
            }
            if (coverage.count_ones() as usize) < minimum_coverage {
                continue;
            }
            let mut passages = Vec::new();
            let mut strongest_context = 0;
            for (i, block) in item.blocks.iter().enumerate() {
                let (metadata, direct) = blocks[i];
                if metadata { continue }
                let row = table_row(block.location);
                let context = row.and_then(|row| rows.get(&row).copied()).unwrap_or(0);
                // An explicit denominator must occur in the source passage or in the same table row.
                let local = direct | context;
                if rates != 0 && (local & rates != rates
                    || local.count_ones() < 3 || local & requested_detail == 0
                    || !has_quantity_value(&block.text, &query, rates))
                {
                    continue;
                }
                if direct == 0 && (context == 0 || !block.text.chars().any(|c| c.is_numeric())) {
                    continue;
                }
                let score = weight(direct) * 2 + weight(context)
                    + u32::from(row.is_some() && block.text.chars().any(|c| c.is_numeric())) * 64;
                if score >= MIN_PASSAGE_SCORE {
                    if local & distinctive != 0 && local.count_ones() >= 2 {
                        strongest_context = strongest_context.max(weight(local));
                    }
                    let missing_date = calendar && !contains_calendar_value(&block.text);
                    passages.push((missing_date, Reverse(score), i));
                }
            }

            // Date-bearing original text precedes nearby supporting passages.
            passages.sort_unstable();
            let Some(&(false, Reverse(best), _)) = passages.first() else { continue };
            // Prefer superseded editions for historical questions after the evidence checks.
            let edition_penalty = historical && !edition.superseded;
            let date = edition.date;
            let date_key = if historical { date.map(|(y, m, d)| (u16::MAX - y, 12 - m, 31 - d)) } else { date };
            let revision = edition.revision.map(|number| if historical { u32::MAX - number } else { number });
            let relevance = weight(coverage) + best + strongest_context;
            let key = (edition_penalty, Reverse(relevance / EDITION_SCORE_BAND),
                Reverse(edition.superseded == historical), Reverse(date_key), Reverse(revision), Reverse(relevance));
            ranked.push((key, id, item, passages));
        }
        // If the requested qualification is absent from the selected corpus,
        // a sole matching passage is insufficient to corroborate it.
        if let [(_, _, _, passages)] = ranked.as_slice()
            && passages.len() == 1 && query.len() >= 5 && frequency[query.len() - 2..].contains(&0)
        {
            return Ok(ReferenceMatches { citations: Vec::new(), has_more: false });
        }
        ranked.sort_by_key(|entry| entry.0);
        let mut citations = Vec::new();
        let mut has_more = false;
        for (_, id, item, passages) in ranked {
            has_more |= passages.len() > PER_DOCUMENT_LIMIT;
            for (_, _, block) in passages.into_iter().take(PER_DOCUMENT_LIMIT) {
                if citations.len() == MAX_MATCHES {
                    return Ok(ReferenceMatches { citations, has_more: true });
                }
                let source = &item.blocks[block];
                citations.push(Citation {
                    index: self.id, workspace, reference: id, generation: item.generation,
                    block, location: source.location, bytes: excerpt(&source.text, &query),
                });
            }
        }
        Ok(ReferenceMatches { citations, has_more })
    }
}
