# Releases

Decides how a version of `hwpleaf` is cut and published.

## Background

The crate is developed and released from its own repository, and users depend on it through crates.io. A release must be the exact code that passed every check, so publishing is automated from a tag.

## Decisions

- Versions follow Semantic Versioning, and they stay below 1.0 until the public API is declared stable.
- Below 1.0, a breaking change to the public API raises the minor version.
- A release is a tag `v<version>` on `main` whose version equals the crate version, and the tag runs the full check on every supported platform before publishing to crates.io and creating a GitHub release.
- Anyone who cannot push tags, such as an agent, tags through the `tag` workflow and then runs the release workflow on that tag by hand.
- A release that stopped partway finishes when its workflow is run again.
- The crates.io token lives only in the `release` environment, which needs a reviewer's approval, and no dependency's build script runs on the runner that holds it.
- `CHANGELOG.md` keeps an `Unreleased` section, and each user-visible change adds a line to it in the same pull request.
- Cutting a release renames `Unreleased` to the new version, which becomes the GitHub release notes.
- The minimum supported Rust version is the toolchain that `mise.toml` pins.
- The crate keeps a byte-identical copy of the workspace README, not a symlink, and a check fails when the copy differs.

## Open

None
