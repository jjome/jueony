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
#[path = "jueony_doc_mcp/mod.rs"]
mod mcp;

#[cfg(windows)]
#[path = "jueony_docx_copy/mod.rs"]
mod docx_copy;

#[cfg(windows)]
#[path = "jueony_pdf_copy/mod.rs"]
mod pdf_copy;

#[cfg(windows)]
#[path = "jueony_pdf_copy/ocr.rs"]
mod pdf_ocr;

#[cfg(windows)]
mod cli {
    use super::{docx_copy, mcp, pdf_copy, pdf_ocr};
    use std::{
        ffi::OsString,
        fmt,
        io::{self, Write},
        ops::Range,
        os::windows::ffi::OsStrExt,
        path::{Component, Path, PathBuf, Prefix, absolute},
        process::ExitCode,
    };

    use jueony_editor_native::{DocumentError, DocumentVersion, FileError, Jueony, PageRect, Paragraph, ReplaceText, TextRange, open};
    use jueony_editor_native::layout_audit::{
        LayoutAuditError, LayoutAuditReport, LayoutIssue, LayoutIssueKind, LayoutSubject, audit_layout, projected_cells,
    };
    use serde_json::{Number, Value, json};
    use jueony_editor_native::view_preferences::DocumentContentFingerprint;

    const HELP: &str = concat!(
        "Usage:\n",
        "  jueony-doc inspect <source.hwp|source.hwpx> [page|first-last]\n",
        "  jueony-doc audit <source.hwp|source.hwpx> <page|first-last>\n",
        "  jueony-doc export-pdf <source.hwp|source.hwpx> <new-target.pdf> [page|first-last]\n",
        "  jueony-doc convert <source.hwp|source.hwpx> <new-target.hwp|new-target.hwpx>\n",
        "  jueony-doc replace-copy --approve <source> <new-target> <sha256> <section> <paragraph> <expected> <replacement>\n",
        "  jueony-doc mcp <absolute-document-root>\n",
        "  jueony-doc review-docx <source.docx>\n",
        "  jueony-doc import-docx --accept-text-loss <source.docx> <new-target.hwpx> <reviewed-sha256>\n",
        "  jueony-doc review-pdf <source.pdf>\n",
        "  jueony-doc import-pdf --accept-text-loss <source.pdf> <new-target.hwpx> <reviewed-plan-sha256>\n",
        "  jueony-doc review-pdf-ocr <source.pdf> <page> <installed-language>\n",
        "  jueony-doc import-pdf-ocr --accept-ocr-loss <source.pdf> <new-target.hwpx> <page> <installed-language> <reviewed-plan-sha256>\n",
        "  jueony-doc --help\n\n",
        "Page numbers start at 1. Ranges include both endpoints.\n",
        "Inspect reports format and total pages. An optional range adds page geometry.\n",
        "Audit reports projected layout findings for the requested pages.\n",
        "Convert saves a new document in the format selected by the target extension.\n",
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

    pub(super) struct ApprovedReplacement<'a> {
        source: &'a Path,
        target: &'a Path,
        fingerprint: DocumentContentFingerprint,
        paragraph: Paragraph,
        expected: &'a str,
        replacement: &'a str,
    }

    impl<'a> ApprovedReplacement<'a> {
        pub(super) fn parse(args: &'a [OsString]) -> Result<Self, CliError> {
            let [approval, source, target, sha256, section, paragraph, expected, replacement] = args else {
                return Err(CliError::Usage);
            };
            if approval != "--approve" {
                return Err(CliError::Usage);
            }
            let sha256 = sha256.to_str().filter(|hash| {
                hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
            }).ok_or(CliError::InvalidReplacement)?;
            let mut digest = [0; 32];
            for (index, byte) in digest.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&sha256[index * 2..index * 2 + 2], 16)
                    .map_err(|_| CliError::InvalidReplacement)?;
            }
            let index = |value: &OsString| value.to_str()
                .filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|text| text.parse::<usize>().ok()).ok_or(CliError::InvalidReplacement);
            Ok(Self {
                source: Path::new(source), target: Path::new(target), fingerprint: DocumentContentFingerprint::from_sha256(digest),
                paragraph: Paragraph { section: index(section)?, index: index(paragraph)? },
                expected: expected.to_str().ok_or(CliError::InvalidReplacement)?,
                replacement: replacement.to_str().ok_or(CliError::InvalidReplacement)?,
            })
        }
    }

    enum Command<'a> {
        Help,
        ReplaceCopy(ApprovedReplacement<'a>),
        ReviewDocx(&'a Path),
        ReviewPdf(&'a Path),
        ReviewPdfOcr(pdf_ocr::Request<'a>),
        ImportPdfOcr { request: pdf_ocr::Request<'a>, target: &'a Path, digest: &'a str },
        ImportPdf { source: &'a Path, target: &'a Path, digest: &'a str },
        ImportDocx { source: &'a Path, target: &'a Path, digest: &'a str },
        Inspect { source: &'a Path, pages: Option<Pages> },
        Audit { source: &'a Path, pages: Pages },
        Convert { source: &'a Path, target: &'a Path },
        ExportPdf { source: &'a Path, target: &'a Path, pages: Option<Pages> },
    }

    impl<'a> Command<'a> {
        pub(super) fn parse(args: &'a [OsString]) -> Result<Self, CliError> {
            let Some((verb, arguments)) = args.split_first() else { return Err(CliError::Usage) };
            let help_flag = |value: &OsString| value == "--help" || value == "-h";
            if (help_flag(verb) || verb == "help") && arguments.is_empty() {
                return Ok(Self::Help);
            }
            if (verb == "inspect" || verb == "audit" || verb == "export-pdf" || verb == "convert" || verb == "replace-copy" || verb == "review-docx" || verb == "import-docx" || verb == "review-pdf" || verb == "import-pdf"
                || verb == "review-pdf-ocr" || verb == "import-pdf-ocr")
                && matches!(arguments, [flag] if help_flag(flag))
            {
                return Ok(Self::Help);
            }
            match (verb.to_str(), arguments) {
                (Some("review-docx"), [source]) => Ok(Self::ReviewDocx(Path::new(source))),
                (Some("review-pdf"), [source]) => Ok(Self::ReviewPdf(Path::new(source))),
                (Some("review-pdf-ocr"), [source, page, language]) =>
                    Ok(Self::ReviewPdfOcr(pdf_ocr::Request::parse(source, page, language)?)),
                (Some("import-pdf-ocr"), [accept, source, target, page, language, digest]) if accept == "--accept-ocr-loss" => {
                    let digest = digest.to_str().filter(|value| value.len() == 64
                        && value.bytes().all(|byte| byte.is_ascii_hexdigit())).ok_or(CliError::Usage)?;
                    Ok(Self::ImportPdfOcr {
                        request: pdf_ocr::Request::parse(source, page, language)?, target: Path::new(target), digest,
                    })
                }
                (Some("import-docx" | "import-pdf"), [accept, source, target, digest]) if accept == "--accept-text-loss" => {
                    let digest = digest.to_str().filter(|value| value.len() == 64
                        && value.bytes().all(|byte| byte.is_ascii_hexdigit())).ok_or(CliError::Usage)?;
                    let (source, target) = (Path::new(source), Path::new(target));
                    if verb == "import-pdf" {
                        Ok(Self::ImportPdf { source, target, digest })
                    } else {
                        Ok(Self::ImportDocx { source, target, digest })
                    }
                }
                (Some("replace-copy"), args) => ApprovedReplacement::parse(args).map(Self::ReplaceCopy),
                (Some("inspect"), [source]) => {
                    Ok(Self::Inspect { source: Path::new(source), pages: None })
                }
                (Some("inspect"), [source, range]) => {
                    Ok(Self::Inspect { source: Path::new(source), pages: Some(Pages::parse(range)?) })
                }
                (Some("audit"), [source, range]) => {
                    Ok(Self::Audit { source: Path::new(source), pages: Pages::parse(range)? })
                }
                (Some("convert"), [source, target]) => Ok(Self::Convert {
                    source: Path::new(source), target: Path::new(target),
                }),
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
    pub(super) enum CliError {
        ApprovalCancelled,
        Import(&'static str),
        Usage,
        InvalidRange,
        OutsidePages(u32),
        AuditRangeLimit,
        InvalidSource,
        InvalidTarget,
        InvalidDocumentTarget,
        InvalidReplacement,
        SourceChanged,
        Edit(DocumentError),
        SaveCopy(FileError),
        Source(FileError),
        Layout(DocumentError),
        InvalidLayout,
        Export(FileError),
        Convert(FileError),
        Output,
    }

    impl CliError {
        fn status(self) -> ExitCode {
            match self {
                Self::Usage | Self::InvalidRange | Self::OutsidePages(_) | Self::AuditRangeLimit
                | Self::InvalidSource | Self::InvalidTarget | Self::InvalidDocumentTarget | Self::InvalidReplacement => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }

    impl fmt::Display for CliError {
        fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Import(message) => output.write_str(message),
                Self::ApprovalCancelled => output.write_str("Local approval was cancelled."),
                Self::Usage => output.write_str("Expected a valid subcommand and argument count."),
                Self::InvalidRange => output.write_str("Use a positive page number or range such as 2-4."),
                Self::OutsidePages(count) => write!(output, "Requested range exceeds {count} pages."),
                Self::AuditRangeLimit => output.write_str("The requested page range exceeds the audit limit."),
                Self::InvalidSource => output.write_str("Use a normal .hwp or .hwpx file path."),
                Self::InvalidTarget => output.write_str("Use a normal path for a new .pdf file."),
                Self::InvalidDocumentTarget => output.write_str("Use a normal path for a new .hwp or .hwpx file."),
                Self::InvalidReplacement => output.write_str("Use a SHA-256 digest, zero-based indices and valid Unicode text."),
                Self::SourceChanged => output.write_str("The source does not match the approved hash or paragraph."),
                Self::Edit(error) => write!(output, "Cannot apply the approved paragraph edit ({error:?})."),
                Self::SaveCopy(error) => write!(output, "Cannot save the approved edit as a new file ({error:?})."),
                Self::Convert(error) => write!(output, "Document conversion failed ({error:?})."),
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
        if let [verb, root] = args.as_slice() && verb == "mcp" {
            return match mcp::run(Path::new(root)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("MCP server: {error}");
                    ExitCode::FAILURE
                }
            };
        }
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
            Command::Audit { source, pages } => audit(source, pages)?,
            Command::ReviewPdf(source) => pdf_copy::review(source)?,
            Command::ReviewPdfOcr(request) => pdf_ocr::review(request)?,
            Command::ImportPdfOcr { request, target, digest } => pdf_ocr::save(request, target, digest)?,
            Command::ImportPdf { source, target, digest } => pdf_copy::save(source, target, digest)?,
            Command::ReviewDocx(source) => docx_copy::review(source)?,
            Command::ImportDocx { source, target, digest } => docx_copy::save(source, target, digest)?,
            Command::ReplaceCopy(approved) => replace_copy(approved)?,
            Command::Convert { source, target } => convert(source, target)?,
            Command::ExportPdf { source, target, pages } => export_pdf(source, target, pages)?,
        };
        serde_json::to_writer(&mut output, &report).map_err(|_| CliError::Output)?;
        output.write_all(b"\n").map_err(|_| CliError::Output)
    }

    pub(super) fn file_path(path: &Path, failure: CliError) -> Result<PathBuf, CliError> {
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

    fn audit(source: &Path, selected: Pages) -> Result<Value, CliError> {
        let source = file_path(source, CliError::InvalidSource)?;
        let format = source_format(&source)?;
        let mut editor = open();
        let version = editor.open_file(source).map_err(CliError::Source)?;
        audit_document(&editor, version, format, selected)
    }

    fn audit_document(editor: &Jueony, version: DocumentVersion, format: &str, selected: Pages) -> Result<Value, CliError> {
        let count = editor.page_layout(version, 0..0).map_err(CliError::Layout)?.total_pages;
        let pages = selected.in_document(count)?;
        let report = audit_layout(editor, version, pages).map_err(|error| match error {
            LayoutAuditError::InvalidPageRange => CliError::OutsidePages(count),
            LayoutAuditError::TooManyPages => CliError::AuditRangeLimit,
            LayoutAuditError::Document(error) => CliError::Layout(error),
        })?;
        let projected = projected_cells::audit(editor, &report).map_err(CliError::Layout)?;
        let mut result = audit_json(format, count, &report);
        result["projected_cell_issues"] = json!(projected.issues.iter().map(projected_issue_json).collect::<Vec<_>>());
        result["projected_cell_scan_limited"] = json!(projected.limited);
        result["right_table_caption_issues"] = json!(projected.right_captions.iter().map(|(page, caption)| {
            let mut issue = json!({
                "page": page + 1, "section": caption.anchor.section, "paragraph": caption.anchor.paragraph,
                "control": caption.control, "kind": "table_caption_outside_paper",
                "first_visible_run_bounds": projected_bounds_json(caption.bounds),
            });
            if !caption.ancestors.is_empty() {
                issue["kind"] = json!("table_caption_outside_parent_cell");
                issue["ancestors"] = json!(caption.ancestors.iter().map(|step| json!({
                    "control": step.control, "cell": step.cell, "paragraph": step.paragraph,
                })).collect::<Vec<_>>());
            }
            issue
        }).collect::<Vec<_>>());
        result["right_body_text_box_issues"] = json!(projected.right_text_boxes.iter().map(|(page, text_box)| json!({
            "page": page + 1, "section": text_box.owner.anchor.section, "paragraph": text_box.owner.anchor.paragraph,
            "control": text_box.owner.control, "kind": "body_text_box_outside_paper",
            "first_visible_run_bounds": projected_bounds_json(text_box.bounds),
        })).collect::<Vec<_>>());
        Ok(result)
    }

    fn audit_json(format: &str, count: u32, report: &LayoutAuditReport) -> Value {
        json!({
            "source_format": format,
            "source_page_count": count,
            "first_page": report.pages.start + 1,
            "last_page": report.pages.end,
            "issues": report.issues.iter().map(issue_json).collect::<Vec<_>>(),
            "truncated": report.truncated,
            "overlap_scan_limited": report.overlap_scan_limited,
            "cell_overlap_scope": "visible_direct_unmerged_body_cells",
        })
    }

    fn projected_issue_json(issue: &projected_cells::Issue) -> Value {
        use projected_cells::Kind;
        let mut value = json!({ "page": issue.page_index + 1, "cell": projected_cell_json(&issue.cell) });
        match &issue.kind {
            Kind::Overlap { other } => {
                value["kind"] = json!("overlapping_cell");
                value["other_cell"] = projected_cell_json(other);
            }
            Kind::RepeatedTitleOutside { bounds } => {
                value["kind"] = json!("repeated_title_text_outside_cell");
                value["visible_only"] = json!(true);
                value["first_visible_run_bounds"] = projected_bounds_json(*bounds);
            }
            Kind::TextOutside { paragraph, characters, bounds } => {
                value["kind"] = json!("text_outside_cell");
                value["text"] = json!({
                    "paragraph": paragraph, "start": characters.start, "end": characters.end,
                    "bounds": projected_bounds_json(*bounds),
                });
            }
        }
        value
    }

    fn projected_cell_json(cell: &projected_cells::Cell) -> Value {
        let owner = &cell.owner;
        json!({
            "table": {
                "section": owner.anchor.section, "paragraph": owner.anchor.paragraph, "control": owner.control,
                "ancestors": owner.ancestors.iter().map(|step| json!({
                    "control": step.control, "cell": step.cell, "paragraph": step.paragraph,
                })).collect::<Vec<_>>(),
            },
            "model_cell": cell.model_cell,
            "row": cell.rows.start, "row_end": cell.rows.end,
            "column": cell.columns.start, "column_end": cell.columns.end,
            "bounds": projected_bounds_json(cell.bounds),
        })
    }

    fn projected_bounds_json(bounds: rhwp_wrap::Rect) -> Value {
        bounds_json(PageRect { x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height })
    }

    fn issue_json(issue: &LayoutIssue) -> Value {
        let subject = match issue.subject {
            LayoutSubject::Page => json!({ "kind": "page" }),
            LayoutSubject::TextRun { index } => json!({ "kind": "text_run", "index": index }),
            LayoutSubject::Table { index } => json!({ "kind": "table", "index": index }),
            LayoutSubject::Picture { index } => json!({ "kind": "picture", "index": index }),
            LayoutSubject::TableCell { index, table, row, column } => json!({
                "kind": "table_cell", "index": index, "row": row, "column": column,
                "table": { "section": table.anchor.section, "paragraph": table.anchor.index, "control": table.control },
            }),
        };
        let kind = match issue.kind {
            LayoutIssueKind::InvalidBounds => "invalid_bounds",
            LayoutIssueKind::OutsidePage => "outside_page",
            LayoutIssueKind::InvalidBaseline => "invalid_baseline",
            LayoutIssueKind::EmptyFontFamily => "empty_font_family",
            LayoutIssueKind::InvalidFontSize => "invalid_font_size",
            LayoutIssueKind::OverlappingCell { .. } => "overlapping_cell",
        };
        let mut observation = json!({
            "page": issue.page_index + 1,
            "kind": kind,
            "subject": subject,
            "bounds": bounds_json(issue.bounds),
        });
        if let LayoutIssueKind::OverlappingCell { index, row, column, bounds } = issue.kind {
            observation["other_cell"] = json!({ "index": index, "row": row, "column": column, "bounds": bounds_json(bounds) });
        }
        observation
    }

    fn bounds_json(bounds: PageRect) -> Value {
        let coordinate = |value| Number::from_f64(value).map_or(Value::Null, Value::Number);
        json!({
            "x_dip": coordinate(bounds.x),
            "y_dip": coordinate(bounds.y),
            "width_dip": coordinate(bounds.width),
            "height_dip": coordinate(bounds.height),
        })
    }

    fn replace_copy(approved: ApprovedReplacement<'_>) -> Result<Value, CliError> {
        replace_copy_with(approved, || true, |editor, version, target| {
            editor.save_new_file(version, target).map(|_| ()).map_err(CliError::SaveCopy)
        })
    }

    pub(super) fn replace_copy_with(
        approved: ApprovedReplacement<'_>, confirm: impl FnOnce() -> bool,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), CliError>,
    ) -> Result<Value, CliError> {
        let source = file_path(approved.source, CliError::InvalidSource)?;
        let input_format = source_format(&source)?;
        let target = file_path(approved.target, CliError::InvalidDocumentTarget)?;
        let output_format = source_format(&target).map_err(|_| CliError::InvalidDocumentTarget)?;
        let mut editor = open();
        let version = editor.open_file(source).map_err(CliError::Source)?;
        let (_, opened) = editor.view_source(version).map_err(CliError::Source)?;
        if opened != approved.fingerprint
            || editor.paragraph(version, approved.paragraph).map_err(CliError::Edit)? != approved.expected
        {
            return Err(CliError::SourceChanged);
        }

        if !confirm() {
            return Err(CliError::ApprovalCancelled);
        }
        let changed = editor.replace_text(ReplaceText {
            version,
            range: TextRange { paragraph: approved.paragraph, bytes: 0..approved.expected.len() },
            replacement: approved.replacement,
        }).map_err(CliError::Edit)?;
        save(&mut editor, changed, target)?;
        Ok(json!({
            "format": output_format, "source_format": input_format,
            "section": approved.paragraph.section, "paragraph": approved.paragraph.index,
        }))
    }

    fn convert(source: &Path, target: &Path) -> Result<Value, CliError> {
        let source = file_path(source, CliError::InvalidSource)?;
        let input_format = source_format(&source)?;
        let target = file_path(target, CliError::InvalidDocumentTarget)?;
        let output_format = source_format(&target).map_err(|_| CliError::InvalidDocumentTarget)?;
        let mut editor = open();
        let version = editor.open_file(source).map_err(CliError::Source)?;
        editor.save_new_file(version, target).map_err(CliError::Convert)?;
        Ok(json!({ "format": output_format, "source_format": input_format }))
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
        use jueony_editor_native::{DocumentFormat, TableAddress, TextPosition};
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
            for args in [["--help"].as_slice(), ["inspect", "-h"].as_slice(), ["audit", "--help"].as_slice(),
                ["export-pdf", "--help"].as_slice()]
            {
                let mut report = Vec::new();
                run_with(&arguments(args), &mut report).unwrap();
                assert_eq!(report, HELP.as_bytes());
            }
            for args in [
                ["inspect", "input.hwp", "1", "2"].as_slice(),
                ["audit", "input.hwp"].as_slice(),
                ["audit", "input.hwp", "1", "2"].as_slice(),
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
        fn g125_cli_reports_right_caption_geometry_without_text() {
            mod fixture {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/right_caption_audit_fixture.rs"));
            }
            use jueony_editor_native::DocumentFormat;
            let dir = tempfile::tempdir().unwrap();
            let mut editor = open();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (gap, expected) in [(850, 0), (3500, 1)] {
                    let version = editor.open_document(&fixture::right_caption(gap)).unwrap();
                    let bytes = editor.encode_document(version, format).unwrap();
                    let file = dir.path().join(format!("caption-{gap}.{ext}"));
                    fs::write(&file, &bytes).unwrap();
                    let mut output = Vec::new();
                    run_with(&["audit".into(), file.as_os_str().to_owned(), "1".into()], &mut output).unwrap();
                    let report: Value = serde_json::from_slice(&output).unwrap();
                    let issues = report["right_table_caption_issues"].as_array().unwrap();
                    assert_eq!(issues.len(), expected, "{ext}/{gap}: {report}");
                    if let [issue] = issues.as_slice() {
                        assert_eq!(issue["page"], 1);
                        assert_eq!(issue["paragraph"], 1);
                        assert_eq!(issue["kind"], "table_caption_outside_paper");
                        assert!(issue["first_visible_run_bounds"].is_object());
                    }
                    assert!(!String::from_utf8(output).unwrap().contains("Caption proof"));
                    assert_eq!(fs::read(file).unwrap(), bytes);
                }
            }
        }

        #[test]
        fn g125_cli_reports_body_text_box_geometry_without_text() {
            mod fixture {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/right_text_box_audit_fixture.rs"));
            }
            use jueony_editor_native::DocumentFormat;
            let dir = tempfile::tempdir().unwrap();
            let mut editor = open();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (offset, expected) in [(45000, 0), (53000, 0), (56800, 1), (60500, 0)] {
                    let version = editor.open_document(&fixture::right_text_box(offset)).unwrap();
                    let bytes = editor.encode_document(version, format).unwrap();
                    let file = dir.path().join(format!("box-{offset}.{ext}"));
                    fs::write(&file, &bytes).unwrap();
                    let mut output = Vec::new();
                    run_with(&["audit".into(), file.as_os_str().to_owned(), "1".into()], &mut output).unwrap();
                    let report: Value = serde_json::from_slice(&output).unwrap();
                    let issues = report["right_body_text_box_issues"].as_array().unwrap();
                    assert_eq!(issues.len(), expected, "{ext}/{offset}: {report}");
                    if let [issue] = issues.as_slice() {
                        assert_eq!(issue["page"], 1);
                        assert_eq!(issue["section"], 0);
                        assert_eq!(issue["paragraph"], 0);
                        assert_eq!(issue["kind"], "body_text_box_outside_paper");
                        assert!(issue["first_visible_run_bounds"].is_object());
                    }
                    assert!(report["right_table_caption_issues"].as_array().unwrap().is_empty());
                    assert!(!String::from_utf8(output).unwrap().contains("Box proof"));
                    assert_eq!(fs::read(file).unwrap(), bytes);
                }
            }
        }

        #[test]
        fn g125_cli_reports_only_the_verified_nested_caption() {
            mod fixture {
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
            }
            use jueony_editor_native::DocumentFormat;
            let dir = tempfile::tempdir().unwrap();
            let mut editor = open();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (gap, split, expected) in [(0, false, 0), (5300, false, 1), (10500, false, 0), (5300, true, 0)] {
                    let version = editor.open_document(&fixture::nested_right_caption(gap, split)).unwrap();
                    let bytes = editor.encode_document(version, format).unwrap();
                    let file = dir.path().join(format!("nested-{gap}-{split}.{ext}"));
                    fs::write(&file, &bytes).unwrap();
                    let mut output = Vec::new();
                    run_with(&["audit".into(), file.as_os_str().to_owned(), "1".into()], &mut output).unwrap();
                    let report: Value = serde_json::from_slice(&output).unwrap();
                    let issues = report["right_table_caption_issues"].as_array().unwrap();
                    assert_eq!(issues.len(), expected, "{ext}/{gap}/{split}: {report}");
                    if let [issue] = issues.as_slice() {
                        assert_eq!(issue["page"], 1);
                        assert_eq!(issue["paragraph"], 0);
                        assert_eq!(issue["control"], 0);
                        assert_eq!(issue["kind"], "table_caption_outside_parent_cell");
                        assert_eq!(issue["ancestors"], json!([{"control": 2, "cell": 0, "paragraph": 1}]));
                    }
                    assert!(!String::from_utf8(output).unwrap().contains("Nested proof"));
                    assert_eq!(fs::read(file).unwrap(), bytes);
                }
            }
        }

        #[test]
        fn g125_cli_reports_repeat_only_on_the_second_page() {
            mod fixture {
                use rhwp_wrap as engine;
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/repeated_title_audit_fixture.rs"));
            }
            let dir = tempfile::tempdir().unwrap();
            for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
                for (narrow, repeat, expected) in [(false, true, 0), (true, false, 0), (true, true, 1)] {
                    let bytes = fixture::repeated_title_seed(format, narrow, repeat);
                    let file = dir.path().join(format!("title-{narrow}-{repeat}.{ext}"));
                    fs::write(&file, &bytes).unwrap();
                    for (page, expected) in [("1", 0), ("2", expected)] {
                        let mut output = Vec::new();
                        run_with(&["audit".into(), file.as_os_str().to_owned(), page.into()], &mut output).unwrap();
                        let report: Value = serde_json::from_slice(&output).unwrap();
                        assert_eq!(report["source_page_count"], 2);
                        let repeated: Vec<_> = report["projected_cell_issues"].as_array().unwrap().iter()
                            .filter(|issue| issue["kind"] == "repeated_title_text_outside_cell").collect();
                        assert_eq!(repeated.len(), expected, "{ext}/{narrow}/{repeat}/{page}: {report}");
                        if let [issue] = repeated.as_slice() {
                            assert_eq!(issue["page"], 2);
                            assert_eq!(issue["visible_only"], true);
                            assert!(issue.get("text").is_none());
                        }
                    }
                    assert_eq!(fs::read(file).unwrap(), bytes);
                }
            }
        }

        #[test]
        fn g125_cli_reports_only_the_verified_ordinary_cell() {
            mod fixture {
                use jueony_editor_native as api;
                include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/layout_audit_fixture.rs"));
            }
            let scratch = tempfile::tempdir().unwrap();
            for (format, ext) in [(jueony_editor_native::DocumentFormat::Hwp, "hwp"),
                (jueony_editor_native::DocumentFormat::Hwpx, "hwpx")] {
                for narrow in 0..2 {
                    let (bytes, tables) = fixture::ordinary_two_page_seed(narrow, format);
                    let path = scratch.path().join(format!("audit-{narrow}.{ext}"));
                    fs::write(&path, &bytes).unwrap();
                    let mut stdout = Vec::new();
                    let args = ["audit".into(), path.as_os_str().to_owned(), "1-2".into()];
                    run_with(&args, &mut stdout).unwrap();
                    let report: Value = serde_json::from_slice(&stdout).unwrap();
                    let [issue] = report["projected_cell_issues"].as_array().unwrap().as_slice() else {
                        panic!("{ext}/{narrow}: {report}");
                    };
                    assert_eq!(issue["page"], json!(narrow + 1));
                    assert_eq!(issue["kind"], "text_outside_cell");
                    assert_eq!(issue["cell"]["table"]["paragraph"], json!(tables[narrow].anchor.index));
                    assert_eq!(issue["cell"]["table"]["control"], json!(tables[narrow].control));
                    assert_eq!(issue["cell"]["table"]["ancestors"], json!([]));
                    assert_eq!(issue["cell"]["row_end"], 1);
                    assert_eq!(issue["cell"]["column_end"], 1);
                    assert_eq!(fs::read(path).unwrap(), bytes);
                }
            }
        }

        #[test]
        fn native_formats_keep_their_bytes_through_inspect_audit_and_pdf() {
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

                let audit_args = ["audit".into(), source.as_os_str().to_owned(), "1-2".into()];
                let mut audited = Vec::new();
                run_with(&audit_args, &mut audited).unwrap();
                let result: Value = serde_json::from_slice(&audited).unwrap();
                assert_eq!(result["source_format"], format);
                assert_eq!(result["source_page_count"], count);
                assert_eq!((result["first_page"].as_u64(), result["last_page"].as_u64()), (Some(1), Some(2)));
                assert_eq!(result["truncated"], false);
                assert_eq!(result["overlap_scan_limited"], false);
                assert!(result["issues"].as_array().unwrap().iter().all(|issue| issue["page"].as_u64().is_some_and(|page| (1..=2).contains(&page))));
                assert!(!String::from_utf8_lossy(&audited).contains(PRIVATE_BODY));
                assert!(!String::from_utf8_lossy(&audited).contains("한글 원본"));
                let mut repeated = Vec::new();
                run_with(&audit_args, &mut repeated).unwrap();
                assert_eq!(audited, repeated);
                for (range, error) in [("0".into(), CliError::InvalidRange), ((count + 1).to_string(), CliError::OutsidePages(count))] {
                    let rejected = ["audit".into(), source.as_os_str().to_owned(), range.into()];
                    let mut no_output = Vec::new();
                    assert_eq!(run_with(&rejected, &mut no_output), Err(error));
                    assert!(no_output.is_empty());
                }
                assert_eq!(fs::read(&source).unwrap(), bytes);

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

        #[test]
        fn audit_json_carries_geometry_and_pair_identity_with_nonfinite_coordinates_as_null() {
            let mut editor = open();
            let version = editor.create_document().unwrap();
            let picture = LayoutIssue {
                page_index: 2,
                subject: LayoutSubject::Picture { index: 5 },
                bounds: PageRect { x: f64::NAN, y: f64::INFINITY, width: f64::NEG_INFINITY, height: 8.25 },
                kind: LayoutIssueKind::InvalidBounds,
            };
            let cell_bounds = PageRect { x: 9.5, y: 4.25, width: 10.0, height: 12.0 };
            let cell = LayoutIssue {
                page_index: 3,
                subject: LayoutSubject::TableCell {
                    index: 8, table: TableAddress { anchor: Paragraph { section: 1, index: 7 }, control: 2 }, row: 4, column: 3,
                },
                bounds: cell_bounds,
                kind: LayoutIssueKind::OverlappingCell {
                    index: 9, row: 4, column: 4, bounds: PageRect { x: 10.0, ..cell_bounds },
                },
            };
            let report = LayoutAuditReport { version, pages: 2..4, issues: vec![picture, cell], truncated: true, overlap_scan_limited: true };
            let audit = audit_json("hwpx", 10, &report);
            assert_eq!(audit["first_page"], 3);
            assert_eq!(audit["last_page"], 4);
            assert_eq!(audit["truncated"], true);
            assert_eq!(audit["overlap_scan_limited"], true);
            assert_eq!(audit["cell_overlap_scope"], "visible_direct_unmerged_body_cells");
            assert_eq!(audit["issues"][0], json!({
                "page": 3, "kind": "invalid_bounds", "subject": { "kind": "picture", "index": 5 },
                "bounds": { "x_dip": null, "y_dip": null, "width_dip": null, "height_dip": 8.25 },
            }));
            assert_eq!(audit["issues"][1], json!({
                "page": 4, "kind": "overlapping_cell",
                "subject": { "kind": "table_cell", "index": 8, "row": 4, "column": 3,
                    "table": { "section": 1, "paragraph": 7, "control": 2 } },
                "bounds": { "x_dip": 9.5, "y_dip": 4.25, "width_dip": 10.0, "height_dip": 12.0 },
                "other_cell": { "index": 9, "row": 4, "column": 4,
                    "bounds": { "x_dip": 10.0, "y_dip": 4.25, "width_dip": 10.0, "height_dip": 12.0 } },
            }));
            let encoded = serde_json::to_vec(&audit).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&encoded).unwrap(), audit);
        }

        #[test]
        fn corrupt_sources_and_stale_versions_fail_without_modifying_original_state() {
            let scratch = tempfile::tempdir().unwrap();
            let invalid = scratch.path().join("손상 원본.hwpx");
            let original = b"corrupt fixture bytes";
            fs::write(&invalid, original).unwrap();
            let mut output = Vec::new();
            let args = ["audit".into(), invalid.as_os_str().to_owned(), "1".into()];
            assert!(matches!(run_with(&args, &mut output), Err(CliError::Source(_))));
            assert!(output.is_empty());
            assert_eq!(fs::read(&invalid).unwrap(), original);
            assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);

            let mut editor = open();
            let old = editor.create_document().unwrap();
            let current = editor.replace_text(ReplaceText {
                version: old, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: PRIVATE_BODY,
            }).unwrap();
            let before = editor.encode_document(current, DocumentFormat::Hwp).unwrap();
            assert_eq!(audit_document(&editor, old, "hwp", Pages { first: 1, last: 1 }),
                Err(CliError::Layout(DocumentError::StaleVersion)));
            assert_eq!(editor.encode_document(current, DocumentFormat::Hwp).unwrap(), before);
        }

        fn arguments(values: &[&str]) -> Vec<OsString> {
            values.iter().map(OsString::from).collect()
        }

        #[test]
        fn converts_both_directions_and_preserves_sources_and_existing_targets() {
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = open();
            let version = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: PRIVATE_BODY,
            }).unwrap();

            for (input, from, to) in [
                (DocumentFormat::Hwp, "hwp", "hwpx"),
                (DocumentFormat::Hwpx, "hwpx", "hwp"),
            ] {
                let source = scratch.path().join(format!("source.{from}"));
                let target = scratch.path().join(format!("copy.{to}"));
                let original = editor.encode_document(version, input).unwrap();
                fs::write(&source, &original).unwrap();
                let args = ["convert".into(), source.as_os_str().to_owned(), target.as_os_str().to_owned()];
                let mut output = Vec::new();
                run_with(&args, &mut output).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&output).unwrap(),
                    json!({ "format": to, "source_format": from }));

                let mut reader = open();
                let converted = reader.open_file(target.clone()).unwrap();
                assert_eq!(reader.paragraph(converted, FIRST).unwrap(), PRIVATE_BODY);
                let before = fs::read(&target).unwrap();
                assert_eq!(convert(&source, &target), Err(CliError::Convert(FileError::TargetExists)));
                assert_eq!(convert(&source, &source), Err(CliError::Convert(FileError::TargetExists)));

                let corrupt = scratch.path().join(format!("corrupt.{from}"));
                let new_target = scratch.path().join(format!("never-created.{to}"));
                fs::write(&corrupt, b"invalid document").unwrap();
                assert!(matches!(convert(&corrupt, &target), Err(CliError::Source(_))));
                assert!(matches!(convert(&corrupt, &new_target), Err(CliError::Source(_))));
                assert!(!new_target.exists());
                assert_eq!(fs::read(corrupt).unwrap(), b"invalid document");
                assert_eq!(fs::read(target).unwrap(), before);
                assert_eq!(fs::read(source).unwrap(), original);
            }
        }

        #[test]
        fn approved_paragraph_replacement_preserves_both_sources_and_existing_targets() {
            use sha2::{Digest, Sha256};
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = open();
            let reviewed = "검토 🧭 e\u{0301}";
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: FIRST, bytes: 0..0 }, replacement: reviewed,
            }).unwrap();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let source = scratch.path().join(format!("source.{ext}"));
                let target = scratch.path().join(format!("copy.{ext}"));
                let original = editor.encode_document(version, format).unwrap();
                fs::write(&source, &original).unwrap();
                let digest = format!("{:x}", Sha256::digest(&original));
                let replacement = "승인된 본문 🧭";
                let mut args = arguments(&[
                    "replace-copy", "--approve", source.to_str().unwrap(), target.to_str().unwrap(),
                    &digest, "0", "0", reviewed, replacement,
                ]);
                args[1] = "--preview".into();
                assert_eq!(run_with(&args, Vec::new()), Err(CliError::Usage));
                args[1] = "--approve".into();
                args[4] = "0".repeat(64).into();
                assert_eq!(run_with(&args, Vec::new()), Err(CliError::SourceChanged));
                args[4] = digest.into();
                args[7] = "검토 🧭 é".into();
                assert_eq!(run_with(&args, Vec::new()), Err(CliError::SourceChanged));
                args[7] = reviewed.into();
                assert!(!target.exists());

                for kind in ["hwt", "hml", "docx", "pdf"] {
                    let incompatible = scratch.path().join(format!("existing.{kind}"));
                    fs::write(&incompatible, &original).unwrap();
                    let mut wrong_type = args.clone();
                    wrong_type[2] = incompatible.as_os_str().to_owned();
                    assert_eq!(run_with(&wrong_type, Vec::new()), Err(CliError::InvalidSource));
                    wrong_type[2] = source.as_os_str().to_owned();
                    wrong_type[3] = incompatible.as_os_str().to_owned();
                    assert_eq!(run_with(&wrong_type, Vec::new()), Err(CliError::InvalidDocumentTarget));
                    assert_eq!(fs::read(incompatible).unwrap(), original);
                }
                let other_ext = if ext == "hwp" { "hwpx" } else { "hwp" };
                let wrong_magic = scratch.path().join(format!("wrong-magic.{other_ext}"));
                fs::write(&wrong_magic, &original).unwrap();
                let mut wrong_type = args.clone();
                wrong_type[2] = wrong_magic.as_os_str().to_owned();
                assert_eq!(run_with(&wrong_type, Vec::new()), Err(CliError::Source(FileError::FormatMismatch)));
                assert_eq!(fs::read(wrong_magic).unwrap(), original);
                assert!(!target.exists());

                let mut output = Vec::new();
                run_with(&args, &mut output).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&output).unwrap(),
                    json!({ "format": ext, "source_format": ext, "section": 0, "paragraph": 0 }));
                let mut reader = open();
                let copy = reader.open_file(target.clone()).unwrap();
                assert_eq!(reader.paragraph(copy, FIRST).unwrap(), replacement);

                let saved = fs::read(&target).unwrap();
                assert_eq!(run_with(&args, Vec::new()), Err(CliError::SaveCopy(FileError::TargetExists)));
                args[3] = source.as_os_str().to_owned();
                assert_eq!(run_with(&args, Vec::new()), Err(CliError::SaveCopy(FileError::TargetExists)));
                assert_eq!(fs::read(&source).unwrap(), original);
                assert_eq!(fs::read(&target).unwrap(), saved);
            }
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
