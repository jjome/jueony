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

/// [`installed_families`] with whether each family draws Hangul (가).
pub(crate) fn installed_family_scripts() -> Vec<(String, bool)> {
    installed_font_details().into_iter().map(|font| (font.name, font.hangul)).collect()
}

/// One installed family for the 글꼴 list: its name, whether it draws Hangul, and whether
/// Hancom made it (탭별 목록's 한컴 글꼴), read from its manufacturer and copyright strings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FontDetails {
    pub(crate) name: String,
    pub(crate) hangul: bool,
    pub(crate) hancom: bool,
}

/// Whether a font's maker strings name Hancom (한글과컴퓨터, once Haansoft).
pub(crate) fn made_by_hancom(strings: &[String]) -> bool {
    strings.iter().any(|text| {
        let lower = text.to_lowercase();
        lower.contains("hancom") || lower.contains("haansoft") || text.contains("한글과컴퓨터") || text.contains("한컴")
    })
}

fn first_string(strings: &windows::Win32::Graphics::DirectWrite::IDWriteLocalizedStrings) -> Option<String> {
    let length = unsafe { strings.GetStringLength(0) }.ok()?;
    let mut buffer = vec![0u16; length as usize + 1];
    unsafe { strings.GetString(0, &mut buffer) }.ok()?;
    Some(String::from_utf16_lossy(&buffer[..length as usize]))
}

pub(crate) fn installed_font_details() -> Vec<FontDetails> {
    use windows::Win32::Graphics::DirectWrite::{DWRITE_INFORMATIONAL_STRING_COPYRIGHT_NOTICE, DWRITE_INFORMATIONAL_STRING_MANUFACTURER};
    let Ok(factory) = (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }) else { return Vec::new() };
    let mut collection = None;
    if unsafe { factory.GetSystemFontCollection(&mut collection, false) }.is_err() {
        return Vec::new();
    }
    let Some(collection) = collection else { return Vec::new() };
    let mut families: Vec<FontDetails> = Vec::new();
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
        if !name.trim().is_empty() && !name.starts_with('@') && !families.iter().any(|known| known.name == name) {
            let font = unsafe { family.GetFont(0) }.ok();
            let hangul = font.as_ref().and_then(|font| unsafe { font.HasCharacter(0xAC00) }.ok()).is_some_and(|has| has.as_bool());
            let makers: Vec<String> = font.iter().flat_map(|font| {
                [DWRITE_INFORMATIONAL_STRING_MANUFACTURER, DWRITE_INFORMATIONAL_STRING_COPYRIGHT_NOTICE].into_iter().filter_map(|id| {
                    let mut strings = None;
                    let mut exists = BOOL(0);
                    unsafe { font.GetInformationalStrings(id, &mut strings, &mut exists) }.ok()?;
                    strings.filter(|_| exists.as_bool()).as_ref().and_then(first_string)
                }).collect::<Vec<_>>()
            }).collect();
            families.push(FontDetails { name, hangul, hancom: made_by_hancom(&makers) });
        }
    }
    families.sort_by(|a, b| a.name.cmp(&b.name));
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
    fn hancom_fonts_are_known_by_their_maker() {
        assert!(super::made_by_hancom(&["Copyright (c) 2010 Hancom Inc.".to_owned()]));
        assert!(super::made_by_hancom(&["(주)한글과컴퓨터".to_owned()]));
        assert!(!super::made_by_hancom(&["© 2006 Microsoft Corporation".to_owned()]));
        let details = super::installed_font_details();
        // Windows' own 맑은 고딕 is a system font; 한글 2024 brings 함초롬바탕, made by Hancom.
        assert_eq!(details.iter().find(|font| font.name == "맑은 고딕").map(|font| font.hancom), Some(false));
        if let Some(font) = details.iter().find(|font| font.name == "함초롬바탕") {
            assert!(font.hancom, "{font:?}");
        }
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
