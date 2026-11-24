use std::{env, fs, path::Path, time::Instant};

use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open};

const TITLE: &str = "Windows 대형 문서 반응 측정 첫 쪽";
const TAIL: &str = "후반쪽조판측정기준";
const TEXT: &str = "이 합성 문서는 화면에 표시되는 한글과 줄 바꿈, 문단 사이 간격을 반복해서 측정합니다. ";

fn write(editor: &mut Jueony, version: DocumentVersion, range: TextRange, text: &str) -> DocumentVersion {
    editor.replace_text(ReplaceText { version, range, replacement: text }).unwrap()
}

fn fixtures(out: &Path) -> [Vec<u8>; 2] {
    let mut editor = open();
    let mut version = editor.create_document().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    version = write(&mut editor, version, TextRange { paragraph: first, bytes: 0..0 }, TITLE);
    let mut at = TextPosition { paragraph: first, byte: TITLE.len() };
    for index in 1..=140 {
        let split = editor.split_paragraph(version, at).unwrap();
        let mut state = index as u32 + 0x939a4;
        let varied: String = (0..42 * TEXT.chars().count()).map(|offset| {
            if offset % 7 == 6 { return ' '; }
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            char::from_u32(0xac00 + (state >> 12) % 11172).unwrap()
        }).collect();
        let text = format!("{index:04} {varied}");
        version = write(&mut editor, split.version, TextRange { paragraph: split.caret.paragraph, bytes: 0..0 }, &text);
        at = TextPosition { paragraph: split.caret.paragraph, byte: text.len() };
        if editor.page_layout(version, 0..0).unwrap().total_pages >= 73 { break; }
    }
    let split = editor.split_paragraph(version, at).unwrap();
    version = write(&mut editor, split.version, TextRange { paragraph: split.caret.paragraph, bytes: 0..0 }, TAIL);
    [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)].map(|(label, format)| {
        let bytes = editor.encode_document(version, format).unwrap();
        fs::write(out.join(format!("synthetic.{label}")), &bytes).unwrap();
        bytes
    })
}

fn main() {
    let scratch = env::args_os().nth(1).expect("new output directory");
    let scratch = Path::new(&scratch);
    fs::create_dir(scratch).unwrap();
    let inputs = fixtures(scratch);
    for ((label, format), input) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)].into_iter().zip(inputs) {
        let mut editor = open();
        let v = editor.open_document(&input).unwrap();
        assert_eq!(editor.page_layout(v, 0..0).unwrap().total_pages, 73);
        let paragraph = Paragraph { section: 0, index: 33 };
        let original = editor.paragraph(v, paragraph).unwrap().to_owned();
        let edges: Vec<_> = original.char_indices().map(|(i, _)| i).chain([original.len()]).collect();
        let page_at = |byte| editor.caret_rect(v, TextPosition { paragraph, byte }).unwrap().page_index;
        let split = edges.partition_point(|&byte| page_at(byte) <= 36);
        let range = edges[split - 8]..edges[split + 8];
        assert_eq!((page_at(range.start), page_at(range.end)), (36, 37));
        let mut edited = original.clone();
        edited.replace_range(range.clone(), "검");
        let caret = TextPosition { paragraph, byte: range.start + "검".len() };
        let mut expected = [None, None, None];
        let mut timings: [[Vec<f64>; 3]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
        for (round, reuse) in [false, true, true, false].into_iter().cycle().take(24).enumerate() {
            let mut editor = open();
            let loaded = editor.open_document(&input).unwrap();
            let mut version = write(&mut editor, loaded, TextRange { paragraph, bytes: range.clone() }, "검");
            for stage in 0..3 {
                if stage == 1 { version = editor.undo(version).unwrap(); }
                if stage == 2 { version = editor.redo(version).unwrap(); }
                let body = if stage == 1 { &original } else { &edited };
                assert_eq!(editor.paragraph(version, paragraph).unwrap(), body);
                let started = Instant::now();
                let (rect, page) = editor.page_after_caret(version, caret, if reuse { 36 } else { 37 }).unwrap();
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                let rect = rect.unwrap();
                assert_eq!((rect.page_index, page.total_pages), (36, 73));
                let saved = editor.encode_document(version, format).unwrap();
                let fingerprint = (rect.x, rect.y, rect.height, page, saved);
                if let Some(fixed) = &expected[stage] {
                    assert_eq!(&fingerprint, fixed);
                } else {
                    let mut reopened = open();
                    let saved_version = reopened.open_document(&fingerprint.4).unwrap();
                    assert_eq!(reopened.page_layout(saved_version, 0..0).unwrap().total_pages, 73);
                    assert_eq!(reopened.paragraph(saved_version, paragraph).unwrap(), body);
                    expected[stage] = Some(fingerprint);
                }
                if round >= 4 { timings[usize::from(reuse)][stage].push(elapsed); }
            }
        }
        assert_eq!(expected[0], expected[2]);
        assert_eq!(fs::read(scratch.join(format!("synthetic.{label}"))).unwrap(), input);
        for (mode, conditions) in timings.iter_mut().enumerate() {
            for (stage, times) in conditions.iter_mut().enumerate() {
                times.sort_by(f64::total_cmp);
                assert_eq!(times.len(), 10);
                println!("{label} reuse={} stage={stage} samples=10 p50_ms={:.3} p95_ms={:.3}",
                    mode == 1, (times[4] + times[5]) / 2.0, times[9]);
            }
        }
        println!("{label} original_unchanged=true saved_reopened=true page_and_coordinates_equal=true");
    }
}
