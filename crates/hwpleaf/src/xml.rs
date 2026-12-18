use std::borrow::Cow;
use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::BytesStart;
use quick_xml::events::Event;

use crate::budget::Budget;
use crate::error::Error;
use crate::error::ErrorKind;

const NONE: u32 = u32::MAX;
const XMLNS: &str = "xmlns";
const HANCOM: &str = "http://www.hancom.co.kr/hwpml/";
const MAX_DEPTH_PER_LEVEL: usize = 16;
const DEPTH_SLACK: usize = 32;
const POOL_SLACK: usize = 2;
const NAMESPACE_ENTRY: usize = 256;

/// The family of an element's namespace. Hancom has written the same family under several
/// years, so the year does not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ns {
    /// Paragraphs and what they hold.
    Paragraph,
    /// The root of a section.
    Section,
    /// The header: shapes, numberings, and styles.
    Head,
    /// Shared basic types, such as images.
    Core,
    /// The OPF package.
    Opf,
    /// The OCF container.
    Container,
    /// Any other namespace.
    Other,
    /// No namespace.
    None,
}

impl Ns {
    fn of(uri: &str) -> Self {
        if let Some(rest) = uri.strip_prefix(HANCOM) {
            return match rest.rsplit('/').next().unwrap_or_default() {
                "paragraph" => Self::Paragraph,
                "section" => Self::Section,
                "head" => Self::Head,
                "core" => Self::Core,
                _ => Self::Other,
            };
        }
        match uri.trim_end_matches('/') {
            "http://www.idpf.org/2007/opf" => Self::Opf,
            "urn:oasis:names:tc:opendocument:xmlns:container" => Self::Container,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ElementData {
    ns: Ns,
    name: (u32, u32),
    attributes: (u32, u32),
    first_child: u32,
    next: u32,
}

#[derive(Clone, Copy, Debug)]
struct TextData {
    span: (u32, u32),
    next: u32,
}

#[derive(Clone, Copy, Debug)]
enum NodeData {
    Element(ElementData),
    Text(TextData),
}

impl NodeData {
    fn set_next(&mut self, next: u32) {
        match self {
            Self::Element(element) => element.next = next,
            Self::Text(text) => text.next = next,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct AttributeData {
    name: (u32, u32),
    value: (u32, u32),
}

/// A parsed XML part: elements, attributes, and text in one arena.
#[derive(Debug)]
pub(crate) struct Tree {
    nodes: Vec<NodeData>,
    attributes: Vec<AttributeData>,
    pool: String,
    root: usize,
}

/// An element of a [`Tree`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Element<'t> {
    tree: &'t Tree,
    data: &'t ElementData,
}

/// A child of an element.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Child<'t> {
    /// A child element.
    Element(Element<'t>),
    /// Character data.
    Text(&'t str),
}

/// The children of an element in document order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Children<'t> {
    tree: &'t Tree,
    next: u32,
}

#[derive(Clone, Copy)]
struct Chain {
    first: u32,
    last: u32,
}

impl Chain {
    const EMPTY: Self = Self {
        first: NONE,
        last: NONE,
    };
}

struct Open {
    node: u32,
    children: Chain,
    declared: usize,
}

fn text_of(pool: &str, span: (u32, u32)) -> &str {
    let start = span.0 as usize;
    pool.get(start..start.saturating_add(span.1 as usize))
        .unwrap_or_default()
}

fn index_of(length: usize) -> Result<u32, Error> {
    u32::try_from(length)
        .ok()
        .filter(|index| *index != NONE)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::LimitExceeded,
                "a part holds more nodes or text than the reader can index",
            )
        })
}

fn paid(budget: &Budget) -> Result<(), Error> {
    budget.check()
}

impl Tree {
    /// Parses `bytes` as one XML part.
    ///
    /// Every element, attribute, namespace declaration, and run of text counts one record, and
    /// each is charged to `budget` at its size in the tree. Elements may nest `max_depth`
    /// controls deep, which the depth of the XML follows. A part that is cut or broken after its
    /// root began keeps the tree up to there. Whitespace between elements is dropped unless the
    /// parent is one of `keep_blank`.
    pub(crate) fn parse(
        bytes: &[u8],
        max_depth: usize,
        budget: &mut Budget,
        keep_blank: &[&str],
    ) -> Result<Self, Error> {
        let text = decode(bytes);
        let mut tree = Self {
            nodes: Vec::new(),
            attributes: Vec::new(),
            pool: String::new(),
            root: 0,
        };
        let depth = max_depth
            .saturating_mul(MAX_DEPTH_PER_LEVEL)
            .saturating_add(DEPTH_SLACK);
        let mut parsing = Parsing {
            open: Vec::new(),
            top: Chain::EMPTY,
            root: None,
            scopes: Scopes::default(),
            depth,
            keep_blank,
        };
        let outcome = parsing.read(&text, &mut tree, budget);
        match outcome {
            Ok(()) => {}
            Err(failure) => {
                let Failure::Syntax(message) = failure else {
                    return Err(failure.into_error());
                };
                if parsing.root.is_none() && parsing.open.is_empty() {
                    return Err(Error::new(
                        ErrorKind::Damaged,
                        format!("a part is not XML: {message}"),
                    ));
                }
                while let Some(closed) = parsing.open.pop() {
                    parsing.close(&mut tree, closed);
                }
            }
        }
        let root = parsing
            .root
            .ok_or_else(|| Error::new(ErrorKind::Damaged, "a part has no root element"))?;
        tree.root = root;
        Ok(tree)
    }

    /// The root element.
    pub(crate) fn root(&self) -> Option<Element<'_>> {
        match self.nodes.get(self.root) {
            Some(NodeData::Element(data)) => Some(Element { tree: self, data }),
            _ => None,
        }
    }

    fn name_of(&self, span: (u32, u32)) -> &str {
        text_of(&self.pool, span)
    }

    fn add_text(
        &mut self,
        chain: &mut Chain,
        chunk: &str,
        budget: &mut Budget,
    ) -> Result<(), Error> {
        let end = self.pool.len();
        budget.bytes(chunk.len().saturating_mul(POOL_SLACK));
        paid(budget)?;
        if let Some(NodeData::Text(last)) = self.nodes.get_mut(chain.last as usize)
            && last.span.0 as usize + last.span.1 as usize == end
        {
            let len = index_of(chunk.len().saturating_add(last.span.1 as usize))?;
            index_of(end.saturating_add(chunk.len()))?;
            last.span.1 = len;
            self.pool.push_str(chunk);
            return Ok(());
        }
        budget.record();
        budget.node::<NodeData>(0);
        paid(budget)?;
        let start = index_of(end)?;
        let len = index_of(chunk.len())?;
        index_of(end.saturating_add(chunk.len()))?;
        self.pool.push_str(chunk);
        let index = index_of(self.nodes.len())?;
        self.nodes.push(NodeData::Text(TextData {
            span: (start, len),
            next: NONE,
        }));
        self.link(chain, index);
        Ok(())
    }

    fn pool_span(&mut self, value: &str) -> Result<(u32, u32), Error> {
        let start = index_of(self.pool.len())?;
        let len = index_of(value.len())?;
        index_of(self.pool.len().saturating_add(value.len()))?;
        self.pool.push_str(value);
        Ok((start, len))
    }

    fn link(&mut self, chain: &mut Chain, node: u32) {
        match self.nodes.get_mut(chain.last as usize) {
            Some(last) => last.set_next(node),
            None => chain.first = node,
        }
        chain.last = node;
    }
}

impl<'t> Element<'t> {
    /// The family of its namespace.
    pub(crate) fn ns(self) -> Ns {
        self.data.ns
    }

    /// Its name without the prefix.
    pub(crate) fn name(self) -> &'t str {
        self.tree.name_of(self.data.name)
    }

    /// Whether it has the namespace family and name.
    pub(crate) fn is(self, ns: Ns, name: &str) -> bool {
        self.data.ns == ns && self.name() == name
    }

    /// The value of the first attribute with that name, ignoring its prefix.
    pub(crate) fn attribute(self, name: &str) -> Option<&'t str> {
        let tree = self.tree;
        let first = self.data.attributes.0 as usize;
        let end = first.saturating_add(self.data.attributes.1 as usize);
        tree.attributes
            .get(first..end)?
            .iter()
            .find(|attribute| tree.name_of(attribute.name) == name)
            .map(|attribute| text_of(&tree.pool, attribute.value))
    }

    /// The attribute with that name read as an unsigned integer, or `None` when it is missing or
    /// not one.
    pub(crate) fn number(self, name: &str) -> Option<u32> {
        self.attribute(name)
            .and_then(|text| text.trim().parse().ok())
    }

    /// The children in document order.
    pub(crate) fn children(self) -> Children<'t> {
        Children {
            tree: self.tree,
            next: self.data.first_child,
        }
    }

    /// The child elements in document order.
    pub(crate) fn elements(self) -> impl Iterator<Item = Element<'t>> {
        self.children().filter_map(|child| match child {
            Child::Element(element) => Some(element),
            Child::Text(_) => None,
        })
    }

    /// The first child element with the namespace family and name.
    pub(crate) fn child(self, ns: Ns, name: &str) -> Option<Element<'t>> {
        self.elements().find(|element| element.is(ns, name))
    }

    /// The character data directly inside, joined.
    pub(crate) fn text(self) -> String {
        let mut out = String::new();
        for child in self.children() {
            if let Child::Text(text) = child {
                out.push_str(text);
            }
        }
        out
    }
}

impl<'t> Iterator for Children<'t> {
    type Item = Child<'t>;

    fn next(&mut self) -> Option<Child<'t>> {
        crate::work::add(1);
        let node = self.tree.nodes.get(self.next as usize)?;
        match node {
            NodeData::Element(data) => {
                self.next = data.next;
                Some(Child::Element(Element {
                    tree: self.tree,
                    data,
                }))
            }
            NodeData::Text(data) => {
                self.next = data.next;
                Some(Child::Text(text_of(&self.tree.pool, data.span)))
            }
        }
    }
}

#[derive(Default)]
struct Scopes {
    by_prefix: HashMap<Box<str>, Vec<Ns>>,
    log: Vec<Box<str>>,
}

impl Scopes {
    fn declare(&mut self, prefix: &str, ns: Ns) {
        self.by_prefix.entry(prefix.into()).or_default().push(ns);
        self.log.push(prefix.into());
    }

    fn undo(&mut self, until: usize) {
        while self.log.len() > until {
            let Some(prefix) = self.log.pop() else {
                break;
            };
            if let Some(stack) = self.by_prefix.get_mut(&prefix) {
                stack.pop();
                if stack.is_empty() {
                    self.by_prefix.remove(&prefix);
                }
            }
        }
    }

    fn resolve(&self, prefix: &str) -> Ns {
        match self.by_prefix.get(prefix).and_then(|stack| stack.last()) {
            Some(ns) => *ns,
            None if prefix.is_empty() => Ns::None,
            None => Ns::Other,
        }
    }
}

enum Failure {
    Syntax(String),
    Limit(Error),
}

impl Failure {
    fn into_error(self) -> Error {
        match self {
            Self::Syntax(message) => Error::new(ErrorKind::Damaged, message),
            Self::Limit(error) => error,
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Limit(error)
    }
}

fn syntax(error: impl std::fmt::Display) -> Failure {
    Failure::Syntax(error.to_string())
}

struct Parsing<'k> {
    open: Vec<Open>,
    top: Chain,
    root: Option<usize>,
    scopes: Scopes,
    depth: usize,
    keep_blank: &'k [&'k str],
}

impl Parsing<'_> {
    fn read(&mut self, text: &str, tree: &mut Tree, budget: &mut Budget) -> Result<(), Failure> {
        let mut reader = Reader::from_str(text);
        loop {
            crate::work::add(1);
            let event = reader.read_event().map_err(syntax)?;
            match event {
                Event::Start(start) => self.start(&start, tree, budget, false)?,
                Event::Empty(start) => self.start(&start, tree, budget, true)?,
                Event::End(_) => {
                    let Some(closed) = self.open.pop() else {
                        return Err(syntax("an end tag closes no element"));
                    };
                    self.close(tree, closed);
                }
                Event::Text(chunk) => {
                    let content = chunk.xml10_content();
                    self.text(tree, &content, budget)?;
                }
                Event::CData(chunk) => {
                    let content = chunk.xml10_content();
                    self.text(tree, &content, budget)?;
                }
                Event::GeneralRef(reference) => {
                    let resolved = match reference.resolve_char_ref() {
                        Ok(Some(character)) => Some(character.to_string()),
                        _ => resolve_predefined_entity(&reference).map(str::to_string),
                    };
                    if let Some(resolved) = resolved {
                        self.text(tree, &resolved, budget)?;
                    }
                }
                Event::DocType(_) => return Err(syntax("a part declares a document type")),
                Event::Eof => break,
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
            }
        }
        if self.open.is_empty() {
            Ok(())
        } else {
            Err(syntax("the part ends inside an element"))
        }
    }

    fn start(
        &mut self,
        start: &BytesStart<'_>,
        tree: &mut Tree,
        budget: &mut Budget,
        empty: bool,
    ) -> Result<(), Failure> {
        if self.open.len() >= self.depth {
            return Err(Failure::Limit(Error::new(
                ErrorKind::LimitExceeded,
                "XML nests deeper than the limits allow",
            )));
        }
        if self.open.is_empty() && self.root.is_some() {
            return Err(syntax("the part has more than one root element"));
        }
        budget.record();
        budget.node::<NodeData>(0);
        paid(budget)?;
        let declared_before = self.scopes.log.len();
        let first_attribute = index_of(tree.attributes.len())?;
        let mut attributes = 0usize;
        let mut attribute_list = start.attributes();
        attribute_list.with_checks(false);
        for attribute in attribute_list {
            let attribute = attribute.map_err(syntax)?;
            let key = Cow::Borrowed(attribute.key.0);
            let value = attribute_value(&attribute);
            budget.record();
            if key == XMLNS {
                budget.bytes(NAMESPACE_ENTRY);
                paid(budget)?;
                self.scopes.declare("", Ns::of(&value));
            } else if let Some(prefix) = key.strip_prefix("xmlns:") {
                budget.bytes(NAMESPACE_ENTRY.saturating_add(prefix.len().saturating_mul(2)));
                paid(budget)?;
                self.scopes.declare(prefix, Ns::of(&value));
            } else {
                let local_key = key.rsplit(':').next().unwrap_or(&key);
                let pooled = local_key.len().saturating_add(value.len());
                budget.node::<AttributeData>(pooled.saturating_mul(POOL_SLACK));
                paid(budget)?;
                let name = tree.pool_span(local_key)?;
                let value = tree.pool_span(&value)?;
                tree.attributes.push(AttributeData { name, value });
                attributes = attributes.saturating_add(1);
            }
        }
        index_of(tree.attributes.len())?;
        let name = start.name();
        let prefix = name
            .prefix()
            .map(|prefix| prefix.into_inner())
            .unwrap_or_default();
        let ns = self.scopes.resolve(prefix);
        let local = name.local_name().into_inner();
        budget.bytes(local.len().saturating_mul(POOL_SLACK));
        paid(budget)?;
        let name = tree.pool_span(local)?;
        let node = index_of(tree.nodes.len())?;
        tree.nodes.push(NodeData::Element(ElementData {
            ns,
            name,
            attributes: (
                first_attribute,
                u32::try_from(attributes).unwrap_or(u32::MAX),
            ),
            first_child: NONE,
            next: NONE,
        }));
        let open = Open {
            node,
            children: Chain::EMPTY,
            declared: declared_before,
        };
        if empty {
            self.close(tree, open);
        } else {
            self.open.push(open);
        }
        Ok(())
    }

    fn close(&mut self, tree: &mut Tree, closed: Open) {
        self.scopes.undo(closed.declared);
        if let Some(NodeData::Element(element)) = tree.nodes.get_mut(closed.node as usize) {
            element.first_child = closed.children.first;
        }
        let mut chain = match self.open.last_mut() {
            Some(parent) => std::mem::replace(&mut parent.children, Chain::EMPTY),
            None => std::mem::replace(&mut self.top, Chain::EMPTY),
        };
        tree.link(&mut chain, closed.node);
        match self.open.last_mut() {
            Some(parent) => parent.children = chain,
            None => {
                self.top = chain;
                self.root = usize::try_from(closed.node).ok();
            }
        }
    }

    fn text(&mut self, tree: &mut Tree, chunk: &str, budget: &mut Budget) -> Result<(), Failure> {
        let Some(parent) = self.open.last_mut() else {
            return Ok(());
        };
        if chunk.chars().all(char::is_whitespace) {
            let keeps = match tree.nodes.get(parent.node as usize) {
                Some(NodeData::Element(element)) => {
                    self.keep_blank.contains(&tree.name_of(element.name))
                }
                _ => false,
            };
            if !keeps {
                return Ok(());
            }
        }
        let cleaned = without_unreadable_characters(chunk);
        tree.add_text(&mut parent.children, &cleaned, budget)?;
        Ok(())
    }
}

fn attribute_value<'a>(
    attribute: &'a quick_xml::events::attributes::Attribute<'_>,
) -> Cow<'a, str> {
    match attribute.normalized_value(quick_xml::XmlVersion::Implicit1_0) {
        Ok(value) => Cow::Owned(without_unreadable_characters(&value).into_owned()),
        Err(_) => attribute.value.clone(),
    }
}

fn without_unreadable_characters(text: &str) -> Cow<'_, str> {
    crate::source::without(text, |character| {
        (character < ' ' && !matches!(character, '\t' | '\n' | '\r'))
            || crate::source::is_noncharacter(character)
    })
}

fn decode(bytes: &[u8]) -> Cow<'_, str> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes)
}

#[cfg(test)]
#[path = "xml.test.rs"]
mod tests;
