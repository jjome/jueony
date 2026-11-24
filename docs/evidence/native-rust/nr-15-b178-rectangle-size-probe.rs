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
        let original_path = output.join(format!("rectangle-source.{extension}"));
        std::fs::write(&original_path, &original).unwrap();
        for (key, requested, width, height) in [
            ("width", 10_000, 10_000, 6_000),
            ("height", 7_000, 9_000, 7_000),
        ] {
            let mut edited = DocumentCore::from_bytes(&original).unwrap();
            let input = rectangle(&edited, control);
            assert_eq!((input.x_coords, input.y_coords), (original_x, original_y));
            assert_eq!(input.drawing.shape_attr.rotation_angle, 0);
            let body = edited.document().sections[0].paragraphs[0].text.clone();
            edited.set_shape_properties_native(0, 0, control, &format!(r#"{{"{key}":{requested}}}"#)).unwrap();
            let updated = rectangle(&edited, control);
            let vertices = ([0, width, width, 0], [0, 0, height, height]);
            assert_eq!((updated.x_coords, updated.y_coords), vertices);
            let bytes = encode(&edited).unwrap();
            std::fs::write(output.join(format!("rectangle-{key}.{extension}")), &bytes).unwrap();
            let reopened = DocumentCore::from_bytes(&bytes).unwrap();
            let shape = rectangle(&reopened, control);
            assert_eq!((shape.x_coords, shape.y_coords), vertices);
            assert_eq!(reopened.document().sections[0].paragraphs[0].text, body);
            assert_eq!(std::fs::read(&original_path).unwrap(), original);
            println!("{extension} {key}: {original_x:?} {original_y:?} -> {vertices:?} (persisted)");
        }
    }
}
