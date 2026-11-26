use rhwp::{DocumentCore, paint::RenderProfile, renderer::pdf::{PdfExportOptions, svgs_to_pdf_with_links, svgs_to_pdf_with_links_and_to_chunk, svg2pdf_to_chunk}};
use std::{env, fs, path::Path};

fn main() {
    let args: Vec<_> = env::args().collect();
    let mut doc = DocumentCore::from_bytes(&fs::read(&args[1]).unwrap()).unwrap();
    let out = Path::new(&args[2]);
    let link_control = args.get(3).is_some_and(|arg| arg == "--link");
    if link_control {
        let target = rhwp::document_core::hyperlink::HyperlinkTarget::body(0, 0);
        doc.insert_hyperlink_native(&target, 0, 1, "https://example.invalid/proof").unwrap();
    }
    if link_control || args.get(3).is_some_and(|arg| arg == "--control") {
        let pages: Vec<_> = (0..doc.page_count()).rev().collect();
        let mut svgs = Vec::new();
        let mut links = Vec::new();
        for &page in &pages {
            let tree = doc.build_page_layer_tree_with_profile(page, RenderProfile::Print).unwrap();
            links.push(doc.hyperlinks_in_layer_tree(&tree).unwrap().iter().map(|link| link.pdf_link()).collect());
            let svg = doc.render_page_svg_layer_with_profile_native(page, RenderProfile::Print).unwrap();
            fs::write(out.with_extension(format!("{page}.svg")), &svg).unwrap();
            svgs.push(svg);
        }
        if link_control { assert!(links.iter().any(|page: &Vec<_>| !page.is_empty())); }
        let direct = doc.render_pages_pdf_native(&pages).unwrap();
        let replayed = svgs_to_pdf_with_links_and_to_chunk(&svgs, &links, &PdfExportOptions::default(), |tree, embed| {
            let _ = measure(tree, "🙂");
            svg2pdf_to_chunk(tree, embed)
        }).unwrap();
        assert_eq!(direct, replayed);
        fs::write(out.with_extension("pdf"), replayed).unwrap();
        println!("control pages={pages:?} link_counts={:?}", links.iter().map(Vec::len).collect::<Vec<_>>());
        return;
    }
    let svg = doc.render_page_svg_layer_with_profile_native(0, RenderProfile::Print).unwrap();
    let tree = doc.build_page_layer_tree_with_profile(0, RenderProfile::Print).unwrap();
    let links: Vec<_> = doc.hyperlinks_in_layer_tree(&tree).unwrap().iter().map(|link| link.pdf_link()).collect();
    let options = PdfExportOptions::default();
    let mut measurements = Vec::new();
    let baseline = svgs_to_pdf_with_links_and_to_chunk(&[svg.clone()], &[links.clone()], &options, |tree, embed| {
        measurements.extend(measure(tree, "😀"));
        svg2pdf_to_chunk(tree, embed)
    }).unwrap();
    let [advance] = measurements.as_slice() else { panic!("expected exactly one measurable glyph"); };
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let mut emoji = xml.descendants().filter(|n| n.has_tag_name("text") && n.text() == Some("😀"));
    let current = emoji.next().expect("isolated emoji text node");
    assert!(emoji.next().is_none());
    let next = current.next_sibling_element().expect("next printed text element");
    assert_eq!(next.text(), Some("기"));
    assert_eq!(current.attribute("y"), next.attribute("y"));
    assert!(current.attribute("y").is_some());
    assert!(current.attribute("transform").is_none() && next.attribute("transform").is_none());
    assert!(current.attribute("textLength").is_none() && current.attribute("lengthAdjust").is_none());
    assert_eq!(current.children().count(), 1);
    let x = |n: roxmltree::Node| n.attribute("x").unwrap().parse::<f64>().unwrap();
    let width = x(next) - x(current);
    assert!(width.is_finite() && width > 0.0);
    let mut adjusted = svg.clone();
    let insert = current.range().start + "<text".len();
    assert_eq!(&svg[current.range().start..insert], "<text");
    adjusted.insert_str(insert, &format!(" textLength=\"{width:.6}\" lengthAdjust=\"spacingAndGlyphs\""));
    assert!(roxmltree::Document::parse(&adjusted).is_ok());
    let baseline_y: f64 = current.attribute("y").unwrap().parse().unwrap();
    let font_size: f64 = current.attribute("font-size").unwrap().parse().unwrap();
    assert!((width - 6.666666666666667).abs() < 0.000001);
    assert!((font_size - 13.333333333333334).abs() < 0.000001);
    assert!((baseline_y - 143.6).abs() < 0.000001);
    let scale = width / advance;

    for (label, offset) in [("00",0.0),("10",0.1),("20",0.2),("30",0.3),("40",0.4),("42",0.42),("43",0.43),("44",0.44),("45",0.45),("46",0.46),("47",0.47),("48",0.48),("50",0.5)] { let pivot_y = baseline_y - font_size * offset;
        let origin = x(current);
        let mut scaled = svg.clone();
        let attribute = format!(
            " transform=\"translate({origin:.8} {pivot_y:.8}) scale({scale:.8}) translate({:.8} {:.8})\"",
            -origin, -pivot_y,
        );
        scaled.insert_str(insert, &attribute);
        let parsed = roxmltree::Document::parse(&scaled).unwrap();
        let target = parsed.descendants().find(|n| n.has_tag_name("text") && n.text() == Some("😀")).unwrap();
        assert!(target.attribute("transform").is_some());
        let bytes = svgs_to_pdf_with_links(&[scaled.clone()], &[links.clone()], &options).unwrap();
        fs::write(out.with_extension(format!("{label}.svg")), scaled).unwrap();
        fs::write(out.with_extension(format!("{label}.pdf")), bytes).unwrap();
    }
    let fitted = svgs_to_pdf_with_links(&[adjusted.clone()], &[links], &options).unwrap();
    fs::write(out.with_extension("fit.svg"), adjusted).unwrap();
    fs::write(out.with_extension("fit.pdf"), fitted).unwrap();
    println!("emoji origin={} next={} width={width}", x(current), x(next));
    fs::write(out.with_extension("svg"), &svg).unwrap();
    fs::write(out.with_extension("pdf"), baseline).unwrap();
}

fn measure(tree: &usvg::Tree, scalar: &str) -> Vec<f64> {
    fn visit(tree: &usvg::Tree, group: &usvg::Group, scalar: &str, output: &mut Vec<f64>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(child) => visit(tree, child, scalar, output),
                usvg::Node::Text(text) => {
                    for glyph in text.layouted().iter().flat_map(|span| &span.positioned_glyphs) {
                        if glyph.text != scalar { continue; }
                        let transform = text.abs_transform().pre_concat(glyph.transform());
                        if transform.ky != 0.0 || transform.kx != 0.0 || transform.sx <= 0.0 { continue; }
                        let Some(Some(advance)) = tree.fontdb().with_face_data(glyph.font, |data, index| {
                            let face = ttf_parser::Face::parse(data, index).ok()?;
                            face.glyph_hor_advance(ttf_parser::GlyphId(glyph.id.0))
                        }) else { continue };
                        let width = f64::from(advance) * f64::from(transform.sx);
                        if !(width.is_finite() && width > 0.0) { continue; }
                        let face = tree.fontdb().face(glyph.font).unwrap();
                        println!("scalar={scalar} font={} glyph={} advance_units={advance} width_svg={width:.6} x={}", face.post_script_name, glyph.id.0, transform.tx);
                        output.push(width);
                    }
                }
                _ => {}
            }
        }
    }
    let mut output = Vec::new();
    visit(tree, tree.root(), scalar, &mut output);
    output
}
