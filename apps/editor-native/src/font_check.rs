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

/// Every installed font family, by its Korean name where it has one, sorted, without the
/// vertical-writing "@" faces: what 글꼴 lists after the document's own fonts.
pub(crate) fn installed_families() -> Vec<String> {
    installed_family_scripts().into_iter().map(|(name, _)| name).collect()
}

/// [`installed_families`] with whether each family draws Hangul (가), for 탭별 목록's tabs.
pub(crate) fn installed_family_scripts() -> Vec<(String, bool)> {
    let Ok(factory) = (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }) else { return Vec::new() };
    let mut collection = None;
    if unsafe { factory.GetSystemFontCollection(&mut collection, false) }.is_err() {
        return Vec::new();
    }
    let Some(collection) = collection else { return Vec::new() };
    let mut families: Vec<(String, bool)> = Vec::new();
    for index in 0..unsafe { collection.GetFontFamilyCount() } {
        let Ok(family) = (unsafe { collection.GetFontFamily(index) }) else { continue };
        let Ok(names) = (unsafe { family.GetFamilyNames() }) else { continue };
        let mut at = 0u32;
        let mut exists = BOOL(0);
        let mut chosen = None;
        for locale in ["ko-kr", "en-us"] {
            if unsafe { names.FindLocaleName(&HSTRING::from(locale), &mut at, &mut exists) }.is_ok() && exists.as_bool() {
                chosen = Some(at);
                break;
            }
        }
        let at = chosen.unwrap_or(0);
        let Ok(length) = (unsafe { names.GetStringLength(at) }) else { continue };
        let mut buffer = vec![0u16; length as usize + 1];
        if unsafe { names.GetString(at, &mut buffer) }.is_err() {
            continue;
        }
        let name = String::from_utf16_lossy(&buffer[..length as usize]);
        if !name.trim().is_empty() && !name.starts_with('@') && !families.iter().any(|(known, _)| *known == name) {
            let hangul = unsafe { family.GetFont(0) }.and_then(|font| unsafe { font.HasCharacter(0xAC00) }).is_ok_and(|has| has.as_bool());
            families.push((name, hangul));
        }
    }
    families.sort();
    families
}

#[cfg(test)]
mod tests {
    #[test]
    fn installed_fonts_pass_and_made_up_ones_are_named_once() {
        let names = ["Arial", "없는 글꼴 이름 7731", "Arial", "없는 글꼴 이름 7731", ""].map(str::to_owned);
        assert_eq!(super::missing_fonts(names), vec!["없는 글꼴 이름 7731".to_owned()]);
    }

    #[test]
    fn families_say_whether_they_draw_hangul() {
        let families = super::installed_family_scripts();
        // Windows ships 맑은 고딕 with Hangul and Arial without it.
        assert_eq!(families.iter().find(|(name, _)| name == "맑은 고딕").map(|(_, hangul)| *hangul), Some(true), "{families:?}");
        assert_eq!(families.iter().find(|(name, _)| name == "Arial").map(|(_, hangul)| *hangul), Some(false));
    }

    #[test]
    fn installed_families_are_sorted_names_without_vertical_faces() {
        let families = super::installed_families();
        assert!(families.iter().any(|name| name == "Arial"), "{families:?}");
        assert!(families.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(!families.iter().any(|name| name.starts_with('@')));
    }
}
