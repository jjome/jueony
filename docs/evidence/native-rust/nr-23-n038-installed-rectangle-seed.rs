use std::{fs, path::PathBuf};
use jueony_editor_native::{DocumentFormat, PageLength, RectangleAxis, open};
use jueony_editor_native::macro_replay::RectangleResizeProposal;
use jueony_editor_native::macro_store::MacroStore;
use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};

fn main() {
    let out = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir(&out).unwrap();
    let workspaces = out.join("Workspaces");
    let macros = out.join("MacroDefinitions");
    fs::create_dir(&workspaces).unwrap();
    fs::create_dir(&macros).unwrap();
    let mut workspace = WorkspaceStore::open(&workspaces).unwrap();
    let WorkspaceChange::WorkspaceCreated(id) = workspace.apply(
        WorkspaceCommand::CreateWorkspace { name: "합성 사각형 업무" },
    ).unwrap() else { panic!("workspace") };
    let store = MacroStore::open(&macros).unwrap();
    let mut editor = open();
    let seed = editor.open_document(include_bytes!("../../../apps/editor-native/tests/fixtures/basic-rectangle.hwpx")).unwrap();
    for (ext, format, axis) in [
        ("hwp", DocumentFormat::Hwp, RectangleAxis::Width),
        ("hwpx", DocumentFormat::Hwpx, RectangleAxis::Height),
    ] {
        let bytes = editor.encode_document(seed, format).unwrap();
        let version = editor.open_document(&bytes).unwrap();
        let owner = editor.page_layout(version, 0..1).unwrap().pages[0].basic_rectangle.unwrap().owner;
        let selected = editor.rectangle_selection(version, 0, owner).unwrap();
        let before = match axis { RectangleAxis::Width => selected.size().0, RectangleAxis::Height => selected.size().1 };
        let name = format!("fixture-{ext}");
        store.save(id, &name, "before", "after").unwrap();
        RectangleResizeProposal::preview(&editor, selected, format, axis, PageLength(before.0 + 300))
            .unwrap().approve().record(&mut editor, selected, |recipe| store.save_recording(id, &name, recipe))
            .unwrap().unwrap();
        fs::write(out.join(format!("source.{ext}")), bytes).unwrap();
    }
}
