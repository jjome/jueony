use std::{fs, io::{self, Error, ErrorKind, Read, Write}, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::{Path, PathBuf}};

use crate::{
    document_history::authorize_save_path,
    workspaces::{CheckedDirectory, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceStore},
};

pub(crate) fn authorize(
    store: &mut WorkspaceStore, workspace: WorkspaceId, path: &Path,
) -> io::Result<ResolvedWorkspaceDirectory> {
    authorize_save_path(store, workspace, path).map_err(|error| Error::other(format!("{error:?}")))
}

pub(crate) struct Registry {
    profile: CheckedDirectory,
    workspace: WorkspaceId,
}

impl Registry {
    pub(crate) fn open(store: &mut WorkspaceStore, workspace: WorkspaceId) -> io::Result<Self> {
        let (directory, _) = store.history_scope(workspace).map_err(Error::other)?
            .ok_or_else(|| Error::new(ErrorKind::NotFound, "missing history workspace"))?;
        let profile = CheckedDirectory::open_for_store(directory).map_err(Error::other)?;
        Ok(Self { profile, workspace })
    }

    fn binding_path(&self, stamp: [u8; 32]) -> io::Result<PathBuf> {
        let profile = self.profile.canonical_path().map_err(Error::other)?;
        Ok(profile.join(format!("history-binding-v1-{}-{}", self.workspace.get(), hex(&stamp))))
    }

    pub(crate) fn lookup(&self, stamp: [u8; 32]) -> io::Result<Option<String>> {
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let path = self.binding_path(stamp)?;
        let file = match fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
            return Err(Error::new(ErrorKind::InvalidData, "invalid history binding file"));
        }
        let mut document = String::new();
        file.take(37).read_to_string(&mut document)?;
        if document.len() != 36 || !document.strip_prefix("doc-").is_some_and(|id| {
            id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        }) {
            return Err(Error::new(ErrorKind::InvalidData, "invalid history document ID"));
        }
        Ok(Some(document))
    }

    /// Bind the verified new disk identity before recording a Git version.
    /// A failed Git write must not change the document ID on the next save.
    pub(crate) fn advance(&self, before: Option<[u8; 32]>, after: [u8; 32]) -> io::Result<String> {
        let previous = match before {
            Some(stamp) => self.lookup(stamp)?,
            None => None,
        };
        let document = match previous {
            Some(document) => document,
            None => format!("doc-{}", unique_id()?),
        };
        let target = self.binding_path(after)?;
        let mut stage = tempfile::NamedTempFile::new_in(target.parent().expect("binding has a profile directory"))?;
        stage.write_all(document.as_bytes())?;
        stage.as_file().sync_all()?;
        match stage.persist_noclobber(target) {
            Ok(_) => Ok(document),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                self.lookup(after)?.filter(|existing| existing == &document)
                    .ok_or_else(|| Error::new(ErrorKind::AlreadyExists, "history binding conflict"))
            }
            Err(error) => Err(error.error),
        }
    }
}

fn unique_id() -> io::Result<String> {
    let guid = unsafe { windows::Win32::System::Com::CoCreateGuid() }.map_err(Error::other)?;
    Ok(format!("{:08x}{:04x}{:04x}{}", guid.data1, guid.data2, guid.data3, hex(&guid.data4)))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(output, "{byte:02x}").expect("writing to a String");
    }
    output
}

pub(crate) fn save_event() -> io::Result<String> {
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(Error::other)?;
    Ok(format!("auto-{:020}-{}", time.as_millis(), unique_id()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, FileError, Paragraph, ReplaceText, TextRange, open,
        document_history::WorkspaceHistory, workspaces::{WorkspaceChange, WorkspaceCommand}};

    #[test]
    fn native_workspace_automatic_history() {
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("work");
            fs::create_dir(&root).unwrap();
            let mut store = WorkspaceStore::open(scratch.path()).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let path = root.join(format!("source.{extension}"));
            let backend = scratch.path().join("DocumentHistory");
            fs::write(&backend, b"blocked backend").unwrap();
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "원본",
            }).unwrap();
            let (receipt, failed) = editor.save_document_with_automatic_history(
                version, Some(path.clone()), &mut store, workspace,
            ).unwrap();
            assert_eq!(receipt.version, version);
            assert_eq!(receipt.format, format);
            assert!(failed.is_err());
            assert_eq!(fs::read(&backend).unwrap(), b"blocked backend");
            let permanent = editor.workspace_history_document_id(version, &mut store, workspace).unwrap().unwrap();
            fs::remove_file(backend).unwrap();
            drop(editor);

            let mut editor = open();
            let version = editor.open_file(path.clone()).unwrap();
            assert_eq!(editor.workspace_history_document_id(version, &mut store, workspace).unwrap().as_deref(), Some(permanent.as_str()));
            let mut prior_event = None;
            for _ in 0..2 {
                let (receipt, event) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
                assert_eq!(receipt.version, version);
                let event = event.unwrap();
                assert!(event.starts_with("auto-"));
                assert_ne!(prior_event.as_ref(), Some(&event));
                let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
                assert_eq!(history.read(&permanent, format, &event).unwrap().unwrap(), fs::read(&path).unwrap());
                prior_event = Some(event);
            }

            let saved = fs::read(&path).unwrap();
            let replacement = root.join("replacement");
            fs::write(&replacement, &saved).unwrap();
            fs::remove_file(&path).unwrap();
            fs::rename(replacement, &path).unwrap();
            assert!(matches!(editor.save_document_with_automatic_history(version, None, &mut store, workspace),
                Err(FileError::ExternalChange)));
            assert_eq!(fs::read(&path).unwrap(), saved);
            let version = editor.open_file(path.clone()).unwrap();
            assert_eq!(editor.workspace_history_document_id(version, &mut store, workspace).unwrap(), None);
            let (_, event) = editor.save_document_with_automatic_history(version, None, &mut store, workspace).unwrap();
            let event = event.unwrap();
            let rebound = editor.workspace_history_document_id(version, &mut store, workspace).unwrap().unwrap();
            assert_ne!(permanent, rebound);
            let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
            assert_eq!(history.read(&permanent, format, &event).unwrap(), None);
            assert_eq!(history.read(&rebound, format, &event).unwrap().unwrap(), fs::read(&path).unwrap());

            let outside = scratch.path().join(format!("outside.{extension}"));
            editor.save_new_file(version, outside.clone()).unwrap();
            assert!(editor.workspace_history_document_id(version, &mut store, workspace).is_err());
            assert_eq!(editor.save_document(version).unwrap().path, outside);
        }
    }
}
