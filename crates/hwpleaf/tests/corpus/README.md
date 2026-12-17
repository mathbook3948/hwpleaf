# Reference corpus

Each `.hwp` or `.hwpx` here is a test file of another HWP library, copied unchanged under that library's license. Beside it, `<file>.md` is the Markdown `hwpleaf` produces for it, reviewed by hand, and `<file>.error` is the error kind it reads as instead. The `corpus` test reads every file and compares, and prints the path and the differing lines of each file that differs.

After a change to the output, run `HWPLEAF_BLESS=1 cargo test --package hwpleaf --test corpus` to write every expected file again, and review the difference with `git diff` before committing it.

`sweep.sh` clones every library below at its commit and reads every `.hwp` and `.hwpx` in it, failing on a panic or a run past ten seconds, but not on an error. The `corpus` workflow runs it in CI.

The expected files hold the text of the documents as it is, so they contain characters such as middle dots that the forbidden-characters check rejects elsewhere. That check skips every file inside a folder of this directory and still checks this README and `sweep.sh`.

## Libraries

| Folder | Library | Commit | License | Files |
| --- | --- | --- | --- | --- |
| `hwplib` | [hwplib](https://github.com/neolord0/hwplib) | `db5269ff723e` | Apache-2.0, in `licenses/hwplib-LICENSE` | 43 |
| `hwpxlib` | [hwpxlib](https://github.com/neolord0/hwpxlib) | `5c41a49b6af6` | Apache-2.0, in `licenses/hwpxlib-LICENSE` | 49 |
| `hwp-rs` | [hwp-rs](https://github.com/hahnlee/hwp-rs) | `e41e7b427e13` | Apache-2.0, in `licenses/hwp-rs-LICENSE` | 12 |

hwplib and hwpxlib state their license in the `licenses` element of their `pom.xml` and ship the Apache-2.0 text as `license.txt`. hwp-rs ships it as `LICENSE`. None of the three has a `NOTICE` file.

## Where the files come from

| Folder | Path in the library | Taken |
| --- | --- | --- |
| `hwplib` | `sample_hwp/` | every `.hwp` but `big_file.hwp`, with the same relative path |
| `hwpxlib` | `testFile/` | every `.hwpx`, with the same relative path |
| `hwp-rs` | `crates/hwp/tests/integration/project/files/` | every `.hwp`, directly in the folder |

## Left out

- `crates/hwp/tests/integration/hancom/files/` of hwp-rs holds Hancom's own format documents, and its README says Hancom holds the copyright. They are not under the license of hwp-rs, so they are not copied.
- `crates/hwp/tests/integration/naver_documents/files/` of hwp-rs holds two forms that Naver published, and its README says Naver holds the copyright. They are left out for the same reason.
- `sample_hwp/image/sample.jpg` of hwplib and the XML files in `testFile/reader_writer/` of hwpxlib are not HWP documents.
- `sample_hwp/big_file.hwp` of hwplib is 10 MB of the same paragraphs repeated, and its Markdown is 5.7 MB, so only `sweep.sh` reads it.
