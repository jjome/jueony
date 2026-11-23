use jueony_editor_native::{
    CellParagraph, CellSearchLocation, CellTextRange, DocumentError, DocumentFormat,
    DocumentSourceLocation, ReplaceCellText, open,
};
use std::{fs, path::PathBuf};

fn main() {
    let [fixture, output]: [PathBuf; 2] = std::env::args_os().skip(1).map(PathBuf::from)
        .collect::<Vec<_>>().try_into().expect("Usage: checkpoint_cell_find <fixture> <new-directory>");
    fs::create_dir(&output).unwrap();
    let output = output.canonicalize().unwrap();
    let original_fixture = fs::read(&fixture).unwrap();
    let mut editor = open();
    let source = editor.open_document(&original_fixture).unwrap();
    let cell = editor.source_locations(source).unwrap().find_map(|location| match location {
        DocumentSourceLocation::Cell(cell @ CellParagraph { column: 2, .. }) => Some(cell),
        _ => None,
    }).expect("Expected a direct cell next to the nested table");
    let authored = editor.replace_cell_text(ReplaceCellText {
        version: source,
        range: CellTextRange { paragraph: cell, bytes: 0..0 },
        replacement: "직접한📝",
    }).unwrap().version;
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let source = output.join(format!("search-source.{extension}"));
        let original = editor.encode_document(authored, format).unwrap();
        fs::write(&source, &original).unwrap();
        let version = editor.open_file(source.clone()).unwrap();
        let direct = editor.find_cell_text(version, "직접한📝").unwrap();
        assert_eq!(direct.matches.len(), 1);
        let nested = editor.find_nested_cell_text(version, "한📝").unwrap();
        let found = nested.matches.into_iter().find(|candidate| {
            editor.nested_cell_text(version, candidate.address()) == Ok("한📝한")
        }).expect("Expected the first synthetic nested cell");
        let location = found.address().clone();
        let prior = editor.nested_cell_text(version, &location).unwrap();
        assert_eq!(prior, "한📝한");
        assert_eq!(found.bytes(), 0.."한📝".len());
        assert!(!editor.cell_search_fragments(version, CellSearchLocation::Nested(&location),
            found.bytes()).unwrap().is_empty());
        let replaced = editor.replace_nested_cell_match(found.clone(), "한📝", "가🙂").unwrap();
        assert_eq!(replaced.replaced, 1);
        assert_eq!(editor.nested_cell_text(replaced.version, &location), Ok("가🙂한"));
        assert_eq!(editor.find_cell_text(replaced.version, "직접한📝").unwrap().matches.len(), 1);
        assert_eq!(editor.replace_nested_cell_match(found, "한📝", "금지"),
            Err(DocumentError::StaleVersion));
        let undo = editor.undo(replaced.version).unwrap();
        assert_eq!(editor.nested_cell_text(undo, &location), Ok("한📝한"));
        let redo = editor.redo(undo).unwrap();
        let target = output.join(format!("search-edited.{extension}"));
        editor.save_new_file(redo, target.clone()).unwrap();
        let reopened = editor.open_file(target).unwrap();
        assert_eq!(editor.nested_cell_text(reopened, &location), Ok("가🙂한"));
        assert_eq!(fs::read(source).unwrap(), original);
        println!("{extension}: scoped direct/nested results, UTF-8 range, highlight, stale rejection, undo/redo, source bytes");
    }
    assert_eq!(fs::read(fixture).unwrap(), original_fixture);
}
