use std::{fs, io::{self, Error, ErrorKind, Read, Write}, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::Path};
pub(crate) const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

pub(crate) fn check_history_file(file: &fs::File) -> io::Result<()> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
        return Err(Error::new(ErrorKind::InvalidData, "invalid history state file"));
    }
    Ok(())
}

pub(crate) fn record(
    target: &Path, lock_path: &Path, new_event: Option<fn() -> io::Result<String>>,
    write: impl FnOnce(&str) -> io::Result<()>,
) -> io::Result<Option<String>> {
    let lock = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(lock_path)?;
    check_history_file(&lock)?;
    lock.lock()?;
    let event = match read_pending_event(target)? {
        Some(event) => event,
        None => {
            let Some(new_event) = new_event else { return Ok(None) };
            let event = new_event()?;
            let mut stage = tempfile::NamedTempFile::new_in(target.parent().expect("pending history profile"))?;
            stage.write_all(event.as_bytes())?;
            stage.as_file().sync_all()?;
            stage.persist_noclobber(target).map_err(|error| error.error)?;
            event
        }
    };
    write(&event)?;
    fs::remove_file(target)?;
    Ok(Some(event))
}

pub(crate) fn read_pending_event(path: &Path) -> io::Result<Option<String>> {
    let file = match fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    check_history_file(&file)?;
    let mut event = String::new();
    file.take(59).read_to_string(&mut event)?;
    let valid = event.strip_prefix("auto-").and_then(|rest| rest.split_once('-')).is_some_and(|(time, id)| {
        time.len() == 20 && time.bytes().all(|byte| byte.is_ascii_digit())
            && id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    });
    if !valid {
        return Err(Error::new(ErrorKind::InvalidData, "invalid pending history event"));
    }
    Ok(Some(event))
}
