#![cfg(windows)]

use std::fs;

use jueony_editor_native::workspaces::{StyleGalleryPreviewError, WorkspaceCommand, WorkspaceStore};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[path = "support/style_gallery_profile.rs"]
mod style_gallery_profile;
use style_gallery_profile::legacy_profile;

#[test]
fn n013_style_gallery_export_obeys_destination_workspace_copy_policy() {
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations};
    use StyleGalleryPreviewError::Export;

    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let target_root = scratch.path().join("target-workspace");
    let nested = target_root.join("locked-folder");
    fs::create_dir(&profile).unwrap();
    fs::create_dir_all(&nested).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "대상 업무" }).unwrap();
    let owner = store.state().active_workspace().unwrap();
    store.set_work_root(owner, Some(&target_root)).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "검토 업무" }).unwrap();
    let active = store.state().active_workspace().unwrap();
    assert_ne!(active, owner);
    let root = store.state().workspace(owner).unwrap().work_root().unwrap().clone();
    let policy = WorkspaceMutations::for_workspace(&root, &profile, owner).unwrap();
    let source = scratch.path().join("source.json");
    let original = serde_json::to_vec_pretty(&legacy_profile()).unwrap();
    fs::write(&source, &original).unwrap();
    let snapshot = fs::read(profile.join("workspaces.json")).unwrap();
    let approval = store.preview_style_gallery(active.get(), &source).unwrap();

    let blocked = target_root.join("blocked.json");
    policy.protect_directory(&FolderRelativePath::root(), true).unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&approval, &source, &blocked), Err(Export(_))));
    assert!(!blocked.exists());
    let outside = scratch.path().join("outside.json");
    store.export_reviewed_style_gallery(&approval, &source, &outside).unwrap();
    assert_eq!(fs::read(outside).unwrap(), original);

    policy.protect_directory(&FolderRelativePath::root(), false).unwrap();
    let subfolder = FolderRelativePath::parse(std::path::Path::new("locked-folder")).unwrap();
    policy.protect_directory(&subfolder, true).unwrap();
    let blocked = nested.join("blocked.json");
    assert!(matches!(store.export_reviewed_style_gallery(&approval, &source, &blocked), Err(Export(_))));
    assert!(!blocked.exists());

    let reserved = target_root.join("reserved.json");
    fs::write(&reserved, b"claimed after preview").unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&approval, &source, &reserved), Err(Export(_))));
    assert_eq!(fs::read(reserved).unwrap(), b"claimed after preview");
    let allowed = target_root.join("allowed.json");
    store.export_reviewed_style_gallery(&approval, &source, &allowed).unwrap();
    assert_eq!(fs::read(allowed).unwrap(), original);
    assert_eq!(fs::read(source).unwrap(), original);
    assert_eq!(fs::read(profile.join("workspaces.json")).unwrap(), snapshot);
}

#[test]
fn n013_style_gallery_exports_only_approved_original_bytes_to_a_new_path() {
    use StyleGalleryPreviewError::{Export, InvalidExportKeymap, SourceChanged, WorkspaceChanged};

    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("workspaces");
    fs::create_dir(&directory).unwrap();
    let mut store = WorkspaceStore::open(&directory).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 기관 업무" }).unwrap();
    let id = store.state().active_workspace().unwrap().get();
    let snapshot = directory.join("workspaces.json");
    let before = fs::read(&snapshot).unwrap();
    let settings = root.path().join("document-view.style-shortcuts.json");
    fs::write(&settings, b"original shortcut settings").unwrap();
    let seed = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
    let documents = [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")]
        .map(|(format, ext)| {
            let path = root.path().join(format!("original.{ext}"));
            let bytes = seed.encode(format).unwrap();
            fs::write(&path, &bytes).unwrap();
            (path, bytes)
        });

    let source = root.path().join("gallery.json");
    let destination = root.path().join("export.json");
    let absent = root.path().join("must-not-exist.json");
    let signature = "\u{feff}".as_bytes();
    let mut original = signature.to_vec();
    original.extend(serde_json::to_vec_pretty(&legacy_profile()).unwrap());
    original.extend_from_slice(b"\r\n");
    fs::write(&source, &original).unwrap();
    let approved = store.preview_style_gallery(id, &source).unwrap();
    assert_eq!(approved.source_sha256, format!("{:x}", Sha256::digest(&original)));
    store.export_reviewed_style_gallery(&approved, &source, &destination).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), original);
    let copy = store.preview_style_gallery(id, &destination).unwrap();
    assert_eq!(copy.source_sha256, approved.source_sha256);
    assert_eq!(copy.entries[0].styles[0].name, "기관 제목");
    assert_eq!(fs::read(&source).unwrap(), original);
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &source, &destination), Err(Export(_))));
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &source, &source), Err(Export(_))));
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &source, &settings), Err(Export(_))));

    let identical = root.path().join("different-identity.json");
    fs::write(&identical, &original).unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &identical, &absent), Err(SourceChanged)));
    fs::write(&source, &original[signature.len()..]).unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &source, &absent), Err(SourceChanged)));
    let mut invalid = legacy_profile();
    invalid["shortcuts"][0]["styleName"] = json!("참조할 정의 없음");
    fs::write(&source, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &source, &absent), Err(SourceChanged)));
    let invalid_review = store.preview_style_gallery(id, &source).unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&invalid_review, &source, &absent), Err(InvalidExportKeymap)));
    assert!(!absent.exists());
    assert_eq!(fs::read(&destination).unwrap(), original);
    assert_eq!(fs::read(&snapshot).unwrap(), before);
    assert_eq!(fs::read(&settings).unwrap(), b"original shortcut settings");
    for (path, bytes) in documents {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    fs::write(&source, &original).unwrap();
    let mut other = WorkspaceStore::open(&directory).unwrap();
    other.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
    let after_switch = fs::read(&snapshot).unwrap();
    assert!(matches!(store.export_reviewed_style_gallery(&approved, &source, &absent), Err(WorkspaceChanged)));
    assert!(!absent.exists());
    assert_eq!(fs::read(&snapshot).unwrap(), after_switch);
}

#[test]
fn n013_style_gallery_preview_detects_content_and_scope_without_writes() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("workspaces");
    fs::create_dir(&directory).unwrap();
    let mut store = WorkspaceStore::open(&directory).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 기관 업무" }).unwrap();
    let workspace = store.state().active_workspace().unwrap();
    let source = root.path().join("gallery.json");
    let snapshot = directory.join("workspaces.json");
    let state_before = fs::read(&snapshot).unwrap();
    let existing_shortcuts = root.path().join("document-view-example.style-shortcuts.json");
    fs::write(&existing_shortcuts, b"existing shortcut bytes").unwrap();
    let mut profile = legacy_profile();
    let original = serde_json::to_vec(&profile).unwrap();
    fs::write(&source, &original).unwrap();
    let first = store.preview_style_gallery(workspace.get(), &source).unwrap();
    assert_eq!(first.source_sha256, format!("{:x}", Sha256::digest(&original)));
    assert_eq!(first.workspace_id, workspace.get());
    assert_eq!(first.declared_shortcuts[0].slot, 2);
    let executable = option_env!("CARGO_BIN_EXE_jueony-workspace").or(option_env!("JUEONY_N013_GALLERY_EXECUTABLE"))
        .expect("the workspace CLI is required for the preview test");
    let run_cli = |id: u64| std::process::Command::new(executable).arg("preview-style-gallery")
        .arg(&source).arg(&directory).arg(id.to_string()).output().unwrap();
    let output = run_cli(workspace.get());
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let cli_preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(cli_preview, serde_json::to_value(&first).unwrap());
    let pretty = serde_json::to_vec_pretty(&profile).unwrap();
    fs::write(&source, &pretty).unwrap();
    let formatted = store.preview_style_gallery(workspace.get(), &source).unwrap();
    assert_ne!(first.source_sha256, formatted.source_sha256);
    assert_eq!(first.entries[0].styles[0].definition_sha256, formatted.entries[0].styles[0].definition_sha256);

    profile["gallery"][0]["package"]["styles"][0]["char"]["fontSize"] = json!(1300);
    let changed = serde_json::to_vec(&profile).unwrap();
    fs::write(&source, &changed).unwrap();
    let second = store.preview_style_gallery(workspace.get(), &source).unwrap();
    assert_eq!(first.profile_id, second.profile_id);
    assert_eq!(first.entries[0].styles[0].name, second.entries[0].styles[0].name);
    assert_eq!(first.entries[0].styles[0].package_index, second.entries[0].styles[0].package_index);
    assert_ne!(first.entries[0].styles[0].definition_sha256, second.entries[0].styles[0].definition_sha256);
    assert_eq!(fs::read(&source).unwrap(), changed);
    assert_eq!(fs::read(&snapshot).unwrap(), state_before);
    assert_eq!(fs::read(&existing_shortcuts).unwrap(), b"existing shortcut bytes");

    let mut other_window = WorkspaceStore::open(&directory).unwrap();
    other_window.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap();
    let active = other_window.state().active_workspace().unwrap();
    let after_switch = fs::read(&snapshot).unwrap();
    assert!(matches!(store.preview_style_gallery(workspace.get(), &source), Err(StyleGalleryPreviewError::WorkspaceChanged)));
    let output = run_cli(workspace.get());
    assert!(!output.status.success() && output.stdout.is_empty());
    assert!(matches!(
        store.preview_style_gallery(active.get(), std::path::Path::new(r"\\example.invalid\share\gallery.json")),
        Err(StyleGalleryPreviewError::Source(_))
    ));
    fs::write(&source, b"{broken").unwrap();
    assert!(matches!(store.preview_style_gallery(active.get(), &source), Err(StyleGalleryPreviewError::CorruptJson)));
    assert_eq!(fs::read(&source).unwrap(), b"{broken");
    assert_eq!(fs::read(&snapshot).unwrap(), after_switch);
}

#[test]
fn n013_style_gallery_preview_rejects_ambiguous_and_unsupported_definitions() {
    use StyleGalleryPreviewError::{InvalidDefinition, UnsupportedDefinition, UnsupportedVersion};
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("gallery.json");
    let mut store = WorkspaceStore::open(root.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    let id = store.state().active_workspace().unwrap().get();
    let mut parse = |value: &Value| {
        fs::write(&source, serde_json::to_vec(value).unwrap()).unwrap();
        store.preview_style_gallery(id, &source)
    };
    let profile = legacy_profile();
    let mut input = profile.clone();
    input["version"] = json!(2);
    assert!(matches!(parse(&input), Err(UnsupportedVersion)));
    let mut input = profile.clone();
    input["gallery"][0]["package"]["styles"][0]["next"] = json!(1);
    assert!(matches!(parse(&input), Err(InvalidDefinition)));
    let mut input = profile.clone();
    input["gallery"][0]["package"]["styles"][0]["para"]["tabs"] = json!({});
    assert!(matches!(parse(&input), Err(InvalidDefinition)));
    input["gallery"][0]["package"]["styles"][0]["para"]["tabs"] = json!({
        "autoLeft": false, "autoRight": false, "stops": [{"position": 1000, "type": 0, "fill": 0}]
    });
    assert!(matches!(parse(&input), Err(UnsupportedDefinition)));
    let mut input = profile;
    input["shortcuts"].as_array_mut().unwrap().push(json!({"slot": 2, "styleName": "다른 이름"}));
    assert!(matches!(parse(&input), Err(InvalidDefinition)));
}
