//! R15 wrapper-only corpus round trip.
//!
//! `scripts/Invoke-NativeIntegratedRegression.ps1` compiles this file with rustc against an existing
//! `librhwp_wrap.rlib`; Cargo never builds it. It opens every `.hwp` and `.hwpx` file in the input
//! directory through the public wrapper API, reads the page count, encodes the document in its own
//! format, writes the bytes into the output directory and reopens them. One JSON object per document
//! is printed on its own line. A document that fails is a recorded result, not a process failure.
use rhwp_wrap::{open_document, DocumentFormat, PageRange};
use std::{
    env, fs,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::ExitCode,
};

struct Outcome {
    format: Option<&'static str>,
    opened: bool,
    page_count: Option<u32>,
    saved: Option<String>,
    reopen_page_count: Option<u32>,
    error: Option<String>,
}

fn signature_format(bytes: &[u8]) -> Option<(DocumentFormat, &'static str)> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        Some((DocumentFormat::Hwp, "hwp"))
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some((DocumentFormat::Hwpx, "hwpx"))
    } else {
        None
    }
}

fn round_trip(bytes: &[u8], saved_path: &Path) -> Outcome {
    let mut outcome = Outcome {
        format: None,
        opened: false,
        page_count: None,
        saved: None,
        reopen_page_count: None,
        error: None,
    };
    let Some((format, label)) = signature_format(bytes) else {
        outcome.error = Some("signature: neither HWP nor HWPX".to_owned());
        return outcome;
    };
    outcome.format = Some(label);
    let document = match open_document(bytes) {
        Ok(document) => document,
        Err(error) => {
            outcome.error = Some(format!("open: {error:?}"));
            return outcome;
        }
    };
    outcome.opened = true;
    match document.layout(PageRange(0..1)) {
        Ok(layout) => outcome.page_count = Some(layout.total_pages),
        Err(error) => {
            outcome.error = Some(format!("layout: {error:?}"));
            return outcome;
        }
    }
    let saved = match document.encode(format) {
        Ok(saved) => saved,
        Err(error) => {
            outcome.error = Some(format!("encode: {error:?}"));
            return outcome;
        }
    };
    if fs::write(saved_path, &saved).is_err() {
        outcome.error = Some("write: saved copy".to_owned());
        return outcome;
    }
    outcome.saved = saved_path.file_name().map(|name| name.to_string_lossy().into_owned());
    match open_document(&saved) {
        Ok(reopened) => match reopened.layout(PageRange(0..1)) {
            Ok(layout) => outcome.reopen_page_count = Some(layout.total_pages),
            Err(error) => outcome.error = Some(format!("reopen layout: {error:?}")),
        },
        Err(error) => outcome.error = Some(format!("reopen: {error:?}")),
    }
    outcome
}

fn quote(text: &str) -> String {
    let mut output = String::with_capacity(text.len() + 2);
    output.push('"');
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            control if (control as u32) < 0x20 => output.push_str(&format!("\\u{:04x}", control as u32)),
            other => output.push(other),
        }
    }
    output.push('"');
    output
}

fn optional_text(value: Option<&str>) -> String {
    value.map_or_else(|| "null".to_owned(), quote)
}

fn optional_number(value: Option<u32>) -> String {
    value.map_or_else(|| "null".to_owned(), |number| number.to_string())
}

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let (Some(input), Some(output), None) = (arguments.next(), arguments.next(), arguments.next()) else {
        eprintln!("usage: r15_corpus_roundtrip <input-directory> <existing-empty-output-directory>");
        return ExitCode::from(2);
    };
    let input = PathBuf::from(input);
    let output = PathBuf::from(output);
    let Ok(entries) = fs::read_dir(&input) else {
        eprintln!("The input directory could not be read.");
        return ExitCode::from(2);
    };
    let output_is_empty = fs::read_dir(&output).map(|mut existing| existing.next().is_none()).unwrap_or(false);
    if !output_is_empty {
        eprintln!("The output directory must exist and be empty.");
        return ExitCode::from(2);
    }
    let mut files = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx")
                })
        })
        .collect::<Vec<_>>();
    files.sort();

    for path in files {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let Ok(bytes) = fs::read(&path) else {
            println!("{{\"name\":{},\"format\":null,\"opened\":false,\"pageCount\":null,\"saved\":null,\"reopenPageCount\":null,\"sourcePreserved\":false,\"error\":\"read: source\"}}", quote(&name));
            continue;
        };
        let saved_path = output.join(format!("saved-{name}"));
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| round_trip(&bytes, &saved_path))).unwrap_or(Outcome {
            format: signature_format(&bytes).map(|(_, label)| label),
            opened: false,
            page_count: None,
            saved: None,
            reopen_page_count: None,
            error: Some("panic: wrapper call unwound".to_owned()),
        });
        let preserved = fs::read(&path).is_ok_and(|after| after == bytes);
        println!(
            "{{\"name\":{},\"format\":{},\"opened\":{},\"pageCount\":{},\"saved\":{},\"reopenPageCount\":{},\"sourcePreserved\":{},\"error\":{}}}",
            quote(&name),
            optional_text(outcome.format),
            outcome.opened,
            optional_number(outcome.page_count),
            optional_text(outcome.saved.as_deref()),
            optional_number(outcome.reopen_page_count),
            preserved,
            optional_text(outcome.error.as_deref()),
        );
    }
    ExitCode::SUCCESS
}
