use crate::xml::Element;
use crate::xml::Ns;

const MAX_DEPTH: usize = 8;
const REQUIRED: &str = "required-namespace";
const UNDERSTOOD: [&str; 2] = [
    "http://www.hancom.co.kr/hwpml/2016/paragraph",
    "http://www.hancom.co.kr/hwpml/2016/HwpUnitChar",
];

/// The namespace that a case holding a chart of a DrawingML part requires.
pub(crate) const OOXML_CHART: &str = "http://www.hancom.co.kr/hwpml/2016/ooxmlchart";

/// The child elements of `parent`, where a `switch` is replaced by the children of the branch
/// a reader that knows the namespaces in `UNDERSTOOD` takes: the first case that requires only
/// those, or else the default.
pub(crate) fn expanded<'t>(parent: Element<'t>) -> Vec<Element<'t>> {
    expanded_with(parent, &|_, _| false)
}

/// As [`expanded`], where a case that requires another namespace is also taken when `takes`
/// accepts that namespace and the case.
pub(crate) fn expanded_with<'t>(
    parent: Element<'t>,
    takes: &dyn Fn(&str, Element<'t>) -> bool,
) -> Vec<Element<'t>> {
    let mut out = Vec::new();
    expand_into(parent, 0, takes, &mut out);
    out
}

fn expand_into<'t>(
    parent: Element<'t>,
    depth: usize,
    takes: &dyn Fn(&str, Element<'t>) -> bool,
    out: &mut Vec<Element<'t>>,
) {
    for child in parent.elements() {
        crate::work::add(1);
        if child.is(Ns::Paragraph, "switch") && depth < MAX_DEPTH {
            if let Some(branch) = branch(child, takes) {
                expand_into(branch, depth.saturating_add(1), takes, out);
            }
        } else {
            out.push(child);
        }
    }
}

fn branch<'t>(
    switch: Element<'t>,
    takes: &dyn Fn(&str, Element<'t>) -> bool,
) -> Option<Element<'t>> {
    switch
        .elements()
        .find(|case| {
            case.is(Ns::Paragraph, "case")
                && case
                    .attribute(REQUIRED)
                    .is_some_and(|uri| UNDERSTOOD.contains(&uri) || takes(uri, *case))
        })
        .or_else(|| switch.child(Ns::Paragraph, "default"))
}
