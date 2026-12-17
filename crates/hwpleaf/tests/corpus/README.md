# Reference corpus

Each `.hwp` or `.hwpx` here is a synthetic test file that the authors of another HWP library made themselves, copied unchanged under that library's license. Beside it, `<file>.md` is the Markdown `hwpleaf` produces for it, reviewed by hand, and `<file>.error` is the error kind it reads as instead. The `corpus` test reads every file and compares, and prints the path and the differing lines of each file that differs.

After a change to the output, run `HWPLEAF_BLESS=1 cargo test --package hwpleaf --test corpus` to write every expected file again, and review the difference with `git diff` before committing it.

`sweep.sh` clones every library below at its commit and reads every `.hwp` and `.hwpx` in it, failing on a panic or a run past ten seconds, but not on an error. The `corpus` workflow runs it in CI.

The expected files hold the text of the documents as it is, so they contain characters such as middle dots that the forbidden-characters check rejects elsewhere. That check skips only the expected files (`*.hwp.md`, `*.hwpx.md`, `*.error`) in this folder and still checks everything else here, such as this README and `sweep.sh`.

## The rule

The corpus holds only files that the library authors made as synthetic test documents: feature probes with placeholder text, such as a table, a field, a drawn shape, or a numbering sample, and with no picture but the author's own. A real-world document is never copied here, because the license of the library cannot grant the rights of the person who wrote it, and it may hold personal data. Real documents are read only by `sweep.sh`, from the pinned commits.

`synthetic.tsv` lists every file in the corpus with a one-line reason drawn from its content. The `corpus` test fails when a file is missing from the list or the list names a file that is gone, so adding a file means classifying it. The test also fails when an expected file holds a phone number, a mail address, or the word for a person in charge. When in doubt about a file, leave it out.

## Libraries

| Folder | Library | Commit | License | Files |
| --- | --- | --- | --- | --- |
| `hwplib` | [hwplib](https://github.com/neolord0/hwplib) | `db5269ff723e` | Apache-2.0, in `licenses/hwplib-LICENSE` | 15 |
| `hwpxlib` | [hwpxlib](https://github.com/neolord0/hwpxlib) | `5c41a49b6af6` | Apache-2.0, in `licenses/hwpxlib-LICENSE` | 27 |
| `hwp-rs` | [hwp-rs](https://github.com/hahnlee/hwp-rs) | `e41e7b427e13` | Apache-2.0, in `licenses/hwp-rs-LICENSE` | 11 |

hwplib and hwpxlib state their license in the `licenses` element of their `pom.xml` and ship the Apache-2.0 text as `license.txt`. hwp-rs ships it as `LICENSE`. None of the three has a `NOTICE` file.

## Where the files come from

| Folder | Path in the library | Taken |
| --- | --- | --- |
| `hwplib` | `sample_hwp/` | the files in `synthetic.tsv`, with the same relative path |
| `hwpxlib` | `testFile/` | the files in `synthetic.tsv`, with the same relative path |
| `hwp-rs` | `crates/hwp/tests/integration/project/files/` | the files in `synthetic.tsv`, directly in the folder |

## Left out

Real-world documents, whose text another person wrote:

- `testFile/error/` of hwpxlib, 17 files that users attached to issues, each in a dated folder. They are a school teaching plan (`20251107/test.hwpx`, `20251107/test_re.hwpx`), a district notice of a rule amendment (`20230413/test.hwpx`), a request for proposals (`20230728/test.hwpx`), a public data standard (`20230818/test.hwpx`), a ministry press release (`20241104/mot.hwpx`), a county notice of an ordinance amendment (`20240626/no_manifest.hwpx`), a disaster situation report (`20250808/`), and smaller files (`20230426/HwpxTest1.hwpx`, `20230809/test.hwpx`, `20231219/test1.hwpx`, `20240305/2022.hwpx`, `20240416/`, `20240919/`, `20250523/`, `20260805/`, `20260806/`). Even the small ones came from outside and were not made by the library authors, so the whole folder is left out.
- `testFile/tool/textextractor/multipara.hwpx` of hwpxlib is the body of a newspaper article.
- `sample_hwp/distribution.hwp` of hwplib is a real tender notice that names an official and gives a phone number. It holds personal data, so neither the file nor its Markdown is committed. The unit tests build a synthetic distribution document instead and read it end to end, in `src/lib.test.rs` and `src/hwp5.test.rs`.
- `sample_hwp/finding-all-field.hwp` of hwplib is an essay passage on a geography hypothesis, apparently from a published book. Its origin is not stated, so it is left out.

Documents with media that the library authors did not make:

- `sample_hwp/구버전(5.0.2.2) Picture 컨트롤.hwp` of hwplib embeds a photograph of a business card of a named person.
- `crates/hwp/tests/integration/project/files/image_fill.hwp` of hwp-rs embeds a photograph of the moon of unknown origin.
- `sample_hwp/changing-image.hwp` of hwplib embeds a clip art face of unknown origin and a company logo.
- `testFile/reader_writer/SimpleVideo.hwpx` of hwpxlib embeds a frame of video footage of unknown origin.

Documents with a third-party logo as an embedded picture. Every embedded picture of every kept candidate, in `BinData` of an HWP file or `BinData/` of an HWPX package, was extracted and looked at, and so were the preview images and the objects of OLE items. A logo is a brand mark that the library authors did not make, so these files leave the corpus, and `sweep.sh` still reads them from the pinned commits:

- The Daum logo, a PNG that is the sample picture of most files of hwplib, is in 24 files of `sample_hwp/`: `blank.hwp`, `basic/blank.hwp`, `getting_clickhere_text.hwp`, and in `basic/`: `ole.hwp`, `각주미주.hwp`, `그림.hwp`, `글상자-압축.hwp`, `글상자.hwp`, `글자겹침.hwp`, `다각형.hwp`, `덧말.hwp`, `머리글꼬리글.hwp`, `바탕쪽.hwp`, `새번호지정.hwp`, `선-사각형-타원.hwp`, `수식.hwp`, `숨은설명.hwp`, `이미지추가.hwp`, `책갈피.hwp`, `페이지숨김.hwp`, `표.hwp`, `필드-누름틀.hwp`, `필드.hwp`, `호-곡선.hwp`.
- `sample_hwp/basic/이미지추가.hwp` of hwplib also embeds the Naver logo as a GIF.
- `testFile/reader_writer/SimplePolygon.hwpx` of hwpxlib embeds the Daum logo as a PNG.
- `testFile/reader_writer/SimpleContainer.hwpx` of hwpxlib embeds the Daum logo as a PNG and the Google logo as a JPEG.
- `testFile/reader_writer/SimplePicture.hwpx` of hwpxlib embeds the Google logo as a JPEG.

Kept although they embed something: `sample_hwp/basic/차트.hwp` of hwplib holds a chart object with no picture, and `testFile/reader_writer/SimpleOLE.hwpx` of hwpxlib holds a bitmap of a few pen strokes, which the library author drew. The preview images of all kept files show only the probes themselves.

Not the license of the library to grant:

- `crates/hwp/tests/integration/hancom/files/` of hwp-rs holds Hancom's own format documents, and its README says Hancom holds the copyright.
- `crates/hwp/tests/integration/naver_documents/files/` of hwp-rs holds two forms that Naver published, and its README says Naver holds the copyright.

Not HWP documents or too large:

- `sample_hwp/image/sample.jpg` of hwplib and the XML files in `testFile/reader_writer/` of hwpxlib are not HWP documents.
- `sample_hwp/big_file.hwp` of hwplib is 10 MB of the same paragraphs repeated, so only `sweep.sh` reads it.

## Classification of the kept files

Every kept file is synthetic: its text is a placeholder, a label, or a digit string, and the document properties name only the library author or the probe tag `fff` that hwpxlib puts in every probe. The reason for each file is in `synthetic.tsv`.

## Doubts

- The document properties of some hwplib files name the library author, who is public as the developer in the pom of hwplib.
- No kept file embeds a picture, so the picture paths are covered by unit tests that build a picture in HWP and in HWPX, in `src/convert.test.rs`, `src/hwp5/body.test.rs`, and `src/hwpx.test.rs`.
