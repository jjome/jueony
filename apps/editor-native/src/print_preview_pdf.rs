use std::ops::ControlFlow;
use std::path::PathBuf;

use jueony_editor_native::{FileError, PageRect, write_new_pdf};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};

use super::{NUpMode, NUpPage, OutputMargin, OutputSheet, preview_sheet_layout, render_page_sequence, valid_raster};

#[cfg(test)]
use crate::print_raster::render_pages;

const DPI: u32 = 192;
const MAX_IMAGE_BYTES: usize = 256 * 1024 * 1024;
const POINTS_PER_DIP: f32 = 0.75;
const IMAGE_NAMES: [Name<'static>; 4] = [Name(b"P0"), Name(b"P1"), Name(b"P2"), Name(b"P3")];
const TARGET_EXISTS: &str = "같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요.";

pub(super) fn save_copy(source: &[u8], pages: &[u32], mode: NUpMode, stock: OutputSheet, margin: OutputMargin, path: PathBuf) -> Result<PathBuf, String> {
    // The target may have appeared after the save dialog closed. The writer
    // still enforces exclusive publication if it appears during rendering.
    if path.is_absolute() && path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        && std::fs::symlink_metadata(&path).is_ok()
    {
        return Err(TARGET_EXISTS.to_owned());
    }
    let imposed;
    let bytes = if mode == NUpMode::One {
        source
    } else {
        imposed = impose(source, pages, mode, stock, margin)?;
        &imposed
    };
    write_new_pdf(path, bytes).map_err(|error| match error {
        FileError::TargetExists => TARGET_EXISTS,
        FileError::InvalidTarget => "확장자가 .pdf인 새 파일 이름을 선택하세요.",
        _ => "PDF 사본을 저장하지 못했습니다.",
    }.to_owned())
}

pub(super) fn impose(source: &[u8], pages: &[u32], mode: NUpMode, stock: OutputSheet, margin: OutputMargin) -> Result<Vec<u8>, String> {
    let invalid = || "모아찍기 PDF의 쪽을 배치할 수 없습니다.".to_owned();
    let per_sheet = mode.pages_per_sheet();
    if pages.is_empty() || pages.len() > crate::print_dialog::MAX_PREVIEW_PAGES || mode == NUpMode::One {
        return Err(invalid());
    }
    let count = pages.len() as u32;
    let paper = stock.size();
    let bounds = PageRect { x: 0.0, y: 0.0, width: paper.width.into(), height: paper.height.into() };
    let layout = preview_sheet_layout(bounds, mode, stock, margin).map_err(|_| invalid())?;
    let mut pdf = Pdf::new();
    let tree = Ref::new(2);
    pdf.catalog(Ref::new(1)).pages(tree);
    let mut kids = Vec::new();
    let mut images = Vec::new();
    let mut content = Content::new();
    let mut image_bytes = 0;
    let mut failure = None;
    let mut next = 0;
    let render = render_page_sequence(source, pages.iter().copied(), DPI, |raster| {
        let position = next;
        next += 1;
        let slot = (position % per_sheet) as usize;
        let source = NUpPage { page_index: raster.index, size: super::NUpSize {
            width: raster.source_width_dips.into(), height: raster.source_height_dips.into(),
        }};
        let Ok(placement) = layout.place_page(slot, source) else {
            failure = Some(invalid());
            return ControlFlow::Break(());
        };
        if !valid_raster(&raster) {
            failure = Some(invalid());
            return ControlFlow::Break(());
        }
        let rgb = compact_bgrx(raster.bgrx);
        let encoded = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
        image_bytes += encoded.len();
        if image_bytes > MAX_IMAGE_BYTES {
            failure = Some("모아찍기 PDF가 저장 크기 한도를 초과했습니다.".to_owned());
            return ControlFlow::Break(());
        }
        let id = Ref::new(3 + position as i32);
        let mut image = pdf.image_xobject(id, &encoded);
        image.filter(Filter::FlateDecode);
        image.width(raster.width as i32).height(raster.height as i32).bits_per_component(8);
        image.color_space().device_rgb();
        image.finish();
        images.push((IMAGE_NAMES[slot], id));

        let target = placement.target;
        content.save_state();
        content.transform([
            target.width as f32 * POINTS_PER_DIP, 0.0, 0.0, target.height as f32 * POINTS_PER_DIP,
            target.x as f32 * POINTS_PER_DIP,
            (paper.height - (target.y + target.height) as f32) * POINTS_PER_DIP,
        ]);
        content.x_object(IMAGE_NAMES[slot]);
        content.restore_state();

        if slot + 1 == per_sheet as usize || next == count {
            let page_id = Ref::new(3 + count as i32 + 2 * kids.len() as i32);
            let stream_id = Ref::new(page_id.get() + 1);
            let mut page = pdf.page(page_id);
            page.parent(tree).contents(stream_id)
                .media_box(Rect::new(0.0, 0.0, paper.width * POINTS_PER_DIP, paper.height * POINTS_PER_DIP));
            page.resources().x_objects().pairs(images.drain(..));
            page.finish();
            pdf.stream(stream_id, &std::mem::replace(&mut content, Content::new()).finish());
            kids.push(page_id);
        }
        ControlFlow::Continue(())
    });
    if let Some(error) = failure { return Err(error); }
    render.map_err(|error| format!("모아찍기 PDF의 쪽을 그릴 수 없습니다. ({error:?})"))?;
    let sheet_count = count.div_ceil(per_sheet) as usize;
    if kids.len() != sheet_count { return Err(invalid()); }
    pdf.pages(tree).kids(kids).count(sheet_count as i32);
    Ok(pdf.finish())
}

// The raster validator guarantees tightly packed complete pixels. Read all
// three channels before writing because input and output may overlap.
fn compact_bgrx(mut bytes: Vec<u8>) -> Vec<u8> {
    let pixels = bytes.len() / 4;
    for index in 0..pixels {
        let source = 4 * index;
        let rgb = [bytes[source + 2], bytes[source + 1], bytes[source]];
        let target = 3 * index;
        bytes[target..target + 3].copy_from_slice(&rgb);
    }
    bytes.truncate(3 * pixels);
    bytes
}

#[cfg(test)]
#[test]
fn compact_rgb_keeps_pixel_order_and_validates_stride_boundaries() {
    let mut raster = super::PrintRasterPage {
        index: 0, width: 2, height: 2, source_width_dips: 2.0, source_height_dips: 2.0,
        stride: 8, bgrx: (0..16).collect(),
    };
    assert!(valid_raster(&raster));
    let expected = [2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12];
    assert_eq!(compact_bgrx(raster.bgrx.clone()), expected);
    assert_eq!(compact_bgrx(vec![6, 5, 4, 99]), [4, 5, 6]);
    raster.bgrx.pop();
    assert!(!valid_raster(&raster));
    raster.bgrx.push(0);
    raster.stride = 7;
    assert!(!valid_raster(&raster));
    raster.stride = 8;
    raster.width = 0;
    assert!(!valid_raster(&raster));
    raster.width = u32::MAX;
    assert!(!valid_raster(&raster));
    raster.width = 2;
    raster.height = u32::MAX;
    assert!(!valid_raster(&raster));
}

#[cfg(test)]
#[test]
fn compact_rgb_save_rejects_invalid_input_before_writing() {
    use std::fs;
    let scratch = tempfile::tempdir().unwrap();
    let mut source = Pdf::new();
    let tree = Ref::new(2);
    source.catalog(Ref::new(1)).pages(tree);
    source.pages(tree).kids([Ref::new(3)]).count(1);
    source.page(Ref::new(3)).parent(tree).media_box(Rect::new(0.0, 0.0, 100.0, 120.0)).contents(Ref::new(4));
    source.stream(Ref::new(4), b"1 0 0 rg 0 0 100 120 re f");
    let source = source.finish();
    let original = scratch.path().join("input.pdf");
    fs::write(&original, &source).unwrap();
    for mode in [NUpMode::Two, NUpMode::Four] {
        let target = scratch.path().join(format!("copy-{}.pdf", mode.pages_per_sheet()));
        assert!(save_copy(&source, &[], mode, OutputSheet::default(), OutputMargin::default(), target.clone()).is_err());
        assert!(save_copy(b"broken", &[0], mode, OutputSheet::default(), OutputMargin::default(), target.clone()).is_err());
        assert!(save_copy(&source, &[0, 1], mode, OutputSheet::default(), OutputMargin::default(), target.clone()).is_err());
        assert!(!target.exists());
        save_copy(&source, &[0], mode, OutputSheet::default(), OutputMargin::default(), target.clone()).unwrap();
        let saved = fs::read(&target).unwrap();
        assert_eq!(
            save_copy(b"broken", &[0], mode, OutputSheet::default(), OutputMargin::default(), target.clone()),
            Err(TARGET_EXISTS.to_owned()),
        );
        assert!(save_copy(&source, &[0, 1], mode, OutputSheet::default(), OutputMargin::default(), target.clone()).is_err());
        assert!(save_copy(&source, &[0], mode, OutputSheet::default(), OutputMargin::default(), target.clone()).is_err());
        assert_eq!(fs::read(target).unwrap(), saved);
        assert_eq!(fs::read(&original).unwrap(), source);
    }
}

#[cfg(test)]
#[test]
fn g127_overlapping_ranges_keep_approved_reverse_even_order_in_pdf() {
    use crate::print_dialog::parse_page_list;
    use crate::print_workflow::{PageOrder, PageParity, ordered_pages};

    let mut source = Pdf::new();
    let tree = Ref::new(2);
    source.catalog(Ref::new(1)).pages(tree);
    source.pages(tree).kids((0..5).map(|index| Ref::new(3 + 2 * index))).count(5);
    for index in 0..5 {
        let page = Ref::new(3 + 2 * index);
        let stream = Ref::new(page.get() + 1);
        source.page(page).parent(tree).media_box(Rect::new(0.0, 0.0, 100.0, 120.0)).contents(stream);
        let rgb = match index { 1 => "1 0 0", 3 => "0 0 1", _ => "0 1 0" };
        source.stream(stream, format!("{rgb} rg 0 0 100 120 re f").as_bytes());
    }
    let pages = parse_page_list("3-5, 2-4, 1, 2", 5).unwrap();
    let order = PageOrder { parity: PageParity::Even, reverse: true };
    let pages = ordered_pages(pages, order).unwrap();
    assert_eq!(pages, [1, 3]);
    let paper = OutputSheet::default().size();
    let bounds = PageRect { x: 0.0, y: 0.0, width: paper.width.into(), height: paper.height.into() };
    let source = source.finish();
    for mode in [NUpMode::Two, NUpMode::Four] {
        let copy = impose(&source, &pages, mode, OutputSheet::default(), OutputMargin::default()).unwrap();
        let layout = preview_sheet_layout(bounds, mode, OutputSheet::default(), OutputMargin::default()).unwrap();
        render_pages(&copy, 0..1, DPI, |sheet| {
            for slot in 0..mode.pages_per_sheet() as usize {
                let placement = layout.place_page(slot, NUpPage {
                    page_index: 0, size: super::NUpSize { width: 100.0, height: 120.0 },
                }).unwrap();
                let center = |origin: f64, length: f64| ((origin + length / 2.0) * f64::from(DPI) / 96.0) as usize;
                let x = center(placement.target.x, placement.target.width);
                let y = center(placement.target.y, placement.target.height);
                let start = y * sheet.stride + x * 4;
                let expected = match slot { 0 => [0, 0, 255], 1 => [255, 0, 0], _ => [255, 255, 255] };
                assert_eq!(sheet.bgrx[start..start + 3], expected);
            }
            ControlFlow::Continue(())
        }).unwrap();
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires the synthetic five-page G127 source matrix"]
fn imposed_pdf_preserves_order_stock_and_blank_slots() {
    verify_imposed_pdf_matrix(&["a4-portrait", "a4-landscape", "letter-portrait", "letter-landscape"], OutputSheet::default(), OutputMargin::default(), "", false);
}

#[cfg(test)]
#[test]
#[ignore = "requires the synthetic G127 letter-landscape inputs"]
fn g127_letter_landscape_uses_selected_sheet_in_both_formats() {
    verify_imposed_pdf_matrix(&["letter-landscape"], OutputSheet::LetterLandscape, OutputMargin::default(), "-letter-output", true);
}

#[cfg(test)]
#[test]
#[ignore = "requires the synthetic G127 letter-landscape inputs"]
fn g127_selected_margins_keep_paper_order_and_blank_slots() {
    verify_imposed_pdf_matrix(&["letter-landscape"], OutputSheet::LetterLandscape, OutputMargin::HalfInch, "-12mm", true);
    verify_imposed_pdf_matrix(&["letter-landscape"], OutputSheet::LetterLandscape, OutputMargin::OneInch, "-25mm", true);
}

#[cfg(test)]
fn verify_imposed_pdf_matrix(input_stocks: &[&str], output_stock: OutputSheet, margin: OutputMargin, output_tag: &str, reverse: bool) {
    use std::fs;
    let root = PathBuf::from(std::env::var_os("JUEONY_G127_OUTPUT").unwrap());
    for stock in input_stocks {
        for format in ["hwp", "hwpx"] {
            let original = root.join(format!("{stock}.{format}"));
            let original_bytes = fs::read(&original).unwrap();
            let source = fs::read(root.join(format!("{stock}-{format}.pdf"))).unwrap();
            for mode in [NUpMode::Two, NUpMode::Four] {
                let per_sheet = mode.pages_per_sheet();
                let pages = if mode == NUpMode::Two && !reverse { [0, 2, 4] } else { [4, 2, 0] };
                let count = (pages.len() as u32).div_ceil(per_sheet);
                let path = root.join(format!("{stock}-{format}-{per_sheet}up{output_tag}.pdf"));
                save_copy(&source, &pages, mode, output_stock, margin, path.clone()).unwrap();
                let bytes = fs::read(&path).unwrap();
                assert!(save_copy(&source, &pages, mode, output_stock, margin, path.clone()).is_err());
                assert_eq!(fs::read(&path).unwrap(), bytes);
                let paper = output_stock.size();
                let layout = preview_sheet_layout(PageRect { x: 0.0, y: 0.0,
                    width: paper.width.into(), height: paper.height.into() }, mode, output_stock, margin).unwrap();
                let mut prior = 0;
                let mut cursor = 0;
                render_pages(&bytes, 0..count, DPI, |sheet| {
                    assert!((sheet.source_width_dips - paper.width).abs() < 0.05);
                    assert!((sheet.source_height_dips - paper.height).abs() < 0.05);
                    let outer_pixels = (margin.dips() * f64::from(DPI) / 96.0) as usize;
                    for (y, row) in sheet.bgrx.chunks_exact(sheet.stride).enumerate() {
                        let width = sheet.width as usize;
                        let height = sheet.height as usize;
                        for (x, pixel) in row[..4 * width].chunks_exact(4).enumerate() {
                            if x < outer_pixels || y < outer_pixels
                                || x >= width - outer_pixels || y >= height - outer_pixels
                            {
                                assert!(pixel[..3].iter().all(|&channel| channel >= 245));
                            }
                        }
                    }
                    for slot in 0..per_sheet {
                        let rect = layout.place_page(slot as usize, NUpPage {
                            page_index: 0, size: super::NUpSize { width: 1.0, height: 1.0 },
                        }).unwrap().slot;
                        let raster_scale = f64::from(DPI) / 96.0;
                        let left = (rect.x * raster_scale).ceil() as usize;
                        let right = ((rect.x + rect.width) * raster_scale).floor() as usize;
                        let top = (rect.y * raster_scale).ceil() as usize;
                        let bottom = ((rect.y + rect.height) * raster_scale).floor() as usize;
                        let mut first_ink = right;
                        let mut last_ink = left;
                        for y in top..bottom {
                            let offset = y * sheet.stride;
                            for (x, pixel) in sheet.bgrx[offset + 4 * left..offset + 4 * right].chunks_exact(4).enumerate() {
                                if pixel[..3].iter().all(|&channel| channel < 245) {
                                    first_ink = first_ink.min(left + x);
                                    last_ink = last_ink.max(left + x + 1);
                                }
                            }
                        }
                        let ink = last_ink.saturating_sub(first_ink);
                        if cursor < pages.len() {
                            assert!(ink > 0);
                            if cursor > 0 {
                                assert_eq!(ink.cmp(&prior), pages[cursor].cmp(&pages[cursor - 1]));
                            }
                            prior = ink;
                            cursor += 1;
                        } else {
                            assert_eq!(ink, 0);
                        }
                    }
                    ControlFlow::Continue(())
                }).unwrap();
                assert_eq!(cursor, pages.len());
                assert!(render_pages(&bytes, count..count + 1, 96, |_| ControlFlow::Continue(())).is_err());
                assert_eq!(fs::read(&original).unwrap(), original_bytes);
                println!("{stock} {format} {per_sheet}up: {count} sheets, 3 selected pages, final blanks retained");
            }
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "writes owned synthetic G127 benchmark files"]
fn imposed_pdf_long_document_probe() {
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};
    use std::{env, fs, time::Instant};

    let root = PathBuf::from(env::var_os("JUEONY_G127_LONG_ROOT").unwrap());
    let count: u32 = env::var("JUEONY_G127_LONG_PAGES").unwrap().parse().unwrap();
    assert!(matches!(count, 17 | 73));
    let extension = env::var("JUEONY_G127_LONG_FORMAT").unwrap();
    let format = match extension.as_str() {
        "hwp" => DocumentFormat::Hwp, "hwpx" => DocumentFormat::Hwpx,
        _ => panic!("unsupported synthetic fixture format"),
    };
    let stem = format!("{count}-pages-{extension}");
    let original = root.join(format!("{stem}.{extension}"));
    let source_pdf = root.join(format!("{stem}-source.pdf"));
    let mode = env::var("JUEONY_G127_LONG_MODE").unwrap();
    if mode == "prepare" {
        let mut editor = open();
        let mut v = editor.create_document().unwrap();
        let mut at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        for index in 1..=count {
            let label = format!("G127 BENCH PAGE {index:03} — 한글 문서\n{}", "Synthetic print content. ".repeat(12));
            let edit = editor.paste_body(v, at, at, &label).unwrap();
            v = edit.version;
            at = edit.caret;
            if index < count {
                let split = editor.insert_page_break(v, at).unwrap();
                v = split.version;
                at = split.caret;
            }
        }
        let bytes = editor.encode_document(v, format).unwrap();
        fs::write(&original, &bytes).unwrap();
        let opened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.page_layout(opened, 0..0).unwrap().total_pages, count);
        let pdf = editor.pdf_bytes(opened, 0..count).unwrap();
        fs::write(source_pdf, &pdf).unwrap();
        println!("prepare {stem} original_bytes={} source_pdf_bytes={}", bytes.len(), pdf.len());
        return;
    }
    let mode = match mode.as_str() {
        "2" => NUpMode::Two, "4" => NUpMode::Four, _ => panic!("unsupported benchmark mode"),
    };
    let per_sheet = mode.pages_per_sheet();
    let output = root.join(format!("{stem}-{per_sheet}up.pdf"));
    let before = fs::read(&original).unwrap();
    let source = fs::read(&source_pdf).unwrap();
    let start = Instant::now();
    save_copy(&source, &(0..count).collect::<Vec<_>>(), mode, OutputSheet::default(), OutputMargin::default(), output.clone()).unwrap();
    let elapsed = start.elapsed();
    let saved = fs::read(&output).unwrap();
    assert!(matches!(write_new_pdf(output.clone(), &saved), Err(FileError::TargetExists)));
    assert_eq!(fs::read(&output).unwrap(), saved);
    assert_eq!(fs::read(&original).unwrap(), before);
    assert_eq!(fs::read(&source_pdf).unwrap(), source);
    println!("save {stem} mode={per_sheet} sheets={} bytes={} elapsed_ms={:.3} originals_and_existing_target_unchanged=true",
        count.div_ceil(per_sheet), saved.len(), elapsed.as_secs_f64() * 1000.0);
}
