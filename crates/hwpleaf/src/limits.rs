/// The deepest controls nest that [`Limits::max_depth`] allows, whatever it is set to.
pub(crate) const MAX_DEPTH: usize = 128;

/// Bounds on the resources that reading one document may take.
///
/// A file that passes a bound fails with [`ErrorKind::LimitExceeded`](crate::ErrorKind::LimitExceeded)
/// rather than taking more.
///
/// Start from [`Limits::default`] and change the fields you need, so that a bound added later
/// keeps its default:
///
/// ```
/// let mut limits = hwpleaf::Limits::default();
/// limits.max_stream_bytes = 64 * 1024 * 1024;
/// # let _ = limits;
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The most bytes one stream may hold after it is decompressed. While it is decompressed it
    /// may briefly take up to three times that.
    pub max_stream_bytes: u64,
    /// The most bytes all the streams read may hold together after they are decompressed.
    pub max_total_bytes: u64,
    /// The most records all the streams read may hold together.
    pub max_records: u64,
    /// The most bytes reading may allocate for what it builds from the streams, which are the
    /// paragraphs, text, tables, and other nodes of the document, the Markdown model made of
    /// them, and the Markdown text. Each is counted at its size when it is made, and none is
    /// given back, so the total is at least the memory held at any moment. The streams
    /// themselves are bounded by [`Limits::max_stream_bytes`] and [`Limits::max_total_bytes`].
    pub max_memory_bytes: u64,
    /// The deepest controls may nest, such as a table inside a cell of a table. Values above
    /// 128 count as 128.
    pub max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_stream_bytes: 256 * 1024 * 1024,
            max_total_bytes: 512 * 1024 * 1024,
            max_records: 32 * 1024 * 1024,
            max_memory_bytes: 1024 * 1024 * 1024,
            max_depth: 64,
        }
    }
}
