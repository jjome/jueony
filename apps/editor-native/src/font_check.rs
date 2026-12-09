//! 환경 설정 › 글꼴 › 주의 글꼴 알림: which of a document's fonts this computer does not have.

use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory};
use windows::core::{BOOL, HSTRING};

/// The names in `names` that no installed font family answers to, each once, in order.
pub(crate) fn missing_fonts(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let Ok(factory) = (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }) else { return Vec::new() };
    let mut collection = None;
    if unsafe { factory.GetSystemFontCollection(&mut collection, false) }.is_err() {
        return Vec::new();
    }
    let Some(collection) = collection else { return Vec::new() };
    let mut missing: Vec<String> = Vec::new();
    for name in names {
        let name = name.trim().to_owned();
        if name.is_empty() || missing.contains(&name) {
            continue;
        }
        let mut index = 0u32;
        let mut exists = BOOL(0);
        let found = unsafe { collection.FindFamilyName(&HSTRING::from(name.as_str()), &mut index, &mut exists) };
        if found.is_ok() && !exists.as_bool() {
            missing.push(name);
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    #[test]
    fn installed_fonts_pass_and_made_up_ones_are_named_once() {
        let names = ["Arial", "없는 글꼴 이름 7731", "Arial", "없는 글꼴 이름 7731", ""].map(str::to_owned);
        assert_eq!(super::missing_fonts(names), vec!["없는 글꼴 이름 7731".to_owned()]);
    }
}
