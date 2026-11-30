use std::fmt::Write;

use jueony_editor_native::{FontWeight, HeaderFooterKind, ParagraphAlignment, document_compare::{
    ComparedParagraph, ComparedTableSpan, ComparisonSelection, ComparisonSide, DocumentComparison, FlatTableComparison,
    InlinePngSizeChange, ParagraphAlignmentChange, ParagraphChangeKind, ParagraphMarginChange, SectionBorderPolicyChange, StoredSumChange,
}};

const MAX_DISPLAY_BYTES: usize = 120 * 1024;

pub(crate) fn comparison_targets(comparison: &DocumentComparison) -> Vec<(ComparisonSelection, String)> {
    const MAX_TARGETS: usize = 256;
    let paragraph_label = |at: jueony_editor_native::Paragraph| format!("{}구역 {}문단", at.section + 1, at.index + 1);
    let body = comparison.hunks().iter().enumerate()
        .filter(|(_, hunk)| hunk.kind != ParagraphChangeKind::Equal)
        .enumerate()
        .flat_map(|(index, (hunk, change))| {
            comparison.before_paragraphs()[change.before.clone()].iter().enumerate()
                .map(move |(paragraph_offset, paragraph)| (
                    ComparisonSelection::Body { hunk, paragraph_offset },
                    format!("본문 변경 {} · {}", index + 1, paragraph_label(paragraph.address)),
                ))
        });
    let cells = comparison.flat_table().into_iter().flat_map(|table| match table {
        FlatTableComparison::Matched { changes, .. } => changes.as_slice(),
        _ => &[],
    }).enumerate().map(|(change, cell)| {
        let label = if cell.span == (1, 1) { "표 셀 변경" } else { "병합 셀 시작 위치" };
        (ComparisonSelection::FlatTableCell { change },
            format!("{label} · {} · {}행 {}열", paragraph_label(cell.address.table.anchor),
                cell.address.row + 1, cell.address.column + 1))
    });
    let alignment = comparison.paragraph_alignment_changes().iter().enumerate().map(|(change, row)| (
        ComparisonSelection::ParagraphAlignment { change },
        format!("문단 정렬 변경 · {}", paragraph_label(row.before_address)),
    ));
    let weight = comparison.paragraph_weight_changes().iter().enumerate().map(|(change, row)| (
        ComparisonSelection::ParagraphWeight { change },
        format!("본문 굵기 변경 · {}", paragraph_label(row.before_address)),
    ));
    let spacing_after = comparison.paragraph_spacing_after_changes().iter().enumerate().map(|(change, row)| (
        ComparisonSelection::ParagraphSpacingAfter { change },
        format!("문단 뒤 간격 변경 · {}", paragraph_label(row.before_address)),
    ));
    let margins = comparison.paragraph_margin_changes().iter().enumerate().map(|(change, row)| (
        ComparisonSelection::ParagraphMargins { change },
        format!("문단 여백·첫 줄 변경 · {}", paragraph_label(row.before_address)),
    ));
    body.chain(cells).chain(alignment).chain(weight).chain(spacing_after).chain(margins).take(MAX_TARGETS).collect()
}

/// Builds bounded read-only comparison columns for the same ordered set of changes.
pub(crate) fn comparison_text(comparison: &DocumentComparison) -> (String, String) {
    let mut before = String::new();
    let mut after = String::new();
    let changes: Vec<_> = comparison.hunks().iter().filter(|change| change.kind != ParagraphChangeKind::Equal).collect();
    for (index, change) in changes.iter().enumerate() {
        let index = index + 1;
        let label = match change.kind {
            ParagraphChangeKind::Insert => "추가",
            ParagraphChangeKind::Delete => "삭제",
            ParagraphChangeKind::Replace => "변경",
            ParagraphChangeKind::Equal => continue,
        };
        let left = change_text(index, label, &comparison.before_paragraphs()[change.before.clone()]);
        let right = change_text(index, label, &comparison.after_paragraphs()[change.after.clone()]);
        if left.len() > MAX_DISPLAY_BYTES - before.len() || right.len() > MAX_DISPLAY_BYTES - after.len() {
            let omitted = format!("\n\n{index}–{}번 변경은 표시 한도를 넘었습니다.", changes.len());
            before.push_str(&omitted);
            after.push_str(&omitted);
            break;
        }
        before.push_str(&left);
        after.push_str(&right);
    }
    if changes.is_empty() {
        let equal = if comparison.paragraph_alignment_changes().is_empty() && comparison.paragraph_weight_changes().is_empty()
            && comparison.paragraph_background_changes().is_empty()
            && comparison.paragraph_border_changes().is_empty()
            && comparison.paragraph_tab_changes().is_empty()
            && comparison.paragraph_spacing_after_changes().is_empty()
            && comparison.paragraph_margin_changes().is_empty()
            && comparison.first_page_margin_changes().is_empty()
            && comparison.first_page_orientation_change().is_none()
            && comparison.first_page_paper_size_change().is_none()
            && comparison.section_column_changes().is_empty()
            && comparison.section_border_policy_changes().is_empty()
            && comparison.direct_story_text_changes().is_empty()
            && comparison.inline_png_size_change().is_none()
            && comparison.stored_sum_changes().is_empty()
        {
            "비교한 일반 본문에 변경이 없습니다."
        } else {
            "비교한 일반 본문 텍스트에 변경이 없습니다."
        };
        before.push_str(equal);
        after.push_str(equal);
    }
    if let Some(table) = comparison.flat_table().filter(|_| comparison.stored_sum_changes().is_empty()) {
        append_flat_table(&mut before, &mut after, table);
    }
    append_format_rows(&mut before, &mut after, "\n\n표 저장 합계 변경\n", "\n이후 저장 합계 변경은 표시 한도를 넘었습니다.",
        comparison.stored_sum_changes().iter().flat_map(|change| {
            let location = stored_sum_location(change);
            stored_sum_rows(change).map(move |(field, old, new)| {
                (format!("{location} · {field} · {old}\n"), format!("{location} · {field} · {new}\n"))
            })
        }));
    append_format_rows(&mut before, &mut after, "\n\n1구역 1쪽 · 쪽 여백 변경\n",
        "\n쪽 여백 변경은 표시 한도를 넘었습니다.", comparison.first_page_margin_changes().iter().map(|change| {
            let side = page_margin_side_label(change.side);
            (format!("{side} · {}\n", page_margin_label(change.before)),
                format!("{side} · {}\n", page_margin_label(change.after)))
        }));
    if let Some((old, new)) = comparison.first_page_orientation_change() {
        append_format_rows(&mut before, &mut after, "\n\n1구역 1쪽 · 용지 방향 변경\n",
            "\n용지 방향 변경은 표시 한도를 넘었습니다.", std::iter::once((
                format!("{}\n", page_orientation_label(old)), format!("{}\n", page_orientation_label(new)),
            )));
    }
    if let Some(change) = comparison.first_page_paper_size_change() {
        append_format_rows(&mut before, &mut after, "\n\n1구역 1쪽 · 용지 크기 변경\n",
            "\n용지 크기 변경은 표시 한도를 넘었습니다.", std::iter::once((
                format!("{}\n", paper_size_label(change.before)),
                format!("{}\n", paper_size_label(change.after)),
            )));
    }
    append_format_rows(&mut before, &mut after, "\n\n다단 변경\n", "\n이후 다단 변경은 표시 한도를 넘었습니다.",
        comparison.section_column_changes().iter().map(|change| {
            let row = |settings| format!("{}구역 · {}\n", change.section + 1, section_columns_label(settings));
            (row(change.before), row(change.after))
        }));
    append_format_rows(&mut before, &mut after, "\n\n쪽 테두리 설정 변경\n", "\n이후 쪽 테두리 변경은 표시 한도를 넘었습니다.",
        comparison.section_border_policy_changes().iter().flat_map(|change| {
            let section = change.section + 1;
            section_border_policy_rows(change).map(move |(field, old, new)| {
                (format!("{section}구역 · {field} · {old}\n"), format!("{section}구역 · {field} · {new}\n"))
            })
        }));
    append_format_rows(&mut before, &mut after, "\n\n1구역 1쪽 · 머리말·꼬리말 문구 변경\n", "\n이후 문구 변경은 표시 한도를 넘었습니다.",
        comparison.direct_story_text_changes().iter().map(|change| {
            let label = direct_story_label(change.owner.kind);
            (format!("{label} · {}\n", change.before), format!("{label} · {}\n", change.after))
        }));
    if let Some(change) = comparison.inline_png_size_change() {
        let location = inline_png_size_location(&change);
        append_format_rows(&mut before, &mut after, "\n\n인라인 PNG 크기 변경\n", "\n인라인 PNG 크기 변경은 표시 한도를 넘었습니다.",
            inline_png_size_rows(&change).map(|(axis, old, new)| {
                (format!("{location} · {axis} · {} HWPUNIT\n", old.0), format!("{location} · {axis} · {} HWPUNIT\n", new.0))
            }));
    }
    append_paragraph_alignment(&mut before, &mut after, comparison.paragraph_alignment_changes());
    append_format_rows(&mut before, &mut after, "\n\n본문 굵기 변경\n", "\n이후 굵기 변경은 표시 한도를 넘었습니다.",
        comparison.paragraph_weight_changes().iter().enumerate().map(|(index, change)| {
            let row = |at: jueony_editor_native::Paragraph, weight| {
                let label = match weight { FontWeight::Regular => "보통", FontWeight::Bold => "굵게" };
                format!("{}. {}구역 {}문단 · {}\n", index + 1, at.section + 1, at.index + 1, label)
            };
            (row(change.before_address, change.before_weight), row(change.after_address, change.after_weight))
        }));
    for (heading, omitted, changes) in [
        ("\n\n문단 배경 변경\n", "\n이후 문단 배경 변경은 표시 한도를 넘었습니다.", comparison.paragraph_background_changes()),
        ("\n\n문단 실선 테두리 색상 변경\n", "\n이후 문단 실선 테두리 변경은 표시 한도를 넘었습니다.", comparison.paragraph_border_changes()),
    ] {
        append_format_rows(&mut before, &mut after, heading, omitted, changes.iter().map(|change| {
            let row = |color| format!("{}구역 {}문단 · {}\n",
                change.address.section + 1, change.address.index + 1, paragraph_color_label(color));
            (row(change.before), row(change.after))
        }));
    }
    append_format_rows(&mut before, &mut after, "\n\n문단 탭 변경\n", "\n이후 문단 탭 변경은 표시 한도를 넘었습니다.",
        comparison.paragraph_tab_changes().iter().map(|change| {
            let row = |tabs| format!("{}구역 {}문단 · {}\n",
                change.address.section + 1, change.address.index + 1, paragraph_tabs_label(tabs));
            (row(&change.before), row(&change.after))
        }));
    append_format_rows(&mut before, &mut after, "\n\n문단 뒤 간격 변경\n", "\n이후 문단 뒤 간격 변경은 표시 한도를 넘었습니다.",
        comparison.paragraph_spacing_after_changes().iter().map(|change| {
            let row = |at: jueony_editor_native::Paragraph, spacing| format!("{}구역 {}문단 · {}\n",
                at.section + 1, at.index + 1, paragraph_length_label(spacing));
            (row(change.before_address, change.before), row(change.after_address, change.after))
        }));
    append_format_rows(&mut before, &mut after, "\n\n문단 여백·첫 줄 변경\n", "\n이후 문단 여백·첫 줄 변경은 표시 한도를 넘었습니다.",
        comparison.paragraph_margin_changes().iter().map(|change| {
            let format_row = |at: jueony_editor_native::Paragraph| format!("{}구역 {}문단\n", at.section + 1, at.index + 1);
            let (mut old, mut new) = (format_row(change.before_address), format_row(change.after_address));
            for (label, before, after) in paragraph_margin_rows(change) {
                let _ = writeln!(old, "{label} · {}", paragraph_length_label(before));
                let _ = writeln!(new, "{label} · {}", paragraph_length_label(after));
            }
            (old, new)
        }));
    (before, after)
}

pub(crate) fn direct_story_label(kind: HeaderFooterKind) -> &'static str {
    match kind {
        HeaderFooterKind::Header => "머리말",
        HeaderFooterKind::Footer => "꼬리말",
    }
}

pub(crate) fn paragraph_length_label(spacing: i32) -> String {
    let points = format!("{:.3}", f64::from(spacing) / 200.0);
    format!("{}pt", points.trim_end_matches('0').trim_end_matches('.'))
}

pub(crate) fn paragraph_margin_rows(change: &ParagraphMarginChange) -> impl Iterator<Item = (&'static str, i32, i32)> {
    let (before, after) = (change.before, change.after);
    [
        ("왼쪽 여백", before.left, after.left),
        ("오른쪽 여백", before.right, after.right),
        ("첫 줄 들여쓰기", before.first_line_indent, after.first_line_indent),
    ].into_iter().filter(|&(_, old, new)| old != new)
}

pub(crate) fn page_margin_label(length: jueony_editor_native::PageLength) -> String {
    format!("{:.3} mm", f64::from(length.0) * 25.4 / 7200.0)
}

pub(crate) fn section_columns_label((count, gap): (u8, jueony_editor_native::PageLength)) -> String {
    if count == 1 {
        "1단".into()
    } else {
        format!("동일 너비 {count}단 · 단 간격 {}", page_margin_label(gap))
    }
}

pub(crate) fn paper_size_label((width, height): (jueony_editor_native::PageLength, jueony_editor_native::PageLength)) -> String {
    format!("{} × {}", page_margin_label(width), page_margin_label(height))
}

pub(crate) fn section_border_policy_rows(
    change: &SectionBorderPolicyChange,
) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    use jueony_editor_native::PageBorderPages;
    let label = |pages| match pages {
        PageBorderPages::All => "모든 쪽",
        PageBorderPages::FirstOnly => "첫 쪽만",
        PageBorderPages::ExceptFirst => "첫 쪽 제외",
    };
    let include = |value| if value { "포함" } else { "제외" };
    let old = change.before;
    let new = change.after;
    (old.pages != new.pages).then(|| ("표시 범위", label(old.pages), label(new.pages))).into_iter().chain([
        ("양쪽 머리말", old.both.header, new.both.header),
        ("양쪽 꼬리말", old.both.footer, new.both.footer),
        ("홀수 쪽 머리말", old.odd.header, new.odd.header),
        ("홀수 쪽 꼬리말", old.odd.footer, new.odd.footer),
        ("짝수 쪽 머리말", old.even.header, new.even.header),
        ("짝수 쪽 꼬리말", old.even.footer, new.even.footer),
    ].into_iter().filter_map(move |(field, old, new)| (old != new).then(|| (field, include(old), include(new)))))
}

pub(crate) fn page_orientation_label(orientation: jueony_editor_native::PageOrientation) -> &'static str {
    use jueony_editor_native::PageOrientation;
    match orientation {
        PageOrientation::Portrait => "세로",
        PageOrientation::Landscape => "가로",
    }
}

pub(crate) fn page_margin_side_label(side: jueony_editor_native::document_compare::PageMarginSide) -> &'static str {
    use jueony_editor_native::document_compare::PageMarginSide;
    match side {
        PageMarginSide::Top => "위 여백",
        PageMarginSide::Bottom => "아래 여백",
        PageMarginSide::Left => "왼쪽 여백",
        PageMarginSide::Right => "오른쪽 여백",
    }
}

pub(crate) fn paragraph_tabs_label(tabs: &jueony_editor_native::ParagraphTabs) -> String {
    let flag = |enabled| if enabled { "켬" } else { "끔" };
    let mut label = format!("자동 왼쪽 {} · 자동 오른쪽 {}", flag(tabs.auto_left), flag(tabs.auto_right));
    if tabs.stops.is_empty() {
        label.push_str(" · 지정 탭 없음");
    }
    for stop in &tabs.stops {
        let _ = write!(label, " · {} HWPUNIT (정렬 {}, 채움 {})",
            stop.position, stop.alignment, stop.leader);
    }
    label
}

pub(crate) fn paragraph_color_label(color: Option<[u8; 3]>) -> String {
    match color {
        Some([red, green, blue]) => format!("#{red:02X}{green:02X}{blue:02X}"),
        None => "없음".into(),
    }
}

pub(crate) fn alignment_label(alignment: ParagraphAlignment) -> &'static str {
    match alignment {
        ParagraphAlignment::Justify => "양쪽",
        ParagraphAlignment::Left => "왼쪽",
        ParagraphAlignment::Right => "오른쪽",
        ParagraphAlignment::Center => "가운데",
        ParagraphAlignment::Distribute => "배분",
        ParagraphAlignment::Split => "나눔",
    }
}

fn append_paragraph_alignment(before: &mut String, after: &mut String, changes: &[ParagraphAlignmentChange]) {
    append_format_rows(before, after, "\n\n본문 문단 정렬 변경\n", "\n이후 문단 정렬 변경은 표시 한도를 넘었습니다.",
        changes.iter().enumerate().map(|(index, change)| {
            let row = |at: jueony_editor_native::Paragraph, alignment| {
                format!("{}. {}구역 {}문단 · {} 정렬\n", index + 1, at.section + 1, at.index + 1, alignment_label(alignment))
            };
            (row(change.before_address, change.before_alignment), row(change.after_address, change.after_alignment))
        }));
}

pub(crate) fn vertical_alignment_label(alignment: jueony_editor_native::CellVerticalAlignment) -> &'static str {
    use jueony_editor_native::CellVerticalAlignment::{Bottom, Center, Top};

    match alignment {
        Top => "위쪽",
        Center => "가운데",
        Bottom => "아래쪽",
    }
}

fn append_format_rows(
    before: &mut String, after: &mut String, heading: &str, omitted: &str, rows: impl Iterator<Item = (String, String)>,
) {
    let mut rows = rows.peekable();
    if rows.peek().is_none() {
        return;
    }
    let mut remaining = MAX_DISPLAY_BYTES.saturating_sub(before.len().max(after.len()));
    if remaining < heading.len() + omitted.len() {
        if remaining >= omitted.len() {
            before.push_str(omitted);
            after.push_str(omitted);
        }
        return;
    }
    before.push_str(heading);
    after.push_str(heading);
    remaining -= heading.len() + omitted.len();
    for (left, right) in rows {
        let needed = left.len().max(right.len());
        if needed > remaining {
            before.push_str(omitted);
            after.push_str(omitted);
            break;
        }
        before.push_str(&left);
        after.push_str(&right);
        remaining -= needed;
    }
}

pub(crate) fn table_page_break_label(policy: jueony_editor_native::TablePageBreak) -> &'static str {
    use jueony_editor_native::TablePageBreak;
    match policy {
        TablePageBreak::None => "나누지 않음",
        TablePageBreak::Cell => "셀 단위",
        TablePageBreak::Row => "행 단위",
    }
}

pub(crate) fn table_heading_changes(
    header_rows: Option<(u16, u16)>, repeat_header: Option<(bool, bool)>,
) -> impl Iterator<Item = (&'static str, String, String)> {
    let repeat_label = |enabled| if enabled { "켜기" } else { "끄기" };
    header_rows.into_iter().map(|(old, new)| ("표 제목 행 수 변경", format!("{old}행"), format!("{new}행")))
        .chain(repeat_header.into_iter().map(move |(old, new)| {
            ("표 제목 반복 변경", repeat_label(old).to_owned(), repeat_label(new).to_owned())
        }))
}

pub(crate) fn table_span_change_text(change: &ComparedTableSpan) -> (String, [String; 2]) {
    let (row, column) = change.start;
    let (rows, columns) = change.span;
    let at = change.table.anchor;
    let location = format!("{}구역 {}문단 개체 슬롯 {} · {}행 {}열부터 {}행 {}열까지",
        at.section + 1, at.index + 1, change.table.control + 1, row + 1, column + 1, row + rows, column + columns);
    let single = format!("병합 셀 1개 · {rows}행×{columns}열");
    let separate = format!("개별 셀 {}개", u32::from(rows) * u32::from(columns));
    let values = match change.merged_side {
        ComparisonSide::Before => [single, separate],
        ComparisonSide::After => [separate, single],
    };
    (location, values)
}

pub(crate) fn inline_png_size_location(change: &InlinePngSizeChange) -> String {
    let owner = change.owner;
    format!("{}구역 {}문단 개체 슬롯 {}", owner.anchor.section + 1, owner.anchor.index + 1, owner.control + 1)
}

pub(crate) fn inline_png_size_rows(
    change: &InlinePngSizeChange,
) -> impl Iterator<Item = (&'static str, jueony_editor_native::PageLength, jueony_editor_native::PageLength)> {
    [("너비", change.before.0, change.after.0), ("높이", change.before.1, change.after.1)].into_iter()
        .filter(|(_, old, new)| old != new)
}

pub(crate) fn stored_sum_location(change: &StoredSumChange) -> String {
    let address = change.address;
    let table = address.table;
    format!("{}구역 {}문단 개체 슬롯 {} · {}행 {}열", table.anchor.section + 1, table.anchor.index + 1,
        table.control + 1, address.row + 1, address.column + 1)
}

pub(crate) fn stored_sum_rows(change: &StoredSumChange) -> impl Iterator<Item = (&'static str, &str, &str)> {
    [("저장 수식", &change.expression), ("저장 계산값", &change.cached_value)].into_iter()
        .filter_map(|(label, values)| values.as_ref().map(|(old, new)| (label, old.as_str(), new.as_str())))
}

fn append_flat_table(before: &mut String, after: &mut String, comparison: &FlatTableComparison) {
    if let FlatTableComparison::SpanChanged(change) = comparison {
        let (location, [old, new]) = table_span_change_text(change);
        append_format_rows(before, after, "\n\n표 셀 병합 상태 변경\n", "\n표 셀 병합 상태 변경은 표시 한도를 넘었습니다.",
            std::iter::once((format!("{location}\n{old}\n"), format!("{location}\n{new}\n"))));
        return;
    }
    let FlatTableComparison::Matched {
        table, changes, row_heights, column_widths, cell_alignments, cell_vertical_alignments,
        page_break, header_rows, repeat_header, default_padding, outer_margin,
    } = comparison else {
        let notice = match comparison {
            FlatTableComparison::TextBudgetExceeded(side) => format!("\n\n표 셀 비교 생략 · {side}의 본문과 표 셀 텍스트 합계가 512 KiB 한도를 넘었습니다."),
            _ => "\n\n표 셀 비교 생략 · 같은 주소와 크기의 일반 평면 표 한 개가 양쪽에 필요합니다.".into(),
        };
        before.push_str(&notice);
        after.push_str(&notice);
        return;
    };
    let scope = format!("\n\n표 셀 · {}구역 {}문단 개체 슬롯 {}\n", table.anchor.section + 1, table.anchor.index + 1, table.control + 1);
    before.push_str(&scope);
    after.push_str(&scope);
    if changes.is_empty() {
        before.push_str("비교한 셀 텍스트에 변경이 없습니다.");
        after.push_str("비교한 셀 텍스트에 변경이 없습니다.");
    }
    for cell in changes {
        let side = |text: &str| {
            let mut display = format!("{}행 {}열", cell.address.row + 1, cell.address.column + 1);
            if cell.span != (1, 1) {
                let _ = write!(display, " 시작 · 병합 {}행×{}열", cell.span.0, cell.span.1);
            }
            display.push('\n');
            if text.is_empty() {
                display.push_str("(빈 셀 텍스트)");
            }
            for ch in text.chars() {
                if ch.is_control() || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                    let _ = write!(display, "[U+{:04X}]", ch as u32);
                } else {
                    display.push(ch);
                }
            }
            display.push_str("\n\n");
            display
        };
        let left = side(&cell.before);
        let right = side(&cell.after);
        if left.len() > MAX_DISPLAY_BYTES.saturating_sub(before.len()) || right.len() > MAX_DISPLAY_BYTES.saturating_sub(after.len()) {
            let notice = "이후 셀 변경은 표시 한도를 넘었습니다.";
            before.push_str(notice);
            after.push_str(notice);
            break;
        }
        before.push_str(&left);
        after.push_str(&right);
    }
    append_format_rows(before, after, "\n\n표 행 높이 변경\n", "\n이후 높이 변경은 표시 한도를 넘었습니다.",
        row_heights.iter().map(|row| {
            let line = |height: jueony_editor_native::PageLength| {
                format!("{}행 · 저장 높이 {:.3} mm\n", row.row + 1, f64::from(height.0) * 25.4 / 7200.0)
            };
            (line(row.before), line(row.after))
        }));
    append_format_rows(before, after, "\n\n표 열 너비 변경\n", "\n이후 너비 변경은 표시 한도를 넘었습니다.",
        column_widths.iter().map(|column| {
            let line = |width: jueony_editor_native::PageLength| {
                format!("{}열 · 저장 너비 {:.3} mm\n", column.column + 1, f64::from(width.0) * 25.4 / 7200.0)
            };
            (line(column.before), line(column.after))
        }));
    append_format_rows(before, after, "\n\n표 셀 문단 정렬 변경\n", "\n이후 셀 정렬 변경은 표시 한도를 넘었습니다.",
        cell_alignments.iter().map(|cell| {
            let line = |alignment| format!("{}행 {}열 · {} 정렬\n",
                cell.address.row + 1, cell.address.column + 1, alignment_label(alignment));
            (line(cell.before), line(cell.after))
        }));
    append_format_rows(before, after, "\n\n표 셀 세로 정렬 변경\n", "\n이후 셀 세로 정렬 변경은 표시 한도를 넘었습니다.",
        cell_vertical_alignments.iter().map(|cell| {
            let line = |alignment| format!("{}행 {}열 · {} 정렬\n",
                cell.address.row + 1, cell.address.column + 1, vertical_alignment_label(alignment));
            (line(cell.before), line(cell.after))
        }));
    append_format_rows(before, after, "\n\n표 쪽 나눔 방식 변경\n", "\n쪽 나눔 방식 변경은 표시 한도를 넘었습니다.",
        page_break.iter().map(|&(old, new)| {
            (format!("{}\n", table_page_break_label(old)), format!("{}\n", table_page_break_label(new)))
        }));
    for (label, old, new) in table_heading_changes(*header_rows, *repeat_header) {
        append_format_rows(before, after, &format!("\n\n{label}\n"), &format!("\n{label}은 표시 한도를 넘었습니다."),
            std::iter::once((format!("{old}\n"), format!("{new}\n"))));
    }
    for (label, change) in [
        ("표 기본 안 여백 변경", default_padding.map(|change| (change.before, change.after))),
        ("표 바깥 여백 변경", outer_margin.map(|change| (change.before, change.after))),
    ] {
        append_format_rows(before, after, &format!("\n\n{label}\n"), &format!("\n{label}은 표시 한도를 넘었습니다."),
            change.into_iter().flat_map(|(old, new)| table_margin_rows(old, new)).map(|(side, old, new)| {
                (format!("{side} · {old}\n"), format!("{side} · {new}\n"))
            }));
    }
}

pub(crate) fn table_margin_rows(before: [i16; 4], after: [i16; 4]) -> impl Iterator<Item = (&'static str, String, String)> {
    ["왼쪽", "오른쪽", "위", "아래"].into_iter().zip(before).zip(after)
        .filter(|((_, old), new)| old != new)
        .map(|((side, old), new)| {
            let millimetres = |units| format!("{:.3} mm", f64::from(units) * 25.4 / 7200.0);
            (side, millimetres(old), millimetres(new))
        })
}

fn change_text(index: usize, label: &str, paragraphs: &[ComparedParagraph]) -> String {
    let mut display = format!("{index}. {label}\n");
    if paragraphs.is_empty() {
        display.push_str("해당 문단 없음\n");
    }
    for paragraph in paragraphs {
        let at = paragraph.address;
        let _ = writeln!(display, "{}구역 {}문단", at.section + 1, at.index + 1);
        for character in paragraph.text.chars() {
            match character {
                '\n' | '\r' | '\t' => display.push(character),
                character if character.is_control() => {
                    let _ = write!(display, "[U+{:04X}]", character as u32);
                }
                _ => display.push(character),
            }
        }
        display.push('\n');
    }
    display.push('\n');
    display
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};

    #[test]
    fn shows_only_changed_row_height_without_a_text_jump() {
        use jueony_editor_native::{CellParagraph, PageLength, document_compare::compare_documents_with_flat_table};

        mod fixture {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/cell_subdivision_fixture.rs"));
        }

        let mut seed = open();
        let version = seed.open_document(&fixture::fixture(3500, false)).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let original = seed.encode_document(version, format).unwrap();
            let mut before = open();
            let mut edited = open();
            let baseline = before.open_document(&original).unwrap();
            let current = edited.open_document(&original).unwrap();
            let table = edited.tables(current, fixture::BODY).unwrap()[0];
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let (width, old_height) = edited.table_cell_size(current, cell).unwrap();
            let new_height = PageLength(8823);
            let changed = match format {
                DocumentFormat::Hwp => edited.set_table_cell_size(current, cell, (width, new_height)),
                DocumentFormat::Hwpx => edited.set_exact_table_row_height(current, cell, new_height),
            }.unwrap();
            let revised = edited.encode_document(changed, format).unwrap();
            let saved = edited.open_document(&revised).unwrap();
            let report = compare_documents_with_flat_table(&before, baseline, &edited, saved).unwrap();

            assert!(comparison_targets(&report).is_empty(), "{format:?}: no text jump for a height change");
            let (left, right) = comparison_text(&report);
            for (display, height) in [(left, old_height), (right, new_height)] {
                assert!(display.contains("표 행 높이 변경"), "{format:?}: {display}");
                assert!(display.contains(&format!("1행 · 저장 높이 {:.3} mm", f64::from(height.0) * 25.4 / 7200.0)));
                assert!(!display.contains("2행 · 저장 높이"), "{format:?}: unchanged adjacent row");
            }
        }
    }

    #[test]
    fn page_only_changes_do_not_claim_that_nothing_changed() {
        use jueony_editor_native::{PageOrientation, document_compare::compare_documents_with_flat_table};

        let at = Paragraph { section: 0, index: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let version = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "같은 본문",
            }).unwrap();
            let mut setup = seed.section_page_setup(version, 0).unwrap();
            setup.orientation = PageOrientation::Portrait;
            let portrait = seed.set_section_page_setup(version, 0, setup).unwrap();
            let original = seed.encode_document(portrait, format).unwrap();
            setup.orientation = PageOrientation::Landscape;
            let landscape = seed.set_section_page_setup(portrait, 0, setup).unwrap();
            let revised = seed.encode_document(landscape, format).unwrap();
            let (mut before, mut after) = (open(), open());
            let left = before.open_document(&original).unwrap();
            let right = after.open_document(&revised).unwrap();
            let report = compare_documents_with_flat_table(&before, left, &after, right).unwrap();
            assert!(report.first_page_orientation_change().is_some(), "{format:?}");
            let (left, right) = comparison_text(&report);
            for column in [&left, &right] {
                assert!(column.starts_with("비교한 일반 본문 텍스트에 변경이 없습니다."), "{format:?}: {column}");
                assert!(column.contains("1구역 1쪽 · 용지 방향 변경"), "{format:?}: {column}");
            }
        }
    }

    #[test]
    fn table_budget_notice_keeps_body_text_and_identifies_the_limit() {
        use jueony_editor_native::document_compare::ComparisonSide;
        let mut before = "이전 😀".to_owned();
        let mut after = "이후 😀".to_owned();
        append_flat_table(&mut before, &mut after, &FlatTableComparison::TextBudgetExceeded(ComparisonSide::After));
        assert!(before.starts_with("이전 😀"));
        assert!(after.starts_with("이후 😀"));
        assert!(before.ends_with("비교 문서의 본문과 표 셀 텍스트 합계가 512 KiB 한도를 넘었습니다."));
        assert_eq!(before.split_once("\n\n").unwrap().1, after.split_once("\n\n").unwrap().1);
    }

    #[test]
    fn shows_alignment_and_each_address_without_editing_opened_documents() {
        use jueony_editor_native::{DocumentError, TextPosition};
        use jueony_editor_native::document_compare::compare_documents;
        let mut editor = open();
        let at = Paragraph { section: 0, index: 0 };
        let seed = editor.create_document().unwrap();
        let seed = editor.replace_text(ReplaceText {
            version: seed, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "같은 문장🙂",
        }).unwrap();
        let seed = editor.set_paragraph_alignment(seed, at, ParagraphAlignment::Left).unwrap();
        let left = editor.encode_document(seed, DocumentFormat::Hwp).unwrap();
        let before = editor.open_document(&left).unwrap();
        let right = editor.split_paragraph(seed, TextPosition { paragraph: at, byte: 0 }).unwrap();
        let right = editor.set_paragraph_alignment(right.version, right.caret.paragraph, ParagraphAlignment::Right).unwrap();
        let right = editor.encode_document(right, DocumentFormat::Hwpx).unwrap();
        let after = editor.open_document(&right).unwrap();
        let before_bytes = editor.encode_document(before, DocumentFormat::Hwp).unwrap();
        let after_bytes = editor.encode_document(after, DocumentFormat::Hwpx).unwrap();
        let report = compare_documents(&editor, before, &editor, after).unwrap();
        let (left, right) = comparison_text(&report);
        assert!(left.contains("1. 추가\n해당 문단 없음"));
        assert!(right.contains("1. 추가\n1구역 1문단"));
        assert!(left.ends_with("본문 문단 정렬 변경\n1. 1구역 1문단 · 왼쪽 정렬\n"), "{left}");
        assert!(right.ends_with("본문 문단 정렬 변경\n1. 1구역 2문단 · 오른쪽 정렬\n"), "{right}");
        assert_eq!(comparison_targets(&report), vec![(
            ComparisonSelection::ParagraphAlignment { change: 0 },
            "문단 정렬 변경 · 1구역 1문단".into(),
        )]);
        assert!(editor.encode_document(before, DocumentFormat::Hwp).unwrap() == before_bytes);
        assert!(editor.encode_document(after, DocumentFormat::Hwpx).unwrap() == after_bytes);
        assert_eq!(editor.undo(before), Err(DocumentError::HistoryUnavailable));
        assert_eq!(editor.undo(after), Err(DocumentError::HistoryUnavailable));
    }

    #[test]
    fn alignment_rows_are_truncated_together_after_existing_output() {
        let at = jueony_editor_native::Paragraph { section: 0, index: 0 };
        let mut before = "x".repeat(MAX_DISPLAY_BYTES - 200);
        let mut after = "y".repeat(MAX_DISPLAY_BYTES - 200);
        let row = ParagraphAlignmentChange {
            before_address: at, after_address: at,
            before_alignment: ParagraphAlignment::Left, after_alignment: ParagraphAlignment::Right,
        };
        append_paragraph_alignment(&mut before, &mut after, &[row; 8]);
        for column in [&before, &after] {
            assert!(column.len() <= MAX_DISPLAY_BYTES);
            assert!(column.contains("1. 1구역 1문단"));
            assert!(column.ends_with("이후 문단 정렬 변경은 표시 한도를 넘었습니다."));
        }
        assert_eq!(before.matches("1구역").count(), after.matches("1구역").count());
    }

    #[test]
    fn shows_only_changed_paragraphs_and_preserves_each_sources_words_and_address() {
        let mut before = open();
        let mut after = open();
        let at = Paragraph { section: 0, index: 0 };
        let blank = before.create_document().unwrap();
        let original = before.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "이전 결재 📝",
        }).unwrap();
        let left = before.encode_document(original, DocumentFormat::Hwp).unwrap();
        let left = before.open_document(&left).unwrap();
        let blank = after.create_document().unwrap();
        let revised = after.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "새 결재 📝",
        }).unwrap();
        let right = after.encode_document(revised, DocumentFormat::Hwpx).unwrap();
        let right = after.open_document(&right).unwrap();
        let result = jueony_editor_native::document_compare::compare_documents(&before, left, &after, right).unwrap();
        let (before_text, after_text) = comparison_text(&result);
        assert!(before_text.contains("1구역 1문단\n이전 결재 📝"));
        assert!(after_text.contains("1구역 1문단\n새 결재 📝"));
        assert!(!before_text.contains("새 결재"));
        assert!(!after_text.contains("이전 결재"));
        let targets = comparison_targets(&result);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].1, "본문 변경 1 · 1구역 1문단");
        let target = result.resolve_destination(&before, &after,
            jueony_editor_native::document_compare::ComparisonSide::Before, targets[0].0).unwrap().unwrap();
        assert_eq!(target.version, left);
        assert_eq!(target.location, jueony_editor_native::DocumentSourceLocation::Body(at));
        before.replace_text(ReplaceText {
            version: left, range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "다시 ",
        }).unwrap();
        assert!(result.resolve_destination(&before, &after,
            jueony_editor_native::document_compare::ComparisonSide::Before, targets[0].0).is_err());
    }

    #[test]
    fn b135_flat_two_by_two_mixed_formats_preserve_sources_and_close() {
        use jueony_editor_native::{CellParagraph, CellTextPosition, CellTextRange, DocumentError, ReplaceCellText, TextPosition};
        use jueony_editor_native::document_compare::{ComparisonSide, DocumentCompareError, compare_documents_with_flat_table};
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = Paragraph { section: 0, index: 0 };
        let base = editor.insert_table(blank, TextPosition { paragraph: at, byte: 0 }, 2, 2).unwrap();
        let table = editor.source_locations(base).unwrap().find_map(|location| match location {
            jueony_editor_native::DocumentSourceLocation::Cell(cell) => Some(cell.table),
            _ => None,
        }).unwrap();
        let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
        let original_hwp = editor.encode_document(base, DocumentFormat::Hwp).unwrap();
        let changed = editor.replace_cell_text(ReplaceCellText {
            version: base, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "새 값 📝",
        }).unwrap().version;
        let paths = [scratch.path().join("before.hwp"), scratch.path().join("after.hwpx")];
        let originals = [original_hwp,
            editor.encode_document(changed, DocumentFormat::Hwpx).unwrap()];
        for (path, bytes) in paths.iter().zip(&originals) { std::fs::write(path, bytes).unwrap(); }
        let left = editor.open_file(paths[0].clone()).unwrap();
        let right = editor.open_file(paths[1].clone()).unwrap();
        let encoded_before = editor.encode_document(left, DocumentFormat::Hwp).unwrap();
        let encoded_after = editor.encode_document(right, DocumentFormat::Hwpx).unwrap();
        let report = compare_documents_with_flat_table(&editor, left, &editor, right).unwrap();
        let (before, after) = comparison_text(&report);
        assert!(before.contains("2행 1열\n(빈 셀 텍스트)"));
        assert!(after.contains("2행 1열\n새 값 📝"));
        assert!(!after.contains("1행 1열\n"));
        let targets = comparison_targets(&report);
        assert_eq!(targets, vec![(ComparisonSelection::FlatTableCell { change: 0 },
            "표 셀 변경 · 1구역 1문단 · 2행 1열".into())]);
        let target = report.resolve_destination(&editor, &editor, ComparisonSide::Before, targets[0].0).unwrap().unwrap();
        assert_eq!(target.version, left);
        assert_eq!(target.location, jueony_editor_native::DocumentSourceLocation::Cell(cell));
        let caret = CellTextPosition { paragraph: cell, byte: 0 };
        assert_eq!(editor.cell_caret_rect(left, caret).unwrap().page_index, 0);
        let target = report.resolve_destination(&editor, &editor, ComparisonSide::After, targets[0].0).unwrap().unwrap();
        assert_eq!(target.version, right);
        assert_eq!(target.location, jueony_editor_native::DocumentSourceLocation::Cell(cell));
        assert_eq!(editor.cell_caret_rect(right, caret).unwrap().page_index, 0);
        assert_eq!(report.validate_current(&editor, &editor), Ok(()));
        let protected = editor.open_document(&protect_first_cell(&originals[1])).unwrap();
        assert!(matches!(compare_documents_with_flat_table(&editor, left, &editor, protected).unwrap().flat_table(),
            Some(FlatTableComparison::Unavailable)));
        let shifted_blank = editor.create_document().unwrap();
        let shifted_blank = editor.split_paragraph(shifted_blank, TextPosition { paragraph: at, byte: 0 }).unwrap().version;
        let shifted = editor.insert_table(shifted_blank,
            TextPosition { paragraph: Paragraph { index: 1, ..at }, byte: 0 }, 2, 2).unwrap();
        assert!(matches!(compare_documents_with_flat_table(&editor, left, &editor, shifted).unwrap().flat_table(),
            Some(FlatTableComparison::Unavailable)));
        for (version, format, encoded, (path, bytes)) in [
            (left, DocumentFormat::Hwp, encoded_before, (&paths[0], &originals[0])),
            (right, DocumentFormat::Hwpx, encoded_after, (&paths[1], &originals[1])),
        ] {
            assert_eq!(editor.encode_document(version, format).unwrap(), encoded);
            assert_eq!(std::fs::read(path).unwrap(), *bytes);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
        editor.close_document(right).unwrap();
        assert_eq!(report.resolve_destination(&editor, &editor, ComparisonSide::Before, targets[0].0), Err(DocumentCompareError::Unreadable {
            side: ComparisonSide::After, error: DocumentError::DocumentNotFound,
        }));
    }

    fn protect_first_cell(bytes: &[u8]) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        let mut source = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            if entry.name() != "Contents/section0.xml" {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let start = xml.find("<hp:tc ").unwrap();
            let end = start + xml[start..].find('>').unwrap();
            let locked = xml[start..end].replace("protect=\"0\"", "protect=\"1\"");
            assert_ne!(locked, xml[start..end]);
            xml.replace_range(start..end, &locked);
            output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }
}
