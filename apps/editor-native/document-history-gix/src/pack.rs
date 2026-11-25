use crate::{Error, Format, History, git_error, version_prefix, version_ref};
use gix::{ObjectId, objs::{Data, Kind}};
use gix_pack::{Bundle, data::{Version, output::{Count, Entry, bytes::FromEntriesIter}}};
use std::{collections::BTreeSet, fs::{self, OpenOptions}, io, sync::atomic::{AtomicBool, Ordering}};

const MAX_OBJECTS: usize = 384;
const MAX_BYTES: u64 = 32 * 1024 * 1024;

impl History {
    /// Build and publish a bounded pack for one document/format on a maintenance worker.
    /// A worker opens its own History handle. Pack writers serialize independently of saves.
    /// References and loose files are retained, including on error.
    pub fn pack_versions(&self, document: &str, format: Format, cancel: &AtomicBool) -> Result<usize, Error> {
        self.pack_matching(&version_prefix(document, format)?, false, cancel)
    }

    pub(crate) fn pack_version(
        &self, document: &str, format: Format, name: &str, cancel: &AtomicBool,
    ) -> Result<usize, Error> {
        self.pack_matching(&version_ref(document, format, name)?, true, cancel)
    }

    fn pack_matching(&self, prefix: &str, exact: bool, cancel: &AtomicBool) -> Result<usize, Error> {
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(self.0.git_dir().join("jueony-pack.lock")).map_err(Error::Io)?;
        lock.lock().map_err(Error::Io)?;
        let refs = self.0.references().map_err(git_error)?;
        let mut objects = BTreeSet::new();
        let mut bytes = 0;
        check_cancel(cancel)?;
        for (index, reference) in refs.prefixed(prefix.as_bytes()).map_err(git_error)?.enumerate() {
            check_cancel(cancel)?;
            if index >= MAX_OBJECTS {
                return Err(pack_too_large());
            }
            let reference = reference.map_err(Error::Git)?;
            if exact && &reference.name().as_bstr()[..] != prefix.as_bytes() {
                continue;
            }
            let id = reference.try_id().ok_or(Error::SymbolicVersion)?.detach();
            if !self.add_pack_object(&mut objects, &mut bytes, id)? {
                continue;
            }
            match self.0.find_header(id).map_err(git_error)?.kind() {
                Kind::Blob => {}
                Kind::Tree => {
                    let tree = self.0.find_tree(id).map_err(git_error)?;
                    let before = tree.find_entry("before");
                    if tree.iter().count() != 2 + usize::from(before.is_some()) {
                        return Err(Error::InvalidVersion);
                    }
                    let document = tree.find_entry("document").ok_or(Error::InvalidVersion)?;
                    let metadata = tree.find_entry("metadata-v1").ok_or(Error::InvalidVersion)?;
                    for entry in [Some(document), Some(metadata), before].into_iter().flatten() {
                        if entry.mode().kind() != gix::objs::tree::EntryKind::Blob {
                            return Err(Error::InvalidVersion);
                        }
                        let id = entry.id().detach();
                        if self.0.find_header(id).map_err(git_error)?.kind() != Kind::Blob {
                            return Err(Error::InvalidVersion);
                        }
                        self.add_pack_object(&mut objects, &mut bytes, id)?;
                    }
                }
                _ => return Err(Error::InvalidVersion),
            }
            if exact {
                break;
            }
        }
        if objects.is_empty() {
            return Ok(0);
        }
        let count = objects.len();
        let input = objects.into_iter().map(|id| -> Result<_, io::Error> {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            let obj = self.0.find_object(id).map_err(io::Error::other)?;
            if gix::objs::compute_hash(self.0.object_hash(), obj.kind, &obj.data)
                .map_err(io::Error::other)? != id
            {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "history object hash mismatch"));
            }
            let entry = Entry::from_data(&Count::from_data(id, None),
                &Data { kind: obj.kind, data: &obj.data, object_hash: self.0.object_hash() },
                gix::zlib::Compression::BEST_SPEED)
                .map_err(io::Error::other)?;
            Ok(vec![entry])
        });
        let mut writer = FromEntriesIter::new(input, Vec::new(), count as u32, Version::V2, self.0.object_hash());
        for result in &mut writer {
            result.map_err(git_error)?;
        }
        check_cancel(cancel)?;
        let pack = writer.into_write();
        let outcome = Bundle::write_to_directory(
            &mut pack.as_slice(), Some(&self.0.git_dir().join("objects/pack")),
            &mut gix::progress::Discard, cancel, None::<&gix::Repository>, self.0.object_hash(),
            gix_pack::bundle::write::Options { thread_limit: Some(1), alloc_limit_bytes: Some(MAX_BYTES as usize), ..Default::default() },
        ).map_err(git_error)?;
        if let Some(keep) = outcome.keep_path {
            fs::remove_file(keep).map_err(Error::Io)?;
        }
        Ok(count)
    }

    fn add_pack_object(&self, objects: &mut BTreeSet<ObjectId>, bytes: &mut u64, id: ObjectId) -> Result<bool, Error> {
        if !objects.insert(id) {
            return Ok(false);
        }
        let size = self.0.find_header(id).map_err(git_error)?.size();
        *bytes = bytes.checked_add(size).filter(|&total| total <= MAX_BYTES).ok_or_else(pack_too_large)?;
        if objects.len() > MAX_OBJECTS {
            return Err(pack_too_large());
        }
        Ok(true)
    }
}

fn pack_too_large() -> Error {
    Error::Io(io::Error::new(io::ErrorKind::InvalidData, "history pack exceeds maintenance limits"))
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Io(io::Error::from(io::ErrorKind::Interrupted)));
    }
    Ok(())
}
