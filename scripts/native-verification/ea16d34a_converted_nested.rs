use jueony_editor_native::{
    open, Paragraph,
    view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, CellViewResolver, NestedTableOwner},
};
use std::{fs, path::PathBuf};

fn main() {
    let directory = PathBuf::from(std::env::args_os().nth(1).expect("Expected the CLI output directory"));
    let mut editor = open();
    let first = CellCoordinate { row: 0, column: 0 };
    let last = CellCoordinate { row: 1, column: 1 };
    for name in ["nested-hwp.hwpx", "nested-hwpx.hwp"] {
        let path = directory.join(name).canonicalize().unwrap();
        let original = fs::read(&path).unwrap();
        let version = editor.open_file(path.clone()).unwrap();
        let root = (0..8).find_map(|index| {
            editor.tables(version, Paragraph { section: 0, index }).ok()?.into_iter().next()
        }).expect("Expected the outer table");
        let table = CellTablePath::new(root, &[
            NestedTableOwner { cell: CellCoordinate { row: 0, column: 1 }, paragraph: 0, control: 0 },
            NestedTableOwner { cell: CellCoordinate { row: 1, column: 0 }, paragraph: 0, control: 0 },
        ]).unwrap();
        let resolver = editor.cell_view_resolver(version).unwrap();
        let text = resolver.cell_paragraph(&table, first, 0).unwrap();
        assert_eq!(text, "중첩 셀🙂");
        let ending = CellViewLocation::Caret { cell: first, paragraph: 0, byte: text.len() as u32 };
        let caret = resolver.caret(&table, ending).expect("Expected visible geometry after the emoji");
        assert_eq!(caret.page_index, 0);
        let (page, bounds) = resolver.block(&table, last, first).unwrap();
        assert_eq!((page, bounds.len()), (0, 4));
        assert_eq!(fs::read(path).unwrap(), original);
        println!("{name}: depth-two emoji, end caret and four cells; target bytes preserved");
    }
}
