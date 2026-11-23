use crate::n_up::NUpMode;
use crate::print_dialog::{PrintDialogError, PrintSettings};
use crate::print_raster::{PrintRasterError, render_pages};
use crate::print_sink::{GdiPrintJob, PrintScale, PrintSinkError, QueuedPrintJob};
use std::fmt;
use std::io;
use std::ops::{ControlFlow, Range};
use std::thread::{self, JoinHandle};

const RASTER_DPI: u32 = 300;

#[derive(Debug)]
pub(crate) enum PrintWorkflowError {
    Device(PrintDialogError),
    Render(PrintRasterError),
    Queue(PrintSinkError),
    RenderAbortUnconfirmed { render: PrintRasterError, abort: PrintSinkError },
    NoPages,
}

impl fmt::Display for PrintWorkflowError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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

/// Uses an owned subset PDF, whose first page is the first selected document page.
pub(crate) fn start_print(
    pdf: Vec<u8>,
    settings: PrintSettings,
    name: String,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    start_print_with_layout(pdf, settings, name, NUpMode::One)
}

/// Sends the approved source subset using the selected application-side placement.
pub(crate) fn start_print_with_layout(
    pdf: Vec<u8>,
    settings: PrintSettings,
    name: String,
    mode: NUpMode,
) -> io::Result<JoinHandle<Result<QueuedPrintJob, PrintWorkflowError>>> {
    thread::Builder::new().name("jueony-print".into())
        .spawn(move || submit_pdf(&pdf, settings, &name, mode))
}

fn submit_pdf(
    pdf: &[u8],
    settings: PrintSettings,
    name: &str,
    mode: NUpMode,
) -> Result<QueuedPrintJob, PrintWorkflowError> {
    let pages = subset_pages(settings.pages())?;
    // The settings cross the boundary as owned values. Only this worker opens and uses the HDC.
    let device = match mode {
        NUpMode::One => settings.open_dc(),
        NUpMode::Two | NUpMode::Four => settings.open_dc_for_composed_sheets(),
    }.map_err(PrintWorkflowError::Device)?;
    let mut job = None;
    let mut queue_error = None;
    let rendered = render_pages(pdf, pages.clone(), RASTER_DPI, |page| {
        if job.is_none() {
            // `device` outlives the job and is used exclusively on this worker thread.
            let started = unsafe {
                match mode {
                    NUpMode::One => GdiPrintJob::begin(device.handle(), name, PrintScale::ActualSize, pages.clone()),
                    NUpMode::Two | NUpMode::Four => GdiPrintJob::begin_with_layout(
                        device.handle(), name, PrintScale::ActualSize, pages.clone(), mode,
                    ),
                }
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

fn subset_pages(approved: Range<u32>) -> Result<Range<u32>, PrintWorkflowError> {
    if approved.is_empty() {
        return Err(PrintWorkflowError::NoPages);
    }
    Ok(0..approved.end - approved.start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_worker_renders_only_relative_offsets_of_the_approved_contiguous_source() {
        assert_eq!(subset_pages(0..1).unwrap(), 0..1);
        assert_eq!(subset_pages(151..156).unwrap(), 0..5);
        assert_eq!(subset_pages(u32::MAX - 1..u32::MAX).unwrap(), 0..1);
        assert!(matches!(subset_pages(6..6), Err(PrintWorkflowError::NoPages)));
    }
}
