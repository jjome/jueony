#[cfg(windows)]
fn main() -> std::process::ExitCode {
    cli::run()
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("jueony-doc requires Windows.");
    std::process::ExitCode::FAILURE
}

#[cfg(windows)]
mod cli {
    use std::{
        ffi::OsString,
        fmt,
        io::{self, Write},
        ops::Range,
        os::windows::ffi::OsStrExt,
        path::{Component, Path, PathBuf, Prefix, absolute},
        process::ExitCode,
    };

    use jueony_editor_native::{DocumentError, FileError, open};
    use serde_json::{Value, json};

    const HELP: &str = concat!(
        "Usage:\n",
        "  jueony-doc inspect <source.hwp|source.hwpx> [page|first-last]\n",
        "  jueony-doc export-pdf <source.hwp|source.hwpx> <new-target.pdf> [page|first-last]\n",
        "  jueony-doc --help\n\n",
        "Page numbers start at 1. Ranges include both endpoints.\n",
        "Inspect reports format and total pages. An optional range adds page geometry.\n",
        "PDF export creates a new file. Omit the range to export every page.\n",
    );

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct Pages {
        first: u32,
        last: u32,
    }

    impl Pages {
        fn parse(value: &OsString) -> Result<Self, CliError> {
            let text = value.to_str().ok_or(CliError::InvalidRange)?;
            let (first, last) = text.split_once('-').unwrap_or((text, text));
            let first = page_number(first)?;
            let last = page_number(last)?;
            if first > last {
                return Err(CliError::InvalidRange);
            }
            Ok(Self { first, last })
        }

        fn in_document(self, page_count: u32) -> Result<Range<u32>, CliError> {
            if self.last > page_count {
                return Err(CliError::OutsidePages(page_count));
            }
            Ok((self.first - 1)..self.last)
        }
    }

    fn page_number(text: &str) -> Result<u32, CliError> {
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(CliError::InvalidRange);
        }
        text.parse::<u32>().ok().filter(|number| *number != 0).ok_or(CliError::InvalidRange)
    }

    enum Command<'a> {
        Help,
        Inspect { source: &'a Path, pages: Option<Pages> },
        ExportPdf { source: &'a Path, target: &'a Path, pages: Option<Pages> },
    }

    impl<'a> Command<'a> {
        fn parse(args: &'a [OsString]) -> Result<Self, CliError> {
            let Some((verb, arguments)) = args.split_first() else { return Err(CliError::Usage) };
            let help_flag = |value: &OsString| value == "--help" || value == "-h";
            if (help_flag(verb) || verb == "help") && arguments.is_empty() {
                return Ok(Self::Help);
            }
            if (verb == "inspect" || verb == "export-pdf")
                && matches!(arguments, [flag] if help_flag(flag))
            {
                return Ok(Self::Help);
            }
            match (verb.to_str(), arguments) {
                (Some("inspect"), [source]) => {
                    Ok(Self::Inspect { source: Path::new(source), pages: None })
                }
                (Some("inspect"), [source, range]) => {
                    Ok(Self::Inspect { source: Path::new(source), pages: Some(Pages::parse(range)?) })
                }
                (Some("export-pdf"), [source, target]) => Ok(Self::ExportPdf {
                    source: Path::new(source), target: Path::new(target), pages: None,
                }),
                (Some("export-pdf"), [source, target, range]) => Ok(Self::ExportPdf {
                    source: Path::new(source), target: Path::new(target), pages: Some(Pages::parse(range)?),
                }),
                _ => Err(CliError::Usage),
            }
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum CliError {
        Usage,
        InvalidRange,
        OutsidePages(u32),
        InvalidSource,
        InvalidTarget,
        Source(FileError),
        Layout(DocumentError),
        InvalidLayout,
        Export(FileError),
        Output,
    }

    impl CliError {
        fn status(self) -> ExitCode {
            match self {
                Self::Usage | Self::InvalidRange | Self::OutsidePages(_)
                | Self::InvalidSource | Self::InvalidTarget => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }

    impl fmt::Display for CliError {
        fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Usage => output.write_str("Expected a valid subcommand and argument count."),
                Self::InvalidRange => output.write_str("Use a positive page number or range such as 2-4."),
                Self::OutsidePages(count) => write!(output, "Requested range exceeds {count} pages."),
                Self::InvalidSource => output.write_str("Use a normal .hwp or .hwpx file path."),
                Self::InvalidTarget => output.write_str("Use a normal path for a new .pdf file."),
                Self::Source(error) => write!(output, "Cannot open the source document ({error:?})."),
                Self::Layout(error) => write!(output, "Cannot read the page layout ({error:?})."),
                Self::InvalidLayout => output.write_str("The document layout is incomplete or invalid."),
                Self::Export(error) => write!(output, "PDF export failed ({error:?})."),
                Self::Output => output.write_str("Cannot write the command result."),
            }
        }
    }

    pub(super) fn run() -> ExitCode {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let mut output = io::stdout().lock();
        match run_with(&args, &mut output) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                let mut diagnostics = io::stderr().lock();
                let _ = writeln!(diagnostics, "{error}");
                if matches!(error, CliError::Usage) {
                    let _ = diagnostics.write_all(HELP.as_bytes());
                }
                error.status()
            }
        }
    }

    fn run_with(args: &[OsString], mut output: impl Write) -> Result<(), CliError> {
        let report = match Command::parse(args)? {
            Command::Help => return output.write_all(HELP.as_bytes()).map_err(|_| CliError::Output),
            Command::Inspect { source, pages } => inspect(source, pages)?,
            Command::ExportPdf { source, target, pages } => export_pdf(source, target, pages)?,
        };
        serde_json::to_writer(&mut output, &report).map_err(|_| CliError::Output)?;
        output.write_all(b"\n").map_err(|_| CliError::Output)
    }

    fn file_path(path: &Path, failure: CliError) -> Result<PathBuf, CliError> {
        let resolved = absolute(path).map_err(|_| failure)?;
        // Do not resolve Windows device paths or alternate streams as ordinary files.
        if path.components().chain(resolved.components()).any(|component| match component {
            Component::Prefix(prefix) => matches!(prefix.kind(), Prefix::DeviceNS(_) | Prefix::Verbatim(_)),
            Component::Normal(name) => name.encode_wide().any(|unit| unit == u16::from(b':') || unit == 0),
            _ => false,
        }) {
            return Err(failure);
        }
        Ok(resolved)
    }

    fn source_format(source: &Path) -> Result<&'static str, CliError> {
        let extension = source.extension().ok_or(CliError::InvalidSource)?;
        if extension.eq_ignore_ascii_case("hwp") {
            Ok("hwp")
        } else if extension.eq_ignore_ascii_case("hwpx") {
            Ok("hwpx")
        } else {
            Err(CliError::InvalidSource)
        }
    }

    fn inspect(source: &Path, selected: Option<Pages>) -> Result<Value, CliError> {
        let source = file_path(source, CliError::InvalidSource)?;
        let format = source_format(&source)?;
        let mut editor = open();
        let version = editor.open_file(source).map_err(CliError::Source)?;
        let count = editor.page_layout(version, 0..0).map_err(CliError::Layout)?.total_pages;
        let mut report = json!({ "format": format, "page_count": count });
        if let Some(selected) = selected {
            let requested = selected.in_document(count)?;
            let layout = editor.page_layout(version, requested.clone()).map_err(CliError::Layout)?;
            if layout.total_pages != count || layout.pages.len() != requested.len() {
                return Err(CliError::InvalidLayout);
            }
            let mut pages = Vec::with_capacity(layout.pages.len());
            for (index, page) in requested.zip(&layout.pages) {
                let size = page.size;
                if index != page.index || !size.width.is_finite() || size.width <= 0.0
                    || !size.height.is_finite() || size.height <= 0.0
                {
                    return Err(CliError::InvalidLayout);
                }
                pages.push(json!({
                    "page": index + 1,
                    "width_dip": size.width,
                    "height_dip": size.height,
                    "table_count": page.tables.len(),
                    "table_cell_count": page.table_cells.len(),
                }));
            }
            report["pages"] = Value::Array(pages);
        }
        Ok(report)
    }

    fn export_pdf(source: &Path, target: &Path, selected: Option<Pages>) -> Result<Value, CliError> {
        let source = file_path(source, CliError::InvalidSource)?;
        let format = source_format(&source)?;
        let target = file_path(target, CliError::InvalidTarget)?;
        if !target.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("pdf")) {
            return Err(CliError::InvalidTarget);
        }
        let mut editor = open();
        let version = editor.open_file(source).map_err(CliError::Source)?;
        let count = editor.page_layout(version, 0..0).map_err(CliError::Layout)?.total_pages;
        let pages = match selected {
            Some(requested) => requested.in_document(count)?,
            None if count != 0 => 0..count,
            None => return Err(CliError::OutsidePages(count)),
        };
        editor.export_new_pdf(version, pages.clone(), target).map_err(CliError::Export)?;
        Ok(json!({
            "format": "pdf",
            "source_format": format,
            "source_page_count": count,
            "first_page": pages.start + 1,
            "last_page": pages.end,
            "page_count": pages.len(),
        }))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};
        use std::fs;
        use windows::{
            Data::Pdf::PdfDocument,
            Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
            Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        };

        const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
        const PRIVATE_BODY: &str = "검사 결과에는 표시하지 않는 본문 🧭";

        #[test]
        fn help_and_range_parser_are_strict() {
            for args in [["--help"].as_slice(), ["inspect", "-h"].as_slice(),
                ["export-pdf", "--help"].as_slice()]
            {
                let mut report = Vec::new();
                run_with(&arguments(args), &mut report).unwrap();
                assert_eq!(report, HELP.as_bytes());
            }
            for args in [
                ["inspect", "input.hwp", "1", "2"].as_slice(),
                ["export-pdf", "input.hwp", "output.pdf", "1", "2"].as_slice(),
                ["--help", "extra"].as_slice(),
                ["unknown"].as_slice(),
                [].as_slice(),
            ] {
                assert_eq!(run_with(&arguments(args), Vec::new()), Err(CliError::Usage));
            }
            for input in ["0", "0-1", "2-1", "-1", "1-2-3", "+1", "1,2", " 1", "1-", "4294967296"] {
                assert_eq!(Pages::parse(&input.into()), Err(CliError::InvalidRange));
            }
            assert_eq!(Pages::parse(&"2".into()).unwrap().in_document(3), Ok(1..2));
            assert_eq!(Pages::parse(&"2-3".into()).unwrap().in_document(3), Ok(1..3));
            assert_eq!(Pages::parse(&"2".into()).unwrap().in_document(1), Err(CliError::OutsidePages(1)));
            assert_eq!(Pages::parse(&"1".into()).unwrap().in_document(0), Err(CliError::OutsidePages(0)));
        }

        #[test]
        fn rejects_device_names_non_pdf_and_alternate_stream_targets() {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join("source.hwp");
            for target in [scratch.path().join("file.hwp:embedded.pdf"), scratch.path().join("invalid.txt"),
                PathBuf::from(r"\\.\C:\device.pdf")]
            {
                assert_eq!(export_pdf(&source, &target, None), Err(CliError::InvalidTarget));
            }
            assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
        }

        #[test]
        fn actual_hwp_and_hwpx_metadata_and_pdf_are_verified_without_writing_sources() {
            let scratch = tempfile::tempdir().unwrap();
            let (original_hwp, original_hwpx) = document_fixtures();
            for (format, bytes) in [("hwp", original_hwp), ("hwpx", original_hwpx)] {
                let source = scratch.path().join(format!("한글 원본.{format}"));
                let target = scratch.path().join(format!("출력-{format}.pdf"));
                fs::write(&source, &bytes).unwrap();
                let mut basic = Vec::new();
                let args = [OsString::from("inspect"), source.as_os_str().to_owned()];
                run_with(&args, &mut basic).unwrap();
                let basic_report: Value = serde_json::from_slice(&basic).unwrap();
                let count = basic_report["page_count"].as_u64().unwrap() as u32;
                assert!(count >= 2);
                assert_eq!(basic_report, json!({ "format": format, "page_count": count }));
                assert!(!String::from_utf8(basic).unwrap().contains(PRIVATE_BODY));

                let second = Pages { first: 2, last: 2 };
                let with_geometry = inspect(&source, Some(second)).unwrap();
                assert_eq!(with_geometry["pages"].as_array().unwrap().len(), 1);
                assert_eq!(with_geometry["pages"][0]["page"], 2);
                assert!(with_geometry["pages"][0]["width_dip"].as_f64().unwrap() > 0.0);
                assert!(with_geometry["pages"][0]["height_dip"].as_f64().unwrap() > 0.0);
                assert!(!with_geometry.to_string().contains(PRIVATE_BODY));
                assert_eq!(with_geometry["pages"][0].as_object().unwrap().len(), 5);

                let outside = Pages { first: count + 1, last: count + 1 };
                assert_eq!(export_pdf(&source, &target, Some(outside)), Err(CliError::OutsidePages(count)));
                assert!(!target.exists());

                let written = export_pdf(&source, &target, Some(second)).unwrap();
                assert_eq!(written["source_format"], format);
                assert_eq!(written["first_page"], 2);
                assert_eq!(written["last_page"], 2);
                assert_eq!(written["page_count"], 1);
                let pdf = fs::read(&target).unwrap();
                assert!(pdf.starts_with(b"%PDF-"));
                assert_eq!(read_pdf_count(&pdf), 1);
                assert_eq!(export_pdf(&source, &target, None), Err(CliError::Export(FileError::TargetExists)));
                assert_eq!(fs::read(&target).unwrap(), pdf);

                let whole = scratch.path().join(format!("전체-{format}.pdf"));
                let report = export_pdf(&source, &whole, None).unwrap();
                assert_eq!(report["page_count"], count);
                assert_eq!(read_pdf_count(&fs::read(whole).unwrap()), count);
                assert_eq!(fs::read(source).unwrap(), bytes);
            }
        }

        fn arguments(values: &[&str]) -> Vec<OsString> {
            values.iter().map(OsString::from).collect()
        }

        fn document_fixtures() -> (Vec<u8>, Vec<u8>) {
            let mut editor = open();
            let mut version = editor.create_document().unwrap();
            for index in 0..96 {
                let at = if index == 0 {
                    TextPosition { paragraph: FIRST, byte: 0 }
                } else {
                    let split = editor.split_paragraph(version, TextPosition {
                        paragraph: Paragraph { section: 0, index: index - 1 },
                        byte: PRIVATE_BODY.len(),
                    }).unwrap();
                    version = split.version;
                    split.caret
                };
                version = editor.replace_text(ReplaceText {
                    version,
                    range: TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte },
                    replacement: PRIVATE_BODY,
                }).unwrap();
            }
            (
                editor.encode_document(version, DocumentFormat::Hwp).unwrap(),
                editor.encode_document(version, DocumentFormat::Hwpx).unwrap(),
            )
        }

        fn read_pdf_count(bytes: &[u8]) -> u32 {
            struct Apartment;
            impl Drop for Apartment {
                fn drop(&mut self) {
                    unsafe { RoUninitialize() };
                }
            }
            unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
            let _apartment = Apartment;
            let stream = InMemoryRandomAccessStream::new().unwrap();
            let output = stream.GetOutputStreamAt(0).unwrap();
            let writer = DataWriter::CreateDataWriter(&output).unwrap();
            writer.WriteBytes(bytes).unwrap();
            assert_eq!(writer.StoreAsync().unwrap().join().unwrap() as usize, bytes.len());
            assert!(writer.FlushAsync().unwrap().join().unwrap());
            writer.DetachStream().unwrap();
            stream.Seek(0).unwrap();
            let pdf = PdfDocument::LoadFromStreamAsync(&stream).unwrap().join().unwrap();
            pdf.PageCount().unwrap()
        }
    }
}
