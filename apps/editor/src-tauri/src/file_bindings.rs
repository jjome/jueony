use crate::storage::DocumentFile;
use serde::Serialize;
use std::{collections::HashMap, io, path::{Path, PathBuf}};
#[derive(Serialize, Clone)]
pub struct HandleInfo {
    pub token: String,
    pub name: String,
}
struct BoundFile {
    owner: String,
    file: DocumentFile,
}
#[derive(Default)]
pub struct FileBindings {
    files: HashMap<String, BoundFile>,
}
fn denied() -> io::Error {
    io::Error::other("현재 창에 허용되지 않은 파일입니다.")
}
fn canonical_entry(path: &Path) -> io::Result<PathBuf> {
    match std::fs::canonicalize(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A save picker may grant a file name before the destination exists.
            let parent = path.parent().ok_or_else(denied)?;
            match std::fs::canonicalize(parent) {
                Ok(parent) => Ok(parent.join(path.file_name().ok_or_else(denied)?)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path.to_owned()),
                Err(error) => Err(error),
            }
        }
        result => result,
    }
}
impl FileBindings {
    pub fn register(&mut self, owner: &str, path: PathBuf) -> io::Result<HandleInfo> {
        self.insert(owner, DocumentFile::open(path)?)
    }
    pub fn insert(&mut self, owner: &str, file: DocumentFile) -> io::Result<HandleInfo> {
        let name = file
            .path
            .file_name()
            .ok_or_else(denied)?
            .to_string_lossy()
            .into_owned();
        let token = uuid::Uuid::new_v4().to_string();
        self.files.insert(
            token.clone(),
            BoundFile {
                owner: owner.into(),
                file,
            },
        );
        Ok(HandleInfo { token, name })
    }
    pub fn file(&self, owner: &str, token: &str) -> io::Result<&DocumentFile> {
        self.files
            .get(token)
            .filter(|f| f.owner == owner)
            .map(|f| &f.file)
            .ok_or_else(denied)
    }
    pub fn read(&self, owner: &str, token: &str, bound: bool) -> io::Result<Vec<u8>> {
        let f = self.file(owner, token)?;
        if bound {
            f.read_bound()
        } else {
            f.read()
        }
    }
    pub fn write(&mut self, owner: &str, token: &str, bytes: &[u8]) -> io::Result<()> {
        self.files
            .get_mut(token)
            .filter(|f| f.owner == owner)
            .ok_or_else(denied)?
            .file
            .write(bytes)
    }
    pub fn same(&self, owner: &str, a: &str, b: &str) -> io::Result<bool> {
        Ok(canonical_entry(&self.file(owner, a)?.path)?
            == canonical_entry(&self.file(owner, b)?.path)?)
    }
    pub fn same_for_open(&self, owner: &str, a: &str, b: &str) -> io::Result<bool> {
        let left = self.file(owner, a)?;
        let right = self.file(owner, b)?;
        Ok(canonical_entry(&left.path)? == canonical_entry(&right.path)? || left.shares_open_identity(right))
    }
    pub fn revoke(&mut self, owner: &str) {
        self.files.retain(|_, f| f.owner != owner);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cross_window_read_write_and_comparison_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.hwpx");
        std::fs::write(&p, b"original").unwrap();
        let mut f = FileBindings::default();
        let a = f.register("main", p.clone()).unwrap();
        let b = f.register("document-b", p.clone()).unwrap();
        assert!(f.read("document-b", &a.token, false).is_err());
        assert!(f.write("document-b", &a.token, b"changed").is_err());
        assert!(f.same("main", &a.token, &b.token).is_err());
        assert_eq!(std::fs::read(p).unwrap(), b"original");
    }
    #[test]
    fn two_owned_handles_compare_but_close_revokes_only_its_owner() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.hwp");
        std::fs::write(&p, b"own").unwrap();
        let mut f = FileBindings::default();
        let a = f.register("main", p.clone()).unwrap();
        let b = f.register("main", p.clone()).unwrap();
        let c = f.register("child", p).unwrap();
        assert!(f.same("main", &a.token, &b.token).unwrap());
        f.revoke("main");
        assert!(f.read("main", &a.token, false).is_err());
        assert_eq!(f.read("child", &c.token, true).unwrap(), b"own");
    }
    #[test]
    fn new_save_targets_compare_by_path_without_requiring_a_file_at_that_path() {
        let dir = tempfile::tempdir().unwrap();
        let source_folder = dir.path().join("source");
        let source = source_folder.join("same-name.hwp");
        let copy_folder = dir.path().join("copy");
        std::fs::create_dir(&source_folder).unwrap();
        std::fs::create_dir(&copy_folder).unwrap();
        std::fs::write(&source, b"opened original").unwrap();
        let mut files = FileBindings::default();
        let original = files.register("main", source.clone()).unwrap();
        let elsewhere = files.register("main", copy_folder.join("same-name.hwp")).unwrap();
        assert!(!files.same("main", &original.token, &elsewhere.token).unwrap());
        std::fs::remove_file(&source).unwrap();
        let original_path = files.register("main", source).unwrap();
        assert!(files.same("main", &original.token, &original_path.token).unwrap());
        std::fs::remove_dir(source_folder).unwrap();
        assert!(!files.same("main", &original.token, &elsewhere.token).unwrap());
    }
    #[cfg(windows)]
    #[test]
    fn only_live_opened_aliases_share_the_existing_tab() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("original.hwp");
        let alias = dir.path().join("alias.hwp");
        let separate = dir.path().join("same-bytes.hwp");
        std::fs::write(&source, b"same bytes").unwrap();
        std::fs::hard_link(&source, &alias).unwrap();
        std::fs::copy(&source, &separate).unwrap();
        let mut files = FileBindings::default();
        let original = files.register("main", source.clone()).unwrap();
        let link = files.register("main", alias.clone()).unwrap();
        let copy = files.register("main", separate).unwrap();
        let other_window = files.register("other", alias).unwrap();
        assert!(!files.same("main", &original.token, &link.token).unwrap());
        assert!(files.same_for_open("main", &original.token, &link.token).unwrap());
        assert!(!files.same_for_open("main", &original.token, &copy.token).unwrap());
        assert!(files.same_for_open("main", &original.token, &other_window.token).is_err());
        std::fs::remove_file(&source).unwrap();
        std::fs::write(&source, b"same bytes").unwrap();
        assert!(!files.same_for_open("main", &original.token, &link.token).unwrap());
    }
}
