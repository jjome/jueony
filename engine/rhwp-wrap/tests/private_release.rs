//! 개인 정보 보호 해제 for a document Hangul protected. Hangul encrypts the original in a way Hancom
//! has not published, so Jueony cannot decrypt it; `private_fields` reports such a field with
//! `sealed: None`. The user types the original back in, and `release_private` puts it where the mask
//! stood and takes the field away, exactly as it does for a detail Jueony sealed itself.
//!
//! The sample is a real Hangul-made file, so it is not kept in the repository. Point
//! `JUEONY_PRIVATE_SAMPLE` at one (HWP or HWPX) and `JUEONY_PRIVATE_ORIGINALS` at the originals of
//! its protected details, in order, separated by `|`, then run with `--ignored`.

use rhwp_wrap::open_document;

#[test]
#[ignore = "needs a Hangul-made 개인 정보 보호 sample via JUEONY_PRIVATE_SAMPLE"]
fn an_original_typed_in_releases_what_hangul_protected() {
    let path = std::env::var("JUEONY_PRIVATE_SAMPLE").expect("JUEONY_PRIVATE_SAMPLE");
    let originals: Vec<String> =
        std::env::var("JUEONY_PRIVATE_ORIGINALS").expect("JUEONY_PRIVATE_ORIGINALS").split('|').map(str::to_owned).collect();
    let bytes = std::fs::read(&path).expect("read the sample");
    let mut document = open_document(&bytes).expect("open the sample");

    let fields = document.private_fields();
    assert!(!fields.is_empty(), "the sample has no protected detail");
    assert!(fields.iter().all(|field| field.sealed.is_none()), "Jueony cannot decrypt a Hangul-made field");
    assert_eq!(fields.len(), originals.len(), "one original per protected detail, in order");

    let masks: Vec<String> = fields.iter().map(|field| field.shown.clone()).collect();
    let before = document.story_paragraphs().into_iter().map(|p| p.text).collect::<Vec<_>>().join("\n");
    for mask in &masks {
        assert!(before.contains(mask.as_str()), "the mask {mask:?} should stand in the document");
    }

    let typed: Vec<Option<String>> = originals.iter().map(|text| Some(text.clone())).collect();
    document.release_private(&typed).expect("release with the typed originals");

    assert!(document.private_fields().is_empty(), "every field is gone once released");
    let after = document.story_paragraphs().into_iter().map(|p| p.text).collect::<Vec<_>>().join("\n");
    for original in &originals {
        assert!(after.contains(original.as_str()), "the original {original:?} should be back");
    }
    for mask in &masks {
        assert!(!after.contains(mask.as_str()), "no mask should remain");
    }
}
