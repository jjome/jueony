use rhwp::{model::style::HeadType, DocumentCore};
use serde_json::{json, Value};

fn body() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.insert_text_native(0, 0, 0, "한Latin").unwrap();
    core
}

fn both_formats(core: &DocumentCore, verify: impl Fn(&DocumentCore)) {
    for artifact in [
        core.export_hwp_with_adapter_snapshot_with_report().unwrap(),
        core.export_hwpx_native_with_report().unwrap(),
    ] {
        assert!(artifact.content_loss().is_empty());
        verify(&DocumentCore::from_bytes(&artifact.into_bytes()).unwrap());
    }
}

#[test]
fn language_font_references_survive_both_formats() {
    let mut core = body();
    let cs = core.document().sections[0].paragraphs[0].char_shape_id_at(0).unwrap() as usize;
    let mut refs = core.document().doc_info.char_shapes[cs].font_ids;
    let names = ["NR11 Test Hangul", "NR11 Test Latin"];
    for (language, name) in names.into_iter().enumerate() {
        refs[language] = u16::try_from(core.find_or_create_font_id_for_lang(language, name)).unwrap();
    }
    core.apply_char_format_native(0, 0, 0, 6, &json!({"fontIds": refs}).to_string()).unwrap();
    both_formats(&core, |doc| {
        let document = doc.document();
        for (language, name) in names.into_iter().enumerate() {
            let cs = document.sections[0].paragraphs[0].char_shape_id_at(language).unwrap() as usize;
            let font = document.doc_info.char_shapes[cs].font_ids[language] as usize;
            assert_eq!(document.doc_info.font_faces[language][font].name, name);
        }
    });
}

#[test]
fn basic_decimal_numbering_survives_both_formats() {
    let mut core = body();
    let state: Value = serde_json::from_str(&core.get_agent_paragraph_list_native(0, 0)).unwrap();
    assert_eq!(state["editable"], true, "{state}");
    let result = core.set_agent_basic_numbering_native(0, 0, &json!({
        "token": state["token"], "pattern": "decimal", "level": 0, "startNumber": 2,
    }).to_string()).unwrap();
    let result: Value = serde_json::from_str(&result).unwrap();
    both_formats(&core, |doc| {
        let document = doc.document();
        let paragraph = &document.sections[0].paragraphs[0];
        let shape = &document.doc_info.para_shapes[paragraph.para_shape_id as usize];
        assert_eq!(shape.head_type, HeadType::Number);
        assert_eq!(shape.numbering_id as u64, result["definitionId"].as_u64().unwrap());
        assert_eq!(document.doc_info.numberings[shape.numbering_id as usize - 1].start_number, 2);
    });
}

#[test]
fn user_tab_and_automatic_tab_survive_both_formats() {
    let mut core = body();
    let state: Value = serde_json::from_str(&core.get_agent_paragraph_tabs_native(0, 0).unwrap()).unwrap();
    assert_eq!(state["editable"], true, "{state}");
    let stops = json!([{"position": 7200, "type": 0, "fill": 0}]);
    let request = json!({"token": state["token"], "tabStops": stops, "tabAutoLeft": false, "tabAutoRight": true});
    core.set_agent_paragraph_tabs_native(0, 0, &request.to_string()).unwrap();
    assert!(core.set_agent_paragraph_tabs_native(0, 0, &request.to_string()).is_err());
    both_formats(&core, |doc| {
        let state: Value = serde_json::from_str(&doc.get_agent_paragraph_tabs_native(0, 0).unwrap()).unwrap();
        assert_eq!(state["editable"], true, "{state}");
        assert_eq!(state["stops"], stops);
        assert_eq!(state["autoLeft"], false);
        assert_eq!(state["autoRight"], true);
    });
}
