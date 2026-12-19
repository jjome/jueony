//! XML 서식마당: the user's saved XML forms, one HWPX file each, named after the form.

use std::io;
use std::path::PathBuf;

/// A saved form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedForm {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
}

const FOLDER: &str = "XmlForms";
/// A saved form larger than this is not listed.
const MOST_BYTES: u64 = 64 * 1024 * 1024;

fn folder() -> Option<PathBuf> {
    crate::phrases::user_data_folder().map(|folder| folder.join(FOLDER))
}

/// `name` as a file name: the characters Windows refuses become `_`.
fn file_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(80)
        .map(|letter| if letter.is_control() || "\\/:*?\"<>|".contains(letter) { '_' } else { letter }).collect();
    let name = name.trim_end_matches(['.', ' ']);
    let device = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4 && (device.starts_with("COM") || device.starts_with("LPT")) && device.ends_with(|digit: char| digit.is_ascii_digit()));
    (!name.is_empty() && !reserved).then(|| name.to_owned())
}

/// The saved forms by name.
pub(crate) fn list() -> Vec<SavedForm> {
    let Some(entries) = folder().and_then(|folder| std::fs::read_dir(folder).ok()) else { return Vec::new() };
    let mut forms: Vec<SavedForm> = entries.flatten().filter_map(|entry| {
        let path = entry.path();
        let kept = entry.metadata().is_ok_and(|data| data.is_file() && data.len() <= MOST_BYTES)
            && path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("hwpx"));
        Some(SavedForm { name: path.file_stem()?.to_str()?.to_owned(), path: path.clone() }).filter(|_| kept)
    }).collect();
    forms.sort_by(|a, b| a.name.cmp(&b.name));
    forms
}

/// Whether a form of this name is saved already.
pub(crate) fn exists(name: &str) -> bool {
    file_name(name).is_some_and(|name| list().iter().any(|form| form.name.eq_ignore_ascii_case(&name)))
}

/// Saves a form, in place of one with the same name.
pub(crate) fn save(name: &str, hwpx: &[u8]) -> io::Result<()> {
    let folder = folder().ok_or(io::ErrorKind::NotFound)?;
    let name = file_name(name).ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(&folder)?;
    let mut file = tempfile::NamedTempFile::new_in(&folder)?;
    io::Write::write_all(&mut file, hwpx)?;
    file.persist(folder.join(format!("{name}.hwpx"))).map(|_| ()).map_err(|error| error.error)
}

pub(crate) fn read(form: &SavedForm) -> io::Result<Vec<u8>> {
    std::fs::read(&form.path)
}

pub(crate) fn delete(form: &SavedForm) -> io::Result<()> {
    std::fs::remove_file(&form.path)
}
