# Product direction

Defines what hwpleaf is.

## Background

Korean public and business documents are mostly written in Hancom Office, and programs that read them for their content, such as search indexers and language model tools, want the text with its structure. Existing readers either render pages, pull in a large dependency tree, or return plain text without headings and tables.

## Decisions

- hwpleaf is a library crate that reads an HWP 5.0 or HWPX document and returns its content as Markdown.
- It also reads distribution documents (배포용 문서), whose body is encrypted with a key stored in the file, since they need no password.
- HWP 3.x files, password-protected or DRM-protected documents, and encrypted HWPX packages fail with an error.
- The Markdown keeps the document's headings, paragraphs, lists with their numbering, tables, links, emphasis, footnotes and endnotes, and equations as LaTeX, in reading order.
- The same document saved as HWP and as HWPX gives the same Markdown.
- The public API holds only what turning a document into Markdown needs: the input bytes, the options with the limits, the Markdown output, and the error with its kind.
- The document model stays internal, and an item becomes public only once a real caller needs it.
- It reads and never writes or edits a document.
- hwpleaf is written from Hancom's published format documents in pure Rust, with no office library underneath.
- All code is written fresh for hwpleaf, and nothing is translated or copied from another implementation, whatever its language or license.
- Other implementations serve only to understand the format and how real files behave, so the crate stays under MIT OR Apache-2.0.
- No GPL or AGPL code is read at all.
- A damaged or hostile file fails with an error or yields what can be read, and never panics, hangs, or uses memory without bound.
- Rendering, OCR, filling in forms, and editing are out of scope.
- hwpleaf carries the sentence that Hancom's HWP 5.0 format document asks of every product built from it, "본 제품은 한글과컴퓨터의 ᄒᆞᆫ글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다.", word for word in Korean in `README.md`, in `README.ko.md`, and in the crate documentation in `lib.rs`.

## Open

None
