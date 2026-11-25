use std::io::{self, Write};

pub(super) fn report(stage: &'static str, error: &io::Error) {
    // Diagnostics must not affect the result even if stderr is unavailable.
    let _ = write_diagnostic(io::stderr().lock(), stage, error);
}

fn write_diagnostic(mut output: impl Write, stage: &'static str, error: &io::Error) -> io::Result<()> {
    writeln!(output, "macro-store: {stage} kind={:?} os={:?}", error.kind(), error.raw_os_error())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_includes_windows_code_without_formatting_the_error() {
        let mut output = Vec::new();
        write_diagnostic(&mut output, "publish", &io::Error::from_raw_os_error(5)).unwrap();
        write_diagnostic(&mut output, "snapshot", &io::Error::other("private synthetic path and recipe")).unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "macro-store: publish kind=PermissionDenied os=Some(5)\nmacro-store: snapshot kind=Other os=None\n",
        );
    }

    #[test]
    fn diagnostic_preserves_an_actual_windows_sharing_error() {
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

        let path = std::env::temp_dir().join(format!("macro-store-diagnostic-{}.lock", std::process::id()));
        let file = OpenOptions::new().read(true).write(true).create_new(true).share_mode(0)
            .open(&path).unwrap();
        let result = OpenOptions::new().read(true).write(true).open(&path);
        drop(file);
        std::fs::remove_file(path).unwrap();

        let error = result.unwrap_err();
        assert_eq!(error.raw_os_error(), Some(32));
        let mut output = Vec::new();
        write_diagnostic(&mut output, "lock", &error).unwrap();
        let expected = format!("macro-store: lock kind={:?} os=Some(32)\n", error.kind());
        assert_eq!(output, expected.into_bytes());
        report("lock", &error);
        assert_eq!(error.raw_os_error(), Some(32));
    }
}
