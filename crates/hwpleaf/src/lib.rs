//! Reads HWP and HWPX documents into Markdown.
//!
//! [`to_markdown`] reads the bytes of an HWP 5.0 or HWPX document from Hancom Office and renders its
//! headings, paragraphs, lists, tables, links, pictures, and notes as CommonMark with GitHub
//! tables and footnotes. [`to_markdown_with`] does the same within the [`Options`] it is given.
//!
//! ```no_run
//! let bytes = std::fs::read("report.hwp")?;
//! let text = hwpleaf::to_markdown(&bytes)?;
//! println!("{text}");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A document is untrusted input. Reading one never panics, and [`Limits`] bounds the memory
//! and nesting it may take.
//!
//! # Format documents
//!
//! hwpleaf is written from the format documents that Hancom publishes. Hancom asks every product
//! built from its HWP 5.0 document to carry this sentence, which says that the product was developed
//! with reference to Hancom's public document of the Hangul file format (.hwp):
//!
//! > 본 제품은 한글과컴퓨터의 ᄒᆞᆫ글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다.

#![warn(missing_docs)]

mod aes;
mod budget;
mod cfb;
mod convert;
mod covering;
mod equation;
mod error;
#[cfg(test)]
mod fixture;
mod hwp5;
mod hwpx;
mod limits;
mod markdown;
mod model;
mod options;
mod source;
mod work;
mod xml;
mod zip;

use budget::Budget;

pub use error::Error;
pub use error::ErrorKind;
pub use limits::Limits;
pub use options::Options;

const ZIP: [u8; 4] = *b"PK\x03\x04";
const HWP_3: &[u8] = b"HWP Document File V3";

/// Reads an HWP or HWPX document with the default [`Options`] and renders it as Markdown.
pub fn to_markdown(bytes: &[u8]) -> Result<String, Error> {
    to_markdown_with(bytes, &Options::default())
}

/// Reads an HWP or HWPX document and renders it as Markdown within `options`, failing with
/// [`ErrorKind::LimitExceeded`] once it passes their [`Limits`].
pub fn to_markdown_with(bytes: &[u8], options: &Options) -> Result<String, Error> {
    if cfb::is_compound(bytes) {
        let mut budget = Budget::new(&options.limits);
        let source = hwp5::read(bytes, &options.limits, &mut budget)?;
        let document = convert::convert(&source, &mut budget)?;
        drop(source);
        return markdown::render(&document, &mut budget);
    }
    if bytes.starts_with(HWP_3) {
        return Err(Error::new(
            ErrorKind::Unsupported,
            "HWP 3.x documents are not compound files, and hwpleaf reads only HWP 5.0",
        ));
    }
    if bytes.starts_with(&ZIP) {
        let mut budget = Budget::new(&options.limits);
        let source = hwpx::read(bytes, &options.limits, &mut budget)?;
        let document = convert::convert(&source, &mut budget)?;
        drop(source);
        return markdown::render(&document, &mut budget);
    }
    Err(Error::new(
        ErrorKind::NotHwp,
        "the bytes are neither an HWP 5.0 compound file nor an HWPX archive",
    ))
}

#[cfg(test)]
#[path = "hostile.test.rs"]
mod hostile;

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;
