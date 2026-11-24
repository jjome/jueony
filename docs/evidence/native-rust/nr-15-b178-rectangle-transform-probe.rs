use rhwp::{
    document_core::DocumentCore,
    model::{control::Control, shape::{RectangleShape, ShapeObject}},
};

fn rectangle(core: &DocumentCore, control: usize) -> &RectangleShape {
    let Control::Shape(shape) = &core.document().sections[0].paragraphs[0].controls[control]
        else { panic!("expected a direct body shape") };
    let ShapeObject::Rectangle(rectangle) = shape.as_ref()
        else { panic!("expected a rectangle") };
    rectangle
}

fn main() {
    let mut seed = DocumentCore::new_empty();
    seed.create_blank_document_native().unwrap();
    seed.insert_text_native(0, 0, 0, "인접 본문").unwrap();
    seed.create_shape_control_native(
        0, 0, 0, 9_000, 6_000, 12_000, 18_000, false, "Square", "shape", false, false, &[],
    ).unwrap();
    let control = seed.document().sections[0].paragraphs[0].controls.iter()
        .position(|value| matches!(value, Control::Shape(_))).unwrap();
    seed.set_shape_properties_native(0, 0, control, r#"{"fillType":"solid","fillBgColor":1193046,"borderColor":6636321,"borderWidth":100}"#).unwrap();
    let paragraph = &mut seed.document_mut().sections[0].paragraphs[0];
    let Control::Shape(shape) = &mut paragraph.controls[control] else { unreachable!() };
    let ShapeObject::Rectangle(seed_rectangle) = shape.as_mut() else { unreachable!() };
    // This unrotated rectangle is translated inside its local coordinate space.
    let original_x = [100, 8_900, 8_900, 100];
    let original_y = [200, 200, 5_800, 5_800];
    seed_rectangle.x_coords = original_x;
    seed_rectangle.y_coords = original_y;
    let output = std::path::PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    std::fs::create_dir_all(&output).unwrap();

    type Encode = fn(&DocumentCore) -> Result<Vec<u8>, rhwp::error::HwpError>;
    for (extension, encode) in [
        ("hwp", DocumentCore::export_hwp_native as Encode),
        ("hwpx", DocumentCore::export_hwpx_native as Encode),
    ] {
        let original = encode(&seed).unwrap();
        std::fs::write(output.join(format!("source.{extension}")), &original).unwrap();
        for (axis, size) in [("width", 10_000), ("height", 7_000)] {
            let mut core = DocumentCore::from_bytes(&original).unwrap();
            let shape = rectangle(&core, control);
            assert_eq!((shape.x_coords, shape.y_coords), (original_x, original_y));
            assert_eq!(shape.drawing.shape_attr.rotation_angle, 0);
            let before_layout = layout_entry(&core);
            let body = core.document().sections[0].paragraphs[0].text.clone();
            let mut expected = shape.clone();
            let mut draft = core.document().clone();
            let section = &mut draft.sections[0];
            let Control::Shape(shape) = &mut section.paragraphs[0].controls[control] else {
                unreachable!()
            };
            let ShapeObject::Rectangle(target) = shape.as_mut() else { unreachable!() };
            match axis {
                "width" => {
                    expected.common.width = size;
                    expected.drawing.shape_attr.current_width = size;
                }
                "height" => {
                    expected.common.height = size;
                    expected.drawing.shape_attr.current_height = size;
                }
                _ => unreachable!(),
            }
            *target = expected.clone();
            section.raw_stream = None;
            core.set_document(draft);
            let bytes = encode(&core).unwrap();
            std::fs::write(output.join(format!("{axis}.{extension}")), &bytes).unwrap();
            let reopened = DocumentCore::from_bytes(&bytes).unwrap();
            let actual = rectangle(&reopened, control);
            assert_eq!(actual.x_coords, expected.x_coords);
            assert_eq!(actual.y_coords, expected.y_coords);
            let expected = serde_json::to_value(&expected).unwrap();
            let actual = serde_json::to_value(actual).unwrap();
            assert_eq!(actual, expected, "{extension} {axis}: complete Rectangle IR");
            assert_eq!(reopened.document().sections[0].paragraphs[0].text, body);
            let layout = layout_entry(&reopened);
            assert_eq!(layout_entry(&core), layout, "reopen changed layout");
            let mut expected_layout = before_layout;
            let (field, extent) = match axis {
                "width" => ("w", 133.3),
                "height" => ("h", 93.3),
                _ => unreachable!(),
            };
            expected_layout[field] = serde_json::json!(extent);
            assert_eq!(layout, expected_layout, "{extension} {axis}: layout delta");
            assert_eq!(std::fs::read(output.join(format!("source.{extension}"))).unwrap(), original);
            println!("{extension} {axis}: complete Rectangle IR and layout passed: {layout}");
        }
    }
}

fn layout_entry(core: &DocumentCore) -> serde_json::Value {
    let json = core.get_page_control_layout_native(0).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    let controls = parsed["controls"].as_array().unwrap();
    assert_eq!(controls.len(), 1);
    assert_eq!(controls[0]["type"], "shape");
    controls[0].clone()
}
