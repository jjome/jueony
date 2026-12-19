use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 32;

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

/// Each entry keeps the text changes of its edit when they are known (empty otherwise), so
/// undo and redo can move recorded caret positions with the text, and the number of its step.
pub(crate) struct History<Checkpoint> {
    undo: VecDeque<(Checkpoint, Vec<crate::TextChange>, u64)>,
    redo: VecDeque<(Checkpoint, Vec<crate::TextChange>, u64)>,
    /// The step the document stands at with nothing left to undo.
    base: u64,
}

/// A number no step in any document has yet.
fn next_step() -> u64 {
    static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl<Checkpoint> History<Checkpoint> {
    pub(crate) fn new() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: VecDeque::new(),
            base: next_step(),
        }
    }

    /// The step the document stands at and the one redo would do.
    pub(crate) fn place(&self) -> (u64, Option<u64>) {
        (self.undo.back().map_or(self.base, |entry| entry.2), self.redo.back().map(|entry| entry.2))
    }

    pub(crate) fn target(&self, direction: Direction) -> Option<&Checkpoint> {
        match direction {
            Direction::Undo => self.undo.back(),
            Direction::Redo => self.redo.back(),
        }.map(|(checkpoint, ..)| checkpoint)
    }

    pub(crate) fn record_edit(&mut self, previous: Checkpoint) {
        self.redo.clear();
        if self.undo.len() == HISTORY_LIMIT {
            if let Some((.., step)) = self.undo.pop_front() {
                self.base = step;
            }
        }
        self.undo.push_back((previous, Vec::new(), next_step()));
    }

    /// Gives the edit just recorded its text changes.
    pub(crate) fn describe_last_edit(&mut self, changes: Vec<crate::TextChange>) {
        if let Some((_, known, _)) = self.undo.back_mut() {
            *known = changes;
        }
    }

    /// Moves the entry to the other list and returns its edit's text changes (as done, not undone).
    pub(crate) fn record_restore(&mut self, direction: Direction, previous: Checkpoint) -> Vec<crate::TextChange> {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.undo, &mut self.redo),
            Direction::Redo => (&mut self.redo, &mut self.undo),
        };
        let (changes, step) = from.pop_back().map_or_else(|| (Vec::new(), next_step()), |(_, changes, step)| (changes, step));
        to.push_back((previous, changes.clone(), step));
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_clears_the_redo_branch_after_a_new_edit() {
        let mut history = History::new();
        history.record_edit("empty");
        history.record_restore(Direction::Undo, "first");
        assert_eq!(history.target(Direction::Redo), Some(&"first"));

        history.record_edit("empty");
        assert_eq!(history.target(Direction::Redo), None);
        assert_eq!(history.target(Direction::Undo), Some(&"empty"));
    }

    #[test]
    fn history_bounds_the_number_of_owned_checkpoints() {
        let mut history = History::new();
        for previous in 0..=HISTORY_LIMIT {
            history.record_edit(previous);
        }

        for checkpoint in (1..=HISTORY_LIMIT).rev() {
            assert_eq!(history.target(Direction::Undo), Some(&checkpoint));
            history.record_restore(Direction::Undo, checkpoint + 1);
        }
        assert_eq!(history.target(Direction::Undo), None);
    }
}
