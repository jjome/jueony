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
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    thread::Builder::new().name("jueony-print".into())
        .spawn(move || {
            let pages = subset_pages(settings.pages(), order)?;
            submit_pdf(&pdf, settings, &name, mode, pages, scale, None, None)
        })
}

pub(crate) fn start_print_preview(
    pdf: std::sync::Arc<Vec<u8>>, settings: PrintSettings, layout: ApprovedPreviewLayout, name: String,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    start_preview_output(pdf, settings, name, Some(layout), None)
}

#[cfg(test)]
pub(crate) fn start_virtual_preview_output_for_test(
    pdf: std::sync::Arc<Vec<u8>>, settings: PrintSettings, layout: ApprovedPreviewLayout, name: String, output: PathBuf,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    if settings.device_name_for_test() != "Microsoft Print to PDF" || !output.is_absolute() || output.exists() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "test requires Microsoft Print to PDF and a new absolute output path"));
    }
    start_preview_output(pdf, settings, name, Some(layout), Some(output))
}

fn start_preview_output(
    pdf: std::sync::Arc<Vec<u8>>, settings: PrintSettings, name: String, layout: Option<ApprovedPreviewLayout>, output: Option<PathBuf>,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    thread::Builder::new().name("jueony-print-preview-output".into()).spawn(move || {
        let pages = settings.pages();
        if let Some(layout) = layout {
            if let Some((sheet_pdf, stock)) = layout.compose_selected_sheets(&pdf, pages.clone())
                .map_err(PrintWorkflowError::PreviewLayout)?
            {
                let relative = (0..pages.end - pages.start).collect();
                return submit_pdf(&sheet_pdf, settings, &name, NUpMode::One, relative,
                    PrintScale::ActualSize, output.as_deref(), Some(stock));
            }
        }
        submit_pdf(&pdf, settings, &name, NUpMode::One, pages.collect(),
            PrintScale::ActualSize, output.as_deref(), None)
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
    let mut job = None;
    let mut queue_error = None;
    let rendered = render_page_sequence(pdf, pages.iter().copied(), RASTER_DPI, |page| {
        if job.is_none() {
            // `device` outlives the job and is used exclusively on this worker thread.
            let started = unsafe {
                GdiPrintJob::begin_sequence(
                    device.handle(), name, scale, pages.clone(), mode, output,
                )
            };
            match started {
                Ok(started) => job = Some(started),
                Err(error) => {
                    queue_error = Some(error);
                    return ControlFlow::Break(());
                }
            }
        }
        if let Some(job) = &mut job {
            if let Err(error) = job.push_page(&page) {
                queue_error = Some(error);
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    });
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
