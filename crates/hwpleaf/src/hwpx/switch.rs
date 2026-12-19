use crate::xml::Element;
use crate::xml::Ns;

const MAX_DEPTH: usize = 8;
const REQUIRED: &str = "required-namespace";
const UNDERSTOOD: [&str; 3] = [
    "http://www.hancom.co.kr/hwpml/2016/paragraph",
    "http://www.hancom.co.kr/hwpml/2016/HwpUnitChar",
    "http://www.hancom.co.kr/hwpml/2016/ooxmlchart",
];

/// The child elements of `parent`, where a `switch` is replaced by the children of the branch
/// a reader that knows the namespaces in `UNDERSTOOD` takes: the first case that requires only
/// those, or else the default.
pub(crate) fn expanded<'t>(parent: Element<'t>) -> Vec<Element<'t>> {
    let mut out = Vec::new();
    expand_into(parent, 0, &mut out);
    out
}

fn expand_into<'t>(parent: Element<'t>, depth: usize, out: &mut Vec<Element<'t>>) {
    for child in parent.elements() {
        crate::work::add(1);
        if child.is(Ns::Paragraph, "switch") && depth < MAX_DEPTH {
            if let Some(branch) = branch(child) {
                expand_into(branch, depth.saturating_add(1), out);
            }
        } else {
            out.push(child);
        }
    }
}

fn branch(switch: Element<'_>) -> Option<Element<'_>> {
    switch
        .elements()
        .find(|case| {
            case.is(Ns::Paragraph, "case")
                && case
                    .attribute(REQUIRED)
                    .is_some_and(|uri| UNDERSTOOD.contains(&uri))
        })
        .or_else(|| switch.child(Ns::Paragraph, "default"))
}
