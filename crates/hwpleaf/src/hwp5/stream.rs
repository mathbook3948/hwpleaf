use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use crate::cfb::Compound;
use crate::cfb::is_compound;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::hwp5::distribution;
use crate::limits::Limits;

const STORAGE_PREFIX: usize = 4;

/// The streams of a compound file, each read within the [`Limits`].
pub(crate) struct Streams<'b> {
    compound: Compound<'b>,
    /// Whether the streams are compressed.
    pub(crate) compressed: bool,
    /// Whether the body is in encrypted `ViewText` streams.
    pub(crate) distribution: bool,
    limits: &'b Limits,
    total: u64,
}

impl<'b> Streams<'b> {
    pub(crate) fn new(compound: Compound<'b>, limits: &'b Limits) -> Self {
        Self {
            compound,
            compressed: false,
            distribution: false,
            limits,
            total: 0,
        }
    }

    /// The bytes of a stream that the file stores as they are, or `None` when it has none.
    pub(crate) fn read_plain(&mut self, path: &[&str]) -> Result<Option<Vec<u8>>, Error> {
        self.fetch(path, false, false)
    }

    /// The content of a stream, decompressed when the document is compressed, or `None` when it
    /// has none.
    pub(crate) fn read(&mut self, path: &[&str]) -> Result<Option<Vec<u8>>, Error> {
        self.fetch(path, self.compressed, false)
    }

    /// The content of an OLE storage item, which the document compresses or not by the item's
    /// own setting, so the data shows which: a compound file, after a four-byte length or not,
    /// is stored as it is, and anything else is compressed.
    pub(crate) fn read_storage(&mut self, path: &[&str]) -> Result<Option<Vec<u8>>, Error> {
        let Some(raw) = self.fetch(path, false, false)? else {
            return Ok(None);
        };
        let stored = is_compound(&raw) || raw.get(STORAGE_PREFIX..).is_some_and(is_compound);
        if stored {
            return Ok(Some(raw));
        }
        let data = self.inflate(&raw)?;
        self.counted(data)
    }

    /// The content of one section of the body, whether the document keeps it in `BodyText` or,
    /// as a distribution document does, encrypted in `ViewText`, or `None` when it has none.
    pub(crate) fn read_section(&mut self, index: usize) -> Result<Option<Vec<u8>>, Error> {
        let name = format!("Section{index}");
        let storage = if self.distribution {
            "ViewText"
        } else {
            "BodyText"
        };
        self.fetch(&[storage, &name], self.compressed, self.distribution)
    }

    fn fetch(
        &mut self,
        path: &[&str],
        compressed: bool,
        encrypted: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        let Some(index) = self.compound.find(path) else {
            return Ok(None);
        };
        let max = usize::try_from(self.limits.max_stream_bytes).unwrap_or(usize::MAX);
        let size = self.compound.size(index).unwrap_or(0);
        if size > self.limits.max_stream_bytes {
            return Err(too_big());
        }
        let mut raw = self
            .compound
            .read(index, max)
            .ok_or_else(|| Error::new(ErrorKind::Damaged, "a stream of the document is damaged"))?;
        if encrypted && distribution::decrypt(&mut raw).is_none() {
            return Err(Error::new(
                ErrorKind::Damaged,
                "a stream of the distribution document does not start with its distribution record",
            ));
        }
        let data = if compressed { self.inflate(&raw)? } else { raw };
        self.counted(data)
    }

    fn counted(&mut self, data: Vec<u8>) -> Result<Option<Vec<u8>>, Error> {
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
