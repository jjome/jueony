//! A caption opened on an editing screen of its own, as 찾기 opens the one it found words in, and a
//! replacement made in it from outside.
use rhwp_wrap::*;

fn body(paragraph: usize) -> BodyParagraph {
    BodyParagraph { section: 0, paragraph }
}

fn caption(document: &Document) -> StoryParagraphInfo {
    document.story_paragraphs().into_iter().find(|info| info.kind == StoryKind::Caption).expect("a caption")
}

/// A document with a table whose caption below it ends in `words`.
fn captioned(words: &str) -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "표" }).unwrap();
    document.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: body(0), byte: 3 }, rows: 2, columns: 2 }).unwrap();
    let table = (0..3).find_map(|paragraph| document.tables_in_paragraph(body(paragraph)).ok()?.first().copied()).unwrap();
    document.edit_caption(BodyObjectAddress { anchor: table.anchor, control: table.control }, &CaptionEdit::Place(1)).unwrap();
    let line = caption(&document);
    let end = line.text.len();
    let edit = StoryEdit::Replace { changes: vec![(line.place, end..end, Some(words.to_owned()))], format: StoryFormat::default() };
    assert_eq!(document.apply_story_edit(&edit).unwrap().changed, 1);
    document
}

#[test]
fn a_caption_opens_on_a_screen_and_takes_what_was_edited_there() {
    let mut document = captioned("찾는 낱말");
    let line = caption(&document);
    let place = document.story_caption_place(&line.place).expect("the caption's place");
    assert!(place.is_caption());
    let screen = document.story_screen(EditedStory::TextBox(place), 0).unwrap();
    let mut inner = open_document(&screen.document).unwrap();
    let text = inner.story_paragraphs()[0].text.clone();
    assert_eq!(text, line.text, "the caption's own text is the screen's body");
    let from = text.find("낱말").unwrap();
    inner.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: from..text.len() }, replacement: "글" }).unwrap();
    let edited = inner.encode(DocumentFormat::Hwpx).unwrap();
    document.set_hidden_comment_story_in(&CommentParagraph::Whole(EditedStory::TextBox(place)), 0, &edited).unwrap();
    let changed = caption(&document);
    assert_eq!((changed.place.clone(), changed.text.clone()), (line.place, line.text.replace("낱말", "글")));
    assert_eq!(changed.controls.len(), line.controls.len(), "its number stays");
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(caption(&reopened).text, changed.text, "{format:?}");
    }
}

#[test]
fn only_a_caption_has_a_caption_screen() {
    let document = captioned("낱말");
    for info in document.story_paragraphs() {
        assert_eq!(document.story_caption_place(&info.place).is_some(), info.kind == StoryKind::Caption, "{:?}", info.kind);
    }
}
