use crate::{Error, Format, History, LabeledVersion, Version, VersionId};
use std::{
    fs::{self, Metadata, OpenOptions},
    io::ErrorKind,
    num::NonZeroU64,
    path::{Path, PathBuf},
};

#[path = "pack_worker.rs"]
mod pack_worker;

pub struct WorkspaceHistory(History, PathBuf, NonZeroU64);

impl WorkspaceHistory {
    /// Opens a history for browsing without initializing directories or lock files.
    pub fn open_existing((profile, workspace): (&Path, NonZeroU64)) -> Result<Option<Self>, Error> {
        if !profile.is_absolute() || !is_directory(&fs::symlink_metadata(profile).map_err(Error::Io)?) {
            return Err(Error::InvalidDirectory);
        }
        let directory = profile.join("DocumentHistory");
        let repository = directory.join(format!("workspace-{workspace}.git"));
        for path in [&directory, &repository] {
            match fs::symlink_metadata(path) {
                Ok(metadata) if is_directory(&metadata) => {}
                Ok(_) => return Err(Error::InvalidDirectory),
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(Error::Io(error)),
            }
        }
        History::open(&repository).map(|history| Some(Self(history, profile.to_owned(), workspace)))
    }

    /// Opens this workspace's history below the verified WorkspaceStore directory.
    /// The caller must supply the scope returned by the currently authorized store.
    pub fn open((profile, workspace): (&Path, NonZeroU64)) -> Result<Self, Error> {
        if !profile.is_absolute() || !is_directory(&fs::symlink_metadata(profile).map_err(Error::Io)?) {
            return Err(Error::InvalidDirectory);
        }
        let directory = profile.join("DocumentHistory");
        match fs::create_dir(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(Error::Io(error)),
        }
        if !is_directory(&fs::symlink_metadata(&directory).map_err(Error::Io)?) {
            return Err(Error::InvalidDirectory);
        }

        // Serialize first open so another instance does not open a partially initialized repo.
        let repository = directory.join(format!("workspace-{workspace}.git"));
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
        }
        let lock = options.open(repository.with_extension("lock")).map_err(Error::Io)?;
        let metadata = lock.metadata().map_err(Error::Io)?;
        if !metadata.is_file() || is_reparse(&metadata) {
            return Err(Error::InvalidDirectory);
        }
        lock.lock().map_err(Error::Io)?;

        let history = match fs::symlink_metadata(&repository) {
            Ok(metadata) if is_directory(&metadata) => History::open(&repository),
            Ok(_) => return Err(Error::InvalidDirectory),
            Err(error) if error.kind() == ErrorKind::NotFound => History::create(&repository),
            Err(error) => return Err(Error::Io(error)),
        };
        history.map(|history| Self(history, profile.to_owned(), workspace))
    }

    pub fn record(&self, document: &str, format: Format, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.0.record(document, format, name, bytes)
    }

    pub fn record_edit(&self, document: &str, format: Format, name: &str, before: &[u8], after: &[u8]) -> Result<(), Error> {
        self.0.record_edit(document, format, name, before, after)?;
        pack_worker::schedule(&self.1, self.2, document, format, name);
        Ok(())
    }

    pub fn read_before_version(&self, document: &str, format: Format, id: &VersionId) -> Result<Option<Vec<u8>>, Error> {
        self.0.read_before_version(document, format, id)
    }

    /// Record a verified snapshot, then request independent best-effort maintenance.
    pub fn record_and_schedule_pack(&self, document: &str, format: Format, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.record(document, format, name, bytes)?;
        pack_worker::schedule(&self.1, self.2, document, format, name);
        Ok(())
    }

    pub fn read(&self, document: &str, format: Format, name: &str) -> Result<Option<Vec<u8>>, Error> {
        self.0.read(document, format, name)
    }

    pub fn versions(&self, document: &str, format: Format) -> Result<Vec<Version>, Error> {
        self.0.versions(document, format)
    }

    pub fn read_version(&self, document: &str, format: Format, id: &VersionId) -> Result<Option<Vec<u8>>, Error> {
        self.0.read_version(document, format, id)
    }

    pub fn label_version(&self, document: &str, format: Format, id: &VersionId, label: &str) -> Result<(), Error> {
        self.0.label_version(document, format, id, label)
    }

    pub fn remove_label(&self, document: &str, format: Format, id: &VersionId, label: &str) -> Result<(), Error> {
        self.0.remove_label(document, format, id, label)
    }

    pub fn version_by_label(&self, document: &str, format: Format, label: &str) -> Result<Option<Version>, Error> {
        self.0.version_by_label(document, format, label)
    }

    pub fn labeled_versions(&self, document: &str, format: Format) -> Result<Vec<LabeledVersion>, Error> {
        self.0.labeled_versions(document, format)
    }
}

fn is_directory(metadata: &Metadata) -> bool {
    metadata.is_dir() && !is_reparse(metadata)
}

fn is_reparse(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}
