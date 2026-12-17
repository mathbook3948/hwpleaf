use crate::limits::Limits;

/// Settings for reading one document.
///
/// Start from [`Options::default`] and set what you need with the builder methods, so that a
/// setting added later keeps its default:
///
/// ```
/// let options = hwpleaf::Options::default().limits(hwpleaf::Limits::default());
/// # let _ = options;
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct Options {
    pub(crate) limits: Limits,
}

impl Options {
    /// Reads within `limits` instead of the default [`Limits`].
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }
}
