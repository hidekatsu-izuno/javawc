//! Compile explicitly supplied grammars. The guest resolves each request
//! outside the host call so application code may throw or re-enter JAXP.
use super::*;
use std::collections::{HashMap, HashSet};

const XSD: &str = "http://www.w3.org/2001/XMLSchema";

struct Request {
    include: bool,
    namespace: Option<String>,
    location: Option<String>,
    base: Option<String>,
}

// Each dynamic validator owns a grammar pool until reset. Never
// hold the lock while a resolver runs, or cache a failed compilation.
#[derive(Default)]
pub(super) struct Pool {
    initial: Option<Arc<Grammar>>,
    grammars: Mutex<HashMap<String, Arc<Grammar>>>,
}

impl Pool {
    fn get(&self, ns: &str) -> Option<Arc<Grammar>> {
        if let Some(schema) = &self.initial
            && schema
                .elements_ns
                .keys()
                .any(|name| name.namespace_uri.as_ref() == ns)
        {
            return Some(schema.clone());
        }
        self.grammars.lock().expect("schema pool").get(ns).cloned()
    }

    pub(super) fn existing(&self, xml: &dom::Xml) -> Option<Arc<Grammar>> {
        let (ns, _) = xml.schema_hint()?;
        self.get(ns.as_deref().unwrap_or_default())
    }
}

#[derive(Default)]
struct Compilation {
    pool: Option<Arc<Pool>>,
    cached: Option<Arc<Grammar>>,
    sources: Sources,
    seen: HashSet<(String, String)>,
    requests: Vec<Request>,
}

fn system_id(base: Option<&str>, location: &str) -> String {
    let mut expanded = resolve(base, location);
    if base.is_some_and(|s| s.starts_with("file:/") && !s.starts_with("file://"))
        && expanded.starts_with("file:///")
        && !location.starts_with("file:")
    {
        expanded.replace_range(5..7, "");
    }
    expanded
}

fn resolve(base: Option<&str>, location: &str) -> String {
    if url::Url::parse(location).is_ok() {
        return location.to_owned();
    }
    base.and_then(|s| url::Url::parse(s).ok())
        .and_then(|b| b.join(location).ok())
        .map(|uri| uri.to_string())
        .unwrap_or_else(|| location.to_owned())
}

// Keep the literal system ID for callbacks, but compare equivalent URL
// spellings (e.g. file:/ and file:///) when following recursive includes.
fn key(namespace: &str, uri: &str) -> (String, String) {
    let uri = url::Url::parse(uri)
        .map(String::from)
        .unwrap_or_else(|_| uri.to_owned());
    (namespace.to_owned(), uri)
}

impl Compilation {
    fn add(&mut self, mut bytes: Vec<u8>, mut id: Option<String>, nested: bool) -> Option<()> {
        let tree = fastxml::Parser::from_reader(bytes.as_slice())
            .parse()
            .ok()?;
        let root = tree.get_root_element_ro().ok()?;
        if root.get_name() != "schema" || root.get_namespace_uri().as_deref() != Some(XSD) {
            return None;
        }
        let mut namespace = root.get_attribute("targetNamespace");
        let mut include = false;
        if nested {
            let request = self.requests.pop()?;
            include = request.include;
            // A chameleon include acquires the enclosing namespace. Modify
            // only this private schema copy, never a caller's source DOM.
            if include
                && namespace.is_none()
                && let Some(ns) = &request.namespace
            {
                tree.get_root_element()
                    .ok()?
                    .set_attribute("targetNamespace", ns);
                bytes = fastxml::Printer::from(&tree).to_string().ok()?.into_bytes();
                namespace = Some(ns.clone());
            }
            if request.namespace != namespace {
                return None;
            }
            if let Some(location) = &request.location {
                let requested = resolve(request.base.as_deref(), location);
                self.seen
                    .insert(key(namespace.as_deref().unwrap_or_default(), &requested));
            }
            id = id
                .or(request.location)
                .map(|s| resolve(request.base.as_deref(), &s));
        }
        let ns = namespace.as_deref().unwrap_or_default();
        if !include && !self.sources.namespaces.insert(ns.to_owned()) {
            return Some(());
        }
        if let Some(uri) = &id {
            self.seen.insert(key(ns, uri));
        }
        if memchr::memmem::find(&bytes, b"enumeration").is_some() {
            self.sources.facets.collect(&root, ns);
        }
        for child in root.get_child_nodes().into_iter().rev() {
            if !child.is_element() || child.get_namespace_uri().as_deref() != Some(XSD) {
                continue;
            }
            let include = match child.get_name().as_str() {
                "include" | "redefine" => true,
                "import" => false,
                _ => continue,
            };
            let location = child.get_attribute("schemaLocation");
            if include && location.is_none() {
                return None;
            }
            let target = if include {
                namespace.clone()
            } else {
                child.get_attribute("namespace")
            };
            if !include && target == namespace {
                return None;
            }
            self.requests.push(Request {
                include,
                namespace: target,
                location,
                base: id.clone(),
            });
        }
        let uri =
            id.unwrap_or_else(|| format!("urn:javawc:source:{}", self.sources.namespaces.len()));
        self.sources.builder = std::mem::take(&mut self.sources.builder).add(uri, bytes);
        Some(())
    }

    fn pending(&mut self) -> bool {
        while let Some(req) = self.requests.last() {
            let ns = req.namespace.as_deref().unwrap_or_default();
            let known = if req.include {
                req.location.as_deref().is_some_and(|s| {
                    self.seen
                        .contains(&key(ns, &resolve(req.base.as_deref(), s)))
                })
            } else {
                self.sources.namespaces.contains(ns)
            };
            if !known {
                return true;
            }
            self.requests.pop();
        }
        false
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaSystemId.name(),
        |mut caller: Caller<'_, T>, base: GuestArray, system: GuestArray| {
            let base = string(&mut caller, &base)?;
            let location = string(&mut caller, &system)?;
            let expanded = system_id(Some(&base), &location);
            char_array(&mut caller, &system, expanded.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaStage.name(),
        |mut caller: Caller<'_, T>,
         state: Option<Handle>,
         source: Option<Handle>,
         id: Option<GuestArray>,
         op: i32|
         -> Result<(Option<Handle>, i32)> {
            // Operations 3–5 are the dynamic counterparts of loading
            // an explicit schema source and creating a compilation.
            if op == 6 {
                // A validator gets a private cache, retaining only the original
                // explicit schema when newValidator() or reset() is called.
                let value = state.context("missing schema")?;
                let seed = value.data(&caller)?.context("missing schema object")?;
                let initial = if let Some(pool) = seed.downcast_ref::<Arc<Pool>>() {
                    pool.initial.clone()
                } else {
                    Some(data::<Arc<Grammar>, _>(&caller, &value)?.clone())
                };
                let pool = Pool {
                    initial,
                    ..Pool::default()
                };
                return Ok((Some(ExternRef::new(&mut caller, Arc::new(pool))?), 0));
            }
            if op == 4 {
                return Ok((
                    Some(ExternRef::new(&mut caller, Arc::new(Pool::default()))?),
                    0,
                ));
            }
            if matches!(op, 3 | 5) {
                let pool =
                    data::<Arc<Pool>, _>(&caller, &state.context("missing schema pool")?)?.clone();
                let base = id.map(|a| string(&mut caller, &a)).transpose()?;
                let Some(Node::Xml(xml)) = source
                    .as_ref()
                    .context("missing validation input")?
                    .data(&caller)?
                    .and_then(|v| v.downcast_ref::<Node>())
                else {
                    return Ok((None, 0));
                };
                let Some((namespace, location)) = xml.schema_hint() else {
                    return Ok((None, 0));
                };
                // OpenJDK 8 exposes literal instance hints. Later releases
                // resolve them against the document URI before the callback.
                let location = if op == 5 {
                    location.map(|s| system_id(base.as_deref(), &s))
                } else {
                    location
                };
                let req = Request {
                    include: false,
                    namespace,
                    location,
                    base,
                };
                let cached = pool.get(req.namespace.as_deref().unwrap_or_default());
                let pending = cached.is_none();
                let mut batch = Compilation {
                    pool: Some(pool),
                    cached,
                    ..Compilation::default()
                };
                if pending {
                    batch.requests.push(req);
                }
                return Ok((
                    Some(ExternRef::new(&mut caller, Mutex::new(batch))?),
                    i32::from(pending),
                ));
            }
            let mut batch = if let Some(state) = state {
                std::mem::take(
                    &mut *data::<Mutex<Compilation>, _>(&caller, &state)?
                        .lock()
                        .expect("schema compilation"),
                )
            } else {
                Compilation::default()
            };
            if op == 2 {
                // Do not publish a partially resolved schema on a null LSInput.
                if !batch.requests.is_empty() && !batch.sources.namespaces.is_empty() {
                    return Ok((None, 0));
                }
                if let Some(cached) = batch.cached {
                    return Ok((Some(ExternRef::new(&mut caller, cached)?), 0));
                }
                let schema = if batch.sources.namespaces.is_empty() {
                    Grammar::builtin()
                } else if let Ok(schema) = batch.sources.builder.resolve() {
                    let Some(grammar) = batch.sources.facets.finish(schema) else {
                        return Ok((None, 0));
                    };
                    grammar
                } else {
                    return Ok((None, 0));
                };
                let schema = Arc::new(schema);
                if let Some(pool) = batch.pool {
                    let mut pool = pool.grammars.lock().expect("schema pool");
                    for ns in batch.sources.namespaces {
                        pool.entry(ns).or_insert_with(|| schema.clone());
                    }
                }
                return Ok((Some(ExternRef::new(&mut caller, schema)?), 0));
            }
            let id = id.map(|a| string(&mut caller, &a)).transpose()?;
            let Some(source) = source else {
                return Ok((None, 0));
            };
            if input(&caller, &source)?
                .and_then(|bytes| batch.add(bytes, id, op == 1))
                .is_none()
            {
                return Ok((None, 0));
            }
            let pending = batch.pending();
            Ok((
                Some(ExternRef::new(&mut caller, Mutex::new(batch))?),
                i32::from(pending),
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaRequest.name(),
        |mut caller: Caller<'_, T>, state: Handle, field: i32, template: GuestArray| {
            let text = {
                let batch = data::<Mutex<Compilation>, _>(&caller, &state)?
                    .lock()
                    .expect("schema compilation");
                let req = batch.requests.last().context("missing schema request")?;
                match field {
                    0 => req.namespace.clone(),
                    1 => req.location.clone(),
                    _ => req.base.clone(),
                }
            };
            text.map(|s| char_array(&mut caller, &template, s.encode_utf16()))
                .transpose()
        },
    )?;
    Ok(())
}
