mod print_raster;

use jueony_editor_native::{DocumentVersion, Jueony, open};
use print_raster::render_page_sequence;
use std::{env, fs, ops::ControlFlow, time::Instant};

fn sample(editor: &Jueony, version: DocumentVersion, sparse: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let first = Instant::now();
    let pdf = if sparse {
        editor.preview_pdf_pages(version, &[0, 72])
    } else {
        editor.pdf_bytes(version, 0..73)
    }.unwrap();
    let preparation = first.elapsed().as_micros();
    let offsets = if sparse { [0, 1] } else { [0, 72] };
    let mut images = Vec::new();
    let raster_start = Instant::now();
    render_page_sequence(&pdf, offsets.into_iter(), 192, |page| {
        images.push((page.width, page.height, page.bgrx));
        ControlFlow::Continue(())
    }).unwrap();
    println!("sparse={sparse} prep_us={preparation} bytes={} decode_total_us={}",
        pdf.len(), raster_start.elapsed().as_micros());
    images
}

fn main() {
    let mut args = env::args().skip(1);
    let path = args.next().unwrap();
    let sparse_first = args.next().as_deref() == Some("sparse-first");
    let bytes = fs::read(&path).unwrap();
    let mut editor = open();
    let version = editor.open_document(&bytes).unwrap();
    assert_eq!(editor.page_layout(version, 0..0).unwrap().total_pages, 73);
    for pair in 0..=5 {
        let first_sparse = sparse_first ^ (pair % 2 == 1);
        println!("pair={pair} first_sparse={first_sparse}");
        let first = sample(&editor, version, first_sparse);
        let second = sample(&editor, version, !first_sparse);
        assert_eq!(first.len(), 2);
        assert!(first[0] != first[1]);
        assert!(first == second, "selected pages differ");
    }
    assert_eq!(fs::read(path).unwrap(), bytes);
}
