#[test]
fn checkpoint_reverse_odd_and_even_paint_only_selected_slots() {
    use crate::print_workflow::{subset_pages, PageOrder, PageParity};

    let pdf = imposition_fixture();
    let caps = LANDSCAPE;
    for (parity, indices, colors) in [
        (PageParity::Odd, &[4, 2][..], &[[0, 255, 255], [0, 255, 0]][..]),
        (PageParity::Even, &[5, 3, 1][..], &[[255, 0, 255], [255, 0, 0], [0, 0, 255]][..]),
    ] {
        let selected = subset_pages(1..6, PageOrder { parity, reverse: true })
            .unwrap().into_iter().map(|offset| offset + 1).collect::<Vec<_>>();
        assert_eq!(selected, indices);
        for mode in [NUpMode::Two, NUpMode::Four] {
            let slots = mode.pages_per_sheet() as usize;
            let layout = SheetLayout::new(caps, PrintScale::ActualSize, mode).unwrap();
            let mut sequence = PageSequence::new(selected.iter().copied(), mode);
            let mut memory = MemoryDc::with_dimensions(104, 220);
            let mut positions = Vec::new();
            let mut consumed = 0;
            let mut sheets = 0;
            let mut empty = 0;
            render_page_sequence(&pdf, selected.iter().copied(), 96, |page| {
                assert_eq!(page.index, indices[consumed]);
                let step = sequence.position(page.index).unwrap();
                assert_eq!(step.slot, consumed % slots);
                let placement = layout.placement(caps, &page, step.slot).unwrap();
                draw_raster(memory.dc, &RasterView::new(&page).unwrap(), placement, caps).unwrap();
                positions.push(placement);
                consumed += 1;
                if step.ends_sheet {
                    assert!(unsafe { GdiFlush() }.as_bool());
                    let first = consumed - positions.len();
                    for (rect, expected) in positions.iter().zip(&colors[first..consumed]) {
                        assert_eq!(at_center(&memory, *rect), *expected);
                    }
                    for slot in positions.len()..slots {
                        let unused = layout.placement(caps, &page, slot).unwrap();
                        assert_eq!(at_center(&memory, unused), [255; 3]);
                        empty += 1;
                    }
                    assert_eq!(memory.color(50, 108), [255; 3]);
                    assert_eq!(memory.color(100, 50), [255; 3]);
                    sheets += 1;
                    positions.clear();
                    memory = MemoryDc::with_dimensions(104, 220);
                }
                sequence.advance();
                ControlFlow::Continue(())
            }).unwrap();
            assert!(sequence.is_complete() && positions.is_empty());
            assert_eq!(consumed, colors.len());
            assert_eq!(sheets, colors.len().div_ceil(slots));
            assert_eq!(empty, sheets * slots - colors.len());
            let human_pages = indices.iter().map(|index| index + 1).collect::<Vec<_>>();
            println!("document pages {human_pages:?}, {slots}-up, sheets {sheets}, white slots {empty}");
        }
    }
}
