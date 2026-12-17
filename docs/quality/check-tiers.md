# Check tiers

Decides which checks run on a commit, a push, and a pull request.

## Background

Every change is reviewed against the same rules, so the rules live in tools that run the same way on a laptop and in CI.

## Decisions

- Every pull request runs `mise run check` on Linux, macOS, and Windows, and merges only when it passes.
- `mise run check` runs the formatting, guard, license, and lint checks, the rustdoc build, and every test.
- The `pre-commit` hook runs `mise run check-fast`, the `commit-msg` hook checks the commit subject, and the `pre-push` hook runs `mise run check`.
- Every pull request also checks each of its commit subjects, that the crate packages and builds from its packaged files alone, and that it builds on the stable toolchain, which may fail without failing the workflow.
- Every push to `main` checks the subject of each commit it adds, which is the pull request title, since pull requests merge by squash.
- Code has no comments, and doc comments document only items with a visibility modifier, which ast-grep rules in `guards/` check.
- Unit tests live in a sibling `<name>.test.rs` file.
- Tests that guard against hostile files count work with a crate-private counter and compare runs of different sizes, and never measure wall-clock time.
- Integration tests in `tests/corpus.rs` read the synthetic test files that the authors of other HWP libraries under Apache-2.0 made themselves, copied unchanged with their licenses and listed with their source commits, and compare each with a checked-in expected Markdown file or error kind, and `HWPLEAF_BLESS=1` writes the expected files again.
- The corpus holds only synthetic feature probes with placeholder text, and a file about which there is doubt stays out.
- A real-world document, such as an attachment to an issue, a tender notice, a news article, a form, or a format document of Hancom, is never committed, and neither is a file that embeds media its authors did not make, such as a photograph or a brand logo.
- `tests/corpus/synthetic.tsv` classifies every corpus file with a reason, a test fails when a file is missing from it, and a test fails when an expected output holds a phone number, a mail address, or a contact person.
- The forbidden-characters check skips only the expected output files of the corpus (`*.hwp.md`, `*.hwpx.md`, `*.error`), which hold the text of the documents as it is, and still checks every other file there.
- `tests/corpus/sweep.sh` reads every HWP and HWPX file of those libraries at their pinned commits, real-world ones included, and fails on a panic or a timeout but not on an error, and the `corpus` workflow runs it on every push to `main`, on pull requests that change the reader or the corpus, and weekly.
- The corpus is not in the published crate.
- Every workflow pins each action to a full commit SHA, and no checkout keeps the token.

## Open

None
