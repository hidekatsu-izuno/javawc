//! Incremental validation of the internal DTD alongside fastxml's event parser.
//!
//! Fastxml validates DOCTYPE syntax internally and omits it from the public
//! event stream. Observe only a bounded decoded prefix until the first element.

mod grammar;

use std::{borrow::Cow, cell::RefCell, io, io::Read};

use fastxml::event::XmlEvent;
use javawc::wasm::archive_runtime::sax as abi;

use grammar::{Content, Grammar};

type SendEvent<'a> = dyn FnMut(i32, &[String], i32, i32) -> io::Result<()> + 'a;
const MAX_PROLOG: usize = 256 * 1024;

#[derive(Default)]
pub(super) struct Prolog {
    bytes: Vec<u8>,
    done: bool,
}

pub(super) struct Observe<'a, R> {
    pub(super) input: R,
    pub(super) prolog: Option<&'a RefCell<Prolog>>,
}

impl<R: Read> Read for Observe<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = self.input.read(buffer)?;
        if let Some(prolog) = self.prolog {
            let mut prolog = prolog.borrow_mut();
            if !prolog.done {
                let remaining = MAX_PROLOG - prolog.bytes.len();
                prolog.bytes.extend_from_slice(&buffer[..n.min(remaining)]);
            }
        }
        Ok(n)
    }
}

impl Prolog {
    fn grammar(&mut self) -> io::Result<Option<Grammar>> {
        self.done = true;
        let bytes = std::mem::take(&mut self.bytes);
        let prefix = std::str::from_utf8(&bytes)
            .unwrap_or_else(|error| std::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap());
        Grammar::parse(prefix)
    }
}

#[derive(Default)]
pub(super) struct Validator {
    grammar: Option<Grammar>,
    initialized: bool,
    elements: Vec<Element>,
}

struct Element {
    name: String,
    states: Vec<usize>,
    invalid: bool,
}

pub(super) enum Event {
    Unchanged,
    Attributes(Vec<(String, String)>, Vec<String>),
    Whitespace,
}

impl Validator {
    pub(super) fn accept(
        &mut self,
        event: &XmlEvent,
        prolog: &RefCell<Prolog>,
        send: &mut SendEvent<'_>,
    ) -> io::Result<Event> {
        match event {
            XmlEvent::StartElement {
                name,
                prefix,
                attributes,
                namespace_decls,
                line,
                column,
                ..
            } => {
                let name = prefix
                    .as_ref()
                    .map_or_else(|| name.to_string(), |prefix| format!("{prefix}:{name}"));
                let line = line
                    .and_then(|value| i32::try_from(value).ok())
                    .unwrap_or(0);
                let column = column
                    .and_then(|value| i32::try_from(value).ok())
                    .unwrap_or(0);
                let mut error =
                    |message: String| send(abi::VALIDITY_ERROR, &[message], line, column);
                if !self.initialized {
                    self.grammar = prolog.borrow_mut().grammar()?;
                    self.initialized = true;
                    let root = self.grammar.as_ref().map(|grammar| grammar.root.as_str());
                    if root != Some(&name) {
                        let root = root.unwrap_or("null");
                        error(format!(
                            "Document root element \"{name}\", must match DOCTYPE root \"{root}\"."
                        ))?;
                    }
                    if self.grammar.is_none() {
                        error("Document is invalid: no grammar found.".into())?;
                    }
                }
                let Some(grammar) = &self.grammar else {
                    return Ok(Event::Unchanged);
                };
                if let Some(parent) = self.elements.last_mut()
                    && let Some(content) = grammar.elements.get(&parent.name)
                {
                    match &content.model {
                        Content::Any => {}
                        Content::Empty => parent.invalid = true,
                        Content::Mixed(names) => parent.invalid |= !names.contains(&name),
                        Content::Children(matcher) => {
                            parent.states = matcher.advance(&parent.states, &name);
                            parent.invalid |= parent.states.is_empty();
                        }
                    }
                }
                let mut defaults = Vec::new();
                let states = if let Some(declaration) = grammar.elements.get(&name) {
                    declaration.model.start()
                } else {
                    error(format!("Element type \"{name}\" must be declared."))?;
                    Vec::new()
                };
                let mut present: Vec<_> = attributes
                    .iter()
                    .map(|(name, value)| (Cow::Borrowed(name.as_str()), value.as_str()))
                    .collect();
                present.extend(namespace_decls.iter().map(|namespace| {
                    let key = if namespace.prefix().is_empty() {
                        Cow::Borrowed("xmlns")
                    } else {
                        Cow::Owned(format!("xmlns:{}", namespace.prefix()))
                    };
                    (key, namespace.uri())
                }));
                let declared = grammar.attributes.get(&name).map_or(&[][..], Vec::as_slice);
                for (key, default) in declared {
                    let actual = present
                        .iter()
                        .find(|(name, _)| name == key.as_str())
                        .map(|(_, value)| *value);
                    match (actual, default) {
                        (None, grammar::Attribute::Required) => error(format!(
                            "Attribute \"{key}\" is required and must be specified for element type \"{name}\"."
                        ))?,
                        (
                            None,
                            grammar::Attribute::Default(value) | grammar::Attribute::Fixed(value),
                        ) => {
                            defaults.push((key.clone(), value.clone()));
                        }
                        (Some(actual), grammar::Attribute::Fixed(value)) if actual != value => {
                            error(format!(
                                "Attribute \"{key}\" with value \"{actual}\" must have a value of \"{value}\"."
                            ))?;
                        }
                        _ => {}
                    }
                }
                for (key, _) in &present {
                    if !declared.iter().any(|(name, _)| name == key.as_ref()) {
                        error(format!(
                            "Attribute \"{key}\" must be declared for element type \"{name}\"."
                        ))?;
                    }
                }
                self.elements.push(Element {
                    name,
                    states,
                    invalid: false,
                });
                if !declared.is_empty() {
                    return Ok(Event::Attributes(
                        defaults,
                        declared.iter().map(|(name, _)| name.clone()).collect(),
                    ));
                }
            }
            XmlEvent::EndElement { .. } => {
                let Some(element) = self.elements.pop() else {
                    return Ok(Event::Unchanged);
                };
                let Some(declaration) = self
                    .grammar
                    .as_ref()
                    .and_then(|grammar| grammar.elements.get(&element.name))
                else {
                    return Ok(Event::Unchanged);
                };
                let cause = if element.invalid {
                    Some("must match")
                } else if !declaration.model.accepts(&element.states) {
                    Some("is incomplete, it must match")
                } else {
                    None
                };
                if let Some(cause) = cause {
                    send(
                        abi::VALIDITY_ERROR,
                        &[format!(
                            "The content of element type \"{}\" {cause} \"{}\".",
                            element.name, declaration.syntax
                        )],
                        0,
                        0,
                    )?;
                }
            }
            XmlEvent::Text(value) | XmlEvent::CData(value) => {
                let Some(element) = self.elements.last_mut() else {
                    return Ok(Event::Unchanged);
                };
                let Some(declaration) = self
                    .grammar
                    .as_ref()
                    .and_then(|grammar| grammar.elements.get(&element.name))
                else {
                    return Ok(Event::Unchanged);
                };
                match &declaration.model {
                    Content::Empty => {
                        element.invalid |= matches!(event, XmlEvent::CData(_)) || !value.is_empty();
                    }
                    Content::Children(_) => {
                        let spaces = value
                            .bytes()
                            .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
                        if matches!(event, XmlEvent::Text(_)) && spaces {
                            return Ok(Event::Whitespace);
                        }
                        element.invalid |= !value.is_empty();
                    }
                    Content::Any | Content::Mixed(_) => {}
                }
            }
            XmlEvent::Comment(_) | XmlEvent::ProcessingInstruction { .. } => {
                if let Some(element) = self.elements.last()
                    && self
                        .grammar
                        .as_ref()
                        .and_then(|grammar| grammar.elements.get(&element.name))
                        .is_some_and(|declaration| matches!(declaration.model, Content::Empty))
                {
                    let kind = if matches!(event, XmlEvent::Comment(_)) {
                        "comment"
                    } else {
                        "processing instruction"
                    };
                    send(
                        abi::VALIDITY_ERROR,
                        &[format!(
                            "The content of element type \"{}\" must match \"EMPTY\".  Children of type \"{kind}\" are not allowed.",
                            element.name
                        )],
                        0,
                        0,
                    )?;
                }
            }
            _ => {}
        }
        Ok(Event::Unchanged)
    }
}
