use super::super::lexer::tokenize;
use super::*;

fn parsed(src: &str) -> Seq {
    parse(&tokenize(src))
}

fn heights_hold(seq: &Seq) -> bool {
    seq.height <= MAX_DEPTH && seq.items.iter().all(|item| item.height <= MAX_DEPTH)
}

#[test]
fn a_flat_script_is_one_item_per_term() {
    assert_eq!(parsed("a b c").items.len(), 3);
    assert_eq!(parsed("a^2 b").items.len(), 2);
}

#[test]
fn over_replaces_the_term_before_it() {
    let seq = parsed("x + a over b");
    assert_eq!(seq.items.len(), 3);
    assert!(matches!(seq.items[2].node, Node::Frac { .. }));
}

#[test]
fn a_stray_close_brace_is_ignored() {
    assert_eq!(parsed("a } b").items.len(), 2);
}

#[test]
fn heights_never_exceed_the_limit() {
    for script in [
        "{".repeat(500) + &"}".repeat(500),
        "sqrt ".repeat(500),
        "a over ".repeat(500),
        "x^".repeat(500),
        "x^{".repeat(500),
    ] {
        assert!(heights_hold(&parsed(&script)), "{}", &script[..12]);
    }
}

#[test]
fn skipped_braces_beyond_the_limit_still_balance() {
    let deep = format!("{}a{} b", "{".repeat(200), "}".repeat(200));
    let seq = parsed(&deep);
    let last = seq.items.last().map(|item| &item.node);
    assert!(matches!(last, Some(Node::Letters(text)) if text == "b"));
}

#[test]
fn an_environment_without_braces_takes_one_term() {
    let seq = parsed("matrix a b");
    assert_eq!(seq.items.len(), 2);
    assert!(matches!(seq.items[0].node, Node::Env { .. }));
}

#[test]
fn a_color_needs_three_channels() {
    assert_eq!(rgb_of(&parsed("1,2,3")), Some([1, 2, 3]));
    assert_eq!(rgb_of(&parsed("1,2")), None);
    assert_eq!(rgb_of(&parsed("1,2,3,4")), None);
    assert_eq!(rgb_of(&parsed("999,0,0")), Some([255, 0, 0]));
}
