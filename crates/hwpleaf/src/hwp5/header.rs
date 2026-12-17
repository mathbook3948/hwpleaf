use crate::error::Error;
use crate::error::ErrorKind;
use crate::hwp5::records::Fields;
use crate::hwp5::stream::Streams;

const SIGNATURE: &[u8] = b"HWP Document File";
const COMPRESSED: u32 = 1;
const PASSWORD: u32 = 1 << 1;
const DISTRIBUTION: u32 = 1 << 2;
const DRM: u32 = 1 << 4;

/// What the FileHeader stream says about how to read the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    /// The version, as the four bytes `major.minor.build.revision`.
    pub(crate) version: [u8; 4],
    /// Whether the streams are compressed.
    pub(crate) compressed: bool,
}

/// Reads and checks the FileHeader stream.
pub(crate) fn read(streams: &mut Streams<'_>) -> Result<Header, Error> {
    let data = streams.read_plain(&["FileHeader"])?.ok_or_else(|| {
        Error::new(
            ErrorKind::NotHwp,
            "the compound file has no FileHeader stream, so it is not an HWP 5.0 document",
        )
    })?;
    if !data.starts_with(SIGNATURE) {
        return Err(Error::new(
            ErrorKind::NotHwp,
            "the FileHeader stream does not carry the HWP signature",
        ));
    }
    let mut fields = Fields::new(&data);
    fields.skip(32);
    let version = fields.u32().to_be_bytes();
    let attributes = fields.u32();
    if attributes & PASSWORD != 0 {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "the document is protected by a password",
        ));
    }
    if attributes & DISTRIBUTION != 0 {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "the document is a distribution document, whose body is encrypted",
        ));
    }
    if attributes & DRM != 0 {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "the document is protected by DRM",
        ));
    }
    Ok(Header {
        version,
        compressed: attributes & COMPRESSED != 0,
    })
}
