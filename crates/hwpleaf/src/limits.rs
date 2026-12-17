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
    /// The most bytes one stream may hold after it is decompressed.
    pub max_stream_bytes: u64,
    /// The most bytes all the streams read may hold together after they are decompressed.
    pub max_total_bytes: u64,
    /// The most records all the streams read may hold together.
    pub max_records: u64,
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
            max_depth: 64,
        }
    }
}
