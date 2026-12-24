//! Translations between [`crate::text_format`] and the wrapper's shape and story requests.

use super::*;
use crate::text_format::{
    CharacterChange, FormatRequest, FormatTarget, NewList, NumberingSpec, ParagraphChange, ParagraphHead, StoryObject, TextLook,
};

fn engine_target(target: &FormatTarget) -> rhwp_wrap::FormatTarget {
    match target {
        FormatTarget::Body { start, end } => rhwp_wrap::FormatTarget::Body { start: engine_position(*start), end: engine_position(*end) },
        FormatTarget::Cell(span) => rhwp_wrap::FormatTarget::Cell(engine_conversion_span(span)),
        FormatTarget::Places(places) => rhwp_wrap::FormatTarget::Places(
            places.iter().map(|(place, bytes)| (engine_conversion_place(place), bytes.clone())).collect(),
        ),
    }
}

fn engine_script(script: crate::BodyScript) -> rhwp_wrap::BodyScript {
    match script {
        crate::BodyScript::Normal => rhwp_wrap::BodyScript::Normal,
        crate::BodyScript::Superscript => rhwp_wrap::BodyScript::Superscript,
        crate::BodyScript::Subscript => rhwp_wrap::BodyScript::Subscript,
    }
}

fn engine_metrics(metrics: crate::BodyCharacterMetrics) -> rhwp_wrap::BodyCharacterMetrics {
    rhwp_wrap::BodyCharacterMetrics {
        ratios: metrics.ratios, spacings: metrics.spacings, relative_sizes: metrics.relative_sizes, offsets: metrics.offsets,
    }
}

fn engine_effects(effects: crate::BodyCharacterEffects) -> rhwp_wrap::BodyCharacterEffects {
    rhwp_wrap::BodyCharacterEffects {
        outline: effects.outline, shadow: effects.shadow, shadow_x: effects.shadow_x, shadow_y: effects.shadow_y,
        shadow_color: effects.shadow_color, underline_top: effects.underline_top, underline_shape: effects.underline_shape, underline_color: effects.underline_color,
        strike_shape: effects.strike_shape, strike_color: effects.strike_color, emphasis: effects.emphasis, kerning: effects.kerning,
        emboss: effects.emboss, engrave: effects.engrave,
    }
}

fn engine_geometry(geometry: ParagraphGeometry) -> rhwp_wrap::ParagraphGeometry {
    rhwp_wrap::ParagraphGeometry {
        margin_left: geometry.margin_left, margin_right: geometry.margin_right, indent: geometry.indent,
        spacing_before: geometry.spacing_before, spacing_after: geometry.spacing_after,
    }
}

fn engine_breaking(breaking: ParagraphBreaking) -> rhwp_wrap::ParagraphBreaking {
    rhwp_wrap::ParagraphBreaking {
        korean_by_word: breaking.korean_by_word, english: breaking.english, minimum_space: breaking.minimum_space, grid: breaking.grid,
    }
}

fn engine_options(options: ParagraphOptions) -> rhwp_wrap::ParagraphOptions {
    rhwp_wrap::ParagraphOptions {
        kind: options.kind, level: options.level, widow_orphan: options.widow_orphan, keep_with_next: options.keep_with_next,
        keep_lines: options.keep_lines, page_break_before: options.page_break_before, vertical_align: options.vertical_align,
        font_line_height: options.font_line_height, single_line: options.single_line,
        auto_space_korean_english: options.auto_space_korean_english, auto_space_korean_number: options.auto_space_korean_number,
    }
}

fn engine_characters(change: &CharacterChange) -> rhwp_wrap::CharacterChange {
    rhwp_wrap::CharacterChange {
        bold: change.bold,
        italic: change.italic,
        underline: change.underline,
        strike: change.strike,
        script: change.script.map(engine_script),
        size: change.size,
        fonts: change.fonts,
        new_fonts: change.new_fonts.clone(),
        color: change.color,
        shade: change.shade,
        pen: change.pen,
        metrics: change.metrics.map(|(before, after)| (engine_metrics(before), engine_metrics(after))),
        effects: change.effects.map(|(before, after)| (engine_effects(before), engine_effects(after))),
        frame: change.frame.map(|frame| rhwp_wrap::CharacterFrame { sides: frame.sides, fill: frame.fill, pattern: frame.pattern }),
        size_step: change.size_step,
        spacing_step: change.spacing_step,
        ratio_step: change.ratio_step,
    }
}

fn engine_paragraphs(change: &ParagraphChange) -> rhwp_wrap::ParagraphChange {
    rhwp_wrap::ParagraphChange {
        alignment: change.alignment.map(engine_paragraph_alignment),
        geometry: change.geometry.map(|(before, after)| (engine_geometry(before), engine_geometry(after))),
        measure_step: change.measure_step,
        line_spacing: change.line_spacing,
        line_spacing_step: change.line_spacing_step,
        breaking: change.breaking.map(|(before, after)| (engine_breaking(before), engine_breaking(after))),
        options: change.options.map(|(before, after)| (engine_options(before), engine_options(after))),
        frame: change.frame.map(|frame| rhwp_wrap::ParagraphFrame {
            sides: frame.sides, fill: frame.fill, pattern: frame.pattern, spacing: frame.spacing,
            connect: frame.connect, ignore_margin: frame.ignore_margin,
        }),
        tabs: change.tabs.as_ref().map(|tabs| rhwp_wrap::ParagraphTabs {
            stops: tabs.stops.iter().map(|stop| rhwp_wrap::ParagraphTabStop {
                position: stop.position, alignment: stop.alignment, leader: stop.leader,
            }).collect(),
            auto_left: tabs.auto_left,
            auto_right: tabs.auto_right,
        }),
        style: change.style,
        head: change.head.map(|head| match head {
            ParagraphHead::None => rhwp_wrap::ParagraphHead::None,
            ParagraphHead::Outline(level) => rhwp_wrap::ParagraphHead::Outline(level),
            ParagraphHead::Number(id, level) => rhwp_wrap::ParagraphHead::Number(id, level),
            ParagraphHead::Bullet(id) => rhwp_wrap::ParagraphHead::Bullet(id),
        }),
    }
}

fn engine_list(list: &NewList) -> rhwp_wrap::NewList {
    match list {
        NewList::Numbering { spec, level } => rhwp_wrap::NewList::Numbering {
            spec: rhwp_wrap::NumberingSpec { levels: spec.levels.clone(), start: spec.start }, level: *level,
        },
        NewList::Bullet(character) => rhwp_wrap::NewList::Bullet(*character),
        NewList::CheckBullet(open, ticked) => rhwp_wrap::NewList::CheckBullet(*open, *ticked),
        NewList::PictureBullet(bytes) => rhwp_wrap::NewList::PictureBullet(bytes.clone()),
    }
}

impl RhwpWrap {
    pub(super) fn read_text_look(document: &Document, target: &FormatTarget) -> Result<TextLook, DocumentError> {
        let target = engine_target(target);
        let characters = document.character_look(&target).map_err(edit_error)?;
        let paragraph = document.paragraph_look(&target).map_err(edit_error)?;
        let (metrics, effects) = (characters.metrics, characters.effects);
        Ok(TextLook {
            bold: characters.bold,
            italic: characters.italic,
            underline: characters.underline,
            strike: characters.strike,
            script: match characters.script {
                rhwp_wrap::BodyScript::Normal => crate::BodyScript::Normal,
                rhwp_wrap::BodyScript::Superscript => crate::BodyScript::Superscript,
                rhwp_wrap::BodyScript::Subscript => crate::BodyScript::Subscript,
            },
            size: characters.size,
            fonts: characters.fonts,
            color: characters.color,
            shade: characters.shade,
            metrics: crate::BodyCharacterMetrics {
                ratios: metrics.ratios, spacings: metrics.spacings, relative_sizes: metrics.relative_sizes, offsets: metrics.offsets,
            },
            effects: crate::BodyCharacterEffects {
                outline: effects.outline, shadow: effects.shadow, shadow_x: effects.shadow_x, shadow_y: effects.shadow_y,
                shadow_color: effects.shadow_color, underline_top: effects.underline_top, underline_shape: effects.underline_shape, underline_color: effects.underline_color,
                strike_shape: effects.strike_shape, strike_color: effects.strike_color, emphasis: effects.emphasis,
                kerning: effects.kerning, emboss: effects.emboss, engrave: effects.engrave,
            },
            frame: crate::CharacterFrame { sides: characters.frame.sides, fill: characters.frame.fill, pattern: characters.frame.pattern },
            alignment: app_paragraph_alignment(paragraph.alignment),
            geometry: ParagraphGeometry {
                margin_left: paragraph.geometry.margin_left, margin_right: paragraph.geometry.margin_right, indent: paragraph.geometry.indent,
                spacing_before: paragraph.geometry.spacing_before, spacing_after: paragraph.geometry.spacing_after,
            },
            line_spacing: paragraph.line_spacing,
            breaking: ParagraphBreaking {
                korean_by_word: paragraph.breaking.korean_by_word, english: paragraph.breaking.english,
                minimum_space: paragraph.breaking.minimum_space, grid: paragraph.breaking.grid,
            },
            options: ParagraphOptions {
                kind: paragraph.options.kind, level: paragraph.options.level, widow_orphan: paragraph.options.widow_orphan,
                keep_with_next: paragraph.options.keep_with_next, keep_lines: paragraph.options.keep_lines,
                page_break_before: paragraph.options.page_break_before, vertical_align: paragraph.options.vertical_align,
                font_line_height: paragraph.options.font_line_height, single_line: paragraph.options.single_line,
                auto_space_korean_english: paragraph.options.auto_space_korean_english,
                auto_space_korean_number: paragraph.options.auto_space_korean_number,
            },
            paragraph_frame: crate::ParagraphFrame {
                sides: paragraph.frame.sides, fill: paragraph.frame.fill, pattern: paragraph.frame.pattern,
                spacing: paragraph.frame.spacing, connect: paragraph.frame.connect, ignore_margin: paragraph.frame.ignore_margin,
            },
            tabs: ParagraphTabs {
                stops: paragraph.tabs.stops.iter().map(|stop| ParagraphTabStop {
                    position: stop.position, alignment: stop.alignment, leader: stop.leader,
                }).collect(),
                auto_left: paragraph.tabs.auto_left,
                auto_right: paragraph.tabs.auto_right,
            },
            style: paragraph.style,
            head: match paragraph.head {
                rhwp_wrap::ParagraphHead::None => ParagraphHead::None,
                rhwp_wrap::ParagraphHead::Outline(level) => ParagraphHead::Outline(level),
                rhwp_wrap::ParagraphHead::Number(id, level) => ParagraphHead::Number(id, level),
                rhwp_wrap::ParagraphHead::Bullet(id) => ParagraphHead::Bullet(id),
            },
        })
    }

    pub(super) fn change_text_shapes(document: &mut Document, request: &FormatRequest) -> Result<bool, DocumentError> {
        let target = engine_target(&request.target);
        match &request.new_list {
            Some(list) => document.give_new_list(&target, &engine_list(list)),
            None => document.change_format(&target, &engine_characters(&request.characters), &engine_paragraphs(&request.paragraphs)),
        }.map_err(edit_error)
    }

    pub(super) fn list_format_places(
        document: &Document, target: &FormatTarget,
    ) -> Result<Vec<(crate::ConversionPlace, Range<usize>)>, DocumentError> {
        let places = document.format_places(&engine_target(target)).map_err(edit_error)?;
        Ok(places.into_iter().map(|(place, bytes)| (app_conversion_place(place), bytes)).collect())
    }

    pub(super) fn read_numbering_spec(document: &Document, id: u16) -> Option<NumberingSpec> {
        document.numbering_spec(id).map(|spec| NumberingSpec { levels: spec.levels, start: spec.start })
    }

    pub(super) fn put_in_story(
        document: &mut Document, place: &crate::ConversionPlace, byte: usize, object: &StoryObject,
    ) -> Result<usize, DocumentError> {
        let length = |length: PageLength| rhwp_wrap::PageLength(length.0);
        let field;
        let object = match object {
            StoryObject::Png { width, height, bytes } =>
                rhwp_wrap::StoryObject::Png { width: length(*width), height: length(*height), bytes },
            StoryObject::Ole { storage, width, height, icon, link } =>
                rhwp_wrap::StoryObject::Ole { storage, width: length(*width), height: length(*height), icon: *icon, link: *link },
            StoryObject::Shape { kind, width, height, text } =>
                rhwp_wrap::StoryObject::Shape { kind: *kind, width: length(*width), height: length(*height), text },
            StoryObject::Form { kind } => rhwp_wrap::StoryObject::Form { kind: *kind },
            StoryObject::Field { spec, editable } => {
                field = engine_field_input(spec.clone());
                rhwp_wrap::StoryObject::Field { input: &field, editable: *editable }
            }
            StoryObject::InputField { guide } => rhwp_wrap::StoryObject::InputField { guide },
            StoryObject::Hyperlink { text, uri } => rhwp_wrap::StoryObject::Hyperlink { text, uri },
            StoryObject::Equation { script } => rhwp_wrap::StoryObject::Equation { script },
            StoryObject::Table { rows, columns } => rhwp_wrap::StoryObject::Table { rows: *rows, columns: *columns },
        };
        document.insert_in_story(&engine_conversion_place(place), byte, object).map_err(edit_error)
    }
}
