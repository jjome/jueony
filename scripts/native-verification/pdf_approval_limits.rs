use jueony_editor_native::{
    model_runtime::ModelSelection,
    pdf_reference::PopplerPdfExtractor,
    reference_transfer::ReferenceTransferError,
    temporary_references::{TemporaryReferenceError, TemporaryReferences},
    workspaces::{WorkspaceCommand, WorkspaceStore},
};
use std::{fs, path::PathBuf};

fn pdf(text: &str) -> Vec<u8> {
    let content = format!("BT /F1 1 Tf 10 90 Td ({text}) Tj ET\n");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 5000 100] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
    ];
    let mut output = "%PDF-1.4\n".to_owned();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(output.len());
        output.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
    }
    let start = output.len();
    output.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        output.push_str(&format!("{offset:010} 00000 n \n"));
    }
    output.push_str(&format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"));
    output.into_bytes()
}

fn main() {
    let [tool, output]: [PathBuf; 2] = std::env::args_os().skip(1).map(PathBuf::from)
        .collect::<Vec<_>>().try_into().expect("Usage: pdf_approval_limits <pdftotext> <new-root>");
    fs::create_dir(&output).unwrap();
    let output = output.canonicalize().unwrap();
    let extractor = PopplerPdfExtractor::new(&tool).unwrap();
    let mut store = WorkspaceStore::open(&output).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 PDF 한도 검수" }).unwrap();
    let mut references = TemporaryReferences::new(&mut store).unwrap();
    let model = ModelSelection::openai("synthetic-openai".into()).unwrap();
    let mut originals = Vec::new();
    let mut attach = |name: &str, text: &str, store: &mut WorkspaceStore, references: &mut TemporaryReferences| {
        let original = pdf(text);
        let file = output.join(name);
        fs::write(&file, &original).unwrap();
        let id = references.attach_pdf(store, &file, &extractor).unwrap();
        originals.push((file, original));
        id
    };
    let repeated = attach("count.pdf", &"TOKEN ".repeat(9), &mut store, &mut references);
    let count = references.find_mixed(&mut store, &[repeated], "TOKEN").unwrap();
    assert_eq!(count.citations.len(), 9);
    assert!(references.capture_pdf_review(&mut store, &model, &count.citations[..8]).is_ok());
    assert!(matches!(references.capture_pdf_review(&mut store, &model, &count.citations),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::LimitReached))));

    let overlong = "x".repeat(4097);
    let long = attach("overlong.pdf", &overlong, &mut store, &mut references);
    let oversized = references.find_mixed(&mut store, &[long], &overlong).unwrap();
    assert_eq!(oversized.citations.len(), 1);
    assert!(matches!(references.capture_pdf_review(&mut store, &model, &oversized.citations),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::LimitReached))));

    let full = "y".repeat(4096);
    let ids = ["a.pdf", "b.pdf", "c.pdf", "d.pdf"]
        .map(|name| attach(name, &full, &mut store, &mut references));
    let hits = references.find_mixed(&mut store, &ids, &full).unwrap();
    assert_eq!(hits.citations.len(), 4);
    let accepted = references.capture_pdf_review(&mut store, &model, &hits.citations[..3]).unwrap();
    assert!(accepted.entries().iter().all(|entry| entry.excerpt.len() == 4096));
    assert!(matches!(references.capture_pdf_review(&mut store, &model, &hits.citations),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::LimitReached))));
    for (file, original) in originals {
        assert_eq!(fs::read(file).unwrap(), original);
    }
    println!("PDF approval: 8 accepted, 9 rejected; 4096 bytes accepted, 4097 rejected; 16 KiB aggregate including labels enforced; all inputs preserved");
}
