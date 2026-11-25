use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

fn fixture(text: &str, breaks: &[usize]) -> rhwp_wrap::Document {
    let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: text,
    }).unwrap();
    for (paragraph, &byte) in breaks.iter().enumerate() {
        document.insert_page_break(rhwp_wrap::TextPosition {
            paragraph: BodyParagraph { paragraph, ..first }, byte,
        }).unwrap();
    }
    document
}

fn main() {
    use rhwp::DocumentCore;
    use rhwp_wrap::{DocumentFormat, PageLength, PageOrientation};
    use serde_json::Value;
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = fixture("앞붙일 문단뒤", &["앞".len(), "붙일 문단".len()]);
        let mut target = fixture("처음가운데마지막", &["처음".len(), "가운데".len()]);
        let mut setup = target.section_page_setup(0).unwrap();
        setup.orientation = PageOrientation::Landscape;
        setup.paper_height = PageLength(setup.paper_height.0 + 8000);
        target.set_section_page_setup(0, setup).unwrap();
        let source = DocumentCore::from_bytes(&source.encode(format).unwrap()).unwrap();
        let mut target = DocumentCore::from_bytes(&target.encode(format).unwrap()).unwrap();
        let deletion: Value = serde_json::from_str(&source.get_page_body_deletion_plan_native(1).unwrap()).unwrap();
        let data = source.copy_page_body_native(1, deletion["token"].as_str().unwrap()).unwrap();
        let plan: Value = serde_json::from_str(&target.get_page_body_paste_plan_native(1, &data).unwrap()).unwrap();
        assert_eq!(plan["sectionsAdded"], 2);
        assert_eq!(plan["paperChanged"], true);
        assert_eq!(plan["styleChanged"], false);
        let target_paper = target.get_page_def_native(0).unwrap();
        let source_paper = source.get_page_def_native(0).unwrap();
        let result = target.paste_page_body_native(1, plan["token"].as_str().unwrap(), &data);
        println!("{format:?} plan={plan} result={result:?}");
        let result: Value = serde_json::from_str(&result.unwrap()).unwrap();
        assert_eq!(result["pageCount"], 4);
        let bytes = match format {
            DocumentFormat::Hwp => target.export_hwp_native().unwrap(),
            DocumentFormat::Hwpx => target.export_hwpx_native().unwrap(),
        };
        let reopened = DocumentCore::from_bytes(&bytes).unwrap();
        assert_eq!(reopened.page_count(), 4);
        assert_eq!(reopened.get_page_def_native(0).unwrap(), target_paper);
        assert_eq!(reopened.get_page_def_native(1).unwrap(), source_paper);
        assert_eq!(reopened.get_page_def_native(2).unwrap(), target_paper);
    }
}
