//! One document for each object and setting an editor can give a document: it is saved in both
//! formats and reopened, and must read the same. With `JUEONY_FEATURE_DOCS` the files are also
//! left in that folder, to be opened in Hangul; what Hangul saves from `name.hwp` there as
//! `name.hwp.han.hwp` is compared too when it is there.
use rhwp_wrap::chart_spec::{
    ChartAxis, ChartKind, ChartSeries, ChartSpec, ChartTable, ErrorBars, LegendPlace, Paint, SecondPlot, Stacking, Stroke, Trend, TrendKind,
};
use rhwp_wrap::*;

type Build = fn(&mut Document);
/// What must be the same after saving, as text.
type Read = fn(&Document) -> String;

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222,
    0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

fn at(paragraph: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte }
}

fn first() -> CommentParagraph {
    CommentParagraph::Body(at(0, 0).paragraph)
}

fn text(document: &mut Document, text: &str) {
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: at(0, 0).paragraph, bytes: 0..0 }, replacement: text,
    }).unwrap();
}

/// The first object of the first page and its address.
fn object(document: &Document) -> BodyObjectAddress {
    objects(document)[0]
}

fn objects(document: &Document) -> Vec<BodyObjectAddress> {
    document.layout(PageRange(0..1)).unwrap().pages[0].drawings.objects.iter().map(|object| object.owner).collect()
}

fn shape(document: &mut Document, kind: u8, x: u32, words: &str) {
    document.apply(DocumentEdit::InsertShape {
        at: at(0, 0), kind, size: (PageLength(12_000), PageLength(6_000)), offset: (PageLength(x), PageLength(15_000)), text: words,
    }).unwrap();
}

fn chart(kind: ChartKind) -> DrawnContent {
    let mut spec = ChartSpec::new(kind);
    spec.categories = vec!["1월".into(), "2월".into(), "3월".into()];
    spec.series = ["서울", "부산"].iter().enumerate().map(|(index, name)| ChartSeries {
        name: (*name).into(),
        values: vec![Some(3.0 + index as f64), Some(5.0), Some(2.5)],
        ..ChartSeries::default()
    }).collect();
    spec.title.text = "매출".into();
    spec.legend = Some(LegendPlace::Bottom);
    DrawnContent::Chart { spec: Box::new(spec), source: Vec::new() }
}

fn put_chart(document: &mut Document, kind: ChartKind) {
    text(document, "차트");
    document.insert_drawn_content(&first(), 0, &chart(kind), PageLength(32_250), PageLength(18_750)).unwrap();
}

/// A chart of two series that `change` makes its own.
fn put_changed_chart(document: &mut Document, change: impl FnOnce(&mut ChartSpec)) {
    text(document, "차트");
    let DrawnContent::Chart { mut spec, source } = chart(ChartKind::Column) else { unreachable!() };
    spec.categories = vec!["1".into(), "2".into(), "3".into()];
    change(&mut spec);
    let content = DrawnContent::Chart { spec, source };
    document.insert_drawn_content(&first(), 0, &content, PageLength(32_250), PageLength(18_750)).unwrap();
}

fn put_solid_chart(document: &mut Document, kind: ChartKind, stacking: Stacking) {
    put_changed_chart(document, |spec| {
        spec.set_kind(kind);
        (spec.solid, spec.stacking) = (true, stacking);
    });
}

fn drawn(document: &Document) -> String {
    let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
    let found: Vec<_> = page.drawings.objects.iter().map(|object| {
        let content = document.drawn_content(&object.path).map(|content| match content {
            DrawnContent::Chart { spec, .. } => DrawnContent::Chart { spec, source: Vec::new() },
            other => other,
        });
        (object.kind, content)
    }).collect();
    assert!(!found.is_empty(), "nothing is drawn");
    format!("{found:?}")
}

fn looks(document: &Document) -> String {
    let found: Vec<_> = objects(document).into_iter().map(|object| document.object_look(object)).collect();
    assert!(!found.is_empty());
    format!("{found:?}")
}

fn memos(document: &Document) -> String {
    let memos = document.memo_views();
    assert!(!memos.is_empty());
    format!("{:?}", memos.into_iter().map(|memo| (memo.place, memo.bytes, memo.author, memo.text, memo.shape, memo.tail)).collect::<Vec<_>>())
}

fn forms(document: &Document) -> String {
    // A file also says the settings every form shares, which a new form leaves at their usual values.
    const OWN: [&str; 13] = ["BorderType", "Delay", "LargeChange", "Max", "Min", "Page", "SmallChange", "Type", "EditEnable",
        "ListBoxRows", "ListBoxWidth", "ItemHeight", "TopIndex"];
    let forms = document.form_views();
    assert!(!forms.is_empty());
    format!("{:?}", forms.into_iter().map(|form| {
        let mut data = form.data;
        data.properties.retain(|(name, _)| OWN.contains(&name.as_str()));
        // A 콤보 상자 without a choice shows and stores its first one.
        if let (2, true, Some(first)) = (data.kind, data.text.is_empty(), data.items.first()) {
            data.text = first.0.clone();
        }
        (form.place, form.byte, data)
    }).collect::<Vec<_>>())
}

fn set_forms(document: &mut Document, change: fn(&mut FormData)) {
    let forms = document.form_views().into_iter().map(|form| {
        let mut data = form.data;
        change(&mut data);
        (form.place, data)
    }).collect();
    document.edit_annotation(&AnnotationEdit::SetForms(forms)).unwrap();
}

fn cells(document: &Document) -> String {
    let at = CellsAt { table: table(document), owners: Vec::new(), rows: (0, 0), columns: (0, 0) };
    let state = document.cells_state(&at).unwrap();
    format!("{:?} {:?} {:?}", state.look, state.settings, state.margins)
}

fn table(document: &Document) -> TableAddress {
    (0..3).find_map(|paragraph| {
        document.tables_in_paragraph(at(paragraph, 0).paragraph).ok()?.first().copied()
    }).unwrap()
}

/// The first cell of a row, by its path.
fn cell_place(table: TableAddress, row: u16) -> NestedCellAddress {
    NestedCellAddress { anchor: table.anchor, path: vec![CellPathStep { control: table.control, row, column: 0, paragraph: 0 }] }
}

fn one_table(document: &mut Document) -> CellsAt {
    text(document, "표");
    document.apply(DocumentEdit::InsertTable { at: at(0, 3), rows: 2, columns: 2 }).unwrap();
    CellsAt { table: table(document), owners: Vec::new(), rows: (0, 0), columns: (0, 0) }
}

const FEATURES: &[(&str, Build, Read)] = &[
    ("chart-column", |document| put_chart(document, ChartKind::Column), drawn),
    ("chart-line", |document| put_chart(document, ChartKind::Line), drawn),
    ("chart-pie", |document| put_chart(document, ChartKind::Pie), drawn),
    ("chart-scatter", |document| put_chart(document, ChartKind::Scatter), drawn),
    ("chart-radar", |document| put_chart(document, ChartKind::Radar), drawn),
    ("chart-solid-column", |document| put_solid_chart(document, ChartKind::Column, Stacking::None), drawn),
    ("chart-solid-bar", |document| put_solid_chart(document, ChartKind::Bar, Stacking::Percent), drawn),
    ("chart-solid-line", |document| put_solid_chart(document, ChartKind::Line, Stacking::None), drawn),
    ("chart-solid-area", |document| put_solid_chart(document, ChartKind::Area, Stacking::Stacked), drawn),
    ("chart-solid-pie", |document| put_solid_chart(document, ChartKind::Pie, Stacking::None), drawn),
    ("chart-pie-of-pie", |document| put_changed_chart(document, |spec| {
        spec.set_kind(ChartKind::Pie);
        spec.second_plot = SecondPlot::Pie;
    }), drawn),
    ("chart-bubble", |document| put_changed_chart(document, |spec| spec.set_kind(ChartKind::Bubble)), drawn),
    ("chart-stock", |document| put_changed_chart(document, |spec| {
        let close = spec.series[0].clone();
        spec.series.push(close);
        spec.set_kind(ChartKind::Stock);
        for series in &mut spec.series {
            series.look.line.paint = Paint::None;
        }
    }), drawn),
    ("chart-volume-stock", |document| put_changed_chart(document, |spec| {
        let (open, close) = (spec.series[0].clone(), spec.series[1].clone());
        spec.series.insert(1, open);
        spec.series.push(close);
        spec.set_kind(ChartKind::Stock);
        spec.volume = true;
        spec.second_axis = ChartAxis { shown: true, ..ChartAxis::default() };
    }), drawn),
    ("chart-surface", |document| put_changed_chart(document, |spec| {
        spec.set_kind(ChartKind::Surface);
        spec.solid = true;
    }), drawn),
    ("chart-contour-wire", |document| put_changed_chart(document, |spec| {
        spec.set_kind(ChartKind::Surface);
        spec.wireframe = true;
    }), drawn),
    ("chart-mixed", |document| put_changed_chart(document, |spec| {
        spec.set_kind(ChartKind::Combo);
        spec.series[1].second = true;
        spec.second_axis = ChartAxis { shown: true, max: Some(10.0), ..ChartAxis::default() };
    }), drawn),
    ("chart-marks", |document| put_changed_chart(document, |spec| {
        spec.table = ChartTable { shown: true, keys: true };
        spec.series[0].trend = Some(Trend { kind: TrendKind::Linear, forward: 0.5, equation: true, ..Trend::default() });
        spec.series[1].errors = Some(ErrorBars::default());
    }), drawn),
    ("text-art", |document| {
        text(document, "글맵시");
        let look = TextArtLook {
            text: "주언이\n둘째".into(), font: "함초롬돋움".into(), bold: true, italic: false, shape: 5, align: 2,
            line_spacing: 120, char_spacing: 100, fill: Paint::Solid([200, 30, 30]),
            line: Stroke { paint: Paint::Solid([0, 0, 200]), width: 1.0, dash: 0 },
            shadow: 1, shadow_color: [120, 120, 120], shadow_offset: (10, 10),
        };
        document.insert_drawn_content(&first(), 0, &DrawnContent::TextArt(Box::new(look)), PageLength(20_000), PageLength(8_000)).unwrap();
    }, drawn),
    ("memo", |document| {
        text(document, "메모를 단 낱말");
        document.edit_annotation(&AnnotationEdit::InsertMemo {
            paragraph: first(), bytes: 0.."메모".len(), last: None, word: false, text: "메모 글".into(), author: "가온".into(),
            created: 134_000_000_000_000_000,
        }).unwrap();
    }, memos),
    ("memo-shape", |document| {
        text(document, "메모를 단 낱말");
        document.edit_annotation(&AnnotationEdit::InsertMemo {
            paragraph: first(), bytes: 0.."메모".len(), last: None, word: false, text: "메모 글".into(), author: "가온".into(),
            created: 134_000_000_000_000_000,
        }).unwrap();
        document.edit_annotation(&AnnotationEdit::MemoShape {
            shape: MemoShape { width: 20_000, line: "DASH".into(), weight: 4, edge: 0x0000FF, fill: 0xAAFF00, active: 0x00FFFF },
            section: None,
        }).unwrap();
    }, memos),
    ("form-scroll", |document| {
        text(document, "양식");
        document.apply(DocumentEdit::InsertFormObject { at: at(0, 0), kind: 6 }).unwrap();
    }, forms),
    ("form-combo", |document| {
        text(document, "양식");
        document.apply(DocumentEdit::InsertFormObject { at: at(0, 0), kind: 2 }).unwrap();
        set_forms(document, |data| {
            data.items = vec![("1".into(), "하나".into()), ("2".into(), "둘".into())];
            data.name = "고르기".into();
        });
    }, forms),
    ("form-list", |document| {
        text(document, "양식");
        document.apply(DocumentEdit::InsertFormObject { at: at(0, 0), kind: 5 }).unwrap();
        set_forms(document, |data| data.items = vec![("1".into(), "하나".into()), ("2".into(), "둘".into())]);
    }, forms),
    ("master-pages", |document| {
        text(document, "바탕쪽");
        for (kind, overlap, front) in [
            (MasterPageKind::Both, false, true), (MasterPageKind::Last, true, false), (MasterPageKind::Page(3), true, true),
        ] {
            document.change_master_pages(MasterPageChange::Create { section: 0, kind, overlap, front, whole: false }).unwrap();
        }
        document.change_master_pages(MasterPageChange::SetHideFirst { section: 0, on: true }).unwrap();
    }, |document| format!("{:?} {:?}", document.master_pages(), document.masters_hidden_on_first_pages())),
    ("line-numbers", |document| {
        text(document, "첫 줄둘째 줄");
        document.apply(DocumentEdit::SplitParagraph { at: at(0, "첫 줄".len()) }).unwrap();
        let settings = SectionLineNumbers { enabled: true, restart: LineNumberRestart::Page, start: 5, interval: 2, distance: 850 };
        document.set_section_line_numbers(0, settings).unwrap();
        document.set_paragraphs_skip_line_numbers(0, 1..=1, true).unwrap();
    }, |document| format!("{:?} {:?}", document.section_line_numbers(0), document.paragraph_skips_line_numbers(at(1, 0).paragraph))),
    ("cell-diagonal", |document| {
        let at = one_table(document);
        let line = TableBorder { kind: 2, width: 3, color: [200, 0, 0] };
        let look = CellLook { diagonal: Some(CellDiagonal { back_slash: 1, slash: 1, centre: 0, line }), each: true, ..CellLook::default() };
        document.edit_cells(&at, &[CellsEdit::Look(look)]).unwrap();
    }, cells),
    ("cell-diagonal-fan", |document| {
        let at = one_table(document);
        let line = TableBorder { kind: 1, width: 6, color: [200, 0, 0] };
        let look = CellLook { diagonal: Some(CellDiagonal { back_slash: 5, slash: 7, centre: 0, line }), each: true, ..CellLook::default() };
        document.edit_cells(&at, &[CellsEdit::Look(look)]).unwrap();
    }, cells),
    ("cell-fill", |document| {
        let at = one_table(document);
        let fill = CellFill::Gradient(TableGradient {
            start: [255, 0, 0], end: [0, 0, 255], kind: 1, angle: 90, center_x: 0, center_y: 0, blur: 255, blur_center: 50,
        });
        let settings = CellSettings { header: Some(true), field_name: Some("이름칸".into()), vertical: Some(1), ..CellSettings::default() };
        document.edit_cells(&at, &[
            CellsEdit::Look(CellLook { fill: Some(fill), each: true, ..CellLook::default() }), CellsEdit::Settings(settings),
        ]).unwrap();
    }, cells),
    ("table-caption", |document| {
        one_table(document);
        let table = table(document);
        let object = BodyObjectAddress { anchor: table.anchor, control: table.control };
        document.edit_caption(object, &CaptionEdit::Place(3)).unwrap();
    }, |document| {
        let table = table(document);
        let object = BodyObjectAddress { anchor: table.anchor, control: table.control };
        format!("{:?} {:?}", document.caption_place(object), document.caption_lines(object))
    }),
    ("shape-look", |document| {
        text(document, "도형");
        shape(document, 1, 12_000, "");
        let shape = object(document);
        let mut look = document.object_look(shape).unwrap();
        look.rotation = 30;
        look.line = Some(ObjectLine { color: [0, 100, 0], width: 113, kind: 3, ..look.line.clone().unwrap() });
        look.fill = Some(ObjectFill {
            kind: 2,
            gradient: Some(ObjectGradient {
                kind: 1, angle: 90, center: [0, 0], steps: 255, step_center: 50, colors: vec![[255, 255, 0], [255, 0, 0]], positions: Vec::new(),
            }),
            ..look.fill.clone().unwrap()
        });
        look.shadow = Some(ObjectShadow { kind: 4, color: [90, 90, 90], offset: [400, 400], transparency: 20 });
        document.set_object_looks(&[(shape, look)]).unwrap();
    }, looks),
    ("shape-skew", |document| {
        text(document, "도형");
        shape(document, 1, 12_000, "");
        let shape = object(document);
        let mut look = document.object_look(shape).unwrap();
        look.skew = [20, 0];
        document.set_object_looks(&[(shape, look)]).unwrap();
    }, looks),
    ("linked-boxes", |document| {
        text(document, "글상자");
        shape(document, 0, 10_000, "이어지는 글");
        shape(document, 0, 30_000, "");
        let boxes = objects(document);
        let (from, to) = if document.link_text_boxes(boxes[0], boxes[1]).is_ok() { (0, 1) } else {
            document.link_text_boxes(boxes[1], boxes[0]).unwrap();
            (1, 0)
        };
        assert_eq!(document.linked_text_boxes(boxes[from]).1, Some(boxes[to]));
    }, |document| format!("{:?}", objects(document).into_iter().map(|object| document.linked_text_boxes(object)).collect::<Vec<_>>())),
    ("vertical", |document| {
        text(document, "세로쓰기 ABC");
        document.set_sections_text_direction(SectionDirectionScope::Document, TextDirection::RotatedLatin, false).unwrap();
    }, |document| format!("{:?}", document.section_text_direction(0))),
    ("vertical-upright", |document| {
        text(document, "세로쓰기 ABC");
        document.set_sections_text_direction(SectionDirectionScope::Document, TextDirection::UprightLatin, true).unwrap();
    }, |document| format!("{:?}", document.section_text_direction(0))),
    ("vertical-cell", |document| {
        let at = one_table(document);
        for (row, direction) in [(0, TextDirection::RotatedLatin), (1, TextDirection::UprightLatin)] {
            document.set_cells_text_direction(&[cell_place(at.table, row)], direction).unwrap();
        }
    }, |document| {
        let table = table(document);
        format!("{:?}", [0, 1].map(|row| document.cell_text_direction(&cell_place(table, row))))
    }),
    ("vertical-box", |document| {
        text(document, "글상자");
        shape(document, 0, 12_000, "세로 글");
        let shape = object(document);
        document.set_text_box_text_direction(shape.anchor, &[(shape.control, 0, 0)], TextDirection::RotatedLatin).unwrap();
    }, looks),
    ("memo-and-masters", |document| {
        text(document, "메모를 단 낱말");
        document.edit_annotation(&AnnotationEdit::InsertMemo {
            paragraph: first(), bytes: 0.."메모".len(), last: None, word: false, text: "메모 글".into(), author: "가온".into(),
            created: 134_000_000_000_000_000,
        }).unwrap();
        document.change_master_pages(MasterPageChange::Create {
            section: 0, kind: MasterPageKind::Last, overlap: true, front: false, whole: false,
        }).unwrap();
    }, |document| format!("{} {:?}", memos(document), document.master_pages())),
    ("memo-in-cell", |document| {
        let at = one_table(document);
        let place = CommentParagraph::NestedCell(cell_place(at.table, 0));
        for text in ["첫 메모", "둘째 메모"] {
            document.edit_annotation(&AnnotationEdit::InsertMemo {
                paragraph: place.clone(), bytes: 0..0, last: None, word: false, text: text.into(), author: "가온".into(), created: 134_000_000_000_000_000,
            }).unwrap();
        }
    }, memos),
    ("picture", |document| {
        text(document, "그림");
        document.insert_inline_png(at(0, 0), PageLength(9_000), PageLength(6_000), PNG).unwrap();
        let picture = object(document);
        let mut look = document.object_look(picture).unwrap();
        let picture_look = look.picture.as_mut().unwrap();
        (picture_look.brightness, picture_look.contrast, picture_look.effect) = (20, -30, 1);
        look.description = "설명 글".into();
        document.set_object_looks(&[(picture, look)]).unwrap();
    }, looks),
    ("picture-effects", |document| {
        text(document, "그림");
        document.insert_inline_png(at(0, 0), PageLength(9_000), PageLength(6_000), PNG).unwrap();
        let picture = object(document);
        let mut look = document.object_look(picture).unwrap();
        let effects = look.picture.as_mut().unwrap();
        effects.glow = Some(PictureGlowLook { color: [255, 0, 0], transparency: 50, size: 500 });
        effects.shadow = Some(PictureShadowLook {
            inside: false, color: [0, 128, 255], transparency: 40, blur: 200, distance: 300, angle: 45, scale: [100, 100], skew: [0, 0],
        });
        effects.soft_edge = Some(500);
        effects.reflection = Some(PictureReflectionLook { transparency: 50, size: 50, distance: 100, blur: 50 });
        document.set_object_looks(&[(picture, look)]).unwrap();
    }, looks),
    ("equation", |document| {
        text(document, "수식");
        document.insert_equation_in(&first(), 0, "a over b").unwrap();
    }, looks),
    ("tracked", |document| {
        text(document, "처음 글");
        document.set_tracking(true);
        let session = TrackingSession { author: "가온".into(), now: [2026, 12, 20, 9, 30], formats: true };
        for (bytes, words) in [(0..0, "넣은 "), ("넣은 ".len().."넣은 처음".len(), "")] {
            let before = document.checkpoint().unwrap();
            document.apply(DocumentEdit::ReplaceText {
                range: TextRange { paragraph: at(0, 0).paragraph, bytes }, replacement: words,
            }).unwrap();
            document.record_tracked_edit(&before, &session).unwrap();
        }
    }, |document| {
        let changes = document.tracked_changes();
        assert_eq!(changes.len(), 2);
        format!("{} {:?}", document.tracking_on(), changes.into_iter().map(|change| {
            (change.kind, change.author, change.time, change.text, change.place, change.start, change.end)
        }).collect::<Vec<_>>())
    }),
    ("tracked-table", |document| {
        one_table(document);
        document.set_tracking(true);
        let session = TrackingSession { author: "가온".into(), now: [2026, 12, 21, 9, 30], formats: true };
        let before = document.checkpoint().unwrap();
        let address = table(document);
        document.insert_table_row(address, 1).unwrap();
        document.record_tracked_edit(&before, &session).unwrap();
        let before = document.checkpoint().unwrap();
        document.delete_table_strip(address, 0, true).unwrap();
        document.record_tracked_edit(&before, &session).unwrap();
    }, |document| {
        let changes = document.tracked_changes();
        // The row put in has an item for each of its two cells.
        assert_eq!(changes.iter().map(|change| (change.id, change.kind)).collect::<Vec<_>>(), [(1, 20), (1, 20), (2, 20)]);
        format!("{:?}", changes.into_iter().map(|change| (change.note, change.author, change.time, change.text, change.place)).collect::<Vec<_>>())
    }),
    ("properties", |document| {
        text(document, "속성");
        document.set_custom_properties(&[("부서".into(), "개발".into()), ("번호".into(), "7".into())]).unwrap();
    }, |document| format!("{:?}", document.custom_properties())),
    ("versions", |document| {
        text(document, "버전");
        for format in [DocumentFormat::Hwp] {
            document.keep_version(KeptVersion {
                number: 1, time: [2026, 12, 0, 20, 9, 30, 0, 0], author: "가온".into(), description: "첫 판".into(), locked: false, auto_save: false,
            }, format).unwrap();
        }
    }, |document| format!("{:?}", document.kept_versions().into_iter().map(|kept| (kept.number, kept.author, kept.description)).collect::<Vec<_>>())),
];

fn text_art(shape: u32, align: u32, shadow: u8) -> DrawnContent {
    DrawnContent::TextArt(Box::new(TextArtLook {
        text: "주언이".into(), font: "함초롬돋움".into(), bold: false, italic: false, shape, align,
        line_spacing: 100, char_spacing: 100, fill: Paint::Solid([200, 30, 30]),
        line: Stroke { paint: Paint::None, width: 0.0, dash: 0 },
        shadow, shadow_color: [120, 120, 120], shadow_offset: if shadow > 0 { (10, 10) } else { (0, 0) },
    }))
}

fn looked(kind: u8, change: impl Fn(&mut ObjectLook) + 'static) -> Box<dyn Fn(&mut Document)> {
    Box::new(move |document| {
        text(document, "도형");
        shape(document, kind, 12_000, "");
        let shape = object(document);
        let mut look = document.object_look(shape).unwrap();
        change(&mut look);
        document.set_object_looks(&[(shape, look)]).unwrap();
    })
}

/// A document for every choice of the settings that each have a name of their own in HWPX.
fn choices() -> Vec<(String, Box<dyn Fn(&mut Document)>, Read)> {
    let mut all: Vec<(String, Box<dyn Fn(&mut Document)>, Read)> = Vec::new();
    let mut art = |name: String, shape: u32, align: u32, shadow: u8| {
        all.push((name, Box::new(move |document: &mut Document| {
            text(document, "글맵시");
            document.insert_drawn_content(&first(), 0, &text_art(shape, align, shadow), PageLength(20_000), PageLength(8_000)).unwrap();
        }), drawn));
    };
    (0..55).for_each(|shape| art(format!("art-shape-{shape}"), shape, 2, 0));
    (0..5).for_each(|align| art(format!("art-align-{align}"), 0, align, 0));
    (1..3).for_each(|shadow| art(format!("art-shadow-{shadow}"), 0, 2, shadow));
    for kind in 1..=5 {
        all.push((format!("shadow-{kind}"), looked(1, move |look| {
            look.shadow = Some(ObjectShadow { kind, color: [90, 90, 90], offset: [400, 400], transparency: 0 });
        }), looks));
    }
    for kind in 0..=11 {
        all.push((format!("line-{kind}"), looked(1, move |look| look.line.as_mut().unwrap().kind = kind), looks));
    }
    for arrow in 1..=9 {
        all.push((format!("arrow-{arrow}"), looked(3, move |look| {
            let line = look.line.as_mut().unwrap();
            (line.arrows, line.arrow_sizes) = ([arrow, 0], [arrow - 1, 4]);
        }), looks));
    }
    for kind in 1..=4 {
        all.push((format!("gradient-{kind}"), looked(1, move |look| {
            let gradient = ObjectGradient {
                kind, angle: 0, center: [50, 50], steps: 255, step_center: 50, colors: vec![[255, 255, 0], [255, 0, 0]], positions: Vec::new(),
            };
            look.fill = Some(ObjectFill { kind: 2, gradient: Some(gradient), ..look.fill.clone().unwrap() });
        }), looks));
    }
    for pattern in 1..=6 {
        all.push((format!("pattern-{pattern}"), looked(1, move |look| {
            look.fill = Some(ObjectFill { kind: 1, color: [255, 255, 200], pattern, pattern_color: [0, 0, 255], ..look.fill.clone().unwrap() });
        }), looks));
    }
    for (name, wrap, side) in [("square", 0, 0), ("left", 0, 1), ("right", 0, 2), ("largest", 0, 3), ("top", 1, 0), ("front", 2, 0), ("behind", 3, 0)] {
        all.push((format!("wrap-{name}"), looked(1, move |look| (look.wrap, look.wrap_side) = (wrap, side)), looks));
    }
    for side in 0..8 {
        all.push((format!("caption-{side}"), Box::new(move |document: &mut Document| {
            one_table(document);
            let table = table(document);
            document.edit_caption(BodyObjectAddress { anchor: table.anchor, control: table.control }, &CaptionEdit::Place(side)).unwrap();
        }), |document: &Document| {
            let table = table(document);
            format!("{:?}", document.caption_place(BodyObjectAddress { anchor: table.anchor, control: table.control }))
        }));
    }
    for kind in 0..7 {
        all.push((format!("form-{kind}"), Box::new(move |document: &mut Document| {
            text(document, "양식");
            document.apply(DocumentEdit::InsertFormObject { at: at(0, 0), kind }).unwrap();
        }), forms));
    }
    for (index, line) in ["SOLID", "DOT", "DASH", "DASH_DOT", "DASH_DOT_DOT", "LONG_DASH"].into_iter().enumerate() {
        all.push((format!("memo-line-{index}"), Box::new(move |document: &mut Document| {
            (FEATURES.iter().find(|(name, ..)| *name == "memo").unwrap().1)(document);
            document.edit_annotation(&AnnotationEdit::MemoShape {
                shape: MemoShape { width: 15_000, line: line.into(), weight: 2, edge: 0, fill: 0xAAFFAA, active: 0x00FFFF }, section: None,
            }).unwrap();
        }), memos));
    }
    all
}

#[test]
fn every_feature_reads_the_same_after_saving_in_both_formats() {
    let folder = std::env::var_os("JUEONY_FEATURE_DOCS").map(std::path::PathBuf::from);
    let mut failures = Vec::new();
    let features = FEATURES.iter().map(|&(name, build, read)| (name.to_owned(), Box::new(build) as Box<dyn Fn(&mut Document)>, read));
    for (name, build, read) in features.chain(choices()) {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut document = new_document(NewDocument::default()).unwrap();
            build(&mut document);
            let expected = read(&document);
            let mut wrong = Vec::new();
            for (format, extension) in FORMATS {
                let bytes = document.encode(format).unwrap();
                if let Some(folder) = &folder {
                    std::fs::write(folder.join(format!("{name}.{extension}")), &bytes).unwrap();
                }
                let reopened = open_document(&bytes).unwrap();
                let actual = read(&reopened);
                if actual != expected {
                    wrong.push(format!("{extension}\n  saved {expected}\n  read  {actual}"));
                }
                if let Some(hangul) = folder.as_ref().filter(|_| extension == "hwpx")
                    .and_then(|folder| std::fs::read(folder.join(format!("{name}.by-hangul.hwpx"))).ok())
                {
                    let actual = read(&open_document(&hangul).unwrap());
                    if actual != expected {
                        wrong.push(format!("HWPX made by Hangul\n  saved {expected}\n  read  {actual}"));
                    }
                }
                let resaved = folder.as_ref().and_then(|folder| std::fs::read(folder.join(format!("{name}.{extension}.han.hwp"))).ok());
                if let Some(resaved) = resaved {
                    let actual = read(&open_document(&resaved).unwrap());
                    if actual != expected {
                        wrong.push(format!("{extension} by Hangul\n  saved {expected}\n  read  {actual}"));
                    }
                }
            }
            wrong
        }));
        match result {
            Ok(wrong) => failures.extend(wrong.into_iter().map(|wrong| format!("{name}: {wrong}"))),
            Err(reason) => failures.push(format!("{name}: panicked: {}", reason.downcast_ref::<String>().map(String::as_str)
                .or_else(|| reason.downcast_ref::<&str>().copied()).unwrap_or("?"))),
        }
    }
    assert!(failures.is_empty(), "{} failures\n{}", failures.len(), failures.join("\n"));
}
