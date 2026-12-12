use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 32;

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

/// Each entry keeps the text changes of its edit when they are known (empty otherwise), so
/// undo and redo can move recorded caret positions with the text.
pub(crate) struct History<Checkpoint> {
    undo: VecDeque<(Checkpoint, Vec<crate::TextChange>)>,
    redo: VecDeque<(Checkpoint, Vec<crate::TextChange>)>,
}

impl<Checkpoint> History<Checkpoint> {
    pub(crate) fn new() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        }
    }

    pub(crate) fn target(&self, direction: Direction) -> Option<&Checkpoint> {
        match direction {
            Direction::Undo => self.undo.back(),
            Direction::Redo => self.redo.back(),
        }.map(|(checkpoint, _)| checkpoint)
    }

    pub(crate) fn record_edit(&mut self, previous: Checkpoint) {
        self.redo.clear();
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back((previous, Vec::new()));
    }

    /// Gives the edit just recorded its text changes.
    pub(crate) fn describe_last_edit(&mut self, changes: Vec<crate::TextChange>) {
        if let Some((_, known)) = self.undo.back_mut() {
            *known = changes;
        }
    }

    /// Moves the entry to the other list and returns its edit's text changes (as done, not undone).
    pub(crate) fn record_restore(&mut self, direction: Direction, previous: Checkpoint) -> Vec<crate::TextChange> {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.undo, &mut self.redo),
            Direction::Redo => (&mut self.redo, &mut self.undo),
        };
        let changes = from.pop_back().map(|(_, changes)| changes).unwrap_or_default();
        to.push_back((previous, changes.clone()));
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
