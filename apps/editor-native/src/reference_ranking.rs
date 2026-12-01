//! N036 — passage ranking for the reference tool.
//!
//! BM25 ranks the attached passages (paragraphs, lines and table cells) by their words, with the
//! parameters of the offline comparison (`tests/support/rag_bm25.rs`). Hybrid ranking fuses that
//! order with an embedding model's order by reciprocal rank, over the passages both returned, as
//! `scripts/evaluate-native-rag-hybrid.py` does. The embedding model is a port: the app ships
//! none, so hybrid ranking is offered only where a host provides one.

use std::collections::{BTreeMap, BTreeSet};

/// A ranking the model may ask the reference tool for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankingMethod {
    /// BM25 over the passages' words.
    Bm25,
    /// BM25 fused with an embedding model's ranking.
    Hybrid,
}

impl RankingMethod {
    pub const ALL: [Self; 2] = [Self::Bm25, Self::Hybrid];

    /// The `mode` of a reference search that asks for this ranking.
    pub fn mode(self) -> &'static str {
        match self {
            Self::Bm25 => "bm25",
            Self::Hybrid => "hybrid",
        }
    }

    pub fn from_mode(mode: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.mode() == mode)
    }
}

/// An embedding model for hybrid ranking.
pub trait PassageEmbedder {
    /// One vector per text, in order, all of one length. `None` when the model cannot run.
    fn embed(&self, texts: &[&str]) -> Option<Vec<Vec<f32>>>;

    /// The cosine score a passage needs to be ranked at all.
    fn floor(&self) -> f32;
}

/// The ranking one search runs.
#[derive(Clone, Copy)]
pub enum Ranking<'a> {
    Bm25,
    Hybrid(&'a dyn PassageEmbedder),
}

pub const BM25_K1: f64 = 1.2;
pub const BM25_B: f64 = 0.75;
pub const RRF_K: f64 = 60.0;
/// Most passages one ranking keeps, as in the comparison.
pub const LIMIT: usize = 64;

const PARTICLES: [&str; 19] = [
    "으로", "에서", "부터", "까지", "에는", "하는", "되는", "이다", "은", "는", "이", "가", "을", "를", "과", "와", "에", "의", "로",
];

/// The words BM25 counts, with their byte offsets: alphanumeric runs, lowercased, with one common
/// Korean particle or ending removed when two characters remain. Shorter words are not counted.
pub fn words(text: &str) -> Vec<(String, usize)> {
    text.split(|character: char| !character.is_alphanumeric()).filter_map(|word| {
        let offset = word.as_ptr() as usize - text.as_ptr() as usize;
        let stem = PARTICLES.iter().find_map(|suffix| {
            let head = word.strip_suffix(suffix)?;
            (head.chars().take(2).count() == 2).then_some(head)
        }).unwrap_or(word);
        (stem.chars().take(2).count() == 2).then(|| (stem.to_lowercase(), offset))
    }).collect()
}

fn query_words(query: &str) -> BTreeSet<String> {
    words(query).into_iter().map(|(word, _)| word).collect()
}

/// Passages with a positive BM25 score for `query`, best first, ties in passage order.
pub fn bm25(passages: &[&str], query: &str) -> Vec<(usize, f64)> {
    let terms = query_words(query);
    if terms.is_empty() || passages.is_empty() {
        return Vec::new();
    }
    let counted: Vec<(BTreeMap<String, usize>, usize)> = passages.iter().map(|text| {
        let all = words(text);
        let mut counts = BTreeMap::new();
        for (word, _) in &all {
            if terms.contains(word) {
                *counts.entry(word.clone()).or_insert(0) += 1;
            }
        }
        (counts, all.len())
    }).collect();
    let total: usize = counted.iter().map(|(_, length)| length).sum();
    if total == 0 {
        return Vec::new();
    }
    let n = passages.len() as f64;
    let average = total as f64 / n;
    let mut scores = vec![0.0_f64; passages.len()];
    for term in &terms {
        let df = counted.iter().filter(|(counts, _)| counts.contains_key(term)).count();
        if df == 0 {
            continue;
        }
        let df = df as f64;
        let idf = ((n - df + 0.5) / (df + 0.5)).ln_1p();
        for (score, (counts, length)) in scores.iter_mut().zip(&counted) {
            let Some(&count) = counts.get(term) else { continue };
            let tf = count as f64;
            *score += idf * tf * (BM25_K1 + 1.0) / (tf + BM25_K1 * (1.0 - BM25_B + BM25_B * *length as f64 / average));
        }
    }
    let mut ranked: Vec<(usize, f64)> = scores.into_iter().enumerate().filter(|(_, score)| *score > 0.0).collect();
    ranked.sort_by(|(left_id, left), (right_id, right)| right.total_cmp(left).then_with(|| left_id.cmp(right_id)));
    ranked
}

fn cosine(left: &[f32], right: &[f32]) -> f32 {
    let norm = |vector: &[f32]| vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    let (left_norm, right_norm) = (norm(left), norm(right));
    if left_norm == 0.0 || right_norm == 0.0 {
        return 0.0;
    }
    left.iter().zip(right).map(|(a, b)| a * b).sum::<f32>() / (left_norm * right_norm)
}

/// Passages at or above the embedder's floor, best first, ties in passage order. `None` when the
/// model did not return one vector of one length for the query and each passage.
pub fn dense(embedder: &dyn PassageEmbedder, passages: &[&str], query: &str) -> Option<Vec<(usize, f32)>> {
    let mut texts = Vec::with_capacity(passages.len() + 1);
    texts.push(query);
    texts.extend_from_slice(passages);
    let vectors = embedder.embed(&texts)?;
    let (query, passages) = vectors.split_first()?;
    if passages.len() != texts.len() - 1 || query.is_empty() || passages.iter().any(|vector| vector.len() != query.len()) {
        return None;
    }
    let floor = embedder.floor();
    let mut scored: Vec<(usize, f32)> = passages.iter().map(|vector| cosine(query, vector)).enumerate()
        .filter(|(_, score)| score.is_finite() && *score >= floor).collect();
    scored.sort_by(|(left_id, left), (right_id, right)| right.total_cmp(left).then_with(|| left_id.cmp(right_id)));
    Some(scored)
}

/// Reciprocal rank fusion over the passages both rankings returned, best first, ties in passage order.
pub fn fuse(dense: &[usize], lexical: &[usize]) -> Vec<usize> {
    let lexical_ranks: BTreeMap<usize, usize> = lexical.iter().enumerate().map(|(rank, &id)| (id, rank + 1)).collect();
    let mut scored: Vec<(f64, usize)> = dense.iter().enumerate().filter_map(|(rank, id)| {
        let lexical_rank = *lexical_ranks.get(id)?;
        Some((1.0 / (RRF_K + (rank + 1) as f64) + 1.0 / (RRF_K + lexical_rank as f64), *id))
    }).collect();
    scored.sort_by(|(left, left_id), (right, right_id)| right.total_cmp(left).then_with(|| left_id.cmp(right_id)));
    scored.into_iter().map(|(_, id)| id).collect()
}

/// The passages `ranking` orders for `query`, best first and at most [`LIMIT`], and whether more
/// were ranked. `None` when the embedding model of a hybrid ranking could not run.
pub fn rank(ranking: Ranking<'_>, passages: &[&str], query: &str) -> Option<(Vec<usize>, bool)> {
    let lexical = bm25(passages, query);
    let has_more = lexical.len() > LIMIT;
    let lexical: Vec<usize> = lexical.into_iter().take(LIMIT).map(|(id, _)| id).collect();
    match ranking {
        Ranking::Bm25 => Some((lexical, has_more)),
        Ranking::Hybrid(embedder) => {
            let dense: Vec<usize> = dense(embedder, passages, query)?.into_iter().take(LIMIT).map(|(id, _)| id).collect();
            Some((fuse(&dense, &lexical), false))
        }
    }
}

/// The byte offset of the first word of `text` that is a word of `query`.
pub fn first_match(text: &str, query: &str) -> Option<usize> {
    let terms = query_words(query);
    words(text).into_iter().find(|(word, _)| terms.contains(word)).map(|(_, offset)| offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixed embedding for the tests: one dimension per listed word.
    struct WordEmbedder(&'static [&'static str]);

    impl PassageEmbedder for WordEmbedder {
        fn embed(&self, texts: &[&str]) -> Option<Vec<Vec<f32>>> {
            Some(texts.iter().map(|text| self.0.iter().map(|word| f32::from(u8::from(text.contains(word)))).collect()).collect())
        }

        fn floor(&self) -> f32 {
            0.5
        }
    }

    struct BrokenEmbedder;

    impl PassageEmbedder for BrokenEmbedder {
        fn embed(&self, texts: &[&str]) -> Option<Vec<Vec<f32>>> {
            // One vector short of the texts it was given.
            Some(vec![vec![1.0]; texts.len() - 1])
        }

        fn floor(&self) -> f32 {
            0.0
        }
    }

    #[test]
    fn n036_words_drop_particles_short_words_and_case_and_keep_offsets() {
        assert_eq!(words("승강기는 Cooling 점검을 한다"), vec![
            ("승강기".to_owned(), 0), ("cooling".to_owned(), "승강기는 ".len()), ("점검".to_owned(), "승강기는 Cooling ".len()),
            ("한다".to_owned(), "승강기는 Cooling 점검을 ".len()),
        ]);
        assert!(words("가 나 · 1").is_empty(), "one-character words are not counted");
        assert_eq!(first_match("본관 승강기 점검 주기", "승강기의 점검"), Some("본관 ".len()));
        assert_eq!(first_match("본관 승강기", "수장고"), None);
        assert_eq!(RankingMethod::from_mode("bm25"), Some(RankingMethod::Bm25));
        assert_eq!(RankingMethod::from_mode("hybrid").map(RankingMethod::mode), Some("hybrid"));
        assert_eq!(RankingMethod::from_mode("question"), None);
    }

    #[test]
    fn n036_bm25_ranks_more_and_repeated_query_words_first_and_drops_unrelated_passages() {
        let passages = ["승강기 점검 주기는 6개월이다.", "보일러 점검 주기는 1년이다.", "보일러 보일러 교체 예산", "예비 필터 보관 온도"];
        let ranked = bm25(&passages, "보일러 점검");
        let order: Vec<usize> = ranked.iter().map(|(id, _)| *id).collect();
        // Both words beat one, and a word said twice beats the same word said once.
        assert_eq!(order, [1, 2, 0], "{ranked:?}");
        assert!(ranked.iter().all(|(_, score)| *score > 0.0));
        assert!(bm25(&passages, "수장고 소방").is_empty(), "no shared word, no passage");
        assert!(bm25(&passages, "가").is_empty(), "a query without a counted word ranks nothing");
        assert!(bm25(&[], "보일러").is_empty());
        // Equal scores keep passage order.
        assert_eq!(bm25(&["점검 기록", "점검 기록"], "점검").iter().map(|(id, _)| *id).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn n036_hybrid_fuses_only_passages_both_rankings_returned() {
        // 3: 1/61 + 1/62; 2: 1/63 + 1/61; 1 and 4 appear in one ranking only.
        assert_eq!(fuse(&[3, 1, 2], &[2, 3, 4]), vec![3, 2]);
        assert_eq!(fuse(&[5, 6], &[6, 5]), vec![5, 6], "equal fused scores keep passage order");
        assert!(fuse(&[1, 2], &[3, 4]).is_empty());
        assert!(fuse(&[], &[1]).is_empty());

        let passages = ["보일러 교체 예산", "보일러 점검 주기", "승강기 교체 일정"];
        let embedder = WordEmbedder(&["보일러", "교체", "승강기"]);
        let scored = dense(&embedder, &passages, "보일러 교체").unwrap();
        assert_eq!(scored.first().map(|(id, _)| *id), Some(0), "{scored:?}");
        assert!(scored.iter().all(|(_, score)| *score >= 0.5));
        let (order, has_more) = rank(Ranking::Hybrid(&embedder), &passages, "보일러 교체").unwrap();
        assert_eq!(order.first(), Some(&0));
        assert!(!has_more);
        assert!(order.iter().all(|id| bm25(&passages, "보일러 교체").iter().any(|(lexical, _)| lexical == id)));
    }

    #[test]
    fn n036_hybrid_without_a_working_model_ranks_nothing_and_bm25_keeps_its_limit() {
        let passages = ["보일러 교체 예산", "보일러 점검 주기"];
        assert!(dense(&BrokenEmbedder, &passages, "보일러").is_none());
        assert!(rank(Ranking::Hybrid(&BrokenEmbedder), &passages, "보일러").is_none());
        assert_eq!(rank(Ranking::Bm25, &passages, "보일러").map(|(order, _)| order), Some(vec![0, 1]));

        let many: Vec<String> = (0..LIMIT + 3).map(|index| format!("점검 기록 {index}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let (order, has_more) = rank(Ranking::Bm25, &many, "점검").unwrap();
        assert_eq!(order.len(), LIMIT);
        assert!(has_more);
    }
}
