use super::*;

#[test]
fn an_identical_copy_passes() {
    assert!(copy_problems(b"# hwpleaf\n", b"# hwpleaf\n", false).is_empty());
}

#[test]
fn a_symlink_left_as_a_text_file_fails() {
    assert_eq!(
        copy_problems(b"# hwpleaf\n", b"../../README.md", false).len(),
        1
    );
}

#[test]
fn a_symlink_fails_even_where_it_reads_as_the_readme() {
    assert_eq!(copy_problems(b"# hwpleaf\n", b"# hwpleaf\n", true).len(), 1);
}

#[test]
fn line_ending_changes_fail() {
    assert_eq!(
        copy_problems(b"# hwpleaf\n", b"# hwpleaf\r\n", false).len(),
        1
    );
}

const DOCUMENT: &str = "# Title\n\nFirst.\n\nSecond.\n\nThird.\n";

fn readme(cell: &str) -> String {
    format!("Intro\n\n<td width=\"420\" valign=\"top\">\n\n{cell}\n\n</td>\n")
}

#[test]
fn an_excerpt_of_whole_lines_passes() {
    assert!(example_problems("README.md", &readme("First.\n\nSecond."), DOCUMENT).is_empty());
}

#[test]
fn an_edited_excerpt_fails() {
    assert_eq!(
        example_problems("README.md", &readme("First.\n\nSecond, edited."), DOCUMENT).len(),
        1
    );
}

#[test]
fn an_excerpt_that_cuts_a_line_fails() {
    assert_eq!(
        example_problems("README.md", &readme("irst.\n\nSecond."), DOCUMENT).len(),
        1
    );
}

#[test]
fn a_readme_without_the_cell_fails() {
    assert_eq!(example_problems("README.md", "Intro\n", DOCUMENT).len(), 1);
}
