use super::*;

#[test]
fn reports_line_and_name_of_each_forbidden_char() {
    let text = "plain - hyphen\na \u{2014} b\n\u{300C}quoted\u{300D}";

    assert_eq!(
        forbidden_chars_in(text),
        vec![
            ForbiddenChar {
                line: 2,
                name: "em dash"
            },
            ForbiddenChar {
                line: 3,
                name: "left corner bracket"
            },
            ForbiddenChar {
                line: 3,
                name: "right corner bracket"
            },
        ]
    );
}

#[test]
fn allows_ascii_punctuation() {
    assert!(forbidden_chars_in("a - b <T> . * | ~").is_empty());
}

#[test]
fn skips_vendored_skills() {
    assert!(is_vendored(".claude/skills/rigor-mode/SKILL.md"));
}

#[test]
fn checks_project_files_next_to_vendored_ones() {
    assert!(!is_vendored("crates/hwpleaf/src/lib.rs"));
    assert!(!is_vendored("docs/README.md"));
}

#[test]
fn skips_the_expected_outputs_inside_the_corpus_folders() {
    for name in [
        "hwplib/basic/blank.hwp.md",
        "hwpxlib/reader_writer/SimpleTable.hwpx.md",
        "hwplib/basic/broken.hwp.error",
    ] {
        assert!(is_vendored(&format!("crates/hwpleaf/tests/corpus/{name}")));
    }
}

#[test]
fn checks_every_other_file_in_the_corpus_folders() {
    for name in [
        "README.md",
        "sweep.sh",
        "synthetic.tsv",
        "licenses/hwplib-LICENSE",
        "hwplib/notes.md",
        "hwplib/basic/blank.hwp",
        "hwpxlib/reader_writer/SimpleTable.hwpx",
    ] {
        assert!(!is_vendored(&format!("crates/hwpleaf/tests/corpus/{name}")));
    }
    assert!(!is_vendored("crates/hwpleaf/tests/corpus.rs"));
}
