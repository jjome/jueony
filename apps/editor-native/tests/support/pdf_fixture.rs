// Build a deterministic synthetic three-page PDF with a blank middle page.
pub fn document(first: &str, last: &str) -> Vec<u8> {
    let page = |contents| format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /Resources << /Font << /F1 6 0 R >> >> /Contents {contents} 0 R >>"
    );
    let stream = |text: &str| {
        let body = format!("BT /F1 12 Tf 40 450 Td ({text}) Tj ET\n");
        format!("<< /Length {} >>\nstream\n{body}endstream", body.len())
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>".to_owned(),
        page(7), page(8), page(9),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        stream(first), "<< /Length 0 >>\nstream\nendstream".to_owned(), stream(last),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut offsets = Vec::new();
    for (position, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", position + 1));
    }
    let xref = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1));
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1,
    ));
    pdf.into_bytes()
}
