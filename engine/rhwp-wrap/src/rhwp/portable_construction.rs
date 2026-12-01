//! N011: portable v1 JSON style packages whose shapes the target lacks.
//!
//! The strict import binds each requested style to an existing shape pair
//! with exactly the same portable projection. When that is refused, this
//! module builds the missing paragraph shape, character shape, tab definition
//! and basic border from the package values on top of the target's base style,
//! appends them, and requires the portable projection of every built style to
//! equal the request before the edit is installed. Fonts are resolved by name;
//! a name the target lacks is declared in its language slot. An outline level
//! links the built shape to the target section outline, whose definition must
//! project to the package's definition.

use super::*;

impl EngineDocument {
    /// Imports a portable package, building the shapes the target lacks.
    pub(crate) fn import_portable_styles_constructing(
        &mut self, package: &crate::PortableStylePackage, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let entries: Vec<(&crate::PortableParagraphStyleDefinition, Option<usize>)> = match package {
            crate::PortableStylePackage::Paragraphs(styles) => {
                if !(1..=64).contains(&styles.len()) || styles.iter().any(|entry| entry.next_package_index >= styles.len()) {
                    return Err(unsupported);
                }
                styles.iter().map(|entry| (&entry.definition, Some(entry.next_package_index))).collect()
            }
            crate::PortableStylePackage::Character(style) => vec![(style, None)],
        };
        let strict = match package {
            crate::PortableStylePackage::Paragraphs(_) => {
                let pairs: Vec<_> = entries.iter().map(|(style, next)| (*style, next.unwrap_or(0))).collect();
                self.import_portable_paragraph_styles(&pairs, saved_format)
            }
            crate::PortableStylePackage::Character(style) => {
                self.import_portable_character_style(style, saved_format).map(|id| vec![id])
            }
        };
        match strict {
            Err(EditDocumentError::UnsupportedContent) => {}
            outcome => return outcome,
        }

        let format = self.opened_format.or(saved_format).ok_or(unsupported)?;
        self.check_style_reference_resources()?;
        let document = self.core.document();
        let info = &document.doc_info;
        let (base_para, base_chars) = style_shapes(info, 0)?;
        let base_para = info.para_shapes[usize::from(base_para)].clone();
        let base_chars = info.char_shapes[usize::from(base_chars)].clone();
        let mut planned = info.clone();
        let original = OriginalCounts::of(&planned);
        let first = info.styles.len();
        let ids = (first..first + entries.len()).map(u8::try_from)
            .collect::<Result<Vec<_>, _>>().map_err(|_| unsupported)?;
        let mut local_names = info.styles.iter().map(|style| normalized_style_name(&style.local_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        let mut english_names = info.styles.iter().map(|style| normalized_style_name(&style.english_name))
            .collect::<Result<std::collections::HashSet<_>, _>>()?;

        let mut added = Vec::with_capacity(entries.len());
        for (requested, next) in &entries {
            let chars = portable_character_record(&mut planned, &requested.character, &base_chars)?;
            let (style_type, para, next_style_id) = match next {
                Some(next) => (0, portable_paragraph_record(&mut planned, &requested.paragraph, &base_para)?, ids[*next]),
                None => (1, 0, 0),
            };
            added.push(Style {
                raw_data: None,
                local_name: portable_import_name(&requested.name, false, &mut local_names)?,
                english_name: portable_import_name(&requested.english_name, true, &mut english_names)?,
                style_type,
                next_style_id,
                lang_id: 1042,
                para_shape_id: para,
                char_shape_id: chars,
                lock_form: false,
            });
        }

        // The built records must project back to exactly the requested values.
        let mut staged = document.clone();
        staged.doc_info = planned.clone();
        staged.doc_info.styles.extend(added.iter().cloned());
        let mut core = DocumentCore::new_empty();
        core.set_document(staged);
        let outline = std::cell::OnceCell::new();
        for ((requested, next), style) in entries.iter().zip(&added) {
            let matches = match next {
                Some(_) => portable_paragraph_shapes(&core, format, &outline, style.para_shape_id, style.char_shape_id)
                    .is_ok_and(|(para, chars)| para == requested.paragraph && chars == requested.character),
                None => portable_character_shape(&planned, style.char_shape_id).is_ok_and(|chars| chars == requested.character),
            };
            if !matches {
                return Err(unsupported);
            }
        }
        self.install_copied_styles(planned, original, added, format).map(|first| {
            (0..entries.len()).map(|offset| first + offset as u8).collect()
        })
    }
}

fn portable_color(value: &serde_json::Value) -> Result<u32, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let hex = value.as_str().and_then(|text| text.strip_prefix('#')).filter(|hex| hex.len() == 6)
        .ok_or(unsupported)?;
    let channel = |at: usize| u32::from_str_radix(&hex[at..at + 2], 16).map_err(|_| unsupported);
    // Portable colours are #rrggbb. Records store blue, green, red from high to low.
    Ok(channel(0)? | (channel(2)? << 8) | (channel(4)? << 16))
}

fn portable_integer<T: TryFrom<i64>>(value: &serde_json::Value) -> Result<T, EditDocumentError> {
    value.as_i64().and_then(|number| T::try_from(number).ok()).ok_or(EditDocumentError::UnsupportedContent)
}

fn portable_flag(value: &serde_json::Value) -> Result<bool, EditDocumentError> {
    value.as_bool().ok_or(EditDocumentError::UnsupportedContent)
}

fn portable_array<T: TryFrom<i64> + Copy + Default, const N: usize>(
    value: &serde_json::Value,
) -> Result<[T; N], EditDocumentError> {
    let items = value.as_array().filter(|items| items.len() == N).ok_or(EditDocumentError::UnsupportedContent)?;
    let mut array = [T::default(); N];
    for (slot, item) in array.iter_mut().zip(items) {
        *slot = portable_integer(item)?;
    }
    Ok(array)
}

/// Declares a face the package names but the target lacks, in one language
/// slot. The declaration copies a portable face of that slot (no substitute,
/// embedding or asset) and drops what belongs to that face alone: its default
/// and alternative names and its PANOSE type information.
fn declare_portable_font(planned: &mut DocInfo, language: usize, name: &str) -> Result<usize, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    if !portable_style_label(name, false) || name.trim() != name {
        return Err(unsupported);
    }
    let faces = planned.font_faces.get(language).ok_or(unsupported)?;
    let template = (0..faces.len())
        .find(|&id| u16::try_from(id).is_ok_and(|id| portable_font_name(planned, language, id).is_some()))
        .ok_or(unsupported)?;
    let mut font = planned.font_faces[language][template].clone();
    font.name = name.to_owned();
    font.raw_data = None;
    font.alt_name = None;
    font.default_name = None;
    font.type_info = None;
    let faces = &mut planned.font_faces[language];
    faces.push(font);
    Ok(faces.len() - 1)
}

/// Builds a basic solid border with a solid unpatterned fill, or reuses an
/// equal record. Package decorations carry only this shape.
fn portable_border(planned: &mut DocInfo, decoration: &serde_json::Value) -> Result<u16, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let side = &decoration["borderLeft"];
    if ["borderRight", "borderTop", "borderBottom"].iter().any(|key| decoration[*key] != *side)
        || side["type"].as_i64() != Some(1) || decoration["fillType"] != "solid" || decoration["patternType"].as_i64() != Some(-1)
    {
        return Err(unsupported);
    }
    let line = BorderLine { line_type: BorderLineType::Solid, width: portable_integer(&side["width"])?, color: portable_color(&side["color"])? };
    let border = BorderFill {
        borders: [line; 4],
        fill: Fill {
            fill_type: FillType::Solid,
            solid: Some(SolidFill {
                background_color: portable_color(&decoration["fillColor"])?,
                pattern_color: portable_color(&decoration["patternColor"])?,
                pattern_type: -1,
            }),
            ..Fill::default()
        },
        ..BorderFill::default()
    };
    let wanted = border_fingerprint(&border, true);
    if let Some(index) = planned.border_fills.iter().position(|candidate| {
        candidate.fill.image.is_none() && border_fingerprint(candidate, true) == wanted
    }) {
        return u16::try_from(index + 1).map_err(|_| unsupported);
    }
    planned.border_fills.push(border);
    u16::try_from(planned.border_fills.len()).map_err(|_| unsupported)
}

/// Resolves the requested character values to an existing record with the
/// same projection, or builds one on the base record.
fn portable_character_record(
    planned: &mut DocInfo, requested: &serde_json::Value, base: &CharShape,
) -> Result<u16, EditDocumentError> {
    use ::rhwp::model::style::UnderlineType;
    let unsupported = EditDocumentError::UnsupportedContent;
    let existing: Vec<u16> = (0..planned.char_shapes.len()).filter_map(|id| u16::try_from(id).ok())
        .filter(|&id| portable_character_shape(planned, id).is_ok_and(|shape| shape == *requested))
        .take(2).collect();
    match existing.as_slice() {
        [id] => return Ok(*id),
        [] => {}
        _ => return Err(unsupported),
    }
    let names = requested["fontFamilies"].as_array().filter(|names| names.len() == 7).ok_or(unsupported)?;
    let mut font_ids = [0u16; 7];
    for (language, (slot, name)) in font_ids.iter_mut().zip(names).enumerate() {
        let name = name.as_str().ok_or(unsupported)?;
        let faces = planned.font_faces.get(language).ok_or(unsupported)?;
        let id = match faces.iter().position(|face| face.name == name) {
            Some(id) => id,
            None => declare_portable_font(planned, language, name)?,
        };
        *slot = u16::try_from(id).map_err(|_| unsupported)?;
    }
    let border = match requested.get("decoration") {
        Some(decoration) => portable_border(planned, decoration)?,
        None if portable_empty_border(planned, base.border_fill_id) => base.border_fill_id,
        None => return Err(unsupported),
    };
    let underline = match requested["underlineType"].as_str() {
        Some("None") => UnderlineType::None,
        Some("Bottom") => UnderlineType::Bottom,
        Some("Top") => UnderlineType::Top,
        _ => return Err(unsupported),
    };
    let shade = match requested["shadeColor"].as_str() {
        // The projection writes the no-shade sentinel as white.
        Some("#ffffff") => u32::MAX,
        _ => portable_color(&requested["shadeColor"])?,
    };
    let mods = CharShapeMods {
        font_ids: Some(font_ids),
        base_size: Some(portable_integer(&requested["fontSize"])?),
        bold: Some(portable_flag(&requested["bold"])?),
        italic: Some(portable_flag(&requested["italic"])?),
        underline_type: Some(underline),
        underline_color: Some(portable_color(&requested["underlineColor"])?),
        strikethrough: Some(portable_flag(&requested["strikethrough"])?),
        strike_color: Some(portable_color(&requested["strikeColor"])?),
        text_color: Some(portable_color(&requested["textColor"])?),
        shade_color: Some(shade),
        shadow_type: Some(portable_integer(&requested["shadowType"])?),
        shadow_color: Some(portable_color(&requested["shadowColor"])?),
        shadow_offset_x: Some(portable_integer(&requested["shadowOffsetX"])?),
        shadow_offset_y: Some(portable_integer(&requested["shadowOffsetY"])?),
        outline_type: Some(portable_integer(&requested["outlineType"])?),
        subscript: Some(portable_flag(&requested["subscript"])?),
        superscript: Some(portable_flag(&requested["superscript"])?),
        emboss: Some(portable_flag(&requested["emboss"])?),
        engrave: Some(portable_flag(&requested["engrave"])?),
        emphasis_dot: Some(portable_integer(&requested["emphasisDot"])?),
        underline_shape: Some(portable_integer(&requested["underlineShape"])?),
        strike_shape: Some(portable_integer(&requested["strikeShape"])?),
        kerning: Some(portable_flag(&requested["kerning"])?),
        ratios: Some(portable_array(&requested["ratios"])?),
        spacings: Some(portable_array(&requested["spacings"])?),
        relative_sizes: Some(portable_array(&requested["relativeSizes"])?),
        char_offsets: Some(portable_array(&requested["charOffsets"])?),
        border_fill_id: Some(border),
        ..CharShapeMods::default()
    };
    let mut shape = mods.apply_to(base);
    shape.raw_data = None;
    let id = u16::try_from(planned.char_shapes.len()).map_err(|_| unsupported)?;
    planned.char_shapes.push(shape);
    if portable_character_shape(planned, id).ok().as_ref() != Some(requested) {
        return Err(unsupported);
    }
    Ok(id)
}

/// Builds the requested paragraph values on the base record, reusing an equal
/// record, tab definition or border when one exists.
fn portable_paragraph_record(
    planned: &mut DocInfo, requested: &serde_json::Value, base: &ParaShape,
) -> Result<u16, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    if requested["lineSpacingType"] != "Percent"
        || requested["spacingBefore"].as_i64() != Some(0) || requested["spacingAfter"].as_i64() != Some(0)
        || requested["singleLine"] != false || requested["borderConnect"] != false || requested["borderIgnoreMargin"] != false
        || base.head_type != HeadType::None || base.numbering_id != 0 || !raw_shape_can_rebuild(base)
    {
        return Err(unsupported);
    }
    // An outline level links the shape to the target section outline. The
    // final projection check compares that definition with the package.
    let outline = match requested.get("outline") {
        Some(outline) => Some(portable_integer::<u8>(&outline["level"]).ok().filter(|level| *level <= 6).ok_or(unsupported)?),
        None => None,
    };
    let alignment = match requested["alignment"].as_str() {
        Some("justify") => Alignment::Justify,
        Some("left") => Alignment::Left,
        Some("right") => Alignment::Right,
        Some("center") => Alignment::Center,
        Some("distribute") => Alignment::Distribute,
        Some("distribute-space") => Alignment::Split,
        _ => return Err(unsupported),
    };
    // Portable horizontal geometry is one-decimal CSS pixels at 150 units each.
    let horizontal = |key: &str| -> Result<i32, EditDocumentError> {
        let pixels = requested[key].as_f64().ok_or(unsupported)?;
        let units = (pixels * 150.0).round();
        if (units - pixels * 150.0).abs() > 1e-6 || !(-150_000.0..=150_000.0).contains(&units) {
            return Err(unsupported);
        }
        Ok(units as i32)
    };
    let tab = match requested.get("tabs") {
        Some(tabs) => {
            let stops = tabs["stops"].as_array().ok_or(unsupported)?.iter().map(|stop| Ok(TabItem {
                position: portable_integer(&stop["position"])?,
                tab_type: portable_integer(&stop["type"])?,
                fill_type: portable_integer(&stop["fill"])?,
            })).collect::<Result<Vec<_>, EditDocumentError>>()?;
            let (left, right) = (portable_flag(&tabs["autoLeft"])?, portable_flag(&tabs["autoRight"])?);
            TabDef {
                raw_data: None, attr: u32::from(left) | (u32::from(right) << 1), tabs: stops,
                auto_tab_left: left, auto_tab_right: right,
            }
        }
        None => TabDef { raw_data: None, attr: 0, tabs: Vec::new(), auto_tab_left: false, auto_tab_right: false },
    };
    let tab_id = match planned.tab_defs.iter().position(|candidate| *candidate == tab) {
        Some(index) => u16::try_from(index).map_err(|_| unsupported)?,
        None => {
            planned.tab_defs.push(tab);
            u16::try_from(planned.tab_defs.len() - 1).map_err(|_| unsupported)?
        }
    };
    let border = match requested.get("decoration") {
        Some(decoration) if decoration["borderSpacing"] == serde_json::json!([0, 0, 0, 0]) => {
            portable_border(planned, decoration)?
        }
        Some(_) => return Err(unsupported),
        None if portable_empty_border(planned, base.border_fill_id) => base.border_fill_id,
        None => return Err(unsupported),
    };
    let mods = ParaShapeMods {
        alignment: Some(alignment),
        line_spacing: Some(portable_integer(&requested["lineSpacing"])?),
        line_spacing_type: Some(LineSpacingType::Percent),
        margin_left: Some(horizontal("marginLeft")?),
        margin_right: Some(horizontal("marginRight")?),
        indent: Some(horizontal("indent")?),
        spacing_before: Some(0),
        spacing_after: Some(0),
        widow_orphan: Some(portable_flag(&requested["widowOrphan"])?),
        keep_with_next: Some(portable_flag(&requested["keepWithNext"])?),
        keep_lines: Some(portable_flag(&requested["keepLines"])?),
        page_break_before: Some(portable_flag(&requested["pageBreakBefore"])?),
        font_line_height: Some(portable_flag(&requested["fontLineHeight"])?),
        auto_space_kr_en: Some(portable_flag(&requested["autoSpaceKrEn"])?),
        auto_space_kr_num: Some(portable_flag(&requested["autoSpaceKrNum"])?),
        vertical_align: Some(portable_integer(&requested["verticalAlign"])?),
        english_break_unit: Some(portable_integer(&requested["englishBreakUnit"])?),
        korean_break_unit: Some(portable_integer(&requested["koreanBreakUnit"])?),
        head_type: Some(if outline.is_some() { HeadType::Outline } else { HeadType::None }),
        para_level: Some(outline.unwrap_or(0)),
        tab_def_id: Some(tab_id),
        border_fill_id: Some(border),
        border_spacing: Some([0; 4]),
        ..ParaShapeMods::default()
    };
    let mut shape = mods.apply_to(base);
    shape.line_spacing_v2 = shape.line_spacing as u32;
    shape.raw_data = None;
    // Keep `attr1` as the HWP writer packs it from the fields, so an equal
    // record read back from a file is recognised and reopening agrees.
    shape.attr1 = canonical_para_attr(&shape);
    if let Some(index) = planned.para_shapes.iter().position(|candidate| *candidate == shape) {
        return u16::try_from(index).map_err(|_| unsupported);
    }
    planned.para_shapes.push(shape);
    u16::try_from(planned.para_shapes.len() - 1).map_err(|_| unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewDocument;

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    #[test]
    fn n011_portable_package_builds_missing_paragraph_and_character_shapes_in_both_formats() {
        for format in FORMATS {
            // A new document saved straight to HWP keeps template DocInfo
            // records the portable ports refuse, so the blank goes through HWPX.
            let fresh = crate::new_document(NewDocument::default()).unwrap();
            let blank = crate::open_document(&fresh.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            let source = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let base = source.body_paragraph_style(BODY).unwrap();
            let package: serde_json::Value = serde_json::from_slice(
                &source.inner.export_portable_paragraph_styles(&[base], false, None).unwrap(),
            ).unwrap();
            let mut style = package["styles"][0].clone();
            style["para"]["alignment"] = serde_json::json!("center");
            style["para"]["marginLeft"] = serde_json::json!(12.5);
            style["para"]["keepWithNext"] = serde_json::json!(true);
            style["para"]["tabs"] = serde_json::json!({"autoLeft": false, "autoRight": false, "stops": [
                {"position": 8000, "type": 1, "fill": 0},
            ]});
            style["char"]["fontSize"] = serde_json::json!(1350);
            style["char"]["bold"] = serde_json::json!(true);
            style["char"]["textColor"] = serde_json::json!("#1a2b3c");
            // The public definition type has no Clone, so each package builds its own.
            let definition = |character: serde_json::Value| crate::PortableParagraphStyleDefinition {
                name: "합성 패키지 스타일".into(),
                english_name: String::new(),
                paragraph: style["para"].clone(),
                character,
            };
            let package = crate::PortableStylePackage::Paragraphs(vec![crate::PortableParagraphStyleEntry {
                definition: definition(style["char"].clone()), next_package_index: 0,
            }]);

            let mut target = crate::open_document(&blank.encode(format).unwrap()).unwrap();
            let before = target.encode(format).unwrap();
            assert_eq!(target.import_portable_styles(&package), Err(EditDocumentError::UnsupportedContent), "{format:?}");
            let checkpoint = target.checkpoint().unwrap();
            let ids = target.inner.import_portable_styles_constructing(&package, None)
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(ids.len(), 1);
            let mut reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let exported: serde_json::Value = serde_json::from_slice(
                &reopened.inner.export_portable_paragraph_styles(&[ids[0]], false, None).unwrap(),
            ).unwrap();
            assert_eq!(exported["styles"][0]["para"], style["para"], "{format:?}");
            assert_eq!(exported["styles"][0]["char"], style["char"], "{format:?}");
            assert_eq!(reopened.next_paragraph_style(ids[0]), Ok(Some(ids[0])));
            assert!(reopened.set_body_paragraph_style(BODY, ids[0]).unwrap().changed);
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(format).unwrap() == before);

            // A font name the target does not declare is declared in its slot.
            let mut unknown = style["char"].clone();
            unknown["fontFamilies"][0] = serde_json::json!("Jueony 새 글꼴");
            let declared = crate::PortableStylePackage::Character(definition(unknown.clone()));
            let checkpoint = target.checkpoint().unwrap();
            let ids = target.inner.import_portable_styles_constructing(&declared, None)
                .unwrap_or_else(|error| panic!("{format:?} font: {error:?}"));
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let exported: serde_json::Value = serde_json::from_slice(
                &reopened.inner.export_portable_styles(ids[0], None).unwrap(),
            ).unwrap();
            assert_eq!(exported["styles"][0]["char"], unknown, "{format:?}");
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(format).unwrap() == before);

            // A name that is not a valid face name is refused unchanged.
            let mut invalid = style["char"].clone();
            invalid["fontFamilies"][0] = serde_json::json!("제어\u{7}문자");
            let refused = crate::PortableStylePackage::Character(definition(invalid));
            assert_eq!(target.inner.import_portable_styles_constructing(&refused, None), Err(EditDocumentError::UnsupportedContent));
            assert!(target.encode(format).unwrap() == before);
        }
    }


    /// A document with an outline style that portable v1 can carry. The
    /// template outline styles cannot be exported: their 2000-unit left margin
    /// is not a tenth of a pixel and their minimum space (`condense="20"`) has
    /// no v1 value. As in the exact outline import test, the section outline is
    /// a basic seven-level definition without head markers, which the engine
    /// certifies in both formats.
    fn portable_outline_seed() -> (EngineDocument, u8) {
        let fresh = crate::new_document(NewDocument::default()).unwrap();
        let mut seed = EngineDocument::open(&fresh.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        seed.replace_text(crate::TextRange { paragraph: BODY, bytes: 0..0 }, "개요 원본").unwrap();
        let numbering = seed.create_basic_numbering(BODY, BasicNumbering {
            pattern: BasicNumberingPattern::Parenthesized, level: 6, start: 23,
        }).unwrap();
        seed.set_body_paragraph_numbering(BODY, None).unwrap();
        let section = &mut seed.core.document_mut().sections[0];
        section.section_def.outline_numbering_id = numbering;
        let mut owners = section.paragraphs[0].controls.iter_mut().filter_map(|control| match control {
            Control::SectionDef(owner) => Some(owner),
            _ => None,
        });
        owners.next().unwrap().outline_numbering_id = numbering;
        assert!(owners.next().is_none());
        seed.set_body_paragraph_outline(BODY, Some(6)).unwrap();
        let model = seed.core.document();
        let para = model.sections[0].paragraphs[0].para_shape_id;
        let chars = model.doc_info.styles[0].char_shape_id;
        let style = seed.add_style_definition("합성 개요", 0, para, chars, None, None).unwrap();
        let resources = &mut seed.core.document_mut().doc_info;
        let definition = &mut resources.numberings[usize::from(numbering - 1)];
        for head in &mut definition.heads {
            head.char_shape_id = u32::MAX;
        }
        definition.raw_data = None;
        definition.raw_para_heads = None;
        definition.raw_para_heads_namespaces = None;
        resources.raw_stream_dirty = true;
        (seed, style)
    }

    fn outline_package(
        paragraph: &serde_json::Value, character: &serde_json::Value, name: &str,
    ) -> crate::PortableStylePackage {
        crate::PortableStylePackage::Paragraphs(vec![crate::PortableParagraphStyleEntry {
            definition: crate::PortableParagraphStyleDefinition {
                name: name.into(), english_name: String::new(),
                paragraph: paragraph.clone(), character: character.clone(),
            },
            next_package_index: 0,
        }])
    }

    #[test]
    fn n011_portable_outline_style_builds_a_shape_linked_to_the_target_outline() {
        let (seed, outline_style) = portable_outline_seed();
        let mut hwpx_request = None;
        for format in FORMATS {
            let bytes = seed.encode(format).unwrap();
            let source = crate::open_document(&bytes).unwrap();
            let package: serde_json::Value = serde_json::from_slice(
                &source.inner.export_portable_paragraph_styles(&[outline_style], false, None)
                    .unwrap_or_else(|error| panic!("{format:?} export: {error:?}")),
            ).unwrap();
            let style = &package["styles"][0];
            assert_eq!(style["name"], "합성 개요");
            assert_eq!(style["para"]["outline"]["level"], 6);
            // HWP stores seven outline levels; HWPX stores ten.
            let levels = if format == DocumentFormat::Hwp { 7 } else { 10 };
            assert_eq!(style["para"]["outline"]["definition"]["levels"].as_array().map(Vec::len), Some(levels));
            let mut paragraph = style["para"].clone();
            paragraph["alignment"] = serde_json::json!("center");
            let character = style["char"].clone();

            // A target with the same outline builds the missing shape and links it.
            let mut target = crate::open_document(&bytes).unwrap();
            let before = target.encode(format).unwrap();
            let checkpoint = target.checkpoint().unwrap();
            let ids = target.inner
                .import_portable_styles_constructing(&outline_package(&paragraph, &character, "합성 가운데 개요"), None)
                .unwrap_or_else(|error| panic!("{format:?} construct: {error:?}"));
            let reopened = crate::open_document(&target.encode(format).unwrap()).unwrap();
            let info = &reopened.inner.core.document().doc_info;
            let shape = &info.para_shapes[usize::from(style_shapes(info, ids[0]).unwrap().0)];
            assert_eq!((shape.head_type.clone(), shape.numbering_id, shape.para_level), (HeadType::Outline, 0, 6));
            let exported: serde_json::Value = serde_json::from_slice(
                &reopened.inner.export_portable_paragraph_styles(&[ids[0]], false, None).unwrap(),
            ).unwrap();
            assert_eq!(exported["styles"][0]["para"], paragraph, "{format:?}");
            target.restore_checkpoint(&checkpoint).unwrap();
            assert!(target.encode(format).unwrap() == before);

            // A different outline definition cannot be linked and is refused.
            let mut other = paragraph.clone();
            other["outline"]["definition"]["start"] = serde_json::json!(9);
            assert_eq!(
                target.inner.import_portable_styles_constructing(&outline_package(&other, &character, "다른 개요"), None),
                Err(EditDocumentError::UnsupportedContent),
            );
            assert!(target.encode(format).unwrap() == before);
            if format == DocumentFormat::Hwpx {
                hwpx_request = Some((paragraph, character));
            }
        }

        // The ten-level HWPX definition does not match the seven-level HWP
        // section outline, so an HWP target refuses the HWPX package unchanged.
        let (paragraph, character) = hwpx_request.unwrap();
        let mut target = crate::open_document(&seed.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let (_, _, levels) = certified_portable_section_outline(&target.inner.core, DocumentFormat::Hwp).unwrap();
        assert_eq!(levels, 7);
        let before = target.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(
            target.inner.import_portable_styles_constructing(&outline_package(&paragraph, &character, "HWP 개요"), None),
            Err(EditDocumentError::UnsupportedContent),
        );
        assert!(target.encode(DocumentFormat::Hwp).unwrap() == before);
    }
}
