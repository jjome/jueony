use jueony_editor_native::{PageLength, Paragraph, TextPosition, open};
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let [directory, indent_source]: [PathBuf; 2] = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "Usage: release_fixture_assets <new-directory> <indented-hwpx>")?;
    std::fs::create_dir(&directory)?;
    let directory = directory.canonicalize()?;

    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&[255, 0, 0, 0, 0, 255])?;
    writer.finish()?;

    let mut editor = open();
    let blank = editor.create_document().map_err(|e| format!("{e:?}"))?;
    for extension in ["hwp", "hwpx"] {
        editor
            .save_new_file(blank, directory.join(format!("blank.{extension}")))
            .map_err(|e| format!("{e:?}"))?;
    }
    let picture = editor
        .insert_inline_png(
            blank,
            TextPosition {
                paragraph: Paragraph { section: 0, index: 0 },
                byte: 0,
            },
            PageLength(4800),
            PageLength(2400),
            &png,
        )
        .map_err(|e| format!("{e:?}"))?;
    for extension in ["hwp", "hwpx"] {
        let file = directory.join(format!("picture.{extension}"));
        editor.save_new_file(picture, file.clone()).map_err(|e| format!("{e:?}"))?;
        let reopened = editor.open_file(file).map_err(|e| format!("{e:?}"))?;
        let layout = editor.page_layout(reopened, 0..1).map_err(|e| format!("{e:?}"))?;
        let [page] = layout.pages.as_slice() else { return Err("Expected one page".into()) };
        let [picture] = page.pictures.as_slice() else { return Err("Expected one picture".into()) };
        if picture.png != png || (picture.bounds.width - 64.0).abs() > 0.02
            || (picture.bounds.height - 32.0).abs() > 0.02
        {
            return Err(format!("{extension}: picture bytes or bounds changed").into());
        }
    }
    let indent = editor
        .open_file(indent_source.canonicalize()?)
        .map_err(|e| format!("{e:?}"))?;
    editor
        .save_new_file(indent, directory.join("indent.hwp"))
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}
