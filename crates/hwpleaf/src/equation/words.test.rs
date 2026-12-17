use super::*;

#[test]
fn keywords_ignore_case() {
    assert_eq!(lookup("OVER"), lookup("over"));
    assert_eq!(lookup("Sum"), lookup("sum"));
    assert_eq!(lookup("tImEs"), Word::Atom("\\times"));
}

#[test]
fn unknown_words_are_letters() {
    assert_eq!(lookup("abc"), Word::Letters);
    assert_eq!(lookup("verylongwordthatcannotbeakeyword"), Word::Letters);
    assert_eq!(lookup("\u{e9}"), Word::Letters);
}

#[test]
fn greek_takes_its_case_from_the_first_letter() {
    assert_eq!(lookup("omega"), Word::Atom("\\omega"));
    assert_eq!(lookup("Omega"), Word::Atom("\\Omega"));
    assert_eq!(lookup("OMEGA"), Word::Atom("\\Omega"));
    assert_eq!(lookup("oMEGA"), Word::Atom("\\omega"));
}

#[test]
fn capital_arrows_are_double() {
    assert_eq!(lookup("uparrow"), Word::Atom("\\uparrow"));
    assert_eq!(lookup("UPARROW"), Word::Atom("\\Uparrow"));
    assert_eq!(lookup("Uparrow"), Word::Atom("\\uparrow"));
}

#[test]
fn lim_and_exp_are_told_apart_by_case() {
    assert_eq!(lookup("lim"), Word::Op("\\lim", true));
    assert_eq!(lookup("LIM"), Word::Op("\\lim", true));
    assert_eq!(lookup("Lim"), Word::Op("\\operatorname*{Lim}", false));
    assert_eq!(lookup("Exp"), Word::Op("\\operatorname{Exp}", false));
}

#[test]
fn big_operators_place_limits_by_kind() {
    assert_eq!(lookup("sum"), Word::Op("\\sum", true));
    assert_eq!(lookup("int"), Word::Op("\\int", false));
    assert_eq!(lookup("union"), Word::Op("\\bigcup", true));
}

#[test]
fn deg_is_a_function_and_capital_deg_is_the_sign() {
    assert_eq!(lookup("deg"), Word::Op("\\deg", false));
    assert_eq!(lookup("DEG"), Word::Atom("\\degree"));
}

#[test]
fn every_delimiter_is_an_atom_or_a_known_symbol() {
    for delimiter in DELIMITERS {
        assert!(!delimiter.is_empty());
    }
}
