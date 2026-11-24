use super::EngineDocument;
use crate::{DocumentFormat, NewDocument, PageRange};
use serde_json::Value;

#[test]
fn full_body_page_deletion_engine_probe() {
    let mut fixture = EngineDocument::create(NewDocument::default()).unwrap();
    let core = &mut fixture.core;
    core.insert_text_native(0, 0, 0, "앞쪽삭제대상뒤쪽").unwrap();
    core.insert_page_break_native(0, 0, 2).unwrap();
    core.insert_page_break_native(0, 1, 4).unwrap();

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let input = fixture.encode(format).unwrap();
        let mut document = EngineDocument::open(&input).unwrap();
        let original = document.encode(format).unwrap();
        let before = document.layout(PageRange(0..3)).unwrap();
        let checkpoint = document.checkpoint().unwrap();
        let plan = |document: &EngineDocument, page| -> Value {
            let json = document.core.get_page_body_deletion_plan_native(page).unwrap();
            serde_json::from_str(&json).unwrap()
        };
        let middle = plan(&document, 1);
        assert_eq!(middle["supported"], true);
        assert_eq!(middle["page"], 1);
        assert_eq!(middle["section"], 0);
        assert_eq!(middle["firstParagraph"], 1);
        assert_eq!(middle["texts"], serde_json::json!(["삭제대상"]));
        assert_eq!(middle["retainsEmptySection"], false);
        // The native token hashes the section, so it is identical across its pages.
        assert_eq!(plan(&document, 0)["token"], middle["token"]);
        assert_eq!(plan(&document, 2)["token"], middle["token"]);
        assert!(document.core.delete_page_body_native(1, "stale token").is_err());
        assert_eq!(document.encode(format).unwrap(), original);

        let token = middle["token"].as_str().unwrap();
        let reply = document.core.delete_page_body_native(1, token).unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["pageCount"], 2);
        let saved = document.encode(format).unwrap();
        let reopened = EngineDocument::open(&saved).unwrap();
        let after = reopened.layout(PageRange(0..2)).unwrap();
        assert_eq!(after.total_pages, 2);
        assert_eq!(after.pages[0], before.pages[0]);
        let mut last = before.pages[2].clone();
        last.index = 1;
        assert_eq!(after.pages[1], last);
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);

        // The planner alone does not screen page-owned backgrounds.
        document.set_section_solid_background(0, Some([190, 205, 220])).unwrap();
        assert_eq!(plan(&document, 1)["supported"], true);
    }
}
