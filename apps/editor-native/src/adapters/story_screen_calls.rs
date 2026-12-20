//! 바탕쪽 and 머리말/꼬리말 editing screens: the wrapper's calls in Jueony's own values.

use super::*;
use super::page_drawings::{app_path, engine_path};
use crate::story_screens::{DocumentStories, EditedStory, MasterPageChange, MasterPageInfo, MasterPageKind, StoryScreen, TextBoxPlace};

pub(super) fn engine_story(story: EditedStory) -> rhwp_wrap::EditedStory {
    match story {
        EditedStory::MasterPage { section, index } => rhwp_wrap::EditedStory::MasterPage { section, index },
        EditedStory::HeaderFooter(address) => rhwp_wrap::EditedStory::HeaderFooter(engine_footer(address)),
        EditedStory::TextBox(place) => rhwp_wrap::EditedStory::TextBox(engine_box(place)),
    }
}

pub(super) fn engine_box(place: TextBoxPlace) -> rhwp_wrap::TextBoxPlace {
    // The same limits on both sides, so the place always fits.
    let path = engine_path(&place.path());
    let made = if place.is_caption() { rhwp_wrap::TextBoxPlace::caption(&path) } else { rhwp_wrap::TextBoxPlace::new(&path, place.children()) };
    made.expect("a place made from the engine's")
}

pub(super) fn app_story(story: rhwp_wrap::EditedStory) -> EditedStory {
    match story {
        rhwp_wrap::EditedStory::MasterPage { section, index } => EditedStory::MasterPage { section, index },
        rhwp_wrap::EditedStory::HeaderFooter(address) => EditedStory::HeaderFooter(footer_address(address)),
        rhwp_wrap::EditedStory::TextBox(place) => EditedStory::TextBox(app_box(place).expect("a place the engine made")),
    }
}

pub(super) fn app_box(place: rhwp_wrap::TextBoxPlace) -> Option<TextBoxPlace> {
    let path = rhwp_wrap::ObjectPath {
        section: place.anchor.section, paragraph: place.anchor.paragraph, steps: place.steps().to_vec(), control: place.control,
    };
    if place.is_caption() { TextBoxPlace::caption(&app_path(&path)) } else { TextBoxPlace::new(&app_path(&path), place.children()) }
}

pub(super) fn text_box_at(document: &Document, page: u32, x: f64, y: f64) -> Option<TextBoxPlace> {
    document.text_box_at(page, x, y).and_then(app_box)
}

pub(super) fn text_box_of(document: &Document, path: &crate::ObjectPath) -> Option<TextBoxPlace> {
    document.text_box_of(&engine_path(path)).and_then(app_box)
}

fn engine_kind(kind: MasterPageKind) -> rhwp_wrap::MasterPageKind {
    use rhwp_wrap::MasterPageKind as Engine;
    match kind {
        MasterPageKind::Both => Engine::Both,
        MasterPageKind::Odd => Engine::Odd,
        MasterPageKind::Even => Engine::Even,
        MasterPageKind::Last => Engine::Last,
        MasterPageKind::Page(number) => Engine::Page(number),
    }
}

fn app_master(info: rhwp_wrap::MasterPageInfo) -> MasterPageInfo {
    use rhwp_wrap::MasterPageKind as Engine;
    let rhwp_wrap::MasterPageInfo { section, index, kind, overlap, front } = info;
    let kind = match kind {
        Engine::Both => MasterPageKind::Both,
        Engine::Odd => MasterPageKind::Odd,
        Engine::Even => MasterPageKind::Even,
        Engine::Last => MasterPageKind::Last,
        Engine::Page(number) => MasterPageKind::Page(number),
    };
    MasterPageInfo { section, index, kind, overlap, front }
}

fn engine_kind_of_story(kind: HeaderFooterKind) -> rhwp_wrap::HeaderFooterKind {
    match kind {
        HeaderFooterKind::Header => rhwp_wrap::HeaderFooterKind::Header,
        HeaderFooterKind::Footer => rhwp_wrap::HeaderFooterKind::Footer,
    }
}

pub(super) fn document_stories(document: &Document) -> DocumentStories {
    DocumentStories {
        masters: document.master_pages().into_iter().map(app_master).collect(),
        header_footers: document.header_footers().into_iter().map(footer_address).collect(),
        hidden_on_first: document.masters_hidden_on_first_pages(),
    }
}

pub(super) fn page_master(document: &Document, page: u32) -> Option<MasterPageInfo> {
    document.page_master(page).map(app_master)
}

pub(super) fn shown_header_footer(document: &Document, page: u32, kind: HeaderFooterKind) -> Option<HeaderFooterAddress> {
    document.shown_header_footer(page, engine_kind_of_story(kind)).map(footer_address)
}

pub(super) fn story_screen(document: &Document, story: EditedStory, page: u32) -> Result<StoryScreen, DocumentError> {
    let rhwp_wrap::StoryScreen { document, backdrop, page, area, frame, turn } = document.story_screen(engine_story(story), page).map_err(edit_error)?;
    Ok(StoryScreen { document, backdrop, page, area, frame, turn })
}

pub(super) fn change_master_pages(document: &mut Document, change: MasterPageChange) -> Result<Option<EditedStory>, DocumentError> {
    use rhwp_wrap::MasterPageChange as Engine;
    let change = match change {
        MasterPageChange::Create { section, kind, overlap, front, whole } => Engine::Create { section, kind: engine_kind(kind), overlap, front, whole },
        MasterPageChange::Delete { section, index } => Engine::Delete { section, index },
        MasterPageChange::DeleteSection { section } => Engine::DeleteSection { section },
        MasterPageChange::DeleteAll => Engine::DeleteAll,
        MasterPageChange::SetFront { section, index, on } => Engine::SetFront { section, index, on },
        MasterPageChange::SetOverlap { section, index, on } => Engine::SetOverlap { section, index, on },
        MasterPageChange::SetHideFirst { section, on } => Engine::SetHideFirst { section, on },
        MasterPageChange::Copy { from, to } => Engine::Copy { from, to },
        MasterPageChange::Unlink { section, from } => Engine::Unlink { section, from },
    };
    document.change_master_pages(change).map(|story| story.map(app_story)).map_err(edit_error)
}

pub(super) fn create_story_header_footer(
    document: &mut Document, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
) -> Result<HeaderFooterAddress, DocumentError> {
    let pages = match pages {
        HeaderFooterPages::All => rhwp_wrap::HeaderFooterPages::All,
        HeaderFooterPages::Even => rhwp_wrap::HeaderFooterPages::Even,
        HeaderFooterPages::Odd => rhwp_wrap::HeaderFooterPages::Odd,
    };
    document.create_story_header_footer(section, engine_kind_of_story(kind), pages, engine_template(template)).map(footer_address).map_err(edit_error)
}

fn engine_template(template: HeaderFooterTemplate) -> rhwp_wrap::HeaderFooterTemplate {
    use rhwp_wrap::HeaderFooterTemplate as Engine;
    match template {
        HeaderFooterTemplate::Empty => Engine::Empty,
        HeaderFooterTemplate::PageNumberLeft => Engine::PageNumberLeft,
        HeaderFooterTemplate::PageNumberCenter => Engine::PageNumberCenter,
        HeaderFooterTemplate::PageNumberRight => Engine::PageNumberRight,
        HeaderFooterTemplate::PageNumberAndFileName => Engine::PageNumberAndFileName,
        HeaderFooterTemplate::FileNameAndPageNumber => Engine::FileNameAndPageNumber,
    }
}

pub(super) fn insert_page_number(document: &mut Document, at: TextPosition, total: bool) -> Result<TextPosition, DocumentError> {
    document.insert_page_number(engine_position(at), total).map(app_position).map_err(edit_error)
}
