//! The streams of another program's compound file, as Word 97-2003 documents are.

/// No stream larger than this is read.
const MAX_STREAM: usize = 512 * 1024 * 1024;

/// The streams `names` of the compound file in `bytes`, none for one it lacks; none at all when
/// `bytes` are not such a file.
pub fn compound_streams(bytes: &[u8], names: &[&str]) -> Option<Vec<Option<Vec<u8>>>> {
    let file = ::rhwp::parser::cfb_reader::LenientCfbReader::open(bytes).ok()?;
    Some(names.iter().map(|name| file.read_stream_raw_limited(name, MAX_STREAM).ok()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, DocumentFormat, NewDocument};

    #[test]
    fn a_compound_file_gives_the_streams_it_has() {
        let hwp = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
        let streams = compound_streams(&hwp, &["FileHeader", "WordDocument"]).unwrap();
        assert!(streams[0].as_ref().unwrap().starts_with(b"HWP Document File"));
        assert!(streams[1].is_none());
        assert!(compound_streams(b"PK\x03\x04", &["FileHeader"]).is_none());
    }
}
