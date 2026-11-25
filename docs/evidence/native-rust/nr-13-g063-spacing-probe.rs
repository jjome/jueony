use rhwp::document_core::DocumentCore;

fn main() {
    for file in std::env::args_os().skip(1) {
        let core = DocumentCore::from_bytes(&std::fs::read(&file).unwrap()).unwrap();
        println!("{file:?}: {} pages", core.page_count());
        for page in 0..core.page_count() {
            println!("page {page}: {}", core.get_page_text_layout_native(page).unwrap());
            println!("objects {page}: {}", core.get_page_control_layout_native(page).unwrap());
        }
    }
}
