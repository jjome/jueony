//! Picture edits and queries on the engine wrapper.
use super::*;
use crate::picture_edits::{DocumentPicture, PictureEdit, PictureFile, PictureQuery, PictureStorageChange, PictureVideo, PictureVideoInfo};

fn length(units: (u32, u32)) -> (rhwp_wrap::PageLength, rhwp_wrap::PageLength) {
    (rhwp_wrap::PageLength(units.0), rhwp_wrap::PageLength(units.1))
}

fn source(file: &PictureFile) -> rhwp_wrap::PictureSource {
    rhwp_wrap::PictureSource { bytes: file.bytes.clone(), extension: file.extension.clone(), pixels: file.pixels, link: file.link.clone() }
}

pub(super) fn edit(document: &mut Document, edit: &PictureEdit) -> Result<(), DocumentError> {
    match edit {
        PictureEdit::Insert { at, pictures } => {
            // The last file first: each goes in at the same place, so they read in order.
            for picture in pictures.iter().rev() {
                let new = rhwp_wrap::NewPicture {
                    source: source(&picture.file),
                    size: length(picture.size),
                    inline: picture.inline,
                    paper_offset: picture.paper_offset.map(length),
                    caption: picture.caption.clone(),
                    video: picture.video.as_ref().map(|video| match video {
                        PictureVideo::File(file) => rhwp_wrap::NewVideo::File(source(file)),
                        PictureVideo::Web(tag) => rhwp_wrap::NewVideo::Web(tag.clone()),
                    }),
                };
                document.insert_picture_object(engine_position(*at), &new).map_err(edit_error)?;
            }
            Ok(())
        }
        PictureEdit::Replace { owner, file } => document.replace_picture(engine_body_object(*owner), &source(file)).map_err(edit_error),
        PictureEdit::Storage(changes) => {
            let changes: Vec<_> = changes.iter().map(|change| match change.clone() {
                PictureStorageChange::Embed { asset, bytes, extension } => rhwp_wrap::PictureAssetChange::Embed { asset, bytes, extension },
                PictureStorageChange::Link { asset, path, bytes, extension } => rhwp_wrap::PictureAssetChange::Link { asset, path, bytes, extension },
                PictureStorageChange::Resample { asset, bytes, extension, old_pixels, pixels, cropped } => {
                    rhwp_wrap::PictureAssetChange::Resample { asset, bytes, extension, old_pixels, pixels, cropped }
                }
            }).collect();
            document.change_picture_assets(&changes).map_err(edit_error)
        }
        PictureEdit::Piece { at, bytes, paper_offset } => {
            document.insert_piece(engine_position(*at), bytes, paper_offset.map(length)).map_err(edit_error)
        }
        PictureEdit::Drawing { at, piece } => {
            let piece = rhwp_wrap::VectorPiece {
                points: piece.points.clone(), fill: piece.fill, line: piece.line, line_width: piece.line_width,
                size: length(piece.size), paper_offset: length(piece.paper_offset),
            };
            document.insert_vector_piece(engine_position(*at), &piece).map_err(edit_error)
        }
    }
}

pub(super) fn query(document: &Document, query: PictureQuery) -> Result<Vec<u8>, DocumentError> {
    match query {
        PictureQuery::Asset(asset) => document.picture_asset_bytes(asset).ok_or(DocumentError::InvalidImage),
        PictureQuery::Piece(owner) => document.object_piece(engine_body_object(owner)).map_err(edit_error),
        PictureQuery::Svg(owner) => document.object_svg(engine_body_object(owner)).map(String::into_bytes).map_err(edit_error),
    }
}

pub(super) fn pictures(document: &Document) -> Vec<DocumentPicture> {
    document.document_pictures().into_iter().map(|picture| DocumentPicture {
        asset: picture.asset,
        extension: picture.extension,
        bytes: picture.bytes,
        link: picture.link,
        anchor: app_paragraph(picture.anchor),
        owner: picture.owner.map(|owner| BodyObjectAddress { anchor: app_paragraph(owner.anchor), control: owner.control }),
        size: (picture.size.0.0, picture.size.1.0),
        crop: picture.crop,
        video: picture.video.map(|video| match video {
            rhwp_wrap::DocumentVideo::Web(tag) => PictureVideoInfo::Web(tag),
            rhwp_wrap::DocumentVideo::File { asset, extension, link } => PictureVideoInfo::File { asset, extension, link },
        }),
    }).collect()
}
