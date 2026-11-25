use rhwp::{DocumentCore, paint::RenderProfile, renderer::pdf::{PdfExportOptions, svgs_to_pdf_with_links}};
use std::{env, fs, path::Path};

fn main() {
    let args: Vec<_> = env::args().collect();
    let doc = DocumentCore::from_bytes(&fs::read(&args[1]).unwrap()).unwrap();
    let out = Path::new(&args[2]);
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
    let fitted = svgs_to_pdf_with_links(&[adjusted.clone()], &[links], &options).unwrap();
    fs::write(out.with_extension("fit.svg"), adjusted).unwrap();
    fs::write(out.with_extension("fit.pdf"), fitted).unwrap();
    println!("emoji origin={} next={} width={width}", x(current), x(next));
    fs::write(out.with_extension("svg"), &svg).unwrap();
    fs::write(out.with_extension("pdf"), baseline).unwrap();
}
