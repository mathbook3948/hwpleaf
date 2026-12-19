# References

Decides which sources hwpleaf consults to understand HWP and HWPX and how each is used.

## Background

Hancom publishes documents that describe its formats, and several open source libraries read them. The crate must stay under MIT OR Apache-2.0 and be written fresh, so each source has a fixed role.

## Decisions

- Hancom's HWP 5.0 format document, its equation document, its distribution document format, and its HWPML document are the primary sources.
- The OWPML standard, KS X 6101, defines HWPX, and Hancom's OWPML model library (Apache-2.0) is read as a schema reference.
- Microsoft's published [MS-XLS] specification is the source for the BIFF8 workbooks that documents embed as OLE objects.
- hwplib and hwpxlib (Apache-2.0), hwp-rs (Apache-2.0), and unhwp and rhwp (MIT) are read only to understand how real files behave where the format documents are silent or wrong.
- No code is translated or copied from any of them, whatever the language or license.
- GPL and AGPL implementations, such as pyhwp and hwp2md, are never read.
- Test files of the Apache-2.0 and MIT libraries may be copied into the repository with their license and source commit.
- Files of unclear provenance are only read locally for sweeps and never committed.

## Open

None
