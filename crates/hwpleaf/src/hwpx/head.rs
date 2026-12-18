use std::collections::HashMap;

use crate::budget::Budget;
use crate::hwpx::switch::expanded;
use crate::source::Baseline;
use crate::source::Bullet;
use crate::source::CharShape;
use crate::source::Document;
use crate::source::Heading;
use crate::source::NumberFormat;
use crate::source::NumberLevel;
use crate::source::Numbering;
use crate::source::ParaShape;
use crate::source::Style;
use crate::source::SymbolFont;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Tree;

/// The indices that the ids of the header map to, in the order the header lists its items.
#[derive(Debug, Default)]
pub(crate) struct Refs {
    pub(crate) char_shapes: HashMap<u32, usize>,
    pub(crate) para_shapes: HashMap<u32, usize>,
    pub(crate) styles: HashMap<u32, usize>,
    pub(crate) numberings: HashMap<u32, usize>,
}

const NO_INDEX: usize = usize::MAX;
const MAP_ENTRY: usize = 48;
const FONT_SLOTS: [(&str, &str); 7] = [
    ("HANGUL", "hangul"),
    ("LATIN", "latin"),
    ("HANJA", "hanja"),
    ("JAPANESE", "japanese"),
    ("OTHER", "other"),
    ("SYMBOL", "symbol"),
    ("USER", "user"),
];

impl Refs {
    pub(crate) fn char_shape(&self, id: Option<u32>) -> usize {
        lookup(&self.char_shapes, id)
    }

    pub(crate) fn para_shape(&self, id: Option<u32>) -> usize {
        lookup(&self.para_shapes, id)
    }

    pub(crate) fn style(&self, id: Option<u32>) -> usize {
        lookup(&self.styles, id)
    }

    pub(crate) fn numbering(&self, id: Option<u32>) -> Option<usize> {
        id.and_then(|id| self.numberings.get(&id).copied())
    }
}

fn lookup(map: &HashMap<u32, usize>, id: Option<u32>) -> usize {
    id.and_then(|id| map.get(&id).copied()).unwrap_or(NO_INDEX)
}

pub(crate) fn number(value: Option<&str>) -> Option<u32> {
    value.and_then(|text| text.trim().parse().ok())
}

/// Reads the definitions of `Contents/header.xml` into `document`, charging each to `budget`,
/// and returns the indices that its ids map to.
pub(crate) fn read(tree: &Tree, document: &mut Document, budget: &mut Budget) -> Refs {
    let mut refs = Refs::default();
    let Some(root) = tree.root() else {
        return refs;
    };
    let Some(list) = root.child(Ns::Head, "refList") else {
        return refs;
    };
    let faces = hangul_faces(list, document, budget);
    let symbol_fonts = symbol_fonts(list, budget);
    let mut bullets: HashMap<u32, usize> = HashMap::new();
    let mut groups: Vec<Element<'_>> = list.elements().collect();
    groups.sort_by_key(|group| !matches!(group.name(), "numberings" | "bullets"));
    for group in groups {
        match group.name() {
            "charProperties" => {
                for item in group.elements().filter(|e| e.is(Ns::Head, "charPr")) {
                    crate::work::add(1);
                    let id = number(item.attribute("id"));
                    let shape = char_shape(item, &faces, &symbol_fonts);
                    if !keep(budget, &mut document.char_shapes, shape, 0, |index| {
                        note(&mut refs.char_shapes, id, index);
                    }) {
                        break;
                    }
                }
            }
            "paraProperties" => {
                for item in group.elements().filter(|e| e.is(Ns::Head, "paraPr")) {
                    crate::work::add(1);
                    let id = number(item.attribute("id"));
                    let shape = para_shape(item, &refs, &bullets);
                    if !keep(budget, &mut document.para_shapes, shape, 0, |index| {
                        note(&mut refs.para_shapes, id, index);
                    }) {
                        break;
                    }
                }
            }
            "numberings" => {
                for item in group.elements().filter(|e| e.is(Ns::Head, "numbering")) {
                    crate::work::add(1);
                    let id = number(item.attribute("id"));
                    let value = numbering(item, budget);
                    if !keep(budget, &mut document.numberings, value, 0, |index| {
                        note(&mut refs.numberings, id, index);
                    }) {
                        break;
                    }
                }
            }
            "bullets" => {
                for item in group.elements().filter(|e| e.is(Ns::Head, "bullet")) {
                    crate::work::add(1);
                    let id = number(item.attribute("id"));
                    if !keep(budget, &mut document.bullets, bullet(item), 0, |index| {
                        note(&mut bullets, id, index);
                    }) {
                        break;
                    }
                }
            }
            _ => {}
        }
        if !budget.alive() {
            return refs;
        }
    }
    for item in list
        .child(Ns::Head, "styles")
        .into_iter()
        .flat_map(Element::elements)
        .filter(|e| e.is(Ns::Head, "style"))
    {
        crate::work::add(1);
        let id = number(item.attribute("id"));
        let style = Style {
            name: item.attribute("name").unwrap_or_default().to_string(),
            english_name: item.attribute("engName").unwrap_or_default().to_string(),
            para_shape: index_of(&refs.para_shapes, item.attribute("paraPrIDRef")),
            char_shape: index_of(&refs.char_shapes, item.attribute("charPrIDRef")),
        };
        let heap = style.name.len().saturating_add(style.english_name.len());
        if !keep(budget, &mut document.styles, style, heap, |index| {
            note(&mut refs.styles, id, index);
        }) {
            break;
        }
    }
    refs
}

fn keep<T>(
    budget: &mut Budget,
    items: &mut Vec<T>,
    item: T,
    heap: usize,
    mut placed: impl FnMut(usize),
) -> bool {
    if !budget.node::<T>(heap) || !budget.bytes(MAP_ENTRY) {
        return false;
    }
    placed(items.len());
    items.push(item);
    true
}

fn note(map: &mut HashMap<u32, usize>, id: Option<u32>, index: usize) {
    if let Some(id) = id {
        map.entry(id).or_insert(index);
    }
}

fn index_of(map: &HashMap<u32, usize>, id: Option<&str>) -> Option<usize> {
    number(id).and_then(|id| map.get(&id).copied())
}

fn hangul_faces(
    list: Element<'_>,
    document: &mut Document,
    budget: &mut Budget,
) -> HashMap<u32, usize> {
    let mut faces = HashMap::new();
    let Some(group) = list.child(Ns::Head, "fontfaces") else {
        return faces;
    };
    for face in group.elements().filter(|e| e.is(Ns::Head, "fontface")) {
        if face.attribute("lang") != Some("HANGUL") {
            continue;
        }
        for font in face.elements().filter(|e| e.is(Ns::Head, "font")) {
            crate::work::add(1);
            let name = font.attribute("face").unwrap_or_default().to_string();
            let id = number(font.attribute("id"));
            let heap = name.len();
            if !keep(budget, &mut document.faces, name, heap, |index| {
                note(&mut faces, id, index);
            }) {
                break;
            }
        }
        break;
    }
    faces
}

fn symbol_fonts(list: Element<'_>, budget: &mut Budget) -> HashMap<(usize, u32), SymbolFont> {
    let mut fonts = HashMap::new();
    let Some(group) = list.child(Ns::Head, "fontfaces") else {
        return fonts;
    };
    for face in group.elements().filter(|e| e.is(Ns::Head, "fontface")) {
        let Some(slot) = FONT_SLOTS
            .iter()
            .position(|(lang, _)| face.attribute("lang") == Some(*lang))
        else {
            continue;
        };
        for font in face.elements().filter(|e| e.is(Ns::Head, "font")) {
            crate::work::add(1);
            let named = font.attribute("face").and_then(SymbolFont::named);
            if let (Some(id), Some(named)) = (number(font.attribute("id")), named) {
                if !budget.bytes(MAP_ENTRY) {
                    return fonts;
                }
                fonts.entry((slot, id)).or_insert(named);
            }
        }
    }
    fonts
}

fn symbol_font(font_ref: Element<'_>, fonts: &HashMap<(usize, u32), SymbolFont>) -> SymbolFont {
    FONT_SLOTS
        .iter()
        .enumerate()
        .find_map(|(slot, (_, attribute))| {
            let id = number(font_ref.attribute(attribute))?;
            fonts.get(&(slot, id)).copied()
        })
        .unwrap_or_default()
}

fn char_shape(
    item: Element<'_>,
    faces: &HashMap<u32, usize>,
    symbol_fonts: &HashMap<(usize, u32), SymbolFont>,
) -> CharShape {
    let mut shape = CharShape::default();
    for child in expanded(item) {
        match child.name() {
            "bold" => shape.bold = true,
            "italic" => shape.italic = true,
            "underline" => shape.underline = child.attribute("type") == Some("BOTTOM"),
            "strikeout" => {
                shape.strike = child
                    .attribute("shape")
                    .is_some_and(|kind| !matches!(kind, "NONE" | "3D"));
            }
            "supscript" => shape.vertical = Baseline::Superscript,
            "subscript" if shape.vertical == Baseline::Normal => {
                shape.vertical = Baseline::Subscript
            }
            "fontRef" => {
                shape.face = index_of(faces, child.attribute("hangul"));
                shape.symbol_font = symbol_font(child, symbol_fonts);
            }
            _ => {}
        }
    }
    shape
}

fn para_shape(item: Element<'_>, refs: &Refs, bullets: &HashMap<u32, usize>) -> ParaShape {
    let mut shape = ParaShape::default();
    for child in expanded(item) {
        match child.name() {
            "heading" => {
                let level =
                    u8::try_from(number(child.attribute("level")).unwrap_or(0).min(9)).unwrap_or(0);
                let id = number(child.attribute("idRef"));
                shape.heading = match child.attribute("type") {
                    Some("OUTLINE") => Heading::Outline { level },
                    Some("NUMBER") => Heading::Number {
                        numbering: refs.numbering(id),
                        level,
                    },
                    Some("BULLET") => Heading::Bullet {
                        bullet: id.and_then(|id| bullets.get(&id).copied()),
                        level,
                    },
                    _ => Heading::None,
                };
            }
            "breakSetting" => {
                shape.page_break_before = child.attribute("pageBreakBefore") == Some("1");
            }
            _ => {}
        }
    }
    shape
}

fn number_format(name: &str) -> NumberFormat {
    match name {
        "CIRCLED_DIGIT" => NumberFormat::CircledDigit,
        "ROMAN_CAPITAL" => NumberFormat::UpperRoman,
        "ROMAN_SMALL" => NumberFormat::LowerRoman,
        "LATIN_CAPITAL" => NumberFormat::UpperLatin,
        "LATIN_SMALL" => NumberFormat::LowerLatin,
        "CIRCLED_LATIN_CAPITAL" => NumberFormat::CircledUpperLatin,
        "CIRCLED_LATIN_SMALL" => NumberFormat::CircledLowerLatin,
        "HANGUL_SYLLABLE" => NumberFormat::HangulSyllable,
        "CIRCLED_HANGUL_SYLLABLE" => NumberFormat::CircledHangulSyllable,
        "HANGUL_JAMO" => NumberFormat::HangulJamo,
        "CIRCLED_HANGUL_JAMO" => NumberFormat::CircledHangulJamo,
        "HANGUL_PHONETIC" => NumberFormat::HangulNumeral,
        "IDEOGRAPH" => NumberFormat::Ideograph,
        "CIRCLED_IDEOGRAPH" => NumberFormat::CircledIdeograph,
        _ => NumberFormat::Digit,
    }
}

fn numbering(item: Element<'_>, budget: &mut Budget) -> Numbering {
    let whole = number(item.attribute("start")).unwrap_or(0);
    let mut heads: Vec<(u32, NumberLevel)> = Vec::new();
    for head in item.elements().filter(|e| e.is(Ns::Head, "paraHead")) {
        crate::work::add(1);
        let level = number(head.attribute("level")).unwrap_or(0);
        let start = number(head.attribute("start")).unwrap_or(0);
        let format = head.text();
        if !budget.node::<(u32, NumberLevel)>(format.len()) {
            break;
        }
        heads.push((
            level,
            NumberLevel {
                format,
                number: number_format(head.attribute("numFormat").unwrap_or_default()),
                start: if start == 0 { whole.max(1) } else { start },
            },
        ));
    }
    heads.sort_by_key(|head| head.0);
    Numbering {
        levels: heads.into_iter().map(|head| head.1).collect(),
    }
}

fn bullet(item: Element<'_>) -> Bullet {
    Bullet {
        character: item
            .attribute("char")
            .and_then(|text| text.chars().next())
            .unwrap_or('\u{2022}'),
    }
}
