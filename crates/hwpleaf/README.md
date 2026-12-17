# hwpleaf

[![CI](https://github.com/mathbook3948/hwpleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/hwpleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/hwpleaf.svg)](https://crates.io/crates/hwpleaf)
[![Documentation](https://docs.rs/hwpleaf/badge.svg)](https://docs.rs/hwpleaf)
[![License](https://img.shields.io/crates/l/hwpleaf)](#license)

English | [한국어](https://github.com/mathbook3948/hwpleaf/blob/main/README.ko.md)

An HWP and HWPX to Markdown converter in pure Rust.

hwpleaf is for programs that need to know what a Hancom Office document says and how it is organized, such as a search index or a tool for a language model. It turns an `.hwp` or `.hwpx` file into CommonMark with GitHub tables and footnotes, keeping headings, numbered lists, tables, and links. The same document saved in either format gives the same Markdown. It does not render or edit documents. It takes one function call, depends on two small crates (`quick-xml` and `miniz_oxide`), and has no unsafe code.

A test document from hwpxlib and the Markdown hwpleaf gives for it, unedited:

<table>
<tr>
<th>Input HWPX</th>
<th>hwpleaf output</th>
</tr>
<tr>
<td width="440" valign="top"><img src="https://raw.githubusercontent.com/mathbook3948/hwpleaf/main/.github/assets/showcase.png" alt="The first page of ParaHead.hwpx as Hancom Office draws it: two bulleted lists, a numbered list with nested numbers such as 3.1 and 4.1.2.1, and an outline of numbered headings" width="420"></td>
<td width="420" valign="top">

- 글머리1-1
- 글머리1-2
- 글머리2-1
- 글머리2-2
1. 번호1
2. 번호2
3. 번호3
   - 3.1. 번호3-1
   - 3.2. 번호3-2
4. 번호4
   - 4.1.1.1. 번호-4-1-1-1
   - 4.1.1.2. 번호-4-1-1-2
   - 4.1.2. 번호-4-1-2
     - 4.1.2.1. 번호-4-1-2-1

# 1. 개요1

## 가. 개요1-1

## 나. 개요1-2

## 다. 개요1-3

# 2. 개요2

## 가. 개요2-1

### 1) 개요2-1-1

</td>
</tr>
</table>

The document is [ParaHead.hwpx](https://github.com/neolord0/hwpxlib/blob/5c41a49b6af6/testFile/tool/textextractor/ParaHead.hwpx), a test file of hwpxlib under the [Apache License 2.0](https://github.com/neolord0/hwpxlib/blob/5c41a49b6af6/license.txt). The picture is the first-page preview that Hancom Office stored inside the file, so it is Hancom's own rendering. The file and the script that remakes this example are in [.github/assets](https://github.com/mathbook3948/hwpleaf/tree/main/.github/assets).

```sh
cargo add hwpleaf
```

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.hwpx")?;
    print!("{}", hwpleaf::to_markdown(&bytes)?);
    Ok(())
}
```

hwpleaf needs Rust 1.100 or newer. The file may be HWP 5.0 or HWPX, and hwpleaf tells them apart by their first bytes. To try it on a file from a clone, run `cargo run --example to_markdown -- report.hwp`.

## What it reads

- **Text and structure:** headings and paragraphs, bold, italic, underline as `<u>`, strikethrough, superscript, and subscript.
- **Lists:** bulleted and numbered lists with the labels Hancom Office computes, such as `1.`, `가.`, or `3.1.`, nested by level.
- **Tables:** GitHub tables. A merged cell is shown once, and a nested table becomes inline HTML with `colspan` and `rowspan`.
- **Links and notes:** hyperlinks, cross references, links to bookmarks, footnotes and endnotes, and table of contents entries as a nested list.
- **Pages:** a `<!-- page 2 -->` marker where a page begins in a document of more than one page, with the page's header and footer between `<!-- header -->` and `<!-- footer -->` comments.
- **Everything else:** equations as LaTeX, text boxes, ruby text, form controls with their visible value, and pictures by their alt text and their path inside the file.
- **Distribution documents** (배포용 문서) read like any other HWP 5.0 file.

Colors, fonts, sizes, and layout are left out on purpose, and so are master pages, hidden comments, memos, chart text, and text art. Change tracking is not read, so text that was deleted with tracking on and is still in the file stays in the Markdown. The image files are not extracted: the Markdown gives each picture's path inside the file, such as `BinData/image1.jpg`. HWP 3.x files, documents protected by a password or DRM, and encrypted HWPX packages fail with an error.

## Untrusted files

An HWP or HWPX file is untrusted input. hwpleaf is written never to panic on one, and it reads within `Limits`. By default one stream may hold 256 MiB after it is decompressed, all streams together 512 MiB, what reading builds from them 1 GiB, and controls may nest 64 levels deep. Pass your own limits through `Options` to `to_markdown_with`:

```rust
use hwpleaf::{ErrorKind, Limits, Options};

fn convert(bytes: &[u8]) {
    let mut limits = Limits::default();
    limits.max_stream_bytes = 64 * 1024 * 1024;
    let options = Options::default().limits(limits);
    match hwpleaf::to_markdown_with(bytes, &options) {
        Ok(markdown) => print!("{markdown}"),
        Err(error) if error.kind() == ErrorKind::Unsupported => eprintln!("protected: {error}"),
        Err(error) => eprintln!("{error}"),
    }
}
```

A failure is an `Error` whose `ErrorKind` says what went wrong. `NotHwp` means the bytes are neither an HWP 5.0 file nor an HWPX package. `Unsupported` means a password, DRM, an encrypted HWPX package, or an HWP 3.x file. `Damaged` means something every document has is missing or broken. `LimitExceeded` means the document passes a limit. A damaged part of the body does not fail: the text read before it is returned.

Every change is tested against the 53 test documents that the authors of hwplib, hwpxlib, and hwp-rs made with their expected Markdown or error, and CI reads every HWP and HWPX file of those projects for panics and timeouts on every change to the reader and once a week. See [tests/corpus](https://github.com/mathbook3948/hwpleaf/tree/main/crates/hwpleaf/tests/corpus).

hwpleaf is in early development, and its API may change before 1.0.

## Format documents

hwpleaf is written from the format documents that Hancom publishes, together with the OWPML standard (KS X 6101) for HWPX. As Hancom's HWP 5.0 document asks of every product built from it:

> 본 제품은 한글과컴퓨터의 ᄒᆞᆫ글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다.

(This product was developed with reference to Hancom's public document of the Hangul file format (.hwp).)

## Contributing

The most useful help is a bug report with an HWP or HWPX file that reads wrong. [CONTRIBUTING.md](https://github.com/mathbook3948/hwpleaf/blob/main/.github/CONTRIBUTING.md) explains how to build and test. Report a file that crashes, hangs, or exhausts memory privately, as [SECURITY.md](https://github.com/mathbook3948/hwpleaf/blob/main/.github/SECURITY.md) explains. Changes are listed in [CHANGELOG.md](https://github.com/mathbook3948/hwpleaf/blob/main/CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/hwpleaf/blob/main/LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/hwpleaf/blob/main/LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
