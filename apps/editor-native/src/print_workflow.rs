use crate::n_up::NUpMode;
use crate::print_dialog::{PrintDialogError, PrintSettings};
use crate::print_preview::ApprovedPreviewLayout;
use crate::print_raster::{PrintRasterError, render_page_sequence};
use crate::print_sink::{GdiPrintJob, PrintScale, PrintSinkError, QueuedPrintJob};
use std::fmt;
use std::io;
use std::ops::{ControlFlow, Range};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

const RASTER_DPI: u32 = 300;

#[derive(Debug)]
pub(crate) enum PrintWorkflowError {
    Device(PrintDialogError),
    Render(PrintRasterError),
    Queue(PrintSinkError),
    RenderAbortUnconfirmed { render: PrintRasterError, abort: PrintSinkError },
    NoPages,
    PreviewLayout(String),
}

impl fmt::Display for PrintWorkflowError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreviewLayout(error) => output.write_str(error),
            Self::Device(error) => write!(output, "인쇄 장치를 열 수 없습니다. {error:?}"),
            Self::Render(error) => write!(output, "인쇄 쪽을 그릴 수 없습니다. {error:?}"),
            Self::Queue(error) => write!(output, "인쇄 큐에 전송하지 못했습니다. {error:?}"),
            Self::RenderAbortUnconfirmed { render, abort } => write!(
                output, "쪽 그림 실패 뒤 인쇄 중단을 확인하지 못했습니다. {render:?} / {abort:?}"
            ),
            Self::NoPages => output.write_str("인쇄할 쪽이 없습니다."),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) enum PageParity {
    #[default]
    All,
    Odd,
    Even,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct PageOrder {
    pub(crate) parity: PageParity,
    pub(crate) reverse: bool,
}

/// Prints the selected document subset, before applying order and imposition.
pub(crate) fn start_print_with_options(
    pdf: Vec<u8>,
    settings: PrintSettings,
    name: String,
    mode: NUpMode,
    order: PageOrder,
    scale: PrintScale,
    extras: crate::print_extras::PrintExtras,
    output: Option<PathBuf>,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    thread::Builder::new().name("jueony-print".into())
        .spawn(move || {
            let pages = match &extras.page_list {
                // Separate pages keep their own order; 홀짝 and 역순 still apply.
                Some(list) => {
                    let first = settings.pages().start;
                    ordered_pages(list.iter().map(|offset| first + offset), order)?.into_iter().map(|page| page - first).collect()
                }
                None => subset_pages(settings.pages(), order)?,
            };
            // 소책자: folding order, two to a side; the printer's 양면 setting prints the back.
            let (pages, mode) = if extras.booklet { (booklet_order(&pages), NUpMode::Two) } else { (pages, mode) };
            // 나눠 찍기: each page goes out as its four enlarged quarters.
            let pages: Vec<u32> = if extras.split { pages.iter().flat_map(|&page| [page; SPLIT_SHEETS]).collect() } else { pages };
            // 빈 쪽 없이 이어서 인쇄: pages with nothing on them are left out.
            let start = settings.pages().start;
            let pages: Vec<u32> = pages.into_iter().filter(|offset| *offset == BLANK || !extras.blank_pages.contains(&(start + offset))).collect();
            // 끊어 찍기: the pages go to the printer as several smaller jobs.
            if extras.chunk > 0 && output.is_none() && !extras.split && pages.len() > extras.chunk {
                let mut total: Option<QueuedPrintJob> = None;
                // Whole sheets per job when 모아 찍기 puts several pages on one.
                let per_sheet = mode.pages_per_sheet() as usize;
                let size = extras.chunk.div_ceil(per_sheet) * per_sheet;
                for (part, chunk) in pages.chunks(size).enumerate() {
                    let queued = submit_pdf_with(
                        &pdf, settings.clone(), &format!("{name} ({})", part + 1), mode, chunk.to_vec(), scale, None, None, &extras,
                    )?;
                    total = Some(match total {
                        None => queued,
                        Some(sum) => QueuedPrintJob {
                            id: queued.id, pages: sum.pages + queued.pages, sheets: sum.sheets + queued.sheets,
                            clipped_pages: sum.clipped_pages + queued.clipped_pages,
                        },
                    });
                }
                if let Some(total) = total {
                    return Ok(total);
                }
            }
            submit_pdf_with(&pdf, settings, &name, mode, pages, scale, output.as_deref(), None, &extras)
        })
}

/// 연결된 문서 포함: each document's own job, one after another, on the same printer and
/// choices; the result counts them all. Stops at the first job that fails.
pub(crate) fn start_print_sequence(
    jobs: Vec<(Vec<u8>, PrintSettings, String, crate::print_extras::PrintExtras)>,
    mode: NUpMode,
    order: PageOrder,
    scale: PrintScale,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    thread::Builder::new().name("jueony-print-chain".into()).spawn(move || {
        let mut total: Option<QueuedPrintJob> = None;
        for (pdf, settings, name, extras) in jobs {
            let handle = start_print_with_options(pdf, settings, name, mode, order, scale, extras, None)
                .map_err(|error| PrintWorkflowError::PreviewLayout(format!("연결된 문서 인쇄를 시작할 수 없습니다. {error}")))?;
            let queued = handle.join()
                .map_err(|_| PrintWorkflowError::PreviewLayout("연결된 문서 인쇄가 멈췄습니다.".to_owned()))??;
            total = Some(match total {
                None => queued,
                Some(sum) => QueuedPrintJob {
                    id: queued.id, pages: sum.pages + queued.pages, sheets: sum.sheets + queued.sheets,
                    clipped_pages: sum.clipped_pages + queued.clipped_pages,
                },
            });
        }
        total.ok_or(PrintWorkflowError::NoPages)
    })
}

/// 나눠 찍기: sheets per page, two across and two down.
pub(crate) const SPLIT_SHEETS: usize = 4;

/// 나눠 찍기: one page picture as its quarters, left to right then top to bottom, each grown to
/// the whole sheet so the four sheets join into a page twice as wide and tall.
pub(crate) fn split_quarters(page: &crate::print_raster::PrintRasterPage) -> Vec<crate::print_raster::PrintRasterPage> {
    let (width, height) = (page.width as usize, page.height as usize);
    let stride = width * 4;
    [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().map(|(across, down)| {
        let mut bgrx = vec![255; stride * height];
        for (y, row) in bgrx.chunks_exact_mut(stride).enumerate() {
            let source_y = (down * height + y) / 2;
            let source = &page.bgrx[source_y * page.stride..source_y * page.stride + stride];
            for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
                let source_x = (across * width + x) / 2;
                pixel.copy_from_slice(&source[source_x * 4..source_x * 4 + 4]);
            }
        }
        crate::print_raster::PrintRasterPage {
            index: page.index, width: page.width, height: page.height, source_width_dips: page.source_width_dips,
            source_height_dips: page.source_height_dips, stride, bgrx,
        }
    }).collect()
}

/// A blank side of a 소책자 sheet, where the pages do not fill the last sheet.
pub(crate) const BLANK: u32 = u32::MAX;

/// 소책자 order: each sheet's front holds the last and the first page, its back the second and
/// the second last, and so on inwards, with [`BLANK`] for pages past the end.
pub(crate) fn booklet_order(pages: &[u32]) -> Vec<u32> {
    let count = pages.len().div_ceil(4) * 4;
    let at = |index: usize| pages.get(index).copied().unwrap_or(BLANK);
    let mut order = Vec::with_capacity(count);
    let (mut low, mut high) = (0, count.saturating_sub(1));
    while low < high {
        order.extend([at(high), at(low), at(low + 1), at(high - 1)]);
        low += 2;
        high -= 2;
    }
    order
}

pub(crate) fn start_print_preview(
    pdf: std::sync::Arc<Vec<u8>>, settings: PrintSettings, layout: ApprovedPreviewLayout, name: String,
    extras: crate::print_extras::PrintExtras,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    start_preview_output(pdf, settings, name, Some(layout), None, extras)
}

#[cfg(test)]
pub(crate) fn start_virtual_preview_output_for_test(
    pdf: std::sync::Arc<Vec<u8>>, settings: PrintSettings, layout: ApprovedPreviewLayout, name: String, output: PathBuf,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    if settings.device_name_for_test() != "Microsoft Print to PDF" || !output.is_absolute() || output.exists() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "test requires Microsoft Print to PDF and a new absolute output path"));
    }
    start_preview_output(pdf, settings, name, Some(layout), Some(output), Default::default())
}

fn start_preview_output(
    pdf: std::sync::Arc<Vec<u8>>, settings: PrintSettings, name: String, layout: Option<ApprovedPreviewLayout>, output: Option<PathBuf>,
    extras: crate::print_extras::PrintExtras,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    thread::Builder::new().name("jueony-print-preview-output".into()).spawn(move || {
        let pages = settings.pages();
        if let Some(layout) = layout {
            if let Some((sheet_pdf, stock)) = layout.compose_selected_sheets(&pdf, pages.clone())
                .map_err(PrintWorkflowError::PreviewLayout)?
            {
                let relative = (0..pages.end - pages.start).collect();
                // Marks made for a page do not fit a sheet of several; the colours do.
                let extras = crate::print_extras::PrintExtras { colours: extras.colours, toner_saving: extras.toner_saving, ..Default::default() };
                return submit_pdf_with(&sheet_pdf, settings, &name, NUpMode::One, relative,
                    PrintScale::ActualSize, output.as_deref(), Some(stock), &extras);
            }
        }
        submit_pdf_with(&pdf, settings, &name, NUpMode::One, pages.collect(),
            PrintScale::ActualSize, output.as_deref(), None, &extras)
    })
}

fn submit_pdf(
    pdf: &[u8],
    settings: PrintSettings,
    name: &str,
    mode: NUpMode,
    pages: Vec<u32>,
    scale: PrintScale,
    output: Option<&Path>,
    stock: Option<(f32, f32)>,
) -> Result<QueuedPrintJob, PrintWorkflowError> {
    submit_pdf_with(pdf, settings, name, mode, pages, scale, output, stock, &crate::print_extras::PrintExtras::default())
}

/// As [`submit_pdf`], with 인쇄's 확장 and 워터마크 choices drawn on each page first.
#[allow(clippy::too_many_arguments)]
fn submit_pdf_with(
    pdf: &[u8],
    settings: PrintSettings,
    name: &str,
    mode: NUpMode,
    pages: Vec<u32>,
    scale: PrintScale,
    output: Option<&Path>,
    stock: Option<(f32, f32)>,
    extras: &crate::print_extras::PrintExtras,
) -> Result<QueuedPrintJob, PrintWorkflowError> {
    // Document page numbers for 인쇄용 머리말/꼬리말: the PDF holds the approved span from here.
    let first = settings.pages().start;
    let mut extras = extras.clone();
    extras.load_picture();
    let extras = &extras;
    // The settings cross the boundary as owned values. Only this worker opens and uses the HDC.
    let device = match mode {
        NUpMode::One if stock.is_none() => settings.open_dc(),
        NUpMode::One => settings.open_dc_for_composed_sheets(),
        NUpMode::Two | NUpMode::Four => settings.open_dc_for_composed_sheets(),
    }.map_err(PrintWorkflowError::Device)?;
    if let Some(stock) = stock {
        if !crate::print_sink::matches_preview_stock(device.handle(), stock).map_err(PrintWorkflowError::Queue)? {
            return Err(PrintWorkflowError::PreviewLayout("프린터의 용지 크기와 방향을 미리보기와 같게 설정하세요.".into()));
        }
    }
    let mut job: Option<GdiPrintJob> = None;
    let mut queue_error = None;
    // Starts the job on the first page and sends each page; false once the queue refuses one.
    let mut send = |page: &crate::print_raster::PrintRasterPage, job: &mut Option<GdiPrintJob>| -> bool {
        if job.is_none() {
            // `device` outlives the job and is used exclusively on this worker thread.
            let started = unsafe {
                GdiPrintJob::begin_sequence(
                    device.handle(), name, scale, pages.clone(), mode, output,
                )
            };
            match started {
                Ok(started) => *job = Some(started),
                Err(error) => {
                    queue_error = Some(error);
                    return false;
                }
            }
        }
        if let Some(job) = job {
            if let Err(error) = job.push_page(page) {
                queue_error = Some(error);
                return false;
            }
        }
        true
    };
    // A white side the size of `page`, for a 소책자 sheet's [`BLANK`].
    let blank = |page: &crate::print_raster::PrintRasterPage| crate::print_raster::PrintRasterPage {
        index: BLANK, width: page.width, height: page.height, source_width_dips: page.source_width_dips,
        source_height_dips: page.source_height_dips, stride: page.stride, bgrx: vec![255; page.bgrx.len()],
    };
    let mut next = 0;
    let mut last = None;
    let mut real: Vec<u32> = pages.iter().copied().filter(|index| *index != BLANK).collect();
    if extras.split {
        // 나눠 찍기 lists each page once per sheet; it is drawn once and cut in four.
        real.dedup();
    }
    let rendered = render_page_sequence(pdf, real.iter().copied(), RASTER_DPI, |mut page| {
        while pages.get(next) == Some(&BLANK) {
            if !send(&blank(&page), &mut job) {
                return ControlFlow::Break(());
            }
            next += 1;
        }
        let number = first + page.index + 1;
        extras.apply(&mut page, number, extras.page_total.max(number));
        let sheets = if extras.split { split_quarters(&page) } else { vec![page] };
        for sheet in &sheets {
            if !send(sheet, &mut job) {
                return ControlFlow::Break(());
            }
            next += 1;
        }
        last = sheets.last().map(blank);
        ControlFlow::Continue(())
    });
    // Blank sides after the last page.
    if rendered.is_ok() {
        if let Some(white) = &last {
            while pages.get(next) == Some(&BLANK) && send(white, &mut job) {
                next += 1;
            }
        }
    }
    drop(send);
    if let Some(error) = queue_error {
        return Err(PrintWorkflowError::Queue(error));
    }
    if let Err(render) = rendered {
        if let Some(job) = job {
            if let Err(abort) = job.cancel() {
                return Err(PrintWorkflowError::RenderAbortUnconfirmed { render, abort });
            }
        }
        return Err(PrintWorkflowError::Render(render));
    }
    job.ok_or(PrintWorkflowError::NoPages)?.finish().map_err(PrintWorkflowError::Queue)
}

pub(crate) fn subset_pages(approved: Range<u32>, order: PageOrder) -> Result<Vec<u32>, PrintWorkflowError> {
    let first = approved.start;
    ordered_pages(approved, order).map(|pages| pages.into_iter().map(|page| page - first).collect())
}

pub(crate) fn ordered_pages(
    pages: impl IntoIterator<Item = u32>, order: PageOrder,
) -> Result<Vec<u32>, PrintWorkflowError> {
    let mut pages: Vec<_> = pages.into_iter().filter(|index| match order.parity {
        PageParity::All => true,
        PageParity::Odd => index % 2 == 0,
        PageParity::Even => index % 2 == 1,
    }).collect();
    if pages.is_empty() {
        return Err(PrintWorkflowError::NoPages);
    }
    if order.reverse {
        pages.reverse();
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_quarters_enlarge_each_corner_to_a_whole_sheet() {
        // A 4 x 4 page whose blue byte is the pixel's own number.
        let page = crate::print_raster::PrintRasterPage {
            index: 3, width: 4, height: 4, source_width_dips: 4.0, source_height_dips: 4.0, stride: 16,
            bgrx: (0..16u8).flat_map(|pixel| [pixel, 0, 0, 0]).collect(),
        };
        let sheets = super::split_quarters(&page);
        assert_eq!(sheets.len(), super::SPLIT_SHEETS);
        let blue = |sheet: &crate::print_raster::PrintRasterPage, x: usize, y: usize| sheet.bgrx[y * sheet.stride + x * 4];
        for (sheet, (left, top)) in sheets.iter().zip([(0, 0), (2, 0), (0, 2), (2, 2)]) {
            assert_eq!((sheet.index, sheet.width, sheet.height), (3, 4, 4));
            for (x, y) in [(0, 0), (1, 1), (3, 0), (2, 3)] {
                assert_eq!(blue(sheet, x, y), (left + x / 2 + (top + y / 2) * 4) as u8, "{left},{top} at {x},{y}");
            }
        }
    }

    #[test]
    fn booklet_order_folds_and_fills_the_last_sheet_with_blanks() {
        assert_eq!(booklet_order(&[0, 1, 2, 3]), [3, 0, 1, 2]);
        assert_eq!(booklet_order(&[0, 1, 2, 3, 4, 5, 6, 7]), [7, 0, 1, 6, 5, 2, 3, 4]);
        assert_eq!(booklet_order(&[10, 11, 12, 13, 14]), [BLANK, 10, 11, BLANK, BLANK, 12, 13, 14]);
        assert_eq!(booklet_order(&[5]), [BLANK, 5, BLANK, BLANK]);
    }

    #[test]
    #[ignore = "explicitly submits one 소책자 job to Microsoft Print to PDF"]
    fn a_booklet_prints_two_up_with_blank_sides() {
        let directory = PathBuf::from(std::env::var_os("JUEONY_PRINT_EXTRAS_OUTPUT").expect("supply a new, empty directory"));
        let output = directory.join("booklet.pdf");
        assert!(directory.is_absolute() && !output.exists());
        let mut editor = jueony_editor_native::open();
        let document = editor.create_document().unwrap();
        let pdf = editor.pdf_bytes(document, 0..1).unwrap();
        let name = "Microsoft Print to PDF";
        let mode = crate::print_dialog::printer_device_mode(windows::Win32::Foundation::HWND::default(), name, None, false)
            .unwrap().expect("Microsoft Print to PDF is installed");
        let settings = crate::print_dialog::printer_settings(name, mode, 0..1, 1).unwrap();
        let extras = crate::print_extras::PrintExtras { booklet: true, page_total: 1, ..Default::default() };
        let queued = submit_pdf_with(&pdf, settings, "Jueony booklet", NUpMode::Two, booklet_order(&[0]),
            PrintScale::ActualSize, Some(&output), None, &extras).unwrap();
        assert_eq!((queued.pages, queued.sheets), (4, 2));
    }

    #[test]
    #[ignore = "explicitly submits one page split in four to Microsoft Print to PDF"]
    fn a_split_page_prints_on_four_sheets() {
        use crate::print_extras::PrintExtras;
        let directory = PathBuf::from(std::env::var_os("JUEONY_PRINT_EXTRAS_OUTPUT").expect("supply a new, empty directory"));
        assert!(directory.is_absolute() && std::fs::read_dir(&directory).unwrap().next().is_none());
        let output = directory.join("split.pdf");
        let mut editor = jueony_editor_native::open();
        let document = editor.create_document().unwrap();
        let pdf = editor.pdf_bytes(document, 0..1).unwrap();
        let name = "Microsoft Print to PDF";
        let mode = crate::print_dialog::printer_device_mode(windows::Win32::Foundation::HWND::default(), name, None, false)
            .unwrap().expect("Microsoft Print to PDF is installed");
        let settings = crate::print_dialog::printer_settings(name, mode, 0..1, 1).unwrap();
        let extras = PrintExtras { split: true, paper_frame: true, page_total: 1, ..PrintExtras::default() };
        let queued = submit_pdf_with(&pdf, settings, "Jueony split", NUpMode::One, vec![0; super::SPLIT_SHEETS],
            PrintScale::ActualSize, Some(&output), None, &extras).unwrap();
        assert_eq!(queued.pages, 4);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let bytes = loop {
            if let Ok(bytes) = std::fs::read(&output) {
                if bytes.starts_with(b"%PDF-") && bytes.trim_ascii_end().ends_with(b"%%EOF") {
                    break bytes;
                }
            }
            assert!(std::time::Instant::now() < deadline, "the virtual printer did not write its PDF");
            thread::sleep(std::time::Duration::from_millis(50));
        };
        // 편집 용지 표시's frame runs round the whole page, so each sheet shows two of its sides.
        let mut framed = Vec::new();
        crate::print_raster::render_pages(&bytes, 0..4, 48, |page| {
            let dark = |x: usize, y: usize| page.bgrx[y * page.stride + x * 4..][..3].iter().all(|value| *value < 200);
            let (width, height) = (page.width as usize, page.height as usize);
            let column = |x: usize| (0..height).filter(|&y| dark(x, y)).count() > height / 2;
            let row = |y: usize| (0..width).filter(|&x| dark(x, y)).count() > width / 2;
            framed.push(((0..width / 8).any(column), (width * 7 / 8..width).any(column), (0..height / 8).any(row), (height * 7 / 8..height).any(row)));
            ControlFlow::Continue(())
        }).unwrap();
        assert_eq!(framed, vec![(true, false, true, false), (false, true, true, false), (true, false, false, true), (false, true, false, true)]);
    }

    #[test]
    #[ignore = "explicitly submits one page with 인쇄 extras to Microsoft Print to PDF"]
    fn print_extras_reach_the_printed_page() {
        use crate::print_extras::{PrintExtras, Watermark};
        let directory = PathBuf::from(std::env::var_os("JUEONY_PRINT_EXTRAS_OUTPUT").expect("supply a new, empty directory"));
        assert!(directory.is_absolute() && std::fs::read_dir(&directory).unwrap().next().is_none());
        let output = directory.join("extras.pdf");
        let mut editor = jueony_editor_native::open();
        let document = editor.create_document().unwrap();
        let pdf = editor.pdf_bytes(document, 0..1).unwrap();
        let name = "Microsoft Print to PDF";
        let mode = crate::print_dialog::printer_device_mode(windows::Win32::Foundation::HWND::default(), name, None, false)
            .unwrap().expect("Microsoft Print to PDF is installed");
        let settings = crate::print_dialog::printer_settings(name, mode, 0..1, 1).unwrap();
        let extras = PrintExtras {
            footer: Some([String::new(), "- &p / &P -".into(), String::new()]),
            paper_frame: true,
            watermark: Some(Watermark::Text {
                text: "대외비".into(), font: "맑은 고딕".into(), size_pt: 72.0, colour: [220, 0, 0], angle: 45,
                transparency: 0, washed: false, behind: true,
            }),
            page_total: 1,
            ..PrintExtras::default()
        };
        let queued = submit_pdf_with(&pdf, settings, "Jueony print extras", NUpMode::One, vec![0],
            PrintScale::ActualSize, Some(&output), None, &extras).unwrap();
        assert_eq!(queued.pages, 1);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let bytes = loop {
            if let Ok(bytes) = std::fs::read(&output) {
                if bytes.starts_with(b"%PDF-") && bytes.trim_ascii_end().ends_with(b"%%EOF") {
                    break bytes;
                }
            }
            assert!(std::time::Instant::now() < deadline, "the virtual printer did not write its PDF");
            thread::sleep(std::time::Duration::from_millis(50));
        };
        let mut red = 0;
        let mut ink_low = 0;
        crate::print_raster::render_pages(&bytes, 0..1, 96, |page| {
            for (row, line) in page.bgrx.chunks_exact(page.stride).enumerate() {
                for pixel in line.chunks_exact(4) {
                    if pixel[2] > 180 && pixel[1] < 90 && pixel[0] < 90 {
                        red += 1;
                    }
                    if row as u32 > page.height * 9 / 10 && pixel[..3].iter().all(|value| *value < 120) {
                        ink_low += 1;
                    }
                }
            }
            ControlFlow::Continue(())
        }).unwrap();
        assert!(red > 500, "the red 대외비 watermark is printed: {red}");
        assert!(ink_low > 20, "the 꼬리말 and frame are printed near the bottom: {ink_low}");
    }

    #[test]
    fn print_worker_renders_only_relative_offsets_of_the_approved_contiguous_source() {
        let odd_reverse = PageOrder { parity: PageParity::Odd, reverse: true };
        let even_reverse = PageOrder { parity: PageParity::Even, reverse: true };
        assert_eq!(subset_pages(151..156, PageOrder::default()).unwrap(), [0, 1, 2, 3, 4]);
        assert_eq!(subset_pages(151..156, odd_reverse).unwrap(), [3, 1]);
        assert_eq!(subset_pages(151..156, even_reverse).unwrap(), [4, 2, 0]);
        assert_eq!(subset_pages(u32::MAX - 1..u32::MAX, odd_reverse).unwrap(), [0]);
        assert!(matches!(subset_pages(151..152, odd_reverse), Err(PrintWorkflowError::NoPages)));
        assert_eq!(ordered_pages([0, 2, 4], odd_reverse).unwrap(), [4, 2, 0]);
        assert_eq!(ordered_pages([4, 1, 3, 0], even_reverse).unwrap(), [3, 1]);
        assert!(matches!(ordered_pages([0, 2, 4], even_reverse), Err(PrintWorkflowError::NoPages)));
    }
}
