use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 32;

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

pub(crate) struct History<Checkpoint> {
    undo: VecDeque<Checkpoint>,
    redo: VecDeque<Checkpoint>,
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
        }
    }

    pub(crate) fn record_edit(&mut self, previous: Checkpoint) {
        self.redo.clear();
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(previous);
    }

    pub(crate) fn record_restore(&mut self, direction: Direction, previous: Checkpoint) {
        let (from, to) = match direction {
            Direction::Undo => (&mut self.undo, &mut self.redo),
            Direction::Redo => (&mut self.redo, &mut self.undo),
        };
        from.pop_back();
        to.push_back(previous);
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
