# Changelog

All notable changes to `hwpleaf` are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). A released section's heading is exactly `## <version>`, such as `## 0.1.0`.

## Unreleased

- Decompress each part of an HWPX document into room of its declared size, so the bytes are not moved as the room grows.
- Read the text of an HWP paragraph without copying it twice on the way, which reads HWP documents a little faster.
- Write the text of a table cell once instead of twice, which reads documents of large tables about 1.1 times as fast.
- Write the text of paragraphs and table cells faster, about 1.1 times for a whole document, by escaping it straight into the output and looking for a web address only where one can start.
- Check the CRC-32 of each part of an HWPX document eight bytes at a time, which reads HWPX documents about 1.2 times as fast.
- Read HWPX documents about 1.3 times as fast, such as 125 ms instead of 165 ms for a report whose section is 12 MB of XML, by keeping the names and values of the XML where the part has them instead of copying each one.

## 0.2.1

- Count the pages a table row taller than a page runs over, such as a regulation's comparison table whose one row of amended articles fills three pages, instead of counting the row as one page.
- Count a table cell as tall as its text runs, not only the height saved for it, so a long table of wrapped rows, such as a training syllabus over fifteen pages, passes the pages it fills in the print.
- Count the pages a long table runs over, such as a regulation's table of delegated duties spanning five pages, so the page markers and page numbers after it match the print instead of falling behind by every page the table fills.
- Use about half the memory on documents of large tables, such as 29 MB instead of 60 MB for a table of tens of thousands of cells, by keeping no spare room in finished lists.
- Keep the braces of an equation written as `LEFT { … RIGHT }`, such as the sequence $\{a_n\}$ in an exam paper, instead of dropping them.
- Show a picture in a merged table cell once, instead of repeating it in every row the cell spans, such as the logo beside an exam paper's running title.
- Write a table that only frames other content, a table of one column or one filled cell to a row with a table among them, such as the outer box of an official letter, a boxed headline, or a titled box like `<보 기>` above its table, as the blocks it holds, so its title and paragraphs read as text and the tables inside become Markdown tables instead of HTML squeezed into a cell.
- Write a paragraph of body text whose style is named for an outline level, such as `개요 2`, as a paragraph instead of a heading when it runs over more than two lines, so a report that uses the style for its text no longer turns whole paragraphs into headings.
- Write the number of a table, figure, or equation caption with the emphasis of the text around it, such as `**[표 1] 대상 업종**` instead of `**[표** 1<strong>] 대상 업종</strong>`.
- Write the rows of one cell across the top of a table, such as a form's name or a `(단위 : 명)` line, as paragraphs before the table, so the table's header is the row of column names below them instead of a title padded with empty cells.
- Write the text of a drawn box that sits in a line of text as a character, such as a boxed word in an exam passage, in that line, as a table of one cell in a line already is, instead of after the paragraph with a gap left in the sentence.
- Write a table, text box, or picture that floats above the paragraph it is anchored to, such as an exam paper's title block above its first passage or a figure at the top of a page, before that paragraph, where the print shows it, instead of after it.
- Write links and cross references that go to a bookmark by the form `?name`, such as the page numbers of a table of contents, as links to an anchor at that bookmark, bookmark fields included, instead of plain text.
- Write emphasis over the lines of a table cell as one span, such as `**금융<br>보험업**` instead of `**금융**<br>**보험업**`.
- Write two bold or italic runs with only plain spaces between them as one span, such as `**(규모별) 300인 미만**` instead of `**(규모별)** **300인 미만**`.

## 0.2.0

- Write the characters a section prints around note numbers next to each note reference, such as `문[^1]）` for an exam question kept as an endnote or `[^1])` for Hancom's default footnote mark, instead of leaving them out.
- Write the vertical bar that Hancom's equation editor stores as the private-use character U+E04D, such as in `P(A|B)`, as `|`, instead of passing on a character that LaTeX renderers reject.
- Mark the pages that Hancom Office lays out without flagging them, from where the vertical positions of the lines restart and the number of columns, so page markers, headers, footers, and master pages follow the printed pages far more closely, such as 20 pages instead of 16 for a two-column exam paper.
- Write the text of master pages, such as a running title or a notice on the last page, on the pages they apply to, instead of leaving it out.
- Write chart values under a date or time format, such as `yyyy-mm-dd` or `mmm-yy`, as the dates they show, instead of their serial day numbers.
- Write memos and hidden comments as footnotes labelled `[^c1]` and on, a memo after the text it marks and opening with its author, instead of leaving them out.
- Write the text of HWP and HWPX text art, as the text box Hancom draws it in, instead of leaving it out.
- Leave out a click-here field that still shows its guide text, such as `이곳을 마우스로 누르고 내용을 입력하세요`, as Hancom does not print a field the author never filled in.
- Leave out the text, tables, and pictures that HWPX change tracking marks as deleted, as Hancom prints the final version, instead of writing the deleted words next to the ones that replaced them.
- Write a chart as its title and a table of its data, one column per series and one row per category, with plain number formats such as `0.0`, `#,##0`, and `0%` applied, instead of leaving it out: HWPX charts from their chart part and HWP charts from the OLE object that Hancom Office 2018 and later save, the data sheet of the older charts saved before 2018, and the chart of an embedded Excel or Hancell workbook.
- Write `it` inside a group of a roman or bold equation, such as `rm N LEFT ( it m RIGHT )`, as italic, instead of leaving it roman.
- Read an equation keyword glued to the word after it, such as `rmCH_3`, `tantheta`, or `itaq`, as Hancom does, instead of writing `rm` and `it` as letters.
- Leave out a picture that refers to no image and has no description, as Hancom approval forms hold in their logo slots, instead of writing an empty `![]()`.
- Write a table of one row of short boxes, such as a numbered title box like `붙임 1 | 개요` or the date line of a press release, as one line of text instead of a table with a header and no rows.
- Leave out the empty columns and rows of a table, which Hancom layouts such as organization charts and boxed forms make by the dozen, so a table keeps only the columns and rows that hold text.
- Write a table that pads one filled cell with empty cells, as title boxes, label boxes, and boxes around a whole document often do, as that cell's content, like a table of one cell.
- Write a box set as a character in a sentence, such as a boxed word or a label like `신규`, in its sentence instead of after the paragraph.
- Write a table of one cell, which Hancom documents use as a box around a notice, a title, or a whole form, as its content: paragraphs, lists, and the tables inside it as Markdown blocks instead of one table cell joined by `<br>`.
- Write private use characters as the symbols Hancom Office draws for them: symbol-font codes from U+F020 to U+F0FF, which text pasted from Word keeps, as Wingdings or, in a run set in Symbol, Symbol glyphs, such as `▪` for U+F0A7, and Hancom's own code points whose glyph is known, such as squared digits, quotation marks, white corner brackets, and ballot boxes.
- Write the line-drawing characters that documents first made in HWP 3 keep as Hancom private use code points as box-drawing characters, such as `─`, `│`, and `┐`, and Hancom's own circled digits as circled numbers.
- Write overlapping characters in their frame: a number in a circle as a circled number, such as `⑫`, which HWP 5.0 often stores as Hancom private use code points for its digits, one character in a circle or a square with its enclosing mark, and without the frame symbol that HWP 5.0 stores before the characters, such as `◯` or `□`.
- Count the strings of an HWP 5.0 control, such as a link target or a bookmark name, once against `Limits::max_memory_bytes`, as for HWPX, instead of twice, so an HWP document no longer fails the memory limit sooner than the same document saved as HWPX.

## 0.1.0

- Read HWP 5.0 documents into Markdown: paragraphs, headings, lists, emphasis, tables with merged cells, footnotes and endnotes, links, bookmarks, pictures, text boxes, equations as LaTeX, ruby text, and overlapping characters.
- Convert Hancom equation scripts to LaTeX.
- Read HWPX documents into the same Markdown as HWP 5.0, ruby text and overlapping characters included: the OWPML package is read through its container and OPF manifest, within the same limits and the same memory budget, and an encrypted package fails with `ErrorKind::Unsupported`.
- Fix strikethrough, which a three-dimensional line shape no longer sets, and outline and numbered paragraphs at levels 8 to 10 in HWP 5.0 documents.
- Read HWP distribution documents (배포용 문서), whose body is AES-encrypted in `ViewText`.
- Write table of contents entries, paragraphs in styles named like `차례 1` or `TOC 2`, as a nested list of their titles without the tab and page number, and write a link only where it lands: links to a paragraph by its id, cross references, and bookmarks become anchors, and targets that are no web or mail address keep only their text.
- Write headers and footers between `<!-- header -->` and `<!-- footer -->` comments on every page they apply to, with the page number of a footer, and leave out the header or footer on a page that hides it.
- Write form controls: check boxes and radio buttons as a ballot box with their caption, push buttons as their caption, and edit and combo boxes as their text.
