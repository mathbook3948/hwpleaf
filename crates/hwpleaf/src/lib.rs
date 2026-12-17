//! Reads HWP and HWPX documents into Markdown.
//!
//! [`to_markdown`] takes the bytes of a document from Hancom Office and returns its content as
//! Markdown. This release only recognizes the two formats and reads nothing yet.
//!
//! A document is untrusted input. Reading one never panics.

#![warn(missing_docs)]

#[allow(
    dead_code,
    reason = "the document reader will call the equation converter once it exists"
)]
mod equation;
mod error;

pub use error::Error;
pub use error::ErrorKind;

const COMPOUND_FILE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ZIP: [u8; 4] = *b"PK\x03\x04";

/// Reads an HWP or HWPX document and renders it as Markdown.
pub fn to_markdown(bytes: &[u8]) -> Result<String, Error> {
    if bytes.starts_with(&COMPOUND_FILE) || bytes.starts_with(&ZIP) {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "reading documents is not implemented yet",
        ));
    }
    Err(Error::new(
        ErrorKind::NotHwp,
        "the bytes are neither an HWP compound file nor an HWPX archive",
    ))
}

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;
