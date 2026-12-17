use crate::model::Inline;
use crate::model::TextStyle;

/// The emphasis that covers every visible character of a run of inlines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Covering {
    bold: bool,
    italic: bool,
    underline: bool,
}

impl Covering {
    /// The emphasis that every non-blank text in `inlines` carries, or none when it has no text.
    pub(crate) fn of(inlines: &[Inline]) -> Self {
        let mut covering = Self {
            bold: true,
            italic: true,
            underline: true,
        };
        let mut seen = false;
        each_text(inlines, &mut |text, style| {
            if text.trim().is_empty() {
                return;
            }
            seen = true;
            covering.bold &= style.bold;
            covering.italic &= style.italic;
            covering.underline &= style.underline;
        });
        if seen { covering } else { Self::default() }
    }

    /// The style without the emphasis this covering holds.
    pub(crate) fn strip(self, style: TextStyle) -> TextStyle {
        TextStyle {
            bold: style.bold && !self.bold,
            italic: style.italic && !self.italic,
            underline: style.underline && !self.underline,
            ..style
        }
    }

    /// Takes the emphasis this covering holds off every text in `inlines`.
    pub(crate) fn strip_all(self, inlines: &mut [Inline]) {
        for inline in inlines {
            match inline {
                Inline::Text { style, .. } => *style = self.strip(*style),
                Inline::Link { inlines, .. } => self.strip_all(inlines),
                _ => {}
            }
        }
    }
}

fn each_text(inlines: &[Inline], visit: &mut impl FnMut(&str, &TextStyle)) {
    for inline in inlines {
        match inline {
            Inline::Text { text, style } => visit(text, style),
            Inline::Link { inlines, .. } => each_text(inlines, visit),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "covering.test.rs"]
mod tests;
