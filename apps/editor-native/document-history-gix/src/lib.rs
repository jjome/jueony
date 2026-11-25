//! In-process Git history and workspace scoping for native document snapshots.

use gix::refs::transaction::PreviousValue;
use std::{fs::{self, File, OpenOptions}, io, path::Path};

mod workspace;
pub use workspace::WorkspaceHistory;
mod timeline;
pub use timeline::{LabeledVersion, Version, VersionId};
mod pack;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format { Hwp, Hwpx }

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    InvalidName,
    InvalidLabel,
    InvalidDirectory,
    InvalidVersion,
    InvalidTimestamp,
    InitializationCleanup { initialization: Box<Error>, cleanup: io::Error },
    UnsupportedRepository,
    VersionExists,
    LabelExists,
    SymbolicVersion,
    Git(Box<dyn std::error::Error + Send + Sync>),
}

pub struct History(gix::Repository);

impl History {
    /// Initializes a new bare repository at a caller-owned location.
    pub fn create(path: &Path) -> Result<Self, Error> {
        Self::initialize(path, || {
            // The explicit form of init_bare keeps configuration reads local.
            gix::ThreadSafeRepository::init_opts(
                path, gix::create::Kind::Bare, gix::create::Options::default(), gix::open::Options::isolated(),
            ).map(|repository| Self(repository.into())).map_err(git_error)
        })
    }

    fn initialize(path: &Path, init: impl FnOnce() -> Result<Self, Error>) -> Result<Self, Error> {
        fs::create_dir(path).map_err(Error::Io)?;
        match init() {
            Ok(history) => Ok(history),
            Err(initialization) => match fs::remove_dir_all(path) {
                Ok(()) => Err(initialization),
                Err(cleanup) => Err(Error::InitializationCleanup { initialization: Box::new(initialization), cleanup }),
            },
        }
    }

    pub fn open(path: &Path) -> Result<Self, Error> {
        let options = gix::open::Options::isolated().open_path_as_is(true);
        let repository = gix::open_opts(path, options).map_err(git_error)?;
        if !repository.is_bare() || repository.object_hash() != gix::hash::Kind::Sha1 {
            return Err(Error::UnsupportedRepository);
        }
        Ok(Self(repository))
    }

    pub fn record(&self, document: &str, format: Format, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.record_snapshot(document, format, name, bytes, None)
    }

    pub fn record_edit(&self, document: &str, format: Format, name: &str, before: &[u8], after: &[u8]) -> Result<(), Error> {
        self.record_snapshot(document, format, name, after, Some(before))
    }

    fn record_snapshot(&self, document: &str, format: Format, name: &str, bytes: &[u8], before: Option<&[u8]>) -> Result<(), Error> {
        let reference = version_ref(document, format, name)?;
        // Cooperating instances must also reject identical-blob duplicates.
        let _writer = self.lock_writer()?;
        if self.0.try_find_reference(reference.as_str()).map_err(git_error)?.is_some() {
            return Err(Error::VersionExists);
        }
        let id = self.write_version(name, bytes, before)?;
        self.0.reference(reference.as_str(), id, PreviousValue::MustNotExist, "")
            .map_err(git_error)?;
        Ok(())
    }

    fn lock_writer(&self) -> Result<File, Error> {
        let writer = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(self.0.git_dir().join("jueony-history.lock")).map_err(Error::Io)?;
        writer.lock().map_err(Error::Io)?;
        Ok(writer)
    }

    pub fn read(&self, document: &str, format: Format, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let reference = version_ref(document, format, name)?;
        let Some(reference) = self.0.try_find_reference(reference.as_str()).map_err(git_error)? else {
            return Ok(None);
        };
        let id = reference.try_id().ok_or(Error::SymbolicVersion)?.detach();
        self.version_bytes(id).map(Some)
    }
}

fn git_error(error: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::Git(Box::new(error))
}

fn version_ref(document: &str, format: Format, name: &str) -> Result<String, Error> {
    Ok(format!("{}{}", version_prefix(document, format)?, encode(name)?))
}

fn encode(value: &str) -> Result<String, Error> {
        use std::fmt::Write;
        if value.is_empty() || value.len() > 120 {
            return Err(Error::InvalidName);
        }
        let mut encoded = String::with_capacity(value.len() * 2);
        for byte in value.bytes() {
            write!(encoded, "{byte:02x}").expect("writing to a String");
        }
        Ok(encoded)
}

fn version_prefix(document: &str, format: Format) -> Result<String, Error> {
    let format = match format { Format::Hwp => "hwp", Format::Hwpx => "hwpx" };
    Ok(format!("refs/documents/{}/{format}/", encode(document)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_initialization_is_removed_before_retry() {
        let name = format!("gix-init-retry-{}-{:?}", std::process::id(), std::thread::current().id());
        let root = std::env::temp_dir().join(name);
        let result = History::initialize(&root, || {
            fs::write(root.join("partial"), b"synthetic partial state").map_err(Error::Io)?;
            Err(Error::InvalidVersion)
        });
        assert!(matches!(result, Err(Error::InvalidVersion)));
        assert!(!root.exists());
        let history = History::create(&root).unwrap();
        assert!(matches!(History::create(&root), Err(Error::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists));
        drop(history);
        fs::remove_dir_all(root).unwrap();
    }
}
