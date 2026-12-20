use crate::convert::Around;
use crate::convert::Converter;
use crate::convert::tables::text_in_line;
use crate::model::Inline;
use crate::source::BinItem;
use crate::source::CaptionSide;
use crate::source::Shape;
use crate::source::ShapeKind;

const AUTOMATIC_SENTENCES: [&str; 3] = [
    "\u{ADF8}\u{B9BC}\u{C785}\u{B2C8}\u{B2E4}.",
    "\u{ADF8}\u{B9BC} \u{C785}\u{B2C8}\u{B2E4}.",
    "This is Picture.",
];

fn alt_text(description: &str) -> String {
    if is_automatic(description) {
        return String::new();
    }
    description.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_automatic(description: &str) -> bool {
    let text = description.trim();
    AUTOMATIC_SENTENCES
        .iter()
        .filter_map(|sentence| text.strip_prefix(sentence))
        .any(|rest| {
            rest.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .all(|line| line.contains(':'))
        })
}

impl Converter<'_> {
    /// The pictures of a shape as images, and its text and caption as blocks around the
    /// paragraph that holds it. When a drawn box without a caption sits in its line `in_text`,
    /// with text on both sides of it, and its text is one paragraph of body text, that text is
    /// returned as inlines for the line.
    pub(super) fn shape(
        &mut self,
        shape: &Shape,
        in_text: bool,
        around: &mut Around,
    ) -> Vec<Inline> {
        let mut inlines = Vec::new();
        let boxed = in_text && shape.in_line && matches!(shape.kind, ShapeKind::Other);
        let mut content = Vec::new();
        if boxed {
            crate::work::add(1);
            self.paragraphs(&shape.paragraphs, false, &mut content);
        } else {
            self.shape_into(shape, &mut inlines, around);
        }
        let mut caption = Vec::new();
        self.paragraphs(&shape.caption.paragraphs, false, &mut caption);
        if boxed {
            let line = if caption.is_empty() {
                text_in_line(&mut content)
            } else {
                None
            };
            match line {
                Some(mut line) => inlines.append(&mut line),
                None => around.after.append(&mut content),
            }
        }
        match shape.caption.side {
            CaptionSide::Top | CaptionSide::Left => around.before.append(&mut caption),
            CaptionSide::Bottom | CaptionSide::Right => around.after.append(&mut caption),
        }
        inlines
    }

    fn shape_into(&mut self, shape: &Shape, inlines: &mut Vec<Inline>, around: &mut Around) {
        crate::work::add(1);
        match &shape.kind {
            ShapeKind::Picture { bin_item } => {
                let alt = alt_text(&shape.description);
                let target = bin_item.and_then(|index| self.bin_target(index));
                if target.is_some() || !alt.is_empty() {
                    inlines.push(Inline::Image { alt, target });
                }
            }
            ShapeKind::Group(children) => {
                for child in children {
                    self.shape_into(child, inlines, around);
                }
            }
            ShapeKind::Chart { chart } => {
                if let Some(chart) = chart.and_then(|index| self.source.charts.get(index)) {
                    self.chart(chart, &mut around.after);
                }
            }
            ShapeKind::Ole { bin_item } => {
                let chart = bin_item
                    .and_then(|index| self.source.bin_items.get(index))
                    .and_then(|item| match item {
                        BinItem::Storage { chart, .. } => *chart,
                        BinItem::Embedded { .. } | BinItem::Link { .. } => None,
                    })
                    .and_then(|index| self.source.charts.get(index));
                if let Some(chart) = chart {
                    self.chart(chart, &mut around.after);
                }
            }
            ShapeKind::Other => {}
        }
        self.paragraphs(&shape.paragraphs, false, &mut around.after);
    }

    fn bin_target(&self, index: usize) -> Option<String> {
        match self.source.bin_items.get(index)? {
            BinItem::Embedded { path } | BinItem::Link { path } => Some(path.clone()),
            BinItem::Storage { .. } => None,
        }
    }
}
