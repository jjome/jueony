fn main() {
    let out = env::args_os().nth(1).expect("new output directory");
    let out = Path::new(&out);
    fs::create_dir(out).unwrap();
    for ((label, format), input) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)].into_iter().zip(fixtures(out)) {
        let mut editor = open();
        let version = editor.open_document(&input).unwrap();
        assert_eq!(editor.page_layout(version, 0..0).unwrap().total_pages, 73);
        let cached = editor.find_body_text(version, TITLE).unwrap();
        assert_eq!(cached.version, version);
        assert_eq!(cached.ranges.len(), 1);
        assert!(!cached.has_more);
        let original = editor.encode_document(version, format).unwrap();
        for forward in [true, false] {
            let mut timings = [Vec::new(), Vec::new(), Vec::new()];
            for (round, use_cache) in [false, true, true, false].into_iter().cycle().take(44).enumerate() {
                let started = Instant::now();
                let fresh;
                let hits = if use_cache { &cached } else {
                    fresh = editor.find_body_text(version, TITLE).unwrap();
                    &fresh
                };
                let search = started.elapsed().as_secs_f64() * 1000.0;
                let range = &hits.ranges[0];
                assert_eq!(range, &cached.ranges[0]);
                let selected = if forward { [range.bytes.end, range.bytes.start] } else { [range.bytes.start, range.bytes.end] };
                let geometry_start = Instant::now();
                let rect = selected.map(|byte| editor.caret_rect(version, TextPosition { paragraph: range.paragraph, byte }).unwrap());
                let geometry = geometry_start.elapsed().as_secs_f64() * 1000.0;
                assert!(rect.iter().all(|r| r.page_index == 0 && r.x.is_finite() && r.y.is_finite()));
                if round >= 4 {
                    timings[usize::from(use_cache)].push(search);
                    timings[2].push(geometry);
                }
            }
            for (phase, mut values) in ["search", "borrow", "caret_pair"].into_iter().zip(timings) {
                values.sort_by(f64::total_cmp);
                let n = values.len();
                println!("{label} forward={forward} {phase} n={n} p50_ms={:.6} p95_ms={:.6}",
                    (values[n / 2 - 1] + values[n / 2]) / 2.0, values[(n * 95).div_ceil(100) - 1]);
            }
        }
        assert_eq!(editor.encode_document(version, format).unwrap(), original);
        let changed = write(&mut editor, version, cached.ranges[0].clone(), "바뀐 검색 문구");
        let after = editor.find_body_text(changed, TITLE).unwrap();
        assert_ne!(after.version, cached.version);
        assert!(after.ranges.is_empty());
        assert!(editor.find_body_text(version, TITLE).is_err());
        let saved = editor.encode_document(changed, format).unwrap();
        let mut reopened = open();
        let reopened_version = reopened.open_document(&saved).unwrap();
        assert!(reopened.find_body_text(reopened_version, TITLE).unwrap().ranges.is_empty());
        assert_eq!(reopened.find_body_text(reopened_version, "바뀐 검색 문구").unwrap().ranges.len(), 1);
        assert_eq!(fs::read(out.join(format!("synthetic.{label}"))).unwrap(), input);
        println!("{label} edit_invalidated=true saved_reopened=true source_unchanged=true");
    }
}
