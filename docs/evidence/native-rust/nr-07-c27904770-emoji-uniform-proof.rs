use rhwp::{DocumentCore, paint::RenderProfile, renderer::pdf::{PdfExportOptions, svgs_to_pdf_with_links}};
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
        let replayed = svgs_to_pdf_with_links(&svgs, &links, &PdfExportOptions::default()).unwrap();
        assert_eq!(direct, replayed);
        fs::write(out.with_extension("pdf"), replayed).unwrap();
        println!("control pages={pages:?} link_counts={:?}", links.iter().map(Vec::len).collect::<Vec<_>>());
        return;
    }
    let svg = doc.render_page_svg_layer_with_profile_native(0, RenderProfile::Print).unwrap();
    let tree = doc.build_page_layer_tree_with_profile(0, RenderProfile::Print).unwrap();
    let links: Vec<_> = doc.hyperlinks_in_layer_tree(&tree).unwrap().iter().map(|link| link.pdf_link()).collect();
    let options = PdfExportOptions::default();
    let baseline = svgs_to_pdf_with_links(&[svg.clone()], &[links.clone()], &options).unwrap();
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
    // Fixture-only advance measured in the baseline PDF, in points.
    let original_advance_pt = 13.73;
    let scale = width * 0.75 / original_advance_pt;
    let center_y = baseline_y - font_size / 2.0;
    for (label, pivot_y) in [("uniform-baseline", baseline_y), ("uniform-center", center_y)] {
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
