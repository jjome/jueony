//! R04: wrapper calls of the NR-23 recipe extension edits (rectangle fills and inline pictures).
//!
//! The editing service used to build wrapper addresses, positions and picture formats and to
//! translate wrapper errors itself. Each entry here takes and returns Jueony values, so the
//! service names no wrapper type; the translations are the adapter's shared ones.

use super::*;

/// One inline picture as the editing service sees it: its file extension, embedded-byte digest
/// and size.
pub(crate) type InlinePicture = (&'static str, [u8; 32], (PageLength, PageLength));

impl RhwpWrap {
    /// The plain fill of one direct body rectangle, `None` when it has no fill.
    pub(crate) fn body_rectangle_fill(document: &Document, owner: BodyObjectAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        document.body_rectangle_fill(engine_body_object(owner)).map_err(edit_error)
    }

    /// Sets or clears the plain fill of one direct body rectangle. Returns whether it changed.
    pub(crate) fn set_body_rectangle_fill(
        document: &mut Document, format: DocumentFormat, owner: BodyObjectAddress,
        expected: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<bool, DocumentError> {
        document.set_body_rectangle_fill(engine_format(format), engine_body_object(owner), expected, fill)
            .map_err(edit_error)
    }

    /// The stored format, digest and size of one inline picture. A floating picture is unsupported.
    pub(crate) fn inline_picture(document: &Document, owner: BodyObjectAddress) -> Result<InlinePicture, DocumentError> {
        let image = document.body_picture_image(picture_address(owner)).map_err(picture_error)?;
        if !image.inline {
            return Err(DocumentError::Unsupported);
        }
        Ok((picture_extension(image.format), image.digest, (PageLength(image.width.0), PageLength(image.height.0))))
    }

    /// The direct pictures anchored in one body paragraph, in control order.
    pub(crate) fn body_pictures(document: &Document, paragraph: Paragraph) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        Ok(document.pictures_in_paragraph(body_paragraph(paragraph)).map_err(picture_error)?.into_iter()
            .map(|address| BodyObjectAddress { anchor: paragraph, control: address.control }).collect())
    }

    /// Resizes one inline picture of any supported format.
    pub(crate) fn resize_inline_picture(
        document: &mut Document, owner: BodyObjectAddress, size: (PageLength, PageLength),
    ) -> Result<(), DocumentError> {
        document.resize_inline_picture(picture_address(owner), rhwp_wrap::PageLength(size.0.0), rhwp_wrap::PageLength(size.1.0))
            .map_err(picture_error)
    }

    /// Inserts a PNG, JPEG, BMP or TIFF as an inline picture at `at`.
    pub(crate) fn insert_inline_picture(
        document: &mut Document, at: TextPosition, size: (PageLength, PageLength), bytes: &[u8],
    ) -> Result<(), DocumentError> {
        document.insert_inline_picture(engine_position(at), rhwp_wrap::PageLength(size.0.0), rhwp_wrap::PageLength(size.1.0), bytes)
            .map(|_| ()).map_err(picture_error)
    }

    /// The pixel size of a PNG, JPEG, BMP or TIFF file, checked as an inline picture insertion checks it.
    pub(crate) fn inline_picture_pixels(bytes: &[u8]) -> Result<(u32, u32), DocumentError> {
        rhwp_wrap::PictureImageFormat::measure(bytes).map(|(_, width, height)| (width, height)).map_err(measure_error)
    }
}

fn engine_format(format: DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
}

fn picture_extension(format: rhwp_wrap::PictureImageFormat) -> &'static str {
    match format {
        rhwp_wrap::PictureImageFormat::Png => "png",
        rhwp_wrap::PictureImageFormat::Jpeg => "jpg",
        rhwp_wrap::PictureImageFormat::Bmp => "bmp",
        rhwp_wrap::PictureImageFormat::Tiff => "tif",
        rhwp_wrap::PictureImageFormat::Gif => "gif",
        rhwp_wrap::PictureImageFormat::WebP => "webp",
        rhwp_wrap::PictureImageFormat::Svg => "svg",
        rhwp_wrap::PictureImageFormat::Wmf => "wmf",
        rhwp_wrap::PictureImageFormat::Emf => "emf",
    }
}

/// Measuring only reads the file: a limit or an unreadable image keeps its meaning, and every
/// other refusal means the file is not a picture this build inserts.
fn measure_error(error: rhwp_wrap::PictureError) -> DocumentError {
    use rhwp_wrap::PictureError::*;
    match error {
        ImageLimit => DocumentError::ImageLimit,
        InvalidPng | ImageLoadFailed => DocumentError::InvalidImage,
        _ => DocumentError::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipe_calls_translate_formats_extensions_and_measuring_errors() {
        assert!(matches!(engine_format(DocumentFormat::Hwp), rhwp_wrap::DocumentFormat::Hwp));
        assert!(matches!(engine_format(DocumentFormat::Hwpx), rhwp_wrap::DocumentFormat::Hwpx));
        assert_eq!(
            [rhwp_wrap::PictureImageFormat::Png, rhwp_wrap::PictureImageFormat::Jpeg,
                rhwp_wrap::PictureImageFormat::Bmp, rhwp_wrap::PictureImageFormat::Tiff].map(picture_extension),
            ["png", "jpg", "bmp", "tif"],
        );
        use rhwp_wrap::PictureError::*;
        for (error, expected) in [
            (ImageLimit, DocumentError::ImageLimit),
            (InvalidPng, DocumentError::InvalidImage),
            (ImageLoadFailed, DocumentError::InvalidImage),
            (InvalidSize, DocumentError::Unsupported),
            (UnsupportedContent, DocumentError::Unsupported),
            (ParagraphNotFound, DocumentError::Unsupported),
        ] {
            assert_eq!(measure_error(error), expected);
        }
    }

    #[test]
    fn invalid_picture_input_is_refused_with_jueony_errors_through_the_adapter() {
        // Measuring takes bytes from the user's file; bytes of no supported format are an invalid image.
        assert_eq!(RhwpWrap::inline_picture_pixels(b"not an image"), Err(DocumentError::InvalidImage));
        assert_eq!(RhwpWrap::inline_picture_pixels(&[]), Err(DocumentError::InvalidImage));

        let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let missing = BodyObjectAddress { anchor: first, control: 0 };
        assert_eq!(RhwpWrap::body_pictures(&document, first), Ok(Vec::new()));
        assert_eq!(RhwpWrap::body_pictures(&document, Paragraph { section: 0, index: 99 }), Err(DocumentError::InvalidRange));
        assert_eq!(RhwpWrap::inline_picture(&document, missing), Err(DocumentError::InvalidRange));
        assert_eq!(RhwpWrap::resize_inline_picture(&mut document, missing, (PageLength(1000), PageLength(1000))),
            Err(DocumentError::InvalidRange));
        assert!(RhwpWrap::body_rectangle_fill(&document, missing).is_err());
        assert!(RhwpWrap::set_body_rectangle_fill(&mut document, DocumentFormat::Hwpx, missing, None, Some([1, 2, 3])).is_err());
        // The image bytes are checked before the position.
        let beyond = TextPosition { paragraph: Paragraph { section: 0, index: 99 }, byte: 0 };
        assert_eq!(RhwpWrap::insert_inline_picture(&mut document, beyond, (PageLength(1000), PageLength(1000)), b"x"),
            Err(DocumentError::InvalidImage));
    }
}
