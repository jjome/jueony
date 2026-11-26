use rhwp_wrap::{
    new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError,
    NewDocument, PageRange, TextPosition, TextRange,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

struct CountingAllocator;

static COUNT: AtomicBool = AtomicBool::new(false);
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() && COUNT.load(Relaxed) {
            ALLOCATED.fetch_add(layout.size(), Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let pointer = unsafe { System.realloc(pointer, layout, size) };
        if !pointer.is_null() && COUNT.load(Relaxed) {
            ALLOCATED.fetch_add(size, Relaxed);
        }
        pointer
    }
}

fn measure<T>(edit: impl FnOnce() -> T) -> (T, usize, u128) {
    ALLOCATED.store(0, Relaxed);
    let start = Instant::now();
    COUNT.store(true, Relaxed);
    let result = edit();
    COUNT.store(false, Relaxed);
    (result, ALLOCATED.load(Relaxed), start.elapsed().as_micros())
}

fn compare(input: &[u8], format: DocumentFormat, pages: u32, label: &str, replace: bool) {
    let mut baseline = open_document(input).unwrap();
    let mut candidate = open_document(input).unwrap();
    assert_eq!(candidate.view_page_count(), pages);
    let paragraphs: Vec<_> = candidate.editable_body_paragraphs().filter(|entry| !entry.text.is_empty()).collect();
    let middle = &paragraphs[paragraphs.len() / 2];
    let paragraph = middle.paragraph;
    let (offset, character) = middle.text.char_indices().nth(middle.text.chars().count() / 2).unwrap();
    let range = TextRange { paragraph, bytes: offset..offset + if replace { character.len_utf8() } else { 0 } };
    let replacement = "한🙂";
    let original = middle.text.to_owned();
    let mut expected = original.clone();
    expected.replace_range(range.bytes.clone(), replacement);
    let (prior, old_alloc, old_us) = measure(|| {
        let undo = baseline.checkpoint().unwrap();
        baseline.apply(DocumentEdit::ReplaceText { range: range.clone(), replacement }).unwrap();
        undo
    });
    let ((edit, undo), new_alloc, new_us) = measure(|| {
        candidate.replace_body_text_recorded(range, replacement).unwrap()
    });
    assert!(new_alloc < old_alloc, "{format:?}: candidate={new_alloc} baseline={old_alloc}");
    let caret = edit.insertion_end.unwrap();
    let rect = candidate.caret_rect(caret).unwrap();
    assert_eq!(baseline.caret_rect(caret).unwrap(), rect);
    let visible = PageRange(rect.page_index..rect.page_index + 1);
    let edited_layout = baseline.layout(visible.clone()).unwrap();
    assert_eq!(candidate.layout(visible.clone()).unwrap(), edited_layout);
    assert_eq!(candidate.paragraph_text(paragraph).unwrap(), expected);
    let baseline_bytes = baseline.encode(format).unwrap();
    let saved = candidate.encode(format).unwrap();
    assert_eq!(saved.len(), baseline_bytes.len());
    let reopened = open_document(&saved).unwrap();
    assert_eq!(reopened.paragraph_text(paragraph).unwrap(), expected);
    let redo = candidate.checkpoint().unwrap();
    baseline.restore_checkpoint(&prior).unwrap();
    candidate.restore_checkpoint(&undo).unwrap();
    assert_eq!(candidate.paragraph_text(paragraph).unwrap(), original);
    assert_eq!(candidate.layout(visible.clone()).unwrap(), baseline.layout(visible.clone()).unwrap());
    candidate.restore_checkpoint(&redo).unwrap();
    assert_eq!(candidate.layout(visible).unwrap(), edited_layout);
    assert_eq!(candidate.paragraph_text(paragraph).unwrap(), expected);
    let invalid = TextRange { paragraph, bytes: usize::MAX..usize::MAX };
    assert!(matches!(candidate.replace_body_text_recorded(invalid, "오류"), Err(EditDocumentError::InvalidRange)));
    assert_eq!(candidate.paragraph_text(paragraph).unwrap(), expected);
    println!(
        "{label} {format:?} pages={pages} edit_page={} replace={replace} alloc_bytes={old_alloc}->{new_alloc} elapsed_us={old_us}->{new_us} saved_bytes={} raw_equal={}",
        rect.page_index + 1, saved.len(), saved == baseline_bytes,
    );
}

#[test]
fn recorded_body_edit_reuses_one_snapshot_and_preserves_undo() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
    document.paste_body(start, start, &["첫째 문단", "한A🙂글 비교", "셋째 문단"]).unwrap();
    for (format, variable) in [(DocumentFormat::Hwp, "JUEONY_SNAPSHOT_SYNTHETIC_HWP"), (DocumentFormat::Hwpx, "JUEONY_SNAPSHOT_SYNTHETIC_HWPX")] {
        compare(&document.encode(format).unwrap(), format, 1, "control", false);
        if let Some(path) = std::env::var_os(variable) {
            compare(&std::fs::read(path).unwrap(), format, 73, "long", true);
        }
    }
}
