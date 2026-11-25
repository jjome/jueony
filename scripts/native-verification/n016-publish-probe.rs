// Standalone Windows probe. Build with tempfile = 3.27.0 in a disposable Cargo crate.
use std::{
    env, fs::{self, OpenOptions}, io::{self, Write},
    os::windows::ffi::OsStrExt, path::Path,
};
use tempfile::NamedTempFile;

const PAYLOAD: &[u8] = b"synthetic selection";
const OLD: &[u8] = b"existing synthetic selection";

unsafe extern "system" {
    fn MoveFileExW(source: *const u16, target: *const u16, flags: u32) -> i32;
}

fn rename_no_replace(source: &Path, target: &Path) -> io::Result<()> {
    let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe { MoveFileExW(wide(source).as_ptr(), wide(target).as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn record<T>(stage: &str, result: io::Result<T>) -> io::Result<T> {
    match &result {
        Ok(_) => println!("{stage}: ok"),
        Err(error) => println!("{stage}: {:?} Win32={:?}", error.kind(), error.raw_os_error()),
    }
    result
}

fn stage(root: &Path) -> io::Result<NamedTempFile> {
    let mut staged = record("stage/create", NamedTempFile::new_in(root))?;
    record("stage/write", staged.write_all(PAYLOAD))?;
    record("stage/sync", staged.as_file().sync_all())?;
    Ok(staged)
}

fn publish(root: &Path, occupied: bool) -> io::Result<()> {
    let name = if occupied { "occupied" } else { "new" };
    let target = root.join(format!("{name}.cell-input-field.json"));
    if occupied { fs::write(&target, OLD)?; }
    let result = record(name, stage(root)?.persist_noclobber(&target).map_err(|error| error.error));
    if occupied || result.is_ok() {
        assert_eq!(fs::read(target)?, if occupied { OLD } else { PAYLOAD });
    } else {
        assert!(!target.exists());
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?.join("publish-case");
    fs::create_dir(&root)?;
    println!("probe_dir={}", root.display());
    let ordinary = root.join("ordinary.stage");
    let mut file = record("direct/create", OpenOptions::new().write(true).create_new(true).open(&ordinary))?;
    record("direct/write", file.write_all(PAYLOAD))?;
    record("direct/sync", file.sync_all())?;
    let target = root.join("ordinary-moved.cell-input-field.json");
    if record("MoveFileExW(flags=0), ordinary stage still open", rename_no_replace(&ordinary, &target)).is_ok() {
        assert_eq!(fs::read(target)?, PAYLOAD);
    }
    drop(file);

    publish(&root, false)?;
    publish(&root, true)?;

    // keep performs tempfile's same attribute normalization without doing a rename.
    if let Ok((file, path)) = record("tempfile/normalize", stage(&root)?.keep().map_err(|error| error.error)) {
        let target = root.join("normalized-moved.cell-input-field.json");
        if record("MoveFileExW(flags=0), normalized stage still open", rename_no_replace(&path, &target)).is_ok() {
            assert_eq!(fs::read(target)?, PAYLOAD);
        }
        drop(file);
    }
    Ok(())
}
