# Reading a document

Decides how an HWP or HWPX file becomes a document model and how the model becomes Markdown.

## Background

HWP 5.0 and HWPX store the same document model of Hancom Office, once as binary records in a compound file and once as OWPML XML in a ZIP package. Reading them through two separate pipelines would let the same document give two different Markdown texts.

## Decisions

- The reader is three stages: a format reader, a shared conversion, and a Markdown renderer.
- There are two format readers, one for HWP 5.0 and one for HWPX, and each turns its file into the same source model, which mirrors Hancom's document model rather than Markdown.
- The source model holds the document's character shapes, paragraph shapes, styles, numberings, bullets, and binary items, and its sections, each a list of paragraphs whose content is text runs in a character shape and controls in reading order.
- Controls are tables, drawing objects with their pictures and text, equations as Hancom equation script, footnotes and endnotes, headers and footers, field starts and ends, bookmarks, automatic numbers, ruby text, and overlapping characters.
- Shapes, styles, numberings, bullets, and binary items are referred to by index, with the ids each format uses mapped to the same indices.
- One conversion turns the source model into the Markdown model, so headings, lists, emphasis, tables, notes, and links are decided once for both formats.
- The Markdown model and renderer are those of docxleaf, written again for hwpleaf, so the two crates write the same Markdown for the same structure.
- An HWP file is recognized by the compound file signature and an HWPX file by the ZIP signature, and the format reader is chosen from that alone.
- An HWPX file is a ZIP package read through its container file and OPF manifest, with the header from the manifest item named header, and the sections in the order of the spine, or by the number in their names when the manifest lists none.
- A ZIP reader and an XML reader of the crate's own bound every entry, byte, node, and nesting depth by the same `Limits` as the HWP 5.0 reader, charging each ZIP entry, XML element, attribute, namespace declaration, and run of text to the record budget and, at its size, to the memory budget.
- HWPX elements are matched by namespace family and local name, never by prefix, and any year of a Hancom namespace counts as the same family.
- A part of XML that breaks after its root began keeps the tree up to there, and a document type declaration is refused.
- A `switch` takes the first case that requires only the 2016 paragraph or unit namespaces, or the OOXML chart namespace when every chart in the case names a chart part that was read, and otherwise its default.
- A chart part that is missing, damaged, or not a chart is skipped without failing the document, so its switch gives the default, as a reader without chart support would.
- An HWPX chart is read from the DrawingML chart part its `chartIDRef` names, not from the OLE copy in the switch's default, as Hancom prints the part when the two differ.
- An HWP 5.0 chart is an OLE object whose storage keeps the same DrawingML chart in its `OOXMLChartContents` stream, which Hancom Office 2018 and later write.
- A chart that only Hancom's own older `Contents` stream holds, and any other OLE object, is not written.
- An OLE storage stream is stored as it is when it starts with a compound file, after a four-byte length or not, and is compressed otherwise, since each storage item sets its own compression.
- An HWPX picture refers to its binary item by the item id in the manifest, and an item that the manifest marks as not embedded is a link.
- A binary item carries the path of its data in the file, so the target of a picture is chosen by each format reader and not by the conversion.
- A strikethrough with the three-dimensional line shape is no strikethrough in either format, and a character shape that marks both superscript and subscript is a superscript.
- An outline or numbered paragraph at level 8 to 10 takes its level from the explicit level in HWPX and from the extended level field of its paragraph shape in HWP 5.0.
- A `dutmal` element is a ruby control of its main text and sub text, and a `compose` element is an overlapping-characters control of its compose text and the frame its `circleType` names, the same controls that the ruby and overlap controls of HWP 5.0 give.
- Change tracking marks and text art are not read, so deleted text that the file keeps stays in the text.
- An HWP 5.0 file's streams are read through a compound file reader, and its records through one cursor over the stream bytes that bounds every size by the bytes left.
- A record's children are the records after it with a greater level, and the cursor reads them in one pass with no index of the records.
- Every node that either format reader, the conversion, and the Markdown writer build, and every id map of the HWPX header, is charged to one memory budget, `Limits::max_memory_bytes`, at its size when it is made.
- A document that passes the memory budget or the record limit fails with `ErrorKind::LimitExceeded` and no text.
- A character shape refers to its font name by index, and a style's outline level is read once per style.
- A password-protected document, a DRM-protected document, and an HWP 3.x file fail with `ErrorKind::Unsupported`, and so does one that is both a distribution document and password-protected or DRM-protected.
- An outline paragraph at level L is a Markdown heading of level L plus 1, capped at 6, and a style named for an outline level N gives level N without a label.
- A heading takes its label from the outline numbering of its section.
- A numbered paragraph is a list item at its level, with a label built from the format string of its numbering and the number format of each level.
- Each numbering counts apart from the others, a level restarts when a shallower level advances, and a level starts at its start number.
- An unknown number format falls back to digits.
- A paragraph whose numbering is missing is body text or takes its style's role.
- A label that is only a number and a period becomes a plain number marker, and any other label is written as text.
- A bulleted paragraph is a bullet item whatever its bullet character.
- Bold, italic, underline, strikethrough, superscript, and subscript come from the character shape, and links carry no underline.
- A heading drops each of bold, italic, and underline that covers all of its text where the renderer writes the heading mark, since every format in HWP is direct and the heading role already shows it, while strikethrough and baseline shifts stay and so does emphasis over only part of the heading, and a heading in a table cell, where no mark is written, keeps all its emphasis.
- A ruby control is written as `<ruby>` with its main text and its sub text in `<rt>`, and one with only one of the two is written as that text.
- An overlapping-characters control keeps its frame, which is none, a circle, a square, either of those reversed, or another shape.
- HWP 5.0 stores the frame's symbol before the overlapping characters, such as U+25EF for a circle or U+3000 for none, and the reader drops it.
- Overlapping characters are written as the framed character Unicode has for them, with the blanks around them dropped, and as plain text when Unicode has none.
- A number from 0 to 50 in a circle is a circled number, from 0 to 20 in a reversed circle a negative circled number, and a digit in a square the digit and U+20DE.
- One Hangul syllable from 가 to 하, Hangul consonant, or Latin letter in a circle is its circled letter, and another single character is the character and U+20DD in a circle or U+20DE in a square.
- A reversed frame with no character of its own is written as the plain frame.
- A character that already draws a frame, such as a circled number, an enclosed letter, or a private use character, is written as it is, without a second frame.
- A number past those Unicode frames, such as 51 in a circle or 12 in a square, is written as its digits, since an enclosing mark covers one character only.
- A framed number that Unicode has no single character for is stored as Hancom private use code points, one per digit, each drawing that digit at its place in the frame.
- The digit code points run in a circle from U+F0289 for tens and U+F0292 for units, in a reversed circle from U+F029D and U+F02A6, in a square from U+F02B0 for a lone unit, U+F02BA, and U+F02C3, in a reversed square from U+F02CD, U+F02D7, and U+F02E0, and for three digits in a circle from U+F0491, U+F049A, and U+F04A4, where tens and hundreds start at 1 and units at 0.
- The digits are read whatever their order, since the control lays them over one another, and the number is written in the frame they draw or as its digits.
- Fields other than hyperlinks pass their text through unchanged.
- A hyperlink field command is an address, optionally a bar and a qualifier, then a semicolon and numeric flags, and the target is the address alone, with a backslash escaping the character after it.
- A table of one cell is a frame around its content, as a text box is, so its paragraphs are written as blocks where the table stands, with its caption before or after them, and a table inside it is written as a table of the level it lands on.
- A table whose cells are all empty but one is a frame padded with empty cells and is written as that cell, since a GFM table leaves out the empty columns and rows and would keep only that cell.
- A table of one cell that sits in its line as a character, with text on both sides of it in its paragraph, and frames one paragraph of body text without a caption, such as a boxed word in a sentence, is written as that text in its line, with a space only where a Latin letter or digit of the box would touch one beside it, so Korean text around a box stays joined as it reads.
- A box inside a link stays a block, since its text may hold a link of its own.
- A table of one row whose filled cells each hold one paragraph of body text is a line of boxes side by side, such as a numbered title box or the date line of a press release, and is written as one paragraph of those texts with a space between cells.
- A table of one row with a cell of several paragraphs, a heading, a list, or a table stays a table, since its cells read as columns.
- A table with empty rows under its one filled row stays a table, since it is the header of a form waiting to be filled in.
- An equation in a box that is written into a line of text is inline math, as the line holds more than the equation.
- A table placed as a character at the start or the end of its paragraph stays a block, since such a box is most often as wide as the line, such as a title box before a line of text.
- The first row of a table of more than one cell is its header, and such a table at the top level is always written as a GFM table with a merged cell shown once.
- A nested table is written as inline HTML with its spans.
- Cells are ordered by row and column, rows that hold no cell are dropped, and spans are clamped to the table.
- A GFM table leaves out every column and row where no cell starts with text, since Hancom tables cut their grid at every edge of every cell and pad layouts with empty rows.
- A row that only repeats a merged label from a row above is left out, since it holds no text of its own.
- A table with no text in any cell is not written.
- A caption is written before or after its table or shape by its side, and its automatic number is written as digits.
- Footnotes and endnotes share one numbering in order of first reference, and a note drops its own automatic number.
- A picture is an image whose target is the path of its binary item and whose alt text is its description with whitespace collapsed.
- A picture that refers to no image item, embedded or linked, and has no alt text draws an empty frame, so it is not written, while one with alt text keeps it as an image with an empty target.
- A description that starts with Hancom's fixed picture sentence, in Korean or English, and holds only `label: value` lines after it is the automatic description and gives no alt text.
- The text of a text box or drawing object becomes blocks after the paragraph that holds it.
- A chart becomes blocks after the paragraph that holds it: its title in bold, a table with one column per series, named by its cached name or `Series N`, and one row per category index in ascending order, then the titles of its other shown axes as labelled lines, as docxleaf writes a chart.
- A chart's cached numbers are written at 15 significant digits, the precision of the spreadsheet behind the chart, so binary noise such as `0.24539999999999998` reads `0.2454`.
- A chart value whose format code is a percent with only zeros, such as `0%` or `0.0%`, is written as that percent, since Hancom shows it so, and any other format code leaves the number as it is.
- A bookmark is written as an anchor only when a link targets it, and only its first start in the body counts.
- A paragraph whose style is named like Hancom's table of contents styles is a table of contents entry, a bullet item nested by the one number from 1 to 9 that follows the prefix and optional spaces, such as `차례 1`, `차례1`, `차례 개요 2`, `TOC 2`, or `목차 1`, so a name with other words after the prefix is not an entry, and the `%toc` field is not read.
- A table of contents entry drops the last tab and the page number after it, when the text after the tab is digits or a roman numeral, leaves the link of the entry on its title, and moves a link that held only the page number to the title.
- A table of contents entry is always a list item, so it drops the emphasis that covers all of its text, in a table cell too.
- A hyperlink field and a cross-reference field, `%hlk` and `%xrf` in HWP 5.0 and `HYPERLINK` and `CROSSREF` in HWPX, are links, and the target of a link is the address of the command.
- A target of the form `?#N` points at the paragraph whose instance id is N, which is the last field of the paragraph header in HWP 5.0 and the `id` attribute of `p` in HWPX, and the first paragraph in reading order with that id takes the anchor `<a id="para-N"></a>` when a link points at it.
- A link is written only when it lands: a `#name` target needs a bookmark of that name, a `?#N` target needs a paragraph with that id, and any other target needs an `http`, `https`, `mailto`, `ftp`, or `tel` address, or one that starts with `www.`, which is written with `http://` before it, so `javascript:` targets, bare words, and file paths keep only their text.
- A page marker is written when a paragraph starts a page by its line layout, its page-break flag, or its paragraph shape, or when a new section begins, and only when the document has more than one page.
- Master pages and hidden comments are read but not written.
- Chart text is not written.
- A check box or radio button is written as a ballot box, checked or not, followed by its caption, and a push button as its caption, and an edit box or a combo box as its text.
- A form control in HWP 5.0 is the `form` control with its form object record, and in HWPX the `btn`, `checkBtn`, `radioBtn`, `edit`, and `comboBox` elements.
- A header or footer control that sits in the body, and not in a cell, a text box, or another header, sets the header or footer from the page that holds it on, and a later one replaces it for the pages it applies to.
- A header or footer applies to both pages, even pages, or odd pages, by its apply type, and the parity is that of the page marker's number, since the file's own page numbers are not counted.
- A header is written between `<!-- header -->` and `<!-- /header -->` after the page marker and a footer between `<!-- footer -->` and `<!-- /footer -->` at the end of the page, and a document of one page writes them too.
- A page hiding control hides the header, the footer, or both on the page that holds it, and nothing else it can hide is written.
- An automatic page number in a header or footer shows the number of the page marker it is under, and an automatic page number in the body, and the page number position control, write nothing since the page marker holds the number.
- A header or footer is converted and rendered once, with its page number left as a slot that each page fills by splicing its digits into the rendered text, so a page costs the size of its output.
- A code point from U+F020 to U+F0FF is the byte code of a symbol font, and its run's character shape names that font as the first font, in the order of its language slots, that is Wingdings, Symbol, Wingdings 2, Wingdings 3, or Webdings, with Wingdings when it names none, since Hancom Office draws such code points with Wingdings whatever other font the run names.
- A Wingdings or Symbol code is written as the Unicode character of its glyph, Wingdings by Unicode's source references for it, and a code of another symbol font, or one with no glyph, stays as it is.
- One of Hancom's own private use code points from U+F0000 is written as the Unicode text of its glyph when Hancom Office's prints show that glyph, a squared digit as the digit and U+20DE, and stays as it is otherwise.
- Hancom's line-drawing characters come in seven sets of eleven, the corners and joins from top left to bottom right and then the horizontal and the vertical line, and a set is mapped whole once prints show its glyphs at two of those places: the light set at U+F0806 to U+F0810 and the heavy set at U+F0811 to U+F081B, while the third set keeps its corners at U+F0308 to U+F0310 and its lines at U+F081C and U+F081D, the other four run on from U+F081E, and of those only the lines whose glyph prints show, such as the dotted U+F081C, are mapped.
- Ruby text, form captions, and number labels, which have no character shape of their own, read their symbol codes as Wingdings.
- Unicode noncharacters, which are U+FDD0 to U+FDEF and every code point whose low 16 bits are FFFE or FFFF, carry no text and are dropped where each reader decodes text, so the slot character never occurs in document text.
- A showing after its first is written only while all repeated showings together stay within the body written so far plus 64 KiB, so repetition at most doubles the output beyond that allowance.
- A bookmark or paragraph in a header or footer gives no anchor.
- An equation is converted to LaTeX and written between `$` marks inside its paragraph.
- An equation that is the only visible content of its paragraph is written as display math between `$$` lines.
- An equation with an empty script is dropped.
- A distribution document keeps its body in `ViewText/Section<N>` where other documents use `BodyText/Section<N>`, and the rest of the reader does not know which one a section came from.
- Each `ViewText` stream starts with a distribution record of 256 bytes, which is XORed with a pad that the linear congruential generator of Microsoft Visual C makes from the first four bytes of the record, and the key is the 16 bytes at an offset of four plus the low four bits of that seed.
- The bytes after the record are AES-128 ECB blocks, decrypted in place within the stream's own buffer, and what they hold is the section stream, compressed or not, that any other document has.
- The AES code is written in the crate with the decrypt direction only, and it is not constant-time, since it undoes the obfuscation of a key that the file itself carries and keeps no secret.
- A tail of a view stream that is not a whole block is dropped, and the section is read from what decrypted, as a damaged stream is.
- A view stream that does not start with a distribution record of 256 bytes fails with `ErrorKind::Damaged`.
- The `DocInfo` stream of a distribution document is read as any other.

## Open

- Hancom's own private use code points whose glyph no print has shown yet stay as they are.
- The documents seen so far hold framed numbers from 10 to 19 and 123 only, so the other digit code points follow the layout those show, one code point per digit in order, which no print has confirmed yet.
