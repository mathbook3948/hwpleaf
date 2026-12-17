use super::super::lexer::tokenize;
use super::super::parser::parse;
use super::*;

fn written(src: &str) -> String {
    write(&parse(&tokenize(src)))
}

#[test]
fn a_space_separates_a_control_word_from_a_letter() {
    assert_eq!(written("alpha b"), "\\alpha b");
    assert_eq!(written("alpha 2"), "\\alpha2");
    assert_eq!(written("a alpha"), "a\\alpha");
}

#[test]
fn control_word_detection_ignores_control_symbols() {
    assert!(ends_with_control_word("\\alpha"));
    assert!(!ends_with_control_word("\\{"));
    assert!(!ends_with_control_word("\\\\"));
    assert!(!ends_with_control_word("abc"));
    assert!(!ends_with_control_word("\\mathrm{A}"));
}

#[test]
fn single_glyphs_get_narrow_accents_and_longer_operands_get_wide_ones() {
    assert_eq!(written("hat a"), "\\hat{a}");
    assert_eq!(written("hat {ab}"), "\\widehat{ab}");
    assert_eq!(written("bar a"), "\\bar{a}");
    assert_eq!(written("bar {ab}"), "\\overline{ab}");
    assert_eq!(written("vec a"), "\\vec{a}");
    assert_eq!(written("vec {ab}"), "\\overrightarrow{ab}");
}

#[test]
fn an_empty_argument_becomes_an_empty_group() {
    assert_eq!(written("over"), "\\frac{{}}{{}}");
    assert_eq!(written("sqrt"), "\\sqrt{{}}");
}

#[test]
fn a_root_index_with_a_bracket_is_grouped() {
    assert_eq!(written("root {a]} of x"), "\\sqrt[{a]}]{x}");
    assert_eq!(written("root 3 of x"), "\\sqrt[3]{x}");
}

#[test]
fn text_runs_split_around_math_only_characters() {
    assert_eq!(written("\"a~b\""), "\\text{a}\\tilde{}\\text{b}");
    assert_eq!(written("\"\u{2211}\""), "\u{2211}");
}

#[test]
fn an_alignment_environment_counts_columns() {
    assert_eq!(
        written("pile{a & b & c # d}"),
        "\\begin{array}{ccc}a & b & c \\\\ d\\end{array}"
    );
}

#[test]
fn an_atop_fraction_has_no_rule() {
    assert_eq!(written("a atop b"), "\\genfrac{}{}{0pt}{}{a}{b}");
}
