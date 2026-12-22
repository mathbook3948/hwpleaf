# Check tiers

Decides which checks run on a commit, a push, and a pull request.

## Background

Every change is reviewed against the same rules, so the rules live in tools that run the same way on a laptop and in CI.

## Decisions

- Every pull request runs `mise run check`, and merges only when it passes.
- A pull request runs on macOS and Windows only when a file it changes can behave differently there, since those runners are scarce, and every push to `main` runs all three systems and keeps an issue open while one fails.
- A run that GitHub cancelled for want of a free runner alone is started again, up to six attempts.
- The Git hooks run the same tasks locally: the fast checks before a commit and the full check before a push.
- Pull requests merge by squash, so the pull request title is the commit subject on `main` and is checked as one.
- Code has no comments, and doc comments document only items with a visibility modifier, which ast-grep rules in `guards/` check.
- Unit tests live in a sibling `<name>.test.rs` file.
- Tests that guard against hostile files count work with a crate-private counter and compare runs of different sizes, and never measure wall-clock time.
- The committed corpus holds only synthetic test files that the authors of other HWP libraries under Apache-2.0 made themselves, each with its license, source commit, and reason in `synthetic.tsv`, and each compared with a reviewed expected output.
- A real-world document, or a file that embeds media its authors did not make, is never committed, and when there is doubt a file stays out.
- Real-world files of those libraries are read only by a sweep at pinned commits in CI, which fails on a panic or a timeout but not on an error.
- The corpus is not in the published crate.
- Every workflow pins each action to a full commit SHA, and no checkout keeps the token.

## Open

None
