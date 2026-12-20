//! 연결선 and 글상자 연결 among objects that stand in a table cell or a group: the ends stay on the
//! objects as they move, and all of it reads the same from a saved file.
use rhwp_wrap::*;

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn paragraph() -> BodyParagraph {
    BodyParagraph { section: 0, paragraph: 0 }
}

/// A document whose first cell holds two shapes beside each other, with the words given.
fn two_in_a_cell(kind: u8, words: [&str; 2]) -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(), bytes: 0..0 }, replacement: "표" }).unwrap();
    document.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: paragraph(), byte: 3 }, rows: 2, columns: 2 }).unwrap();
    let table = (0..3).find_map(|paragraph| document.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).ok()?.first().copied()).unwrap();
    let cell = ConversionPlace::Story { anchor: table.anchor, path: vec![(table.control, 0, 0)] };
    for text in words {
        document.insert_in_story(&cell, 0, StoryObject::Shape { kind, width: PageLength(4_000), height: PageLength(3_000), text }).unwrap();
    }
    let owners = inner_objects(&document);
    assert_eq!(owners.len(), 2);
    let looks: Vec<_> = owners.into_iter().zip([0, 10_000]).map(|(owner, offset)| {
        let mut look = document.object_look(owner).unwrap();
        (look.treat_as_char, look.wrap) = (false, 2);
        (look.horz_offset, look.vert_offset) = (offset, offset / 4);
        (owner, look)
    }).collect();
    document.set_object_looks(&looks).unwrap();
    document
}

fn places(document: &Document) -> Vec<PageObject> {
    document.layout(PageRange(0..1)).unwrap().pages[0].drawings.objects.clone()
}

fn inner_objects(document: &Document) -> Vec<BodyObjectAddress> {
    places(document).into_iter().map(|object| object.owner).filter(|owner| owner.is_inner()).collect()
}

fn is_connector(document: &Document, owner: BodyObjectAddress) -> bool {
    document.object_geometry(owner).is_some_and(|geometry| geometry.link.is_some())
}

/// The middle of a side of an object on the paper (1 오른쪽, 3 왼쪽).
fn side(document: &Document, owner: BodyObjectAddress, side: u8) -> (i32, i32) {
    let bounds = places(document).into_iter().find(|object| object.owner == owner).unwrap().bounds;
    let x = if side == 1 { bounds.x + bounds.width } else { bounds.x };
    ((x * 75.0).round() as i32, ((bounds.y + bounds.height / 2.0) * 75.0).round() as i32)
}

fn near(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() <= 80 && (a.1 - b.1).abs() <= 80
}

fn assert_joined(document: &Document, from: BodyObjectAddress, to: BodyObjectAddress, when: &str) {
    let connector = inner_objects(document).into_iter().find(|owner| is_connector(document, *owner)).expect("the connector in the cell");
    let (points, _) = document.object_points(connector).unwrap();
    let wanted = [side(document, from, 1), side(document, to, 3)];
    assert!(near(points[0], wanted[0]) && near(points[1], wanted[1]), "{when}: {points:?} for {wanted:?}");
}

fn shapes(document: &Document) -> [BodyObjectAddress; 2] {
    let mut found: Vec<_> = inner_objects(document).into_iter().filter(|owner| !is_connector(document, *owner)).collect();
    found.sort_by_key(|owner| side(document, *owner, 3).0);
    found.try_into().unwrap()
}

#[test]
fn a_connector_in_a_cell_follows_its_objects_and_is_saved_with_them() {
    let mut document = two_in_a_cell(1, ["", ""]);
    let [from, to] = shapes(&document);
    let end = |object, side| Some(ConnectorEnd { object, leaf: None, side });
    let points = vec![side(&document, from, 1), side(&document, to, 3)];
    document.edit_object_geometry(&ObjectEdit::Draw(DrawnShape {
        kind: DrawnKind::Connector { link: 4, start: end(from, 1), end: end(to, 3) }, page: 0, points,
    })).unwrap();
    let [from, to] = shapes(&document);
    assert_joined(&document, from, to, "drawn");
    document.edit_object_geometry(&ObjectEdit::Move { objects: vec![to], dx: 1_500, dy: 2_000, page: None, at: None, copy: false }).unwrap();
    assert_joined(&document, from, to, "moved");
    document.edit_object_geometry(&ObjectEdit::Resize { object: from, dx: 0, dy: 0, width: 5_000, height: 4_500 }).unwrap();
    assert_joined(&document, from, to, "resized");
    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let [from, to] = shapes(&reopened);
        assert_joined(&reopened, from, to, &format!("{format:?} reopened"));
        let mut look = reopened.object_look(to).unwrap();
        look.vert_offset += 1_200;
        reopened.set_object_looks(&[(to, look)]).unwrap();
        assert_joined(&reopened, from, to, &format!("{format:?} moved by 개체 속성"));
    }
}

#[test]
fn boxes_of_one_cell_are_linked_and_boxes_of_two_places_are_not() {
    let mut document = two_in_a_cell(0, ["이어지는 글", ""]);
    let [a, b] = shapes(&document);
    let (from, to) = if document.link_text_boxes(a, b).is_ok() { (a, b) } else {
        document.link_text_boxes(b, a).unwrap();
        (b, a)
    };
    assert_eq!((document.linked_text_boxes(from), document.linked_text_boxes(to)), ((None, Some(to)), (Some(from), None)));
    document.apply(DocumentEdit::InsertShape {
        at: TextPosition { paragraph: paragraph(), byte: 0 }, kind: 0, size: (PageLength(6_000), PageLength(4_000)),
        offset: (PageLength(10_000), PageLength(40_000)), text: "",
    }).unwrap();
    let body = places(&document).into_iter().map(|object| object.owner).find(|owner| !owner.is_inner() && document.object_look(*owner).is_some_and(|look| look.text_box.is_some()))
        .expect("the box in the body");
    let [a, b] = shapes(&document);
    for cell in [a, b] {
        assert!(document.link_text_boxes(cell, body).is_err(), "a cell's box does not go on in the body");
    }
    for format in FORMATS {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let [a, b] = shapes(&reopened);
        let links = [reopened.linked_text_boxes(a), reopened.linked_text_boxes(b)];
        assert!(links.contains(&(None, Some(b))) || links.contains(&(None, Some(a))), "{format:?}: {links:?}");
    }
    let linked = [a, b].into_iter().find(|owner| document.linked_text_boxes(*owner).1.is_some()).unwrap();
    assert!(document.unlink_text_box(linked).unwrap().changed);
    assert_eq!((document.linked_text_boxes(a), document.linked_text_boxes(b)), ((None, None), (None, None)));
}

#[test]
fn a_connector_holds_on_to_a_shape_inside_a_group() {
    let mut document = new_document(NewDocument::default()).unwrap();
    for x in [6_000, 16_000, 32_000] {
        document.apply(DocumentEdit::InsertShape {
            at: TextPosition { paragraph: paragraph(), byte: 0 }, kind: 1, size: (PageLength(5_000), PageLength(4_000)),
            offset: (PageLength(x), PageLength(20_000)), text: "",
        }).unwrap();
    }
    let mut owners: Vec<_> = places(&document).into_iter().map(|object| (object.bounds.x, object.owner)).collect();
    owners.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (_, group) = document.group_body_objects(&[owners[0].1, owners[1].1]).unwrap();
    let leaves = document.group_leaf_places(0);
    assert_eq!(leaves.iter().map(|(_, leaf, _)| *leaf).collect::<Vec<_>>(), vec![0, 1]);
    let (owner, leaf, _) = *leaves.iter().max_by(|a, b| a.2.x.total_cmp(&b.2.x)).unwrap();
    assert_eq!(owner, group);
    let right = |document: &Document| {
        let bounds = document.group_leaf_places(0).into_iter().find(|(_, known, _)| *known == leaf).unwrap().2;
        (((bounds.x + bounds.width) * 75.0).round() as i32, ((bounds.y + bounds.height / 2.0) * 75.0).round() as i32)
    };
    let start = right(&document);
    let made = document.edit_object_geometry(&ObjectEdit::Draw(DrawnShape {
        kind: DrawnKind::Connector { link: 0, start: Some(ConnectorEnd { object: group, leaf: Some(leaf), side: 1 }), end: None },
        page: 0, points: vec![start, (start.0 + 6_000, start.1 + 9_000)],
    })).unwrap();
    let group = places(&document).into_iter().find(|object| object.kind == PageObjectKind::Group).unwrap().owner;
    document.edit_object_geometry(&ObjectEdit::Move { objects: vec![group], dx: 700, dy: 2_600, page: None, at: None, copy: false }).unwrap();
    let connector = places(&document).into_iter().map(|object| object.owner).find(|owner| is_connector(&document, *owner)).unwrap();
    assert_eq!(made, vec![connector]);
    let (points, _) = document.object_points(connector).unwrap();
    assert!(near(points[0], right(&document)), "{points:?} for {:?}", right(&document));
    assert!(near(points[0], (start.0 + 700, start.1 + 2_600)));
}

#[test]
fn a_connector_in_a_cell_keeps_its_ends_through_another_kind_and_size() {
    let mut document = two_in_a_cell(1, ["", ""]);
    let [from, to] = shapes(&document);
    let end = |object, side| Some(ConnectorEnd { object, leaf: None, side });
    let points = vec![side(&document, from, 1), side(&document, to, 3)];
    document.edit_object_geometry(&ObjectEdit::Draw(DrawnShape {
        kind: DrawnKind::Connector { link: 0, start: end(from, 1), end: end(to, 3) }, page: 0, points,
    })).unwrap();
    // The straight line becomes a curved one and keeps both ends.
    let connector = inner_objects(&document).into_iter().find(|owner| is_connector(&document, *owner)).unwrap();
    document.edit_object_geometry(&ObjectEdit::ConnectorKind { object: connector, link: 7 }).unwrap();
    let [from, to] = shapes(&document);
    assert_joined(&document, from, to, "another kind");
    document.edit_object_geometry(&ObjectEdit::Resize { object: to, dx: 0, dy: 0, width: 3_000, height: 2_000 }).unwrap();
    assert_joined(&document, from, to, "another size");
}
