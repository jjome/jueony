use jueony_editor_native::model_runtime::{
    Cancellation, GenerationRequest, ModelFailure, ModelSelection, NetworkConsent, OpenAiResponses,
    REPLACE_BODY_TOOL,
};

fn main() {
    let provider = OpenAiResponses::new();
    let selection = ModelSelection::openai("synthetic-offline".into()).unwrap();
    let approval = NetworkConsent::from_user_approval(&selection);
    let cancellation = Cancellation::default();
    let request = |consent| GenerationRequest {
        selection: &selection,
        prompt: "Synthetic verification prompt",
        consent,
    };
    let error = provider
        .generate_body_tools_with(request(None), &cancellation, |_| panic!("unapproved dispatch"))
        .unwrap_err();
    assert!(matches!(error, ModelFailure::ConsentRequired));

    let response = provider
        .generate_body_tools_with(request(Some(&approval)), &cancellation, |payload| {
            let payload = String::from_utf8(payload).unwrap();
            assert!(payload.contains("Synthetic verification prompt"));
            assert!(payload.contains(&format!("\"tool_choice\":{{\"name\":\"{REPLACE_BODY_TOOL}\",\"type\":\"function\"}}")));
            assert!(payload.contains("\"parallel_tool_calls\":false"));
            assert!(payload.contains("\"strict\":true"));
            assert!(payload.contains("\"slot\":{\"enum\":[0],\"type\":\"integer\"}"));
            Ok(format!(
                r#"{{"status":"completed","output":[{{"type":"function_call","id":"fc_fixture","call_id":"fixture","status":"completed","name":"{REPLACE_BODY_TOOL}","arguments":"{{\"slot\":0,\"replacement\":\"synthetic\"}}"}}]}}"#
            ).into_bytes())
        })
        .unwrap();
    assert_eq!(OpenAiResponses::decode_body_tool_response(&response, &cancellation).unwrap().len(), 1);

    cancellation.cancel();
    let error = provider
        .generate_body_tools_with(request(Some(&approval)), &cancellation, |_| panic!("cancelled dispatch"))
        .unwrap_err();
    assert!(matches!(error, ModelFailure::Cancelled));
    println!("PASS consent, forced tool schema, synthetic response decoding, and cancellation");
}
