//! N013: public editor API for institution styles in a never-saved document.

use super::Jueony;
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Jueony {
    /// Adds the reviewed institution styles to a document that has never been saved.
    /// The import must hold for both save formats before the live document takes it,
    /// so the first save may choose either HWP or HWPX. A bound document is refused;
    /// it uses `import_reviewed_gallery_styles` against its own format.
    #[cfg(windows)]
    pub fn import_reviewed_gallery_styles_before_first_save(
        &mut self, version: DocumentVersion, store: &mut crate::workspaces::WorkspaceStore,
        review: &crate::workspaces::StyleGalleryPreview, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.host.import_reviewed_gallery_styles_before_first_save(version, store, review, source)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use crate::{DocumentFormat, Paragraph, ReplaceText, TextRange, open, workspaces::{WorkspaceCommand, WorkspaceStore}};

    fn profile(package: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "format": "jueony-style-gallery-profile", "version": 1,
            "id": "test.institution", "name": "합성 기관 보고서", "organization": "합성 기관",
            "gallery": [{ "id": "report", "label": "보고서", "package": package }],
            "shortcuts": [],
        })
    }

    #[test]
    fn n013_gallery_import_before_first_save_holds_for_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };

        // The definition comes from a stored style of a saved HWPX document.
        let mut author = open();
        let blank = author.create_document().unwrap();
        let (styled, style) = author.create_paragraph_style(blank, 0, "기관 제목").unwrap();
        let seed = scratch.path().join("seed.hwpx");
        std::fs::write(&seed, author.encode_document(styled, DocumentFormat::Hwpx).unwrap()).unwrap();
        let seeded = author.open_file(seed).unwrap();
        let package = scratch.path().join("package.json");
        author.export_portable_paragraph_styles(seeded, style, &package).unwrap();
        let package: serde_json::Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
        let json = scratch.path().join("gallery.json");
        std::fs::write(&json, serde_json::to_vec(&profile(package)).unwrap()).unwrap();

        let mut editor = open();
        let created = editor.create_document().unwrap();
        let created = editor.replace_text(ReplaceText {
            version: created, range: TextRange { paragraph, bytes: 0..0 }, replacement: "저장 전🙂본문",
        }).unwrap();
        let review = store.preview_style_gallery(workspace.get(), &json).unwrap().select_import_entry("report").unwrap();
        let declarations = editor.paragraph_style_declarations(created).unwrap();
        let (imported, ids) = editor.import_reviewed_gallery_styles_before_first_save(created, &mut store, &review, &json)
            .unwrap();
        let [id] = ids.as_slice() else { panic!("one imported style: {ids:?}") };
        assert_eq!(imported.revision, created.revision + 1, "one undoable edit");
        assert!(editor.paragraph_style_declarations(imported).unwrap().contains(&(*id, "기관 제목".into())));
        let applied = editor.set_paragraph_style(imported, paragraph, *id).unwrap();

        // Either save format keeps the definition, the reference and the text.
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("first-save.{ext}"));
            std::fs::write(&path, editor.encode_document(applied, format).unwrap()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(path).unwrap();
            assert_eq!(reader.paragraph(saved, paragraph), Ok("저장 전🙂본문"), "{format:?}");
            assert_eq!(reader.paragraph_style(saved, paragraph), Ok(*id), "{format:?}");
            assert!(reader.paragraph_style_declarations(saved).unwrap().contains(&(*id, "기관 제목".into())), "{format:?}");
        }
        let undone = editor.undo(applied).unwrap();
        let undone = editor.undo(undone).unwrap();
        assert_eq!(editor.paragraph_style_declarations(undone).unwrap(), declarations);

        // A replaced profile is refused before the document changes.
        let current = editor.encode_document(undone, DocumentFormat::Hwpx).unwrap();
        let mut replaced: serde_json::Value = serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
        replaced["organization"] = serde_json::json!("교체된 합성 기관");
        std::fs::write(&json, serde_json::to_vec(&replaced).unwrap()).unwrap();
        assert_eq!(editor.import_reviewed_gallery_styles_before_first_save(undone, &mut store, &review, &json),
            Err(crate::DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(undone, DocumentFormat::Hwpx).unwrap(), current);

        // A document bound to a file uses its own format instead.
        let bound = scratch.path().join("bound.hwpx");
        std::fs::write(&bound, editor.encode_document(undone, DocumentFormat::Hwpx).unwrap()).unwrap();
        let opened = editor.open_file(bound).unwrap();
        let review = store.preview_style_gallery(workspace.get(), &json).unwrap().select_import_entry("report").unwrap();
        assert_eq!(editor.import_reviewed_gallery_styles_before_first_save(opened, &mut store, &review, &json),
            Err(crate::DocumentError::Unsupported));
    }

    /// Menu 1705 before the first save: the stored definition is read from an
    /// HWP and an HWPX copy of the revision, and the numbers stay in the session.
    #[test]
    fn n013_declared_numbers_resolve_before_first_save_in_both_save_formats() {
        use crate::user_style_shortcuts::{DeclaredShortcut, DeclaredShortcutStatus, StyleChoice, UserStyleShortcuts};
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };

        let mut author = open();
        let blank = author.create_document().unwrap();
        let (styled, style) = author.create_paragraph_style(blank, 0, "기관 제목").unwrap();
        let seed = scratch.path().join("seed.hwpx");
        std::fs::write(&seed, author.encode_document(styled, DocumentFormat::Hwpx).unwrap()).unwrap();
        let seeded = author.open_file(seed).unwrap();
        let package = scratch.path().join("package.json");
        author.export_portable_paragraph_styles(seeded, style, &package).unwrap();
        let package: serde_json::Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
        let mut gallery = profile(package);
        gallery["shortcuts"] = serde_json::json!([{ "slot": 2, "styleName": "기관 제목" }]);
        let json = scratch.path().join("gallery.json");
        std::fs::write(&json, serde_json::to_vec(&gallery).unwrap()).unwrap();

        let mut editor = open();
        let created = editor.create_document().unwrap();
        let created = editor.replace_text(ReplaceText {
            version: created, range: TextRange { paragraph, bytes: 0..0 }, replacement: "저장 전🙂본문",
        }).unwrap();
        let review = store.preview_style_gallery(workspace.get(), &json).unwrap();
        let declared = |status| vec![DeclaredShortcut { digit: 2, style_name: "기관 제목".into(), status }];
        assert_eq!(UserStyleShortcuts::review_declared(&editor, &mut store, created, &review, &json),
            Ok(declared(DeclaredShortcutStatus::DocumentStyleMissing)));

        let entry = store.preview_style_gallery(workspace.get(), &json).unwrap().select_import_entry("report").unwrap();
        let (imported, ids) = editor.import_reviewed_gallery_styles_before_first_save(created, &mut store, &entry, &json)
            .unwrap();
        let [id] = ids.as_slice() else { panic!("one imported style: {ids:?}") };
        let choice = StyleChoice { id: *id, name: "기관 제목".into() };
        let encoded = editor.encode_document(imported, DocumentFormat::Hwpx).unwrap();
        assert_eq!(UserStyleShortcuts::review_declared(&editor, &mut store, imported, &review, &json),
            Ok(declared(DeclaredShortcutStatus::Ready(choice.clone()))), "both save formats keep the definition");
        assert_eq!(editor.encode_document(imported, DocumentFormat::Hwpx).unwrap(), encoded, "the review edits nothing");

        // Another alignment in the profile is another definition, also before the first save.
        let alignment = &mut gallery["gallery"][0]["package"]["styles"][0]["para"]["alignment"];
        *alignment = serde_json::json!(if *alignment == "center" { "left" } else { "center" });
        let different = scratch.path().join("different.json");
        std::fs::write(&different, serde_json::to_vec(&gallery).unwrap()).unwrap();
        let other = store.preview_style_gallery(workspace.get(), &different).unwrap();
        let differs = UserStyleShortcuts::review_declared(&editor, &mut store, imported, &other, &different).unwrap();
        assert_eq!(differs[0].status, DeclaredShortcutStatus::DefinitionDiffers);

        // The number binds in the session and applies the imported style.
        let mut keys = UserStyleShortcuts::capture(&editor, &mut store, imported).unwrap();
        let before = keys.saved_slots();
        keys.replace_declared(&editor, &mut store, imported, &before, &[(2, choice)]).unwrap();
        let applied = keys.apply(&mut editor, &mut store, imported, 2, paragraph).unwrap();
        assert_eq!(editor.paragraph_style(applied, paragraph), Ok(*id));
        assert_eq!(applied.revision, imported.revision + 1);
    }
}
