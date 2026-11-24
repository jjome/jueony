#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("Administrative audit verification requires Windows.");
    std::process::ExitCode::FAILURE
}

#[cfg(windows)]
fn main() {
    windows::run();
}

#[cfg(windows)]
mod windows {
    use jueony_editor_native::{
        DocumentPage, PageRect, PageTextRun, TableAddress, open,
        view_preferences::{CellCoordinate, CellTablePath, NestedTableOwner},
    };
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{
        ffi::OsString,
        fs,
        os::windows::fs::OpenOptionsExt,
        path::{Path, PathBuf},
        process::Command,
    };

    const NESTED: &str = "중첩 셀 🧩";
    const DECLARED_FONTS: [(u16, &str); 2] = [(0, "함초롬돋움"), (1, "함초롬바탕")];

    pub(super) fn run() {
        let [cli, output]: [OsString; 2] = std::env::args_os().skip(1).collect::<Vec<_>>()
            .try_into().expect("usage: verify_administrative_audit <jueony-doc.exe> <new-output-directory>");
        let cli = PathBuf::from(cli).canonicalize().unwrap();
        let output = PathBuf::from(output);
        fs::create_dir(&output).expect("choose a new output directory");
        let output = output.canonicalize().unwrap();
        let profile = output.join("profile");
        fs::create_dir(&profile).unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");

        let reports = [("nr17-multipage-nested", 2), ("nr17-merged-ltr", 1)].map(|(stem, pages)| {
            let source = fixtures.join(format!("{stem}.hwpx"));
            let _source_lock = read_only_source(&source);
            let source_hash = digest(&source);
            let binary = output.join(format!("{stem}.hwp"));
            cli_json(&cli, &profile, "convert", &source, &binary);
            let _binary_lock = read_only_source(&binary);
            let binary_hash = digest(&binary);
            let reports = [(source.as_path(), "hwpx"), (binary.as_path(), "hwp")].map(|(path, format)| {
                inspect(&cli, &profile, path, format, stem, pages)
            });
            assert_eq!(reports[0], reports[1], "{stem} layouts differ between formats");
            assert_eq!(digest(&source), source_hash);
            assert_eq!(digest(&binary), binary_hash);
            json!({"fixture": stem, "hwpxSha256": source_hash, "hwpSha256": binary_hash,
                "comparison": reports[0]})
        });

        let object_reports = ["hwp", "hwpx"].map(|format| {
            let path = fixtures.join(format!("object-stories.{format}"));
            let _source_lock = read_only_source(&path);
            let hash = digest(&path);
            let mut editor = open();
            let version = editor.open_file(path.clone()).unwrap();
            let layout = editor.page_layout(version, 0..1).unwrap();
            let page = &layout.pages[0];
            assert!(!page.text_boxes.is_empty(), "expected a floating text box");
            let range = Path::new("1");
            let audit = cli_json(&cli, &profile, "audit", &path, range);
            assert_eq!(audit["source_page_count"], layout.total_pages);
            assert_eq!(audit["cell_overlap_scope"], "visible_direct_unmerged_body_cells");
            assert_eq!(digest(&path), hash);
            json!({"format": format, "sha256": hash, "outOfScopeTextBoxes": page.text_boxes.len()})
        });
        fs::write(output.join("result.json"), serde_json::to_vec_pretty(&json!({
            "status": "PASS", "cliSha256": digest(&cli), "fixtures": reports, "outOfScope": object_reports,
        })).unwrap()).unwrap();
    }

    fn inspect(
        cli: &Path, profile: &Path, path: &Path, format: &str, stem: &str, expected_pages: u32,
    ) -> Value {
        let mut editor = open();
        let version = editor.open_file(path.to_path_buf()).unwrap();
        let declared = [0, 1].map(|language| editor.font_declarations(version, language).unwrap());
        let xml_fonts = DECLARED_FONTS.map(|(id, name)| (id, name.to_owned()));
        assert_eq!(declared, [xml_fonts.to_vec(), xml_fonts.to_vec()]);

        let layout = editor.page_layout(version, 0..expected_pages).unwrap();
        assert_eq!(layout.total_pages, expected_pages);
        let range = format!("1-{expected_pages}");
        let inspected = cli_json(cli, profile, "inspect", path, Path::new(&range));
        let audit = cli_json(cli, profile, "audit", path, Path::new(&range));
        assert_eq!(inspected["format"], format);
        assert_eq!(inspected["page_count"], expected_pages);
        assert_eq!(audit["source_format"], format);
        assert_eq!(audit["source_page_count"], expected_pages);
        assert_eq!(audit["first_page"], 1);
        assert_eq!(audit["last_page"], expected_pages);
        assert_eq!(audit["overlap_scan_limited"], false);
        assert_eq!(audit["projected_cell_scan_limited"], false);
        assert_eq!(audit["issues"], json!([]));
        assert_eq!(audit["projected_cell_issues"], json!([]));
        let page_numbers = inspected["pages"].as_array().unwrap();
        assert_eq!(page_numbers.len(), layout.pages.len());
        for (page, reported) in layout.pages.iter().zip(page_numbers) {
            assert_eq!(reported["page"], page.index + 1);
            assert_eq!(reported["width_dip"], page.size.width);
            assert_eq!(reported["height_dip"], page.size.height);
            assert_eq!(reported["table_count"], page.tables.len());
            assert_eq!(reported["table_cell_count"], page.table_cells.len());
        }

        let first_page = &layout.pages[0];
        let cells = if stem == "nr17-multipage-nested" {
            assert_eq!(first_page.tables.len(), 2);
            visible(&layout.pages[1], "둘째");
            visible(first_page, "본문");
            visible(first_page, "첫째");
            let found = editor.find_nested_cell_text(version, NESTED).unwrap();
            assert_eq!(found.matches.len(), 1);
            let matched = &found.matches[0];
            let address = matched.address();
            assert_eq!(editor.nested_cell_text(version, address).unwrap(), NESTED);
            assert_eq!(matched.bytes(), 0..NESTED.len());
            let [outer, inner] = address.path.as_slice() else { panic!("expected one nested table") };
            assert_eq!((outer.row, outer.column), (1, 0));
            assert_eq!((inner.row, inner.column), (0, 0));
            let path = CellTablePath::new(
                TableAddress { anchor: address.anchor, control: outer.control },
                &[NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 },
                    paragraph: outer.paragraph.try_into().unwrap(), control: inner.control.try_into().unwrap() }],
            ).unwrap();
            let cell = CellCoordinate { row: 0, column: 0 };
            let resolver = editor.cell_view_resolver(version).unwrap();
            let (page, bounds) = resolver.block(&path, cell, cell).unwrap();
            let [bounds] = bounds.as_slice() else { panic!("expected one nested cell rectangle") };
            assert_eq!(page, 0);
            let text = visible(first_page, "중첩");
            assert!(contains_text(bounds, text));
            json!({"outerGrid":[outer.row, outer.column], "innerGrid":[inner.row, inner.column],
                "page": page + 1, "text": NESTED, "boundsDip": [bounds.x, bounds.y, bounds.width, bounds.height]})
        } else {
            let merged = first_page.merged_cells.iter().find(|c| c.row == 0 && c.column == 0).unwrap();
            let left = first_page.table_cells.iter().find(|c| c.row == 1 && c.column == 0).unwrap();
            let right = first_page.table_cells.iter().find(|c| c.row == 1 && c.column == 1).unwrap();
            assert_eq!(merged.table, left.table);
            assert_eq!(merged.table, right.table);
            assert!(merged.bounds.width > left.bounds.width && merged.bounds.width > right.bounds.width);
            let x = right.bounds.x + right.bounds.width / 2.0;
            let y = merged.bounds.y + merged.bounds.height / 2.0;
            assert_eq!(first_page.merged_cell_at(x, y), Some(merged));
            assert!(first_page.table_cell_at(x, y).is_none());
            assert!(contains_text(&merged.bounds, visible(first_page, "왼쪽")));
            assert!(contains_text(&right.bounds, visible(first_page, "서식")));
            json!({"mergedOrigin": [0, 0], "coveredGrid": [0, 1], "directGrid": [[1, 0], [1, 1]],
                "boundsDip": [merged.bounds.x, merged.bounds.y, merged.bounds.width, merged.bounds.height]})
        };
        let used_fonts = layout.pages.iter().flat_map(|page| &page.text)
            .filter(|run| !run.text.trim().is_empty()).map(|run| run.font_family.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(used_fonts, std::collections::BTreeSet::from(["함초롬바탕"]));
        json!({"pages": page_numbers, "declaredHangulAndLatin": declared, "visibleFonts": used_fonts,
            "cellEvidence": cells, "legacyIssues": audit["issues"], "projectedIssues": audit["projected_cell_issues"]})
    }

    fn visible<'a>(page: &'a DocumentPage, text: &str) -> &'a PageTextRun {
        let run = page.text.iter().find(|run| run.text.contains(text))
            .unwrap_or_else(|| panic!("page {} has no visible {text:?}", page.index + 1));
        assert_eq!(run.font_family, "함초롬바탕");
        run
    }

    fn contains_text(rect: &PageRect, run: &PageTextRun) -> bool {
        (rect.x..rect.x + rect.width).contains(&run.bounds.x)
            && (rect.y..rect.y + rect.height).contains(&run.baseline_y)
    }

    fn cli_json(cli: &Path, profile: &Path, command: &str, source: &Path, argument: &Path) -> Value {
        let mut child = Command::new(cli);
        child.env_clear().current_dir(profile);
        for name in ["SystemRoot", "WINDIR", "SystemDrive", "PATH"] {
            if let Some(value) = std::env::var_os(name) {
                child.env(name, value);
            }
        }
        for name in ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "TEMP", "TMP"] {
            child.env(name, profile);
        }
        let output = child.arg(command).arg(source).arg(argument).output().unwrap();
        assert!(output.status.success(), "{command} {}: {}", source.display(),
            String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn digest(path: &Path) -> String {
        format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
    }

    fn read_only_source(path: &Path) -> fs::File {
        fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap()
    }
}
