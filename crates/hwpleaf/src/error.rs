use std::fmt;

/// Why a document could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The bytes are neither an HWP 5.0 compound file nor an HWPX package, such as a text file,
    /// a PDF, a ZIP archive of another format, or a damaged file. Check the file type before trying again.
    NotHwp,
    /// The document is valid but uses something hwpleaf does not read, such as a password, a
    /// distribution document, or an HWPX package. Retrying cannot help.
    Unsupported,
    /// The compound file, the archive, or a stream or part that every document has is missing or damaged, so no text
    /// could be read. A damaged part of the body does not cause this: the text read before it
    /// is returned.
    Damaged,
    /// The document passes one of the [`Limits`](crate::Limits).
    LimitExceeded,
}

/// An error reading a document: its [`ErrorKind`] and a message naming what failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The kind of failure.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
