//! Local JAXP schema compilation and validation. Never resolve external schema hints.
pub(super) mod locations;
mod qnames;
mod resolver;
use super::*;
use fastxml::schema::{Schema, Validator};
pub(super) use qnames::Grammar;
pub(super) use resolver::EventSources;

fn input<T>(caller: &Caller<'_, T>, handle: &Handle) -> Result<Option<Vec<u8>>> {
    // DOMSource and decoded SAX input already have a namespace-aware tree.
    if let Some(Node::Xml(xml)) = handle.data(caller)?.and_then(|v| v.downcast_ref::<Node>()) {
        return Ok(xml.schema_source());
    }
    let mut buffer = data::<Input, _>(caller, handle)?
        .lock()
        .expect("XML input buffer");
    let input = std::mem::replace(&mut *buffer, InputData::Bytes(Vec::new()));
    drop(buffer);
    Ok(match input {
        InputData::Bytes(bytes) => xml_input::document_bytes(bytes).map(|v| v.0),
        InputData::Chars(chars) => String::from_utf16(&chars).ok().map(String::into_bytes),
    })
}

fn namespace(bytes: &[u8], facets: &mut qnames::Facets) -> Option<String> {
    let tree = fastxml::Parser::from_reader(bytes).parse().ok()?;
    let root = tree.get_root_element_ro().ok()?;
    if root.get_name() != "schema"
        || root.get_namespace_uri().as_deref() != Some("http://www.w3.org/2001/XMLSchema")
    {
        return None;
    }
    // Loading dependencies requires an application-supplied resolver.
    if root.get_child_nodes().iter().any(|child| {
        child.is_element() && matches!(child.get_name().as_str(), "include" | "import" | "redefine")
    }) {
        return None;
    }
    let ns = root.get_attribute("targetNamespace").unwrap_or_default();
    if memchr::memmem::find(bytes, b"enumeration").is_some() {
        facets.collect(&root, &ns);
    }
    Some(ns)
}

fn compile(bytes: Vec<u8>) -> Option<Grammar> {
    let mut facets = qnames::Facets::default();
    namespace(&bytes, &mut facets)?;
    facets.finish(Schema::from_xsd(bytes).ok()?)
}

#[derive(Default)]
struct Sources {
    facets: qnames::Facets,
    namespaces: std::collections::HashSet<String>,
    builder: fastxml::schema::SchemaBuilder,
}

impl Sources {
    fn add(&mut self, bytes: Vec<u8>) -> Option<()> {
        let mut facets = qnames::Facets::default();
        let ns = namespace(&bytes, &mut facets)?;
        // Xerces retains the first grammar per target namespace.
        if self.namespaces.insert(ns) {
            self.facets.merge(facets);
            let uri = format!("urn:javawc:source:{}", self.namespaces.len());
            self.builder = std::mem::take(&mut self.builder).add(uri, bytes);
        }
        Some(())
    }
}

#[derive(Clone)]
pub(super) struct Diagnostic {
    pub message: Arc<str>,
    pub position: (i32, i32),
    pub ids: Option<locations::Ids>,
}

pub(super) fn position(line: Option<usize>, column: Option<usize>) -> (i32, i32) {
    let number = |n: Option<usize>| n.and_then(|n| i32::try_from(n).ok()).unwrap_or(-1);
    (number(line), number(column))
}

fn validate_input(
    bytes: &[u8],
    schema: &Arc<Grammar>,
    source: &[locations::Span],
) -> Option<Vec<Diagnostic>> {
    if schema.has_checks() {
        return dom::parse_characters(std::str::from_utf8(bytes).ok()?, true)?.apply_schema(schema);
    }
    diagnostics(bytes, schema, source)
}

// Keep the report separate from the builder. Handlers can re-enter the
// runtime, throw, or start another validation without sharing a cursor.
pub(super) fn diagnostics(
    bytes: &[u8],
    schema: &Arc<Grammar>,
    source: &[locations::Span],
) -> Option<Vec<Diagnostic>> {
    remaining(bytes, schema, source, &[])
}

// Per-tag diagnostics already handled by ValidatorHandler. Positions
// alone cannot identify a tag when the SAX reader has no locator.
pub(super) mod checked {
    pub const ATTRIBUTE: u8 = 1;
    pub const VALUE: u8 = 2;
    pub const DECLARATION: u8 = 4;
    pub const CHILD: u8 = 8;
    pub const MINIMUM: u8 = 16;
    pub const NIL: u8 = 32;
    pub const CONTENT: u8 = 64;
}

pub(super) fn remaining(
    bytes: &[u8],
    schema: &Arc<Grammar>,
    source: &[locations::Span],
    reported: &[u8],
) -> Option<Vec<Diagnostic>> {
    use fastxml::error::ValidationErrorType;
    let report = Validator::from(bytes)
        .schema(schema.schema.clone())
        .run()
        .ok()?;
    // fastxml treats a component-free schema as automatic detection.
    // JAXP's explicit empty Source[] still requires a declared root.
    if report.is_valid()
        && schema.elements_ns.is_empty()
        && reported
            .first()
            .is_none_or(|flags| flags & checked::DECLARATION == 0)
    {
        return Some(vec![Diagnostic {
            message: Arc::from("Cannot find the declaration of the root element"),
            ids: source.first().and_then(|span| span.ids(false)),
            position: source.first().map_or((-1, -1), |span| span.start),
        }]);
    }
    let mut errors = Vec::new();
    if report.is_valid() {
        return Some(errors);
    }
    let mut parsed = Vec::new();
    if locations::track(bytes, &mut parsed, |_| Ok(())).is_err() {
        parsed.clear();
    }
    for error in report.errors() {
        let (position, ids, index) = locations::locate(error, &parsed, source);
        // Only suppress checks already delivered for this particular tag.
        let flags = reported.get(index).copied().unwrap_or_default();
        if flags & checked::CONTENT != 0
            && error
                .message
                .ends_with(" has element-only content but contains text")
        {
            continue;
        }
        if flags & checked::NIL != 0 && error.message.contains("xsi:nil=") {
            continue;
        }
        if flags & checked::CHILD != 0
            && (matches!(
                error.error_type,
                ValidationErrorType::TooManyOccurrences
                    | ValidationErrorType::UnexpectedElement
                    | ValidationErrorType::ElementOutOfOrder
                    | ValidationErrorType::UnknownElement
            ) || error.message.contains(" is not expected here in "))
        {
            continue;
        }
        if flags & checked::MINIMUM != 0
            && matches!(
                error.error_type,
                ValidationErrorType::TooFewOccurrences
                    | ValidationErrorType::MissingRequiredElement
            )
        {
            continue;
        }
        if flags & checked::DECLARATION != 0
            && error.error_type == ValidationErrorType::UnknownElement
        {
            continue;
        }
        if flags & checked::ATTRIBUTE != 0
            && error.message.contains("': required attribute '")
            && error.message.ends_with("' is missing")
        {
            continue;
        }
        if flags & checked::VALUE != 0
            && (matches!(
                error.error_type,
                ValidationErrorType::InvalidTextContent | ValidationErrorType::FacetViolation
            ) || error.message.starts_with("invalid content for element"))
        {
            continue;
        }
        errors.push(Diagnostic {
            message: error.message.clone(),
            ids: ids.clone(),
            position,
        });
        // Xerces reports both the failed datatype/facet and the enclosing
        // element whose simple content failed that constraint.
        if (matches!(
            error.error_type,
            ValidationErrorType::InvalidTextContent | ValidationErrorType::FacetViolation
        ) || (error.error_type == ValidationErrorType::InvalidContent
            && error.message.starts_with("invalid content for element")))
            && let Some(name) = &error.node_name
        {
            errors.push(Diagnostic {
                ids,
                message: Arc::from(format!("Invalid value for element '{name}'")),
                position,
            });
        }
    }
    Some(errors)
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    resolver::link(linker)?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaCheck.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         schema: Handle,
         flags: i32|
         -> Result<(Option<Handle>, i32)> {
            let dynamic;
            let schema = if let Some(pool) = schema
                .data(&caller)?
                .and_then(|v| v.downcast_ref::<Arc<resolver::Pool>>())
            {
                // A DocumentBuilder has no Validator resource resolver.
                let Some(Node::Xml(xml)) =
                    handle.data(&caller)?.and_then(|v| v.downcast_ref::<Node>())
                else {
                    return Ok((None, -1));
                };
                dynamic = pool
                    .existing(xml)
                    .unwrap_or_else(|| Arc::new(Grammar::builtin()));
                &dynamic
            } else {
                data::<Arc<Grammar>, _>(&caller, &schema)?
            };
            let errors = if flags & 1 != 0 {
                let Node::Xml(xml) = data::<Node, _>(&caller, &handle)? else {
                    return Ok((None, -1));
                };
                xml.apply_schema(schema)
            } else {
                input(&caller, &handle)?.and_then(|bytes| {
                    if memchr::memmem::find(&bytes, b"<!ENTITY").is_some() {
                        let mut original = locations::Original::default();
                        let input = dom::dtd::validation_input(&bytes, &mut original).ok()?;
                        validate_input(&input, schema, &original.spans)
                    } else {
                        validate_input(&bytes, schema, &[])
                    }
                })
            };
            let Some(errors) = errors else {
                return Ok((None, -1));
            };
            if errors.is_empty() {
                return Ok((None, 0));
            }
            let count = i32::try_from(errors.len())?;
            Ok((Some(ExternRef::new(&mut caller, errors)?), count))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaLocation.name(),
        |caller: Caller<'_, T>, report: Handle, index: i32, column: i32| -> Result<i32> {
            let diagnostic = data::<Vec<Diagnostic>, _>(&caller, &report)?
                .get(usize::try_from(index)?)
                .context("schema diagnostic index")?;
            Ok(match column {
                0 => diagnostic.position.0,
                1 => diagnostic.position.1,
                _ => i32::from(diagnostic.ids.is_some()),
            })
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaDiagnosticId.name(),
        |mut caller: Caller<'_, T>,
         report: Handle,
         index: i32,
         field: i32,
         template: GuestArray| {
            let ids = data::<Vec<Diagnostic>, _>(&caller, &report)?
                .get(usize::try_from(index)?)
                .context("schema diagnostic index")?
                .ids
                .clone();
            ids.as_ref()
                .and_then(|pair| pair[usize::from(field != 0)].as_ref())
                .map(|s| char_array(&mut caller, &template, s.encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaDiagnostic.name(),
        |mut caller: Caller<'_, T>, report: Handle, index: i32, template: GuestArray| {
            let message = data::<Vec<Diagnostic>, _>(&caller, &report)?
                .get(usize::try_from(index)?)
                .context("schema diagnostic index")?
                .message
                .clone();
            char_array(&mut caller, &template, message.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaCompile.name(),
        |mut caller: Caller<'_, T>, handle: Handle| {
            input(&caller, &handle)?
                .and_then(compile)
                .map(|schema| ExternRef::new(&mut caller, Arc::new(schema)))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaSources.name(),
        |mut caller: Caller<'_, T>, prior: Option<Handle>, handle: Option<Handle>, last: i32| {
            let mut sources = if let Some(prior) = prior {
                std::mem::take(
                    &mut *data::<Mutex<Sources>, _>(&caller, &prior)?
                        .lock()
                        .expect("schema sources"),
                )
            } else {
                Sources::default()
            };
            if let Some(handle) = handle
                && input(&caller, &handle)?
                    .and_then(|bytes| sources.add(bytes))
                    .is_none()
            {
                return Ok(None);
            }
            if last == 0 {
                return Ok(Some(ExternRef::new(&mut caller, Mutex::new(sources))?));
            }
            let schema = if sources.namespaces.is_empty() {
                Grammar::builtin()
            } else if let Ok(schema) = sources.builder.resolve() {
                let Some(grammar) = sources.facets.finish(schema) else {
                    return Ok(None);
                };
                grammar
            } else {
                return Ok(None);
            };
            Ok(Some(ExternRef::new(&mut caller, Arc::new(schema))?))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaApply.name(),
        |caller: Caller<'_, T>, handle: Handle, schema: Handle| -> Result<i32> {
            let schema = data::<Arc<Grammar>, _>(&caller, &schema)?;
            let Node::Xml(xml) = data::<Node, _>(&caller, &handle)? else {
                return Ok(0);
            };
            Ok(i32::from(
                xml.apply_schema(schema)
                    .is_some_and(|errors| errors.is_empty()),
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaValidate.name(),
        |caller: Caller<'_, T>, handle: Handle, schema: Handle| -> Result<i32> {
            let schema = data::<Arc<Grammar>, _>(&caller, &schema)?;
            let Some(bytes) = input(&caller, &handle)? else {
                return Ok(-1);
            };
            if schema.has_checks() {
                return Ok(
                    validate_input(&bytes, schema, &[]).map_or(-1, |v| i32::from(v.is_empty()))
                );
            }
            // An explicit schema prevents fastxml from using document-supplied locations.
            Ok(
                match Validator::from(bytes.as_slice())
                    .schema(schema.schema.clone())
                    .max_errors(1)
                    .run()
                {
                    Ok(report) => i32::from(report.is_valid() && !schema.elements_ns.is_empty()),
                    Err(_) => -1,
                },
            )
        },
    )?;
    Ok(())
}
