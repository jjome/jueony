use std::ops::ControlFlow;
use std::path::PathBuf;

use jueony_editor_native::{FileError, PageRect, write_new_pdf};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};

use super::{NUpMode, NUpPage, Sheet, preview_sheet_layout, render_pages, valid_raster};

const DPI: u32 = 192;
const MAX_IMAGE_BYTES: usize = 256 * 1024 * 1024;
const POINTS_PER_DIP: f32 = 0.75;
const IMAGE_NAMES: [Name<'static>; 4] = [Name(b"P0"), Name(b"P1"), Name(b"P2"), Name(b"P3")];

pub(super) fn save_copy(source: &[u8], count: u32, mode: NUpMode, path: PathBuf) -> Result<(), String> {
    let bytes = impose(source, count, mode)?;
    write_new_pdf(path, &bytes).map_err(|error| match error {
        FileError::TargetExists => "같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요.",
        FileError::InvalidTarget => "확장자가 .pdf인 새 파일 이름을 선택하세요.",
        _ => "모아찍기 PDF 사본을 저장하지 못했습니다.",
    }.to_owned())?;
    Ok(())
}

fn impose(source: &[u8], count: u32, mode: NUpMode) -> Result<Vec<u8>, String> {
    let invalid = || "모아찍기 PDF의 쪽을 배치할 수 없습니다.".to_owned();
    let per_sheet = mode.pages_per_sheet();
    if count == 0 || count > 100_000 || mode == NUpMode::One {
        return Err(invalid());
    }
    let a4 = Sheet::A4;
    let bounds = PageRect { x: 0.0, y: 0.0, width: a4.width.into(), height: a4.height.into() };
    let layout = preview_sheet_layout(bounds, mode).map_err(|_| invalid())?;
    let mut pdf = Pdf::new();
    let tree = Ref::new(2);
    pdf.catalog(Ref::new(1)).pages(tree);
    let mut kids = Vec::new();
    let mut images = Vec::new();
    let mut content = Content::new();
    let mut image_bytes = 0;
    let mut failure = None;
    let render = render_pages(source, 0..count, DPI, |raster| {
        let slot = (raster.index % per_sheet) as usize;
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
        let rgb: Vec<_> = raster.bgrx.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();
        let encoded = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
        image_bytes += encoded.len();
        if image_bytes > MAX_IMAGE_BYTES {
            failure = Some("모아찍기 PDF가 저장 크기 한도를 초과했습니다.".to_owned());
            return ControlFlow::Break(());
        }
        let id = Ref::new(3 + raster.index as i32);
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
            (a4.height - (target.y + target.height) as f32) * POINTS_PER_DIP,
        ]);
        content.x_object(IMAGE_NAMES[slot]);
        content.restore_state();

        if slot + 1 == per_sheet as usize || raster.index + 1 == count {
            let page_id = Ref::new(3 + count as i32 + 2 * kids.len() as i32);
            let stream_id = Ref::new(page_id.get() + 1);
            let mut page = pdf.page(page_id);
            page.parent(tree).contents(stream_id)
                .media_box(Rect::new(0.0, 0.0, a4.width * POINTS_PER_DIP, a4.height * POINTS_PER_DIP));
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

#[cfg(test)]
#[test]
#[ignore = "requires the synthetic five-page G127 source matrix"]
fn imposed_pdf_preserves_order_stock_and_blank_slots() {
    use std::fs;
    let root = PathBuf::from(std::env::var_os("JUEONY_G127_OUTPUT").unwrap());
    for stock in ["a4-portrait", "a4-landscape", "letter-portrait", "letter-landscape"] {
        for format in ["hwp", "hwpx"] {
            let original = root.join(format!("{stock}.{format}"));
            let original_bytes = fs::read(&original).unwrap();
            let source = fs::read(root.join(format!("{stock}-{format}.pdf"))).unwrap();
            for mode in [NUpMode::Two, NUpMode::Four] {
                let per_sheet = mode.pages_per_sheet();
                let count = 5_u32.div_ceil(per_sheet);
                let path = root.join(format!("{stock}-{format}-{per_sheet}up.pdf"));
                save_copy(&source, 5, mode, path.clone()).unwrap();
                let bytes = fs::read(&path).unwrap();
                assert!(save_copy(&source, 5, mode, path.clone()).is_err());
                assert_eq!(fs::read(&path).unwrap(), bytes);
                let a4 = Sheet::A4;
                let layout = preview_sheet_layout(PageRect { x: 0.0, y: 0.0,
                    width: a4.width.into(), height: a4.height.into() }, mode).unwrap();
                let mut prior = 0;
                let mut cursor = 0;
                render_pages(&bytes, 0..count, DPI, |sheet| {
                    assert!((sheet.source_width_dips - a4.width).abs() < 0.05);
                    assert!((sheet.source_height_dips - a4.height).abs() < 0.05);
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
                        if cursor < 5 {
                            assert!(ink > prior, "{stock} {format} {per_sheet}up page {cursor}: {ink} <= {prior}");
                            prior = ink;
                            cursor += 1;
                        } else {
                            assert_eq!(ink, 0);
                        }
                    }
                    ControlFlow::Continue(())
                }).unwrap();
                assert_eq!(cursor, 5);
                assert!(render_pages(&bytes, count..count + 1, 96, |_| ControlFlow::Continue(())).is_err());
                assert_eq!(fs::read(&original).unwrap(), original_bytes);
                println!("{stock} {format} {per_sheet}up: {count} sheets, 5 ordered pages, final blanks retained");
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
    save_copy(&source, count, mode, output.clone()).unwrap();
    let elapsed = start.elapsed();
    let saved = fs::read(&output).unwrap();
    assert!(matches!(write_new_pdf(output.clone(), &saved), Err(FileError::TargetExists)));
    assert_eq!(fs::read(&output).unwrap(), saved);
    assert_eq!(fs::read(&original).unwrap(), before);
    assert_eq!(fs::read(&source_pdf).unwrap(), source);
    println!("save {stem} mode={per_sheet} sheets={} bytes={} elapsed_ms={:.3} originals_and_existing_target_unchanged=true",
        count.div_ceil(per_sheet), saved.len(), elapsed.as_secs_f64() * 1000.0);
}
