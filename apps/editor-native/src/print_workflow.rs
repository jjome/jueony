use crate::print_dialog::{PrintDialogError, PrintSettings};
use crate::print_raster::{PrintRasterError, render_pages};
use crate::print_sink::{GdiPrintJob, PrintScale, PrintSinkError, QueuedPrintJob};
use std::fmt;
use std::io;
use std::ops::ControlFlow;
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
    thread::Builder::new().name("jueony-print".into())
        .spawn(move || submit_pdf(&pdf, settings, &name))
}

fn submit_pdf(
    pdf: &[u8],
    settings: PrintSettings,
    name: &str,
) -> Result<QueuedPrintJob, PrintWorkflowError> {
    let requested = settings.pages();
    let pages = 0..requested.end.saturating_sub(requested.start);
    if pages.is_empty() {
        return Err(PrintWorkflowError::NoPages);
    }
    // The settings cross the boundary as owned values. Only this worker opens and uses the HDC.
    let device = settings.open_dc().map_err(PrintWorkflowError::Device)?;
    let mut job = None;
    let mut queue_error = None;
    let rendered = render_pages(pdf, pages.clone(), RASTER_DPI, |page| {
        if job.is_none() {
            // `device` outlives the job and is used exclusively on this worker thread.
            match unsafe { GdiPrintJob::begin(device.handle(), name, PrintScale::ActualSize, pages.clone()) } {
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
