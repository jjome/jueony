fn main() {
    let root = env::args_os().nth(1).expect("new output directory");
    let root = Path::new(&root);
    fs::create_dir(root).unwrap();
    for (index, pages) in [73, 4, 4, 73].into_iter().enumerate() {
        let scratch = root.join(format!("case-{index}"));
        fs::create_dir(&scratch).unwrap();
        let inputs = fixtures(&scratch, pages);
        for (label, original) in ["hwp", "hwpx"].into_iter().zip(inputs) {
            let file = scratch.join(format!("synthetic.{label}"));
            let mut phases: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::new());
            for trial in 0..6 {
                let mut editor = open();
                let start = Instant::now();
                let bytes = fs::read(&file).unwrap();
                let read = start.elapsed();
                let start = Instant::now();
                let version = editor.open_document(&bytes).unwrap();
                let parse = start.elapsed();
                let start = Instant::now();
                let page = editor.page_layout(version, 0..1).unwrap();
                let first = start.elapsed();
                let start = Instant::now();
                let second = editor.page_layout(version, 1..2).unwrap();
                let second_time = start.elapsed();
                assert_eq!(page.total_pages, pages);
                assert_eq!(second.total_pages, pages);
                assert_eq!((page.pages[0].index, second.pages[0].index), (0, 1));
                assert_eq!(bytes, original);
                if trial == 0 { continue; }
                for (samples, elapsed) in phases.iter_mut().zip([read, parse, first, second_time]) {
                    samples.push(elapsed.as_secs_f64() * 1000.0);
                }
            }
            for (phase, mut samples) in ["file_read", "parse_and_register", "first_page", "second_page"].into_iter().zip(phases) {
                samples.sort_by(f64::total_cmp);
                println!("case={} pages={pages} {label} {phase} p50_ms={:.3} p95_ms={:.3}", index + 1, samples[2], samples[4]);
            }
        }
    }
}
