use jueony_editor_native::{DocumentFormat, Paragraph, open};

#[test]
fn body_equation_hit_returns_its_script_and_owner_after_both_format_reopens() {
    let mut editor = open();
    let seed = editor.open_document(include_bytes!("fixtures/equation-owners.hwpx")).unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = editor.encode_document(seed, format).unwrap();
        let current = editor.open_document(&source).unwrap();
        let before = editor.encode_document(current, format).unwrap();
        let layout = editor.page_layout(current, 0..1).unwrap();
        let page = &layout.pages[0];
        assert_eq!(page.equations.len(), 2);
        assert_eq!(editor.paragraph(current, anchor), Ok("앞🙂뒤"));
        assert!(page.equation_at(-1.0, -1.0).is_none());

        let mut controls = Vec::new();
        for script in ["1 over 2", "sqrt {3}"] {
            let equation = page.equations.iter().find(|equation| equation.script == script).unwrap();
            let bounds = equation.bounds;
            assert!(bounds.width > 0.0 && bounds.height > 0.0);
            let selected = page.equation_at(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            assert_eq!(selected, Some(equation));
            assert_eq!(equation.owner.anchor, anchor);
            controls.push(equation.owner.control);
        }
        assert_ne!(controls[0], controls[1]);

        let model = rhwp_wrap::open_document(&before).unwrap();
        let mut expected: Vec<_> = model.body_objects(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap()
            .into_iter().filter(|object| object.kind == rhwp_wrap::BodyObjectKind::Equation)
            .map(|object| object.address.control).collect();
        expected.sort_unstable();
        controls.sort_unstable();
        assert_eq!(controls, expected);
        assert_eq!(editor.encode_document(current, format).unwrap(), before);
        let reopened = editor.open_document(&before).unwrap();
        assert_eq!(editor.page_layout(reopened, 0..1).unwrap().pages[0].equations, page.equations);
    }
}
