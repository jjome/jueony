use super::WorkspaceHistory;
use crate::Format;
use std::{
    collections::VecDeque,
    num::NonZeroU64,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock, atomic::AtomicBool},
};

const MAX_PENDING: usize = 32;
static WORKER: OnceLock<Option<Arc<Queue>>> = OnceLock::new();

struct Request {
    profile: PathBuf,
    workspace: NonZeroU64,
    document: String,
    format: Format,
    name: String,
}

#[derive(Default)]
struct Queue {
    pending: Mutex<VecDeque<Request>>,
    changed: Condvar,
}

impl Queue {
    fn enqueue(&self, request: Request) {
        let Ok(mut pending) = self.pending.lock() else { return };
        if let Some(queued) = pending.iter_mut().find(|queued| {
            queued.profile == request.profile && queued.workspace == request.workspace
                && queued.document == request.document && queued.format == request.format
        }) {
            queued.name = request.name;
        } else if pending.len() < MAX_PENDING {
            pending.push_back(request);
            self.changed.notify_one();
        }
    }

    fn run(&self) {
        let cancel = AtomicBool::new(false);
        loop {
            let Ok(pending) = self.pending.lock() else { return };
            let Ok(mut pending) = self.changed.wait_while(pending, |requests| requests.is_empty())
            else { return };
            let request = pending.pop_front().expect("nonempty queue");
            // A save during a running pack can requeue this key for a later pass.
            drop(pending);
            if let Ok(Some(store)) = WorkspaceHistory::open_existing((&request.profile, request.workspace)) {
                let _ = store.0.pack_version(&request.document, request.format, &request.name, &cancel);
            }
        }
    }
}

pub(super) fn schedule(profile: &Path, workspace: NonZeroU64, document: &str, format: Format, name: &str) {
    let worker = WORKER.get_or_init(|| {
        let queue = Arc::new(Queue::default());
        let runner = queue.clone();
        std::thread::Builder::new().name("jueony-history-pack".into())
            .spawn(move || runner.run()).ok()?;
        Some(queue)
    });
    if let Some(queue) = worker {
        queue.enqueue(Request {
            profile: profile.to_owned(), workspace, document: document.to_owned(), format, name: name.to_owned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_limit_still_allows_replacing_an_existing_request() {
        let queue = Queue::default();
        let request = |document: String, name: &str| Request {
            profile: PathBuf::from("fixture"),
            workspace: NonZeroU64::MIN,
            document,
            format: Format::Hwp,
            name: name.to_owned(),
        };
        for id in 0..=MAX_PENDING {
            queue.enqueue(request(id.to_string(), "first"));
        }
        queue.enqueue(request("0".into(), "newest"));
        let pending = queue.pending.lock().unwrap();
        assert_eq!(pending.len(), MAX_PENDING);
        assert_eq!(pending[0].name, "newest");
        assert_eq!(pending[1].name, "first");
    }
}
