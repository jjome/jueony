use ::rhwp::model::{
    control::Control, document::DocInfo, paragraph::Paragraph, raw_provenance::record_digest,
};

use super::has_unmapped_annotations;
use crate::{Document, HeaderFooterAddress};

/// A read-only projection of the two paragraphs belonging to the rendered page owner.
pub struct TwoParagraphHeaderFooter {
    pub text: String,
    pub style_fingerprint: [[u8; 32]; 2],
}

impl Document {
    pub fn two_paragraph_header_footer(
        &self, page: u32, address: HeaderFooterAddress,
    ) -> Option<TwoParagraphHeaderFooter> {
        let model = self.inner.core.document();
        if model.header.encrypted || model.header.distribution || model.provenance.hwp3_lineage
            || self.page_header_footer(page, address.kind).ok().flatten()? != address
        {
            return None;
        }
        let host = model.sections.get(address.anchor.section)?.paragraphs.get(address.anchor.paragraph)?;
        if host.ctrl_data_records.get(address.control).is_some_and(Option::is_some) {
            return None;
        }
        let paragraphs = match host.controls.get(address.control)? {
            Control::Header(header)
                if header.raw_attr & !3 == 0 && header.raw_ctrl_extra.iter().all(|&byte| byte == 0)
                    && header.list_attr == 0 && header.text_ref == 0 && header.num_ref == 0 =>
            {
                &header.paragraphs
            }
            Control::Footer(footer)
                if footer.raw_attr & !3 == 0 && footer.raw_ctrl_extra.iter().all(|&byte| byte == 0)
                    && footer.list_attr == 0 && footer.text_ref == 0 && footer.num_ref == 0 =>
            {
                &footer.paragraphs
            }
            _ => return None,
        };
        let [first, second] = paragraphs.as_slice() else { return None };
        if !first.controls.is_empty() || !second.controls.is_empty()
            || first.text.encode_utf16().count() + 2 + second.text.encode_utf16().count() > 4096
        {
            return None;
        }
        let style_fingerprint = [plain_style(first, &model.doc_info)?, plain_style(second, &model.doc_info)?];
        let text = format!("{}\r\n{}", first.text, second.text);
        Some(TwoParagraphHeaderFooter { text, style_fingerprint })
    }
}

pub(super) fn plain_style(paragraph: &Paragraph, info: &DocInfo) -> Option<[u8; 32]> {
    if paragraph.text.is_empty() || paragraph.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
        || has_unmapped_annotations(paragraph) || !paragraph.tab_extended.is_empty()
        || paragraph.numbering_restart.is_some() || paragraph.ctrl_data_records.iter().any(Option::is_some)
        || ![0, 10, 12].contains(&paragraph.raw_header_extra.len())
        || paragraph.text.chars().count() != paragraph.char_offsets.len() || paragraph.char_shapes.is_empty()
        || !paragraph.char_shapes.windows(2).all(|pair| pair[0].start_pos < pair[1].start_pos)
    {
        return None;
    }
    let style = info.styles.get(usize::from(paragraph.style_id))?;
    let paragraph_shape = info.para_shapes.get(usize::from(paragraph.para_shape_id))?;
    let runs = paragraph.char_shapes.iter().map(|run| {
        Some((run, info.char_shapes.get(run.char_shape_id as usize)?))
    }).collect::<Option<Vec<_>>>()?;
    Some(record_digest(&(paragraph.style_id, paragraph.para_shape_id, style, paragraph_shape, runs)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, HeaderFooterKind, NewDocument, new_document, open_document};

    #[test]
    fn g099_direct_two_paragraph_header_footer_fixture_for_win32() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "본문 표시 위치").unwrap();
        for is_header in [true, false] {
            core.create_header_footer_native(0, is_header, 0).unwrap();
            core.insert_text_in_header_footer_native(0, is_header, 0, 0, 0, "가🙂다").unwrap();
            core.split_paragraph_in_header_footer_native(0, is_header, 0, 0, 3, None).unwrap();
            core.insert_text_in_header_footer_native(0, is_header, 0, 1, 0, "라😀끝").unwrap();
            core.apply_char_format_in_header_footer_native(0, is_header, 0, 0, 1, 0, 2, r#"{"bold":true}"#).unwrap();
        }
        let directory = std::env::var_os("JUEONY_G099_EXPORT_TWO_PARAGRAPH_FIXTURES")
            .map(std::path::PathBuf::from);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = document.encode(format).unwrap();
            let reopened = open_document(&bytes).unwrap();
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                let owner = reopened.direct_page_header_footer(0, kind).unwrap().unwrap();
                let view = reopened.two_paragraph_header_footer(0, owner).unwrap();
                assert_eq!(view.text, "가🙂다\r\n라😀끝");
                assert_ne!(view.style_fingerprint[0], view.style_fingerprint[1]);
                assert!(reopened.two_paragraph_header_footer(1, owner).is_none());
                let other = HeaderFooterAddress { control: usize::MAX, ..owner };
                assert!(reopened.two_paragraph_header_footer(0, other).is_none());
            }
            if let Some(directory) = &directory {
                use std::io::Write;
                let mut file = std::fs::OpenOptions::new().write(true).create_new(true)
                    .open(directory.join(format!("direct-two-stories.{extension}"))).unwrap();
                file.write_all(&bytes).unwrap();
                file.sync_all().unwrap();
            }
        }
    }
}
