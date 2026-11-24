#![cfg(windows)]

use jueony_editor_native::{DocumentError, DocumentVersion, FileError, Jueony, open};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

#[test]
#[ignore = "requires the local N002 corpus in JUEONY_N002_CORPUS"]
fn edited_public_corpus_preserves_or_refuses_cross_format_saves() {
    let corpus = PathBuf::from(std::env::var_os("JUEONY_N002_CORPUS").unwrap());
    let cli = env!("CARGO_BIN_EXE_jueony-doc");
    for (name, extension, digest, rejected) in [
        ("mcst-bid-2026-edited.hwp", "hwpx", "a354c18d2bd6c8d24a2bd89c40282ae19b98726f439a9b115b1a7461a0bcb5a9", false),
        ("python-hwpx-0-edited.hwpx", "hwp", "101a17ae82d66ca75e6ac6a3b73ff8de08afb228499a25a97eeb78c965c5bfd3", false),
        ("python-hwpx-1-edited.hwpx", "hwp", "12512039d613f7455aef135a46ce48e0bd92d6ceb8af377439551461b605ba9a", true),
        ("python-hwpx-3-edited.hwpx", "hwp", "ca8e587d81a4685dd859188b6abfa312aeae8bc85271a2c0b3609c77d0b7010f", true),
    ] {
        let scratch = tempfile::tempdir().unwrap();
        let input = corpus.join(name);
        let source = scratch.path().join(name);
        let original = fs::read(&input).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&original)), digest);
        fs::write(&source, &original).unwrap();
        let domain_target = scratch.path().join(format!("domain.{extension}"));
        let cli_target = scratch.path().join(format!("cli.{extension}"));
        let existing = scratch.path().join(format!("existing.{extension}"));
        fs::write(&existing, b"occupied target").unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let source_binding = editor.view_source(version).unwrap();
        assert_eq!(editor.save_new_file(version, existing.clone()), Err(FileError::TargetExists));
        let result = editor.save_new_file(version, domain_target.clone());
        let cli_result = Command::new(cli).arg("convert").args([&source, &cli_target]).output().unwrap();
        assert_eq!(cli_result.status.success(), !rejected, "{name}");
        if rejected {
            assert_eq!(result, Err(FileError::Document(DocumentError::ContentLoss)), "{name}");
            assert!(String::from_utf8_lossy(&cli_result.stderr).contains("ContentLoss"));
            assert!(!domain_target.exists() && !cli_target.exists());
            assert_eq!(editor.view_source(version).unwrap(), source_binding);
            let same_format = scratch.path().join("supported.hwpx");
            let layout = layout_digest(&editor, version);
            editor.save_new_file(version, same_format.clone()).unwrap();
            let mut reopened = open();
            let saved = reopened.open_file(same_format.clone()).unwrap();
            assert_eq!(layout_digest(&reopened, saved), layout, "{name}");
            let same_bytes = fs::read(same_format).unwrap();
            assert!(same_bytes == original, "{name}: same-format copy changed the source payload");
            eprintln!("{name}: {digest}, ContentLoss, same-format layout {layout:?}, HWPX {:x}",
                Sha256::digest(same_bytes));
        } else {
            assert_eq!(result.unwrap().path, domain_target);
            let mut reader = open();
            let domain_version = reader.open_file(domain_target.clone()).unwrap();
            let cli_version = reader.open_file(cli_target.clone()).unwrap();
            let input_layout = layout_digest(&editor, version);
            let output_layout = layout_digest(&reader, domain_version);
            assert_eq!(input_layout, output_layout, "{name}");
            assert_eq!(layout_digest(&reader, cli_version), output_layout, "{name}");
            eprintln!("{name}: {digest}, layout {input_layout:?} -> {output_layout:?}, domain {:x}, CLI {:x}",
                Sha256::digest(fs::read(domain_target).unwrap()), Sha256::digest(fs::read(cli_target).unwrap()));
        }
        let occupied = Command::new(cli).arg("convert").args([&source, &existing]).output().unwrap();
        assert!(!occupied.status.success());
        assert!(String::from_utf8_lossy(&occupied.stderr).contains("TargetExists"));
        assert_eq!(fs::read(existing).unwrap(), b"occupied target");
        assert_eq!(fs::read(source).unwrap(), original);
        assert_eq!(fs::read(input).unwrap(), original);
    }
}

fn layout_digest(editor: &Jueony, version: DocumentVersion) -> (u32, String) {
    let pages = editor.page_layout(version, 0..0).unwrap().total_pages;
    let mut hash = Sha256::new();
    for page in 0..pages {
        let layout = editor.page_layout(version, page..page + 1).unwrap();
        hash.update(format!("{layout:?}").as_bytes());
    }
    (pages, format!("{:x}", hash.finalize()))
}
