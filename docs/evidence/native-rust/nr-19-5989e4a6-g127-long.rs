use std::{env, fs, path::PathBuf, time::Instant};

use jueony_editor_native::{PageOrientation, PageRect, open};
use n_up::{NUpLayout, NUpMode, NUpPage, NUpSize};

#[path = "../../../apps/editor-native/src/n_up.rs"]
mod n_up;

fn main() {
    let root = PathBuf::from(env::args_os().nth(1).expect("owned synthetic source directory"));
    let output = PathBuf::from(env::args_os().nth(2).expect("new output directory"));
    fs::create_dir(&output).unwrap();
    for extension in ["hwp", "hwpx"] {
        let path = root.join(format!("synthetic.{extension}"));
        let input = fs::read(&path).unwrap();
        let mut editor = open();
        let version = editor.open_document(&input).unwrap();
        let document = editor.page_layout(version, 0..73).unwrap();
        assert_eq!(document.total_pages, 73);
        let pages: Vec<_> = document.pages.iter().map(|page| NUpPage {
            page_index: page.index,
            size: NUpSize { width: page.size.width.into(), height: page.size.height.into() },
        }).collect();
        let start = Instant::now();
        let pdf = editor.pdf_bytes(version, 0..73).unwrap();
        let pdf_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(pdf.starts_with(b"%PDF-"));
        fs::write(output.join(format!("source-{extension}.pdf")), &pdf).unwrap();
        assert_eq!(fs::read(path).unwrap(), input);
        println!("{extension} input_bytes={} source_pdf_bytes={} pdf_ms={pdf_ms:.2}", input.len(), pdf.len());
        let bounds = PageRect { x: 24.0, y: 32.0, width: 723.0, height: 1038.0 };
        for mode in [NUpMode::Two, NUpMode::Four] {
            let layout = NUpLayout::for_printable_area(bounds, PageOrientation::Portrait, mode, 12.0).unwrap();
            let sheets = layout.sheet_count(pages.len());
            assert_eq!(sheets, if mode == NUpMode::Two { 37 } else { 19 });
            let mut count = 0;
            let mut max_bgra = 0;
            for sheet_index in 0..sheets {
                let sheet = layout.layout_sheet(sheet_index, &pages).unwrap();
                assert_eq!(sheet.bounds, bounds);
                for placement in sheet.placements {
                    assert_eq!(placement.page_index as usize, count);
                    assert_eq!(placement.clip, placement.target);
                    let rect = placement.target;
                    assert!(rect.x >= bounds.x && rect.y >= bounds.y);
                    assert!(rect.x + rect.width <= bounds.x + bounds.width && rect.y + rect.height <= bounds.y + bounds.height);
                    let source = pages[count].size;
                    assert!((rect.width / rect.height - source.width / source.height).abs() < 1e-9);
                    max_bgra = max_bgra.max(4 * rect.width.ceil() as u64 * rect.height.ceil() as u64);
                    count += 1;
                }
            }
            assert_eq!(count, 73);
            println!("{extension} {mode:?} sheets={sheets} pages={count} last_occupied=1 max_slot_bgra_bytes_at_96dpi={max_bgra}");
        }
    }
}
