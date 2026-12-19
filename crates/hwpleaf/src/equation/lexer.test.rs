use super::*;

fn kinds(src: &str) -> Vec<Kind<'_>> {
    tokenize(src).into_iter().map(|token| token.kind).collect()
}

#[test]
fn words_numbers_and_symbols_split_at_their_boundaries() {
    assert_eq!(
        kinds("10a+b2"),
        [
            Kind::Num("10"),
            Kind::Word("a"),
            Kind::Sym("+"),
            Kind::Word("b"),
            Kind::Num("2")
        ]
    );
}

#[test]
fn a_decimal_point_stays_inside_a_number() {
    assert_eq!(kinds("3.14"), [Kind::Num("3.14")]);
    assert_eq!(kinds("3."), [Kind::Num("3"), Kind::Sym(".")]);
    assert_eq!(kinds("1.2.3"), [Kind::Num("1.2.3")]);
}

#[test]
fn compound_symbols_take_the_longest_match() {
    assert_eq!(kinds("<=>"), [Kind::Sym("<=>")]);
    assert_eq!(kinds("<->"), [Kind::Sym("<->")]);
    assert_eq!(kinds("<<<"), [Kind::Sym("<<<")]);
    assert_eq!(kinds("+-"), [Kind::Sym("+-")]);
    assert_eq!(kinds("=<"), [Kind::Sym("="), Kind::Sym("<")]);
}

#[test]
fn punctuation_has_its_own_tokens() {
    assert_eq!(
        kinds("{}^_~`'#&"),
        [
            Kind::OpenBrace,
            Kind::CloseBrace,
            Kind::Caret,
            Kind::Underscore,
            Kind::Tilde,
            Kind::Tick,
            Kind::Prime,
            Kind::Hash,
            Kind::Amp
        ]
    );
}

#[test]
fn a_quote_runs_to_the_closing_quote_or_the_end() {
    assert_eq!(kinds("\"a b\" c"), [Kind::Quote("a b"), Kind::Word("c")]);
    assert_eq!(kinds("\"a {"), [Kind::Quote("a {")]);
    assert_eq!(kinds("\""), [Kind::Quote("")]);
}

#[test]
fn whitespace_is_recorded_on_the_next_token() {
    let tokens = tokenize("a b");
    assert!(tokens[0].space_before);
    assert!(tokens[1].space_before);
    let tokens = tokenize("ab^2");
    assert!(!tokens[1].space_before);
}

#[test]
fn control_characters_and_combining_marks_separate_tokens() {
    assert_eq!(kinds("a\u{0}b"), [Kind::Word("a"), Kind::Word("b")]);
    assert_eq!(kinds("a\u{301}b"), [Kind::Word("a"), Kind::Word("b")]);
}

#[test]
fn non_ascii_letters_form_words() {
    assert_eq!(
        kinds("\u{ac00}\u{b098}x"),
        [Kind::Word("\u{ac00}\u{b098}x")]
    );
    assert_eq!(kinds("\u{d7}"), [Kind::Sym("\u{d7}")]);
}

#[test]
fn a_keyword_that_starts_a_longer_word_is_a_word_of_its_own() {
    assert_eq!(
        kinds("rmCH_3"),
        [
            Kind::Word("rm"),
            Kind::Word("CH"),
            Kind::Underscore,
            Kind::Num("3")
        ]
    );
    assert_eq!(kinds("tantheta"), [Kind::Word("tan"), Kind::Word("theta")]);
    assert_eq!(
        kinds("rmbarFF"),
        [Kind::Word("rm"), Kind::Word("bar"), Kind::Word("FF")]
    );
    assert_eq!(
        kinds("triangleDAE"),
        [Kind::Word("triangle"), Kind::Word("DAE")]
    );
    assert_eq!(kinds("LEQm"), [Kind::Word("LEQ"), Kind::Word("m")]);
    assert_eq!(kinds("sinh"), [Kind::Word("sinh")]);
    assert_eq!(kinds("abc"), [Kind::Word("abc")]);
}

#[test]
fn the_private_bar_of_hancom_equations_is_a_vertical_bar() {
    assert_eq!(
        kinds("A\u{E04D}B"),
        [Kind::Word("A"), Kind::Sym("|"), Kind::Word("B")]
    );
}
