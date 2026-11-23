use jueony_editor_native::{DocumentError, Paragraph, ReplaceText, TextRange, open};
use std::hint::black_box;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const WARMUP: usize = 3;
const TRIALS: usize = 30;

struct Trial {
    blank_first_page: Duration,
    open_first_page: Duration,
    edit_first_page: Duration,
    next_page: Duration,
}

fn measure(input: &Path) -> Result<(u32, Trial), String> {
    let start = Instant::now();
    let mut editor = open();
    let blank = editor.create_document().map_err(engine_error)?;
    black_box(editor.page_layout(blank, 0..1).map_err(engine_error)?);
    let blank_first_page = start.elapsed();
    editor.close_document(blank).map_err(engine_error)?;

    let start = Instant::now();
    let source = editor.open_file(input.to_owned()).map_err(|error| format!("open input ({error:?})"))?;
    let layout = editor.page_layout(source, 0..1).map_err(engine_error)?;
    let pages = black_box(layout).total_pages;
    let open_first_page = start.elapsed();
    if pages < 2 {
        return Err("Use a document with at least two pages and a plain first body paragraph.".into());
    }

    let start = Instant::now();
    let edited = editor.replace_text(ReplaceText {
        version: source,
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "검",
    }).map_err(engine_error)?;
    black_box(editor.page_layout(edited, 0..1).map_err(engine_error)?);
    let edit_first_page = start.elapsed();

    let start = Instant::now();
    black_box(editor.page_layout(edited, 1..2).map_err(engine_error)?);
    let next_page = start.elapsed();
    Ok((pages, Trial { blank_first_page, open_first_page, edit_first_page, next_page }))
}

fn engine_error(error: DocumentError) -> String {
    format!("measure document ({error:?})")
}

fn run(input: &Path) -> Result<(), String> {
    let input = input.canonicalize().map_err(|error| format!("resolve input ({error})"))?;
    let metadata = input.metadata().map_err(|error| format!("inspect input ({error})"))?;
    for _ in 0..WARMUP {
        measure(&input)?;
    }
    let mut trials = Vec::with_capacity(TRIALS);
    let mut pages = 0;
    for _ in 0..TRIALS {
        let (count, trial) = measure(&input)?;
        pages = count;
        trials.push(trial);
    }
    let format = input.extension().and_then(|extension| extension.to_str()).unwrap_or("unknown");
    println!("format={format} pages={pages} bytes={} warmup={WARMUP} trials={TRIALS}", metadata.len());
    println!("metric,min_ms,p50_ms,p95_ms,max_ms");
    report("blank_first_page", &trials, |trial| trial.blank_first_page);
    report("open_first_page", &trials, |trial| trial.open_first_page);
    report("edit_first_page", &trials, |trial| trial.edit_first_page);
    report("next_page", &trials, |trial| trial.next_page);
    Ok(())
}

fn report(name: &str, trials: &[Trial], metric: fn(&Trial) -> Duration) {
    let mut values: Vec<_> = trials.iter().map(metric).collect();
    values.sort_unstable();
    let rank = |percent: usize| values[(values.len() * percent).div_ceil(100) - 1];
    let millis = |time: Duration| time.as_secs_f64() * 1000.0;
    println!("{name},{:.3},{:.3},{:.3},{:.3}",
        millis(values[0]), millis(rank(50)), millis(rank(95)), millis(rank(100)));
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let Some(input) = arguments.next().filter(|_| arguments.next().is_none()) else {
        eprintln!("Usage: editor_baseline <two-page-or-larger-hwp-or-hwpx>");
        return ExitCode::FAILURE;
    };
    match run(Path::new(&input)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
