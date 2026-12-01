//! N036: BM25 and hybrid passage ranking over the selected attachments, cited like any search.
use super::*;
use super::question::rankable_blocks;
use crate::reference_ranking::{self, Ranking};

/// Longer passages are cited by a window of this many bytes around their first query word.
const MAX_EXCERPT_BYTES: usize = 600;

impl ReferenceIndex {
    /// Ranks the passages (paragraphs, lines and table cells) of the selected sources for `query`,
    /// best first. Labelled edition lines are not passages, and a known superseded edition is
    /// ranked only for a question that asks for an earlier one. `Ok(None)` when the embedding model
    /// of a hybrid ranking could not run.
    pub fn find_ranked(
        &self, workspace: WorkspaceId, selected: &[ReferenceId], query: &str, ranking: Ranking<'_>,
    ) -> Result<Option<ReferenceMatches>, ReferenceError> {
        self.require_workspace(workspace)?;
        if query.trim().is_empty() || query.len() > 4096 {
            return Err(ReferenceError::InvalidQuery);
        }
        // Validate every requested ID before ranking any of the attachments.
        let mut seen = HashSet::new();
        let mut passages = Vec::new();
        for &reference in selected.iter().filter(|reference| seen.insert(**reference)) {
            let document = self.references.get(&reference).ok_or(ReferenceError::UnknownReference)?;
            for block in rankable_blocks(&document.blocks, query) {
                passages.push((reference, document.generation, block, &document.blocks[block]));
            }
        }
        let texts: Vec<&str> = passages.iter().map(|(_, _, _, entry)| entry.text.as_str()).collect();
        let Some((order, has_more)) = reference_ranking::rank(ranking, &texts, query) else { return Ok(None) };
        let citations = order.into_iter().map(|passage| {
            let (reference, generation, block, entry) = passages[passage];
            Citation {
                index: self.id, workspace, reference, generation, block, location: entry.location,
                bytes: excerpt(&entry.text, query),
            }
        }).collect();
        Ok(Some(ReferenceMatches { citations, has_more }))
    }
}

/// The whole passage when it is short, or a window from a little before its first query word.
fn excerpt(text: &str, query: &str) -> Range<usize> {
    if text.len() <= MAX_EXCERPT_BYTES {
        return 0..text.len();
    }
    let anchor = reference_ranking::first_match(text, query).unwrap_or(0);
    let start = text.floor_char_boundary(anchor.saturating_sub(MAX_EXCERPT_BYTES / 3));
    start..text.floor_char_boundary(start + MAX_EXCERPT_BYTES)
}
