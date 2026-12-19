//! 번역's job: the confirmed text goes to the confirmed model in pieces, one request after another.
//! An answer that does not match its piece is asked for again in two halves, so a paragraph never
//! gets another's translation. The user can cancel between and during requests.

use std::io;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use jueony_editor_native::model_runtime::{ApiKey, Cancellation, ModelFailure, ModelSelection, NetworkConsent, ProviderPort};

use super::{ModelJob, ModelOutput, REQUEST_TIMEOUT, ports};
use crate::translation;

/// How many entries are done, for the notice line.
#[derive(Debug)]
pub(crate) struct Progress {
    done: AtomicUsize,
    pub(crate) total: usize,
}

impl Progress {
    pub(crate) fn new(total: usize) -> Arc<Self> {
        Arc::new(Self { done: AtomicUsize::new(0), total })
    }

    pub(crate) fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }
}

/// What was confirmed: the order and, entry by entry, the text.
pub(crate) struct Task {
    pub(crate) instruction: String,
    pub(crate) entries: Vec<String>,
    pub(crate) pieces: Vec<Range<usize>>,
    pub(crate) progress: Arc<Progress>,
}

/// The answers, none for an entry without one, and why the job stopped early if it did.
pub(crate) struct Translated {
    pub(crate) target: crate::window::TranslationTarget,
    pub(crate) answers: Vec<Option<String>>,
    pub(crate) stopped: Option<ModelFailure>,
}

/// Waits unless the user cancels; false when they did.
fn wait(cancellation: &Cancellation, time: Duration) -> bool {
    let until = Instant::now() + time;
    while Instant::now() < until {
        if cancellation.is_cancelled() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !cancellation.is_cancelled()
}

impl ModelJob {
    pub(crate) fn spawn_translation(
        task: Task, target: crate::window::TranslationTarget, selection: ModelSelection, consent: NetworkConsent, key: Arc<ApiKey>,
    ) -> io::Result<Self> {
        let port = ports::provider_text(selection.provider())?;
        Self::start(move |cancellation| {
            let Task { instruction, entries, pieces, progress } = task;
            let mut answers: Vec<Option<String>> = vec![None; entries.len()];
            let mut waiting: Vec<Range<usize>> = pieces.into_iter().rev().collect();
            let mut stopped = None;
            while let Some(piece) = waiting.pop() {
                let prompt = format!("{instruction}\n\n{}", translation::array(&entries[piece.clone()]));
                let mut tries = 0;
                let reply = loop {
                    if cancellation.is_cancelled() {
                        return Err(ModelFailure::Cancelled);
                    }
                    let request = Self::approved_request(&selection, &prompt, &consent)?;
                    let reply = port.generate(request, &key, cancellation, REQUEST_TIMEOUT)
                        .and_then(|outcome| Self::complete_text(&selection, outcome));
                    match reply {
                        Err(ModelFailure::RateLimited | ModelFailure::TimedOut | ModelFailure::Transport(_)) if tries < 3 => {
                            tries += 1;
                            if !wait(cancellation, Duration::from_secs(5 * tries)) {
                                return Err(ModelFailure::Cancelled);
                            }
                        }
                        reply => break reply,
                    }
                };
                let found = match reply {
                    Ok(outcome) => translation::answers(&outcome.text, piece.len()),
                    Err(ModelFailure::Incomplete | ModelFailure::InvalidResponse | ModelFailure::EmptyResponse
                        | ModelFailure::ResponseTooLarge | ModelFailure::Refused) => None,
                    Err(ModelFailure::Cancelled) => return Err(ModelFailure::Cancelled),
                    Err(error) if answers.iter().all(Option::is_none) => return Err(error),
                    Err(error) => {
                        stopped = Some(error);
                        break;
                    }
                };
                match found {
                    Some(found) => {
                        for (entry, answer) in answers[piece.clone()].iter_mut().zip(found) {
                            *entry = Some(answer);
                        }
                    }
                    None if piece.len() > 1 => {
                        let middle = piece.start + piece.len() / 2;
                        waiting.push(middle..piece.end);
                        waiting.push(piece.start..middle);
                        continue;
                    }
                    None => {}
                }
                progress.done.fetch_add(piece.len(), Ordering::Relaxed);
            }
            Ok(ModelOutput::Translation(Box::new(Translated { target, answers, stopped })))
        })
    }
}
