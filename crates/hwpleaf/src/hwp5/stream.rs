use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use crate::cfb::Compound;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;

/// The streams of a compound file, each read within the [`Limits`].
pub(crate) struct Streams<'b> {
    compound: Compound<'b>,
    compressed: bool,
    limits: &'b Limits,
    total: u64,
}

impl<'b> Streams<'b> {
    pub(crate) fn new(compound: Compound<'b>, limits: &'b Limits) -> Self {
        Self {
            compound,
            compressed: false,
            limits,
            total: 0,
        }
    }

    pub(crate) fn set_compressed(&mut self, compressed: bool) {
        self.compressed = compressed;
    }

    /// The bytes of a stream that the file stores as they are, or `None` when it has none.
    pub(crate) fn read_plain(&mut self, path: &[&str]) -> Result<Option<Vec<u8>>, Error> {
        self.fetch(path, false)
    }

    /// The content of a stream, decompressed when the document is compressed, or `None` when it
    /// has none.
    pub(crate) fn read(&mut self, path: &[&str]) -> Result<Option<Vec<u8>>, Error> {
        self.fetch(path, self.compressed)
    }

    fn fetch(&mut self, path: &[&str], compressed: bool) -> Result<Option<Vec<u8>>, Error> {
        let Some(index) = self.compound.find(path) else {
            return Ok(None);
        };
        let max = usize::try_from(self.limits.max_stream_bytes).unwrap_or(usize::MAX);
        let size = self.compound.size(index).unwrap_or(0);
        if size > self.limits.max_stream_bytes {
            return Err(too_big());
        }
        let raw = self
            .compound
            .read(index, max)
            .ok_or_else(|| Error::new(ErrorKind::Damaged, "a stream of the document is damaged"))?;
        let data = if compressed { self.inflate(&raw)? } else { raw };
        self.total = self.total.saturating_add(data.len() as u64);
        if self.total > self.limits.max_total_bytes {
            return Err(too_big());
        }
        Ok(Some(data))
    }

    fn inflate(&self, raw: &[u8]) -> Result<Vec<u8>, Error> {
        let room = self.limits.max_total_bytes.saturating_sub(self.total);
        let limit = usize::try_from(self.limits.max_stream_bytes.min(room)).unwrap_or(usize::MAX);
        match decompress_to_vec_with_limit(raw, limit) {
            Ok(data) => Ok(data),
            Err(error) if error.status == TINFLStatus::HasMoreOutput => Err(too_big()),
            Err(error) => match decompress_to_vec_zlib_with_limit(raw, limit) {
                Ok(data) => Ok(data),
                Err(zlib) if zlib.status == TINFLStatus::HasMoreOutput => Err(too_big()),
                Err(_) => Ok(error.output),
            },
        }
    }
}

fn too_big() -> Error {
    Error::new(
        ErrorKind::LimitExceeded,
        "a stream of the document is larger than the limits allow",
    )
}
