# Reading a document

Decides how an HWP or HWPX file becomes a document model and how the model becomes Markdown.

## Background

HWP 5.0 and HWPX store the same document model of Hancom Office, once as binary records in a compound file and once as OWPML XML in a ZIP package. Reading them through two separate pipelines would let the same document give two different Markdown texts.

## Decisions

- The reader is three stages: a format reader, a shared conversion, and a Markdown renderer.
- There are two format readers, one for HWP 5.0 and one for HWPX, and each turns its file into the same source model, which mirrors Hancom's document model rather than Markdown.
- One conversion turns the source model into the Markdown model, so every Markdown decision is made once for both formats and the two forms of a document give the same Markdown.
- The Markdown model and renderer are those of docxleaf, written again for hwpleaf, so the two crates write the same Markdown for the same structure.
- The format reader is chosen from the file's signature alone.
- The compound file, ZIP, and AES readers and the XML tree built on quick-xml's tokens are the crate's own, so one set of `Limits` and one memory budget bound the streams, records, nodes, and nesting from the input to the output.
- An XML part with a document type declaration is refused.
- A document that passes a limit fails with `ErrorKind::LimitExceeded` and no text, and a damaged part of the body ends reading there and returns the text read before it.
- Where the format documents are silent or wrong, the output follows what Hancom Office prints for real files.
- The Markdown holds what Hancom prints: content it hides, such as tracked deletions or an unfilled click-here guide, is left out.
- Page markers, headers, footers, and master pages come from the line layout the file saves, since hwpleaf never lays out text itself.
- The pages a table runs over are estimated from its rows without its caption, outer margins, or cell spacing, so they can differ from the print by a few pages.
- A link is written only when its target lands on an anchor in the document or a web, mail, or phone address, so `javascript:` targets and file paths keep only their text.
- Colors, fonts, sizes, and positions are left out, and a picture is written as the path of its data inside the file, never extracted.
- Content repeated on every page is bounded so that repetition can at most double the output beyond a fixed allowance.
- HWP 5.0 change tracking, which the format document does not lay out, is not read.

## Open

None
