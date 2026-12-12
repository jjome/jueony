//! Characters outside the Basic Multilingual Plane (한중일 통합 확장 한자-B and later), which
//! Shift+Alt+F10 types from a code: HWP and HWPX keep them as UTF-16 surrogate pairs.

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, PageRange, TextPosition, TextRange};

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    #[test]
    fn extension_b_code_swap_survives_hwp_and_hwpx() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = new_document(NewDocument::default()).unwrap();
            doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "x20000" }).unwrap();
            // The key's edit: the five digits become U+20000, then typing goes on after it.
            doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: BODY, bytes: 1..6 }, replacement: "\u{20000}" }).unwrap();
            let after = 1 + '\u{20000}'.len_utf8();
            doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: BODY, bytes: after..after }, replacement: "\u{2a6df}y" }).unwrap();
            let text = "x\u{20000}\u{2a6df}y";
            assert_eq!(doc.paragraph_text(BODY), Ok(text));

            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(BODY), Ok(text), "{format:?}");
            let layout = reopened.layout(PageRange(0..1)).unwrap();
            assert!(layout.pages[0].text.iter().any(|run| run.text.contains('\u{20000}')), "{format:?}");

            // A second round trip keeps them, and the other format reads them too.
            let again = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(again.paragraph_text(BODY), Ok(text));
            let other = match format { DocumentFormat::Hwp => DocumentFormat::Hwpx, _ => DocumentFormat::Hwp };
            assert_eq!(open_document(&again.encode(other).unwrap()).unwrap().paragraph_text(BODY), Ok(text));

            // The caret can sit after the pair and an edit there lands after it.
            let mut edited = again;
            let end = TextPosition { paragraph: BODY, byte: after };
            edited.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: BODY, bytes: end.byte..end.byte }, replacement: "-" }).unwrap();
            assert_eq!(edited.paragraph_text(BODY), Ok("x\u{20000}-\u{2a6df}y"));
        }
    }

    /// Reads files Hangul 2024 saved with `a`, U+20000 and `b` typed through its code key.
    /// `JUEONY_EXTB_FIXTURES` names the folder holding `extb.hwp` and `extb.hwpx`.
    #[test]
    #[ignore = "needs files saved by Hangul 2024"]
    fn opens_extension_b_saved_by_hangul() {
        let dir = std::path::PathBuf::from(std::env::var_os("JUEONY_EXTB_FIXTURES").unwrap());
        for name in ["extb.hwp", "extb.hwpx"] {
            let doc = open_document(&std::fs::read(dir.join(name)).unwrap()).unwrap();
            assert_eq!(doc.paragraph_text(BODY), Ok("a\u{20000}b"), "{name}");
        }
    }
}
