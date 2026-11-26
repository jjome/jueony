#![cfg(windows)]

use std::{collections::BTreeMap, fs, path::Path};
use jueony_editor_native::{
    DocumentError, DocumentFormat, Paragraph, ReplaceText, TextRange, open,
    macro_recipe::{BodyReplacementRecipe, MacroRecipeError},
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
};

#[test]
fn workspace_body_edit_undo_and_approved_macro_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let a = scratch.path().join("a");
    let b = scratch.path().join("b");
    let outside = scratch.path().join("outside");
    for path in [&profile, &a, &b, &outside] { fs::create_dir(path).unwrap(); }
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(id_a) = store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap()
        else { panic!("expected workspace A") };
    store.set_work_root(id_a, Some(&a)).unwrap();
    let WorkspaceChange::WorkspaceCreated(id_b) = store.apply(WorkspaceCommand::CreateWorkspace { name: "B" }).unwrap()
        else { panic!("expected workspace B") };
    store.set_work_root(id_b, Some(&b)).unwrap();
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: id_b }).unwrap();
    assert_eq!(store.state().active_workspace(), Some(id_b));
    let root_a = store.state().workspace(id_a).unwrap().work_root().unwrap();
    let locks = WorkspaceMutations::for_workspace(root_a, &profile, id_a).unwrap();
    let root_path = FolderRelativePath::root();
    let paragraph = Paragraph { section: 0, index: 0 };
    let recipe = BodyReplacementRecipe::new("이전", "바뀜").unwrap();

    for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let mut author = open();
        let blank = author.create_document().unwrap();
        let seeded = author.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "이전 본문",
        }).unwrap();
        let original = author.encode_document(seeded, format).unwrap();
        let open_bound = |folder: &Path| {
            let source = folder.join(format!("input.{ext}"));
            fs::write(&source, &original).unwrap();
            let mut editor = open();
            let version = editor.open_file(source.clone()).unwrap();
            editor.bind_workspace_edit_policy(version, Some(profile.clone()), source.clone());
            (editor, version, source)
        };
        let (mut editor, initial, source) = open_bound(&a);
        let direct = |version| ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "X",
        };
        let modified = editor.replace_text(direct(initial)).unwrap();
        let proposal = recipe.preview(&editor, modified, &BTreeMap::new()).unwrap();
        locks.protect_directory(&root_path, true).unwrap();
        let unrelated = outside.join(format!("other.{ext}"));
        fs::write(&unrelated, &original).unwrap();
        editor.bind_workspace_edit_policy(initial, Some(profile.clone()), unrelated);
        assert_eq!(editor.replace_text(direct(modified)), Err(DocumentError::ProtectedDocument));
        assert_eq!(editor.undo(modified), Err(DocumentError::ProtectedDocument));
        assert_eq!(proposal.approve().apply(&mut editor, modified),
            Err(MacroRecipeError::Document(DocumentError::ProtectedDocument)));
        assert_eq!(editor.paragraph(modified, paragraph), Ok("X이전 본문"));
        assert_eq!(fs::read(&source).unwrap(), original);

        for folder in [&b, &outside] {
            let (mut ordinary, version, _) = open_bound(folder);
            let edited = ordinary.replace_text(direct(version)).unwrap();
            assert_eq!(ordinary.paragraph(edited, paragraph), Ok("X이전 본문"));
            let undone = ordinary.undo(edited).unwrap();
            assert_eq!(ordinary.paragraph(undone, paragraph), Ok("이전 본문"));
        }
        locks.protect_directory(&root_path, false).unwrap();
        let undone = editor.undo(modified).unwrap();
        assert_eq!(editor.paragraph(undone, paragraph), Ok("이전 본문"));
        let approved = recipe.preview(&editor, undone, &BTreeMap::new()).unwrap().approve();
        let applied = approved.apply(&mut editor, undone).unwrap();
        assert_eq!(applied.replaced, 1);
        assert_eq!(editor.paragraph(applied.version, paragraph), Ok("바뀜 본문"));
        assert_eq!(fs::read(source).unwrap(), original);
        println!("{ext}: guarded edit, undo, late macro rejection, normal and external files verified");
    }
}
