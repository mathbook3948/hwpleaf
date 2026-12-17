use super::*;

fn linked(markdown: &str) -> Vec<&str> {
    github_links(markdown)
        .iter()
        .filter_map(|link| markdown.get(link.start..link.end))
        .collect()
}

#[test]
fn addresses_start_as_github_starts_them() {
    assert_eq!(linked("see http://a.com/x now"), ["http://a.com/x"]);
    assert_eq!(linked("1HTTPS://A.B/c"), ["HTTPS://A.B/c"]);
    assert_eq!(linked("(www.a.com/b) _www.c.d"), ["www.a.com/b", "www.c.d"]);
    assert!(linked("xhttp://a.com a.www.b.com -www.c.d Www.e.f WWW.g.h").is_empty());
}

#[test]
fn a_host_with_an_underscore_in_its_last_two_labels_is_not_linked() {
    assert!(linked("http://a_b.cd/x www.a.c_d http://_a.com http://-a.com").is_empty());
    assert_eq!(linked("http://a.b_c.d.com/x"), ["http://a.b_c.d.com/x"]);
    assert_eq!(linked("www.a.com\\~"), ["www.a.com\\"]);
    assert!(linked("www.a.com\\_b").is_empty());
}

#[test]
fn trailing_punctuation_parentheses_and_entities_are_left_out() {
    assert_eq!(linked("http://a.com/x_y.)"), ["http://a.com/x_y"]);
    assert_eq!(linked("http://a.com/(b))"), ["http://a.com/(b)"]);
    assert_eq!(linked("http://a.com/b&amp; x"), ["http://a.com/b"]);
    assert_eq!(linked("http://a.com/b\"> x<y"), ["http://a.com/b\">"]);
}

#[test]
fn finding_links_is_linear_in_the_text() {
    for pattern in [
        "www.|",
        "http://\"",
        "www.a_",
        "(www.",
        "http://a)",
        "_www.a.b_",
    ] {
        let small = pattern.repeat(2000);
        let large = pattern.repeat(8000);
        let before = crate::work::counted();
        github_links(&small);
        let small_work = crate::work::counted().saturating_sub(before);
        let before = crate::work::counted();
        github_links(&large);
        let large_work = crate::work::counted().saturating_sub(before);
        assert!(
            large_work <= 5 * small_work + 64,
            "{pattern}: {small_work} then {large_work}"
        );
    }
}
