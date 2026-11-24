use serde::Deserialize;

#[derive(Deserialize)]
enum Tool {
    #[serde(rename = "set_page_hide")]
    SetPageHide,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    slot: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    name: Tool,
    arguments: Arguments,
}

/// The local fixture authorizes only the application-owned slot.
pub(super) fn accepts_slot_zero(response: &str) -> bool {
    matches!(
        serde_json::from_str::<[Call; 1]>(response),
        Ok([Call { name: Tool::SetPageHide, arguments: Arguments { slot: 0 } }])
    )
}
