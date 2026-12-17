use super::*;

fn text(text: &str, bold: bool, italic: bool) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style: TextStyle {
            bold,
            italic,
            ..TextStyle::default()
        },
    }
}

#[test]
fn emphasis_every_text_carries_is_covering() {
    let inlines = vec![text("a", true, true), text("b", true, false)];
    let covering = Covering::of(&inlines);
    let style = TextStyle {
        bold: true,
        italic: true,
        strike: true,
        ..TextStyle::default()
    };
    assert_eq!(
        covering.strip(style),
        TextStyle {
            italic: true,
            strike: true,
            ..TextStyle::default()
        }
    );
}

#[test]
fn blank_text_and_links_are_looked_through() {
    let inlines = vec![
        text("  ", false, false),
        Inline::Link {
            target: "#x".to_string(),
            inlines: vec![text("a", true, false)],
        },
    ];
    assert_eq!(
        Covering::of(&inlines).strip(TextStyle {
            bold: true,
            ..TextStyle::default()
        }),
        TextStyle::default()
    );
}

#[test]
fn no_text_covers_nothing() {
    let covering = Covering::of(&[text(" ", true, true)]);
    assert_eq!(covering, Covering::default());
}

#[test]
fn strip_all_reaches_the_text_inside_a_link() {
    let mut inlines = vec![Inline::Link {
        target: "#x".to_string(),
        inlines: vec![text("a", true, false)],
    }];
    Covering::of(&inlines).strip_all(&mut inlines);
    assert_eq!(
        inlines,
        vec![Inline::Link {
            target: "#x".to_string(),
            inlines: vec![text("a", false, false)],
        }]
    );
}
