use std::borrow::Cow;
use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::BytesStart;
use quick_xml::events::Event;
use quick_xml::events::attributes::Attribute;
use quick_xml::name::QName;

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
const MAX_BORROWABLE: usize = (u32::MAX / 2) as usize;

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
    /// DrawingML charts.
    Chart,
    /// DrawingML text and shapes inside a chart.
    Drawing,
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
            "http://schemas.openxmlformats.org/drawingml/2006/chart"
            | "http://purl.oclc.org/ooxml/drawingml/chart" => Self::Chart,
            "http://schemas.openxmlformats.org/drawingml/2006/main"
            | "http://purl.oclc.org/ooxml/drawingml/main" => Self::Drawing,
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

/// A parsed XML part: elements, attributes, and text in one arena. A name or value that the
/// part spells as the tree needs it stays where the part has it, and only a changed one is
/// copied.
#[derive(Debug)]
pub(crate) struct Tree<'s> {
    nodes: Vec<NodeData>,
    attributes: Vec<AttributeData>,
    strings: Strings<'s>,
    root: usize,
}

#[derive(Debug)]
struct Strings<'s> {
    source: Cow<'s, str>,
    borrowable: usize,
    changed: String,
}

fn string_at<'a>(
    source: &'a str,
    borrowable: usize,
    changed: &'a str,
    span: (u32, u32),
) -> &'a str {
    let start = span.0 as usize;
    let (text, start) = match start.checked_sub(borrowable) {
        Some(start) => (changed, start),
        None => (source, start),
    };
    text.get(start..start.saturating_add(span.1 as usize))
        .unwrap_or_default()
}

impl Strings<'_> {
    fn get(&self, span: (u32, u32)) -> &str {
        string_at(&self.source, self.borrowable, &self.changed, span)
    }
}

struct Building<'t> {
    nodes: Vec<NodeData>,
    attributes: Vec<AttributeData>,
    source: &'t str,
    borrowable: usize,
    changed: String,
    pooled: usize,
}

/// An element of a [`Tree`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Element<'t> {
    tree: &'t Tree<'t>,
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
    tree: &'t Tree<'t>,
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

impl<'s> Tree<'s> {
    /// Parses `bytes` as one XML part.
    ///
    /// Every element, attribute, namespace declaration, and run of text counts one record, and
    /// each is charged to `budget` at its size in the tree. Elements may nest `max_depth`
    /// controls deep, which the depth of the XML follows. A part that is cut or broken after its
    /// root began keeps the tree up to there. Whitespace between elements is dropped unless the
    /// parent is one of `keep_blank`.
    pub(crate) fn parse(
        bytes: &'s [u8],
        max_depth: usize,
        budget: &mut Budget,
        keep_blank: &[&str],
    ) -> Result<Self, Error> {
        let source = decode(bytes);
        let borrowable = if source.len() <= MAX_BORROWABLE {
            source.len()
        } else {
            0
        };
        let mut tree = Building {
            nodes: Vec::new(),
            attributes: Vec::new(),
            source: &source,
            borrowable,
            changed: String::new(),
            pooled: 0,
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
        let outcome = parsing.read(&source, &mut tree, budget);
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
        let Building {
            nodes,
            attributes,
            changed,
            ..
        } = tree;
        Ok(Self {
            nodes,
            attributes,
            strings: Strings {
                source,
                borrowable,
                changed,
            },
            root,
        })
    }

    /// The root element.
    pub(crate) fn root(&self) -> Option<Element<'_>> {
        match self.nodes.get(self.root) {
            Some(NodeData::Element(data)) => Some(Element { tree: self, data }),
            _ => None,
        }
    }

    fn name_of(&self, span: (u32, u32)) -> &str {
        self.strings.get(span)
    }
}

impl Building<'_> {
    fn get(&self, span: (u32, u32)) -> &str {
        string_at(self.source, self.borrowable, &self.changed, span)
    }

    fn place_in_source(&self, value: &str) -> Option<usize> {
        let at = value
            .as_ptr()
            .addr()
            .checked_sub(self.source.as_ptr().addr())?;
        (at.saturating_add(value.len()) <= self.borrowable).then_some(at)
    }

    fn end_of_changed(&self) -> Result<u32, Error> {
        index_of(self.borrowable.saturating_add(self.changed.len()))
    }

    fn add_text(
        &mut self,
        chain: &mut Chain,
        chunk: &str,
        budget: &mut Budget,
    ) -> Result<(), Error> {
        budget.bytes(chunk.len().saturating_mul(POOL_SLACK));
        budget.check()?;
        if let Some(NodeData::Text(last)) = self.nodes.get(chain.last as usize) {
            let span = last.span;
            let len = index_of(chunk.len().saturating_add(span.1 as usize))?;
            index_of(self.pooled.saturating_add(chunk.len()))?;
            let start = self.grown_in_changed(span, chunk)?;
            self.pooled = self.pooled.saturating_add(chunk.len());
            if let Some(NodeData::Text(last)) = self.nodes.get_mut(chain.last as usize) {
                last.span = (start, len);
            }
            return Ok(());
        }
        budget.record();
        budget.node::<NodeData>(0);
        budget.check()?;
        let span = self.pool_span(chunk)?;
        let index = index_of(self.nodes.len())?;
        self.nodes
            .push(NodeData::Text(TextData { span, next: NONE }));
        self.link(chain, index);
        Ok(())
    }

    fn grown_in_changed(&mut self, span: (u32, u32), chunk: &str) -> Result<u32, Error> {
        let first = span.0 as usize;
        let len = span.1 as usize;
        let in_changed = first.checked_sub(self.borrowable);
        let ends_changed =
            in_changed.is_some_and(|from| from.saturating_add(len) == self.changed.len());
        let start = if ends_changed {
            span.0
        } else {
            let start = self.end_of_changed()?;
            match in_changed {
                Some(from) => self
                    .changed
                    .extend_from_within(from..from.saturating_add(len)),
                None => self.changed.push_str(
                    self.source
                        .get(first..first.saturating_add(len))
                        .unwrap_or_default(),
                ),
            }
            start
        };
        self.changed.push_str(chunk);
        self.end_of_changed()?;
        Ok(start)
    }

    fn pool_span(&mut self, value: &str) -> Result<(u32, u32), Error> {
        let pooled = self.pooled.saturating_add(value.len());
        index_of(pooled)?;
        self.pooled = pooled;
        let len = index_of(value.len())?;
        if let Some(at) = self.place_in_source(value) {
            return Ok((index_of(at)?, len));
        }
        let start = self.end_of_changed()?;
        self.changed.push_str(value);
        self.end_of_changed()?;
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
            .map(|attribute| tree.strings.get(attribute.value))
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
                Some(Child::Text(self.tree.strings.get(data.span)))
            }
        }
    }
}

#[derive(Default)]
struct Scopes {
    by_prefix: HashMap<Box<str>, Vec<Ns>>,
    log: Vec<Box<str>>,
    resolved: Option<(String, Ns)>,
}

impl Scopes {
    fn declare(&mut self, prefix: &str, ns: Ns) {
        self.by_prefix.entry(prefix.into()).or_default().push(ns);
        self.log.push(prefix.into());
        self.resolved = None;
    }

    fn undo(&mut self, until: usize) {
        while self.log.len() > until {
            let Some(prefix) = self.log.pop() else {
                break;
            };
            self.resolved = None;
            if let Some(stack) = self.by_prefix.get_mut(&prefix) {
                stack.pop();
                if stack.is_empty() {
                    self.by_prefix.remove(&prefix);
                }
            }
        }
    }

    fn resolve(&mut self, prefix: &str) -> Ns {
        if let Some((last, ns)) = &self.resolved
            && last == prefix
        {
            return *ns;
        }
        let ns = match self.by_prefix.get(prefix).and_then(|stack| stack.last()) {
            Some(ns) => *ns,
            None if prefix.is_empty() => Ns::None,
            None => Ns::Other,
        };
        let mut last = self
            .resolved
            .take()
            .map(|(last, _)| last)
            .unwrap_or_default();
        last.clear();
        last.push_str(prefix);
        self.resolved = Some((last, ns));
        ns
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
    fn read(
        &mut self,
        text: &str,
        tree: &mut Building<'_>,
        budget: &mut Budget,
    ) -> Result<(), Failure> {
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
        tree: &mut Building<'_>,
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
        budget.check()?;
        let declared_before = self.scopes.log.len();
        let first_attribute = index_of(tree.attributes.len())?;
        let mut attributes = 0usize;
        for attribute in Spelled::of(start.attributes_raw()) {
            let Some(attribute) = attribute else {
                return Err(first_attribute_failure(start));
            };
            let key = attribute.key;
            let value = if attribute.plain {
                Cow::Borrowed(attribute.value)
            } else {
                attribute_value(&Attribute {
                    key: QName(key),
                    value: Cow::Borrowed(attribute.value),
                })
            };
            budget.record();
            if key == XMLNS {
                budget.bytes(NAMESPACE_ENTRY);
                budget.check()?;
                self.scopes.declare("", Ns::of(&value));
            } else if let Some(prefix) = key.strip_prefix("xmlns:") {
                budget.bytes(NAMESPACE_ENTRY.saturating_add(prefix.len().saturating_mul(2)));
                budget.check()?;
                self.scopes.declare(prefix, Ns::of(&value));
            } else {
                let after_prefix = key
                    .bytes()
                    .rposition(|byte| byte == b':')
                    .map_or(0, |colon| colon.saturating_add(1));
                let local_key = key.get(after_prefix..).unwrap_or(key);
                let pooled = local_key.len().saturating_add(value.len());
                budget.node::<AttributeData>(pooled.saturating_mul(POOL_SLACK));
                budget.check()?;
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
        budget.check()?;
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

    fn close(&mut self, tree: &mut Building<'_>, closed: Open) {
        self.scopes.undo(closed.declared);
        if let Some(NodeData::Element(element)) = tree.nodes.get_mut(closed.node as usize) {
            element.first_child = closed.children.first;
        }
        let chain = match self.open.last_mut() {
            Some(parent) => &mut parent.children,
            None => &mut self.top,
        };
        tree.link(chain, closed.node);
        if self.open.is_empty() {
            self.root = usize::try_from(closed.node).ok();
        }
    }

    fn text(
        &mut self,
        tree: &mut Building<'_>,
        chunk: &str,
        budget: &mut Budget,
    ) -> Result<(), Failure> {
        let Some(parent) = self.open.last_mut() else {
            return Ok(());
        };
        if chunk.chars().all(char::is_whitespace) {
            let keeps = match tree.nodes.get(parent.node as usize) {
                Some(NodeData::Element(element)) => {
                    self.keep_blank.contains(&tree.get(element.name))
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

struct Spelled<'a> {
    rest: &'a str,
}

struct SpelledAttribute<'a> {
    key: &'a str,
    value: &'a str,
    plain: bool,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\r' | b'\n' | b'\t')
}

impl<'a> Spelled<'a> {
    fn of(rest: &'a str) -> Self {
        Self { rest }
    }

    fn read(&mut self) -> Option<Option<SpelledAttribute<'a>>> {
        let whole = self.rest;
        let bytes = whole.as_bytes();
        let malformed = Some(None);
        let key_start = bytes.iter().position(|byte| !is_space(*byte))?;
        let mut at = key_start.saturating_add(1);
        while bytes
            .get(at)
            .is_some_and(|byte| *byte != b'=' && !is_space(*byte))
        {
            at = at.saturating_add(1);
        }
        let key_end = at;
        while bytes.get(at).is_some_and(|byte| is_space(*byte)) {
            at = at.saturating_add(1);
        }
        if bytes.get(at) != Some(&b'=') {
            return malformed;
        }
        at = at.saturating_add(1);
        while bytes.get(at).is_some_and(|byte| is_space(*byte)) {
            at = at.saturating_add(1);
        }
        let quote = match bytes.get(at) {
            Some(quote @ (b'"' | b'\'')) => *quote,
            _ => return malformed,
        };
        let value_start = at.saturating_add(1);
        let mut plain = true;
        let mut value_end = value_start;
        loop {
            match bytes.get(value_end) {
                None => return malformed,
                Some(byte) if *byte == quote => break,
                Some(byte) => plain &= (b' '..0x80).contains(byte) && *byte != b'&',
            }
            value_end = value_end.saturating_add(1);
        }
        self.rest = whole.get(value_end.saturating_add(1)..).unwrap_or_default();
        Some(Some(SpelledAttribute {
            key: whole.get(key_start..key_end)?,
            value: whole.get(value_start..value_end)?,
            plain,
        }))
    }
}

impl<'a> Iterator for Spelled<'a> {
    type Item = Option<SpelledAttribute<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        let read = self.read();
        if !matches!(read, Some(Some(_))) {
            self.rest = "";
        }
        read
    }
}

fn first_attribute_failure(start: &BytesStart<'_>) -> Failure {
    let mut attributes = start.attributes();
    attributes.with_checks(false);
    match attributes.find_map(Result::err) {
        Some(failure) => syntax(failure),
        None => syntax("an attribute is malformed"),
    }
}

fn attribute_value<'a>(attribute: &Attribute<'a>) -> Cow<'a, str> {
    match attribute.normalized_value(quick_xml::XmlVersion::Implicit1_0) {
        Ok(Cow::Borrowed(value)) => without_unreadable_characters(value),
        Ok(Cow::Owned(value)) => Cow::Owned(without_unreadable_characters(&value).into_owned()),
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
    match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(text),
        Err(_) => String::from_utf8_lossy(bytes),
    }
}

#[cfg(test)]
#[path = "xml.test.rs"]
mod tests;
