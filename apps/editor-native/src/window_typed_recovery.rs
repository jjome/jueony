//! What is being typed while the document waits, put into its automatic recovery copies: an open
//! 바탕쪽, 머리말/꼬리말, 각주/미주 or 숨은 설명 screen (one inside another too) and a memo or form
//! box. Only the copy takes it; the caret, the screens, the undo history and the open document stay
//! as they are, and the draft of a password-protected document is encrypted as its others are
//! (`Host::encode_typed_draft`).

use std::hash::{DefaultHasher, Hash, Hasher};

use jueony_editor_native::TypedStory;

use super::WindowState;
use super::window_hidden_comment::HiddenCommentScreen;
use crate::preview::Preview;

/// A number for what is typed now, another one when it changes; 0 is kept for nothing typed.
fn stamp(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish().max(1)
}

impl HiddenCommentScreen {
    /// The document under every open screen.
    fn document(&self) -> &Self {
        let mut screen = self;
        while let Some(outer) = &screen.outer {
            screen = outer;
        }
        screen
    }

    /// What the open screens change of the document, as a stamp; 0 when they change nothing.
    /// `shown` is the innermost screen and `boxed` the stamp of a box open on it.
    fn typed_stamp(&self, shown: &Preview, boxed: u64) -> u64 {
        let mut versions = Vec::new();
        if shown.story_screen_changed() || boxed != 0 {
            versions.push(format!("{:?}", shown.document_version()));
        }
        let mut screen = self;
        while let Some(outer) = &screen.outer {
            if screen.body.preview.story_screen_changed() {
                versions.push(format!("{:?}", screen.body.preview.document_version()));
            }
            screen = outer;
        }
        if versions.is_empty() { 0 } else { stamp((versions, boxed)) }
    }

    /// What goes into the document's copy: the outermost screen's story, with each inner screen's
    /// put into the one it is in.
    fn typed_story(&self, shown: &Preview, boxed: Option<TypedStory>) -> Option<TypedStory> {
        let mut story = shown.story_screen_with(boxed.as_slice()).ok()?;
        let mut screen = self;
        loop {
            let typed = story.map(|story| TypedStory::Screen { target: screen.target.clone(), story });
            let Some(outer) = &screen.outer else { return typed };
            story = screen.body.preview.story_screen_with(typed.as_slice()).ok()?;
            screen = outer;
        }
    }
}

impl WindowState {
    /// What is typed in an open memo or form box but not yet in the document, with its stamp.
    pub(super) fn typed_in_box(&self, shown: &Preview) -> (Option<TypedStory>, u64) {
        let Some((edit, text)) = super::window_annotations::typed_box_edit(shown) else { return (None, 0) };
        (Some(TypedStory::Box(edit)), stamp(text))
    }

    /// While a screen is open the document waits aside: its unsaved changes, and what is typed on
    /// the screens, still go to the automatic recovery copies.
    pub(super) fn poll_waiting_recovery(&self, now: std::time::Instant) {
        let schedule = self.auto_recovery_schedule.get();
        let Ok(mut held) = self.hidden_comment_screen.try_borrow_mut() else { return };
        let Some(screen) = held.as_mut() else { return };
        let Ok(shown) = self.preview.try_borrow() else { return };
        let Some(mut recovery) = screen.take_recovery() else { return };
        let (boxed, boxed_stamp) = self.typed_in_box(&shown);
        let typed = screen.typed_stamp(&shown, boxed_stamp);
        let body = &screen.document().body.preview;
        let dirty = body.dirty_version().or_else(|| (typed != 0 && !body.content_read_only()).then(|| body.document_version()));
        let _ = recovery.poll_typed(now, dirty, typed, schedule, |version| {
            let story = if typed == 0 { None } else { screen.typed_story(&shown, boxed) };
            body.recovery_snapshot_with(version, story.as_slice())
        });
        screen.put_recovery(recovery);
    }
}
