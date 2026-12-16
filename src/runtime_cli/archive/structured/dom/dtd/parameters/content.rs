//! Expand parsed entities at their use sites, before fastxml builds the tree.
//! Each replacement must be a balanced fragment in its own right.
use super::*;
use crate::runtime_cli::archive::structured::sax::lexical;

impl Subset<'_> {
    pub(super) fn remember(&mut self, mut declaration: &str) -> Option<()> {
        let name = word(&mut declaration)?;
        if self.general.contains_key(name) {
            return Some(());
        }
        let value = if declaration.starts_with(['\'', '"']) {
            let raw = quoted(&mut declaration)?;
            let mut text = String::new();
            let mut rest = raw;
            while let Some((prefix, reference)) = rest.split_once("&#") {
                text.push_str(prefix);
                let (digits, tail) = reference.split_once(';')?;
                text.push(character(digits).ok()?);
                rest = tail;
            }
            text.push_str(rest);
            Some(Parameter::Literal(Resource {
                text: Arc::from(text),
                base: self.base.clone(),
            }))
        } else {
            let public = match word(&mut declaration)? {
                "PUBLIC" => Some(quoted(&mut declaration)?.to_owned()),
                "SYSTEM" => None,
                _ => return None,
            };
            let system = quoted(&mut declaration)?.to_owned();
            if declaration.is_empty() {
                Some(Parameter::External(Request {
                    base: self.base.clone(),
                    public,
                    system,
                }))
            } else if word(&mut declaration)? == "NDATA" {
                None
            } else {
                return None;
            }
        };
        self.general.insert(name.to_owned(), value);
        Some(())
    }

    pub(super) fn content(&mut self, tail: &str) -> Option<Option<String>> {
        if !self
            .general
            .values()
            .any(|v| matches!(v, Some(Parameter::External(_))))
        {
            return Some(None);
        }
        let mut out = String::with_capacity(tail.len());
        self.fragment(tail, &mut out)?;
        Some(Some(out))
    }

    fn fragment(&mut self, mut raw: &str, out: &mut String) -> Option<()> {
        let mut depth = 0usize;
        while let Some(pos) = raw.find(['<', '&']) {
            out.push_str(&raw[..pos]);
            raw = &raw[pos..];
            if let Some(rest) = raw.strip_prefix('&') {
                let (name, tail) = rest.split_once(';')?;
                if primitive(name) {
                    out.push_str(&raw[..name.len() + 2]);
                } else {
                    if depth == 0 && self.active.is_empty() {
                        return None;
                    }
                    let resolve = self.resolver.take()?;
                    let replacement = self.enter(name, resolve)?;
                    self.resolver = Some(resolve);
                    self.fragment(&replacement, out)?;
                    self.active.pop();
                }
                raw = tail;
                continue;
            }
            let end = self.markup(raw, &mut depth)?;
            out.push_str(&raw[..end]);
            raw = &raw[end..];
        }
        out.push_str(raw);
        (depth == 0).then_some(())
    }

    fn enter(&mut self, name: &str, resolve: &mut Resolve<'_>) -> Option<Arc<str>> {
        if !valid_name(name)
            || self.active.len() >= MAX_DEPTH
            || self.active.iter().any(|n| n == name)
            || self.references >= MAX_REFERENCES
        {
            return None;
        }
        self.references += 1;
        let replacement = match self.general.get(name)?.as_ref()? {
            Parameter::External(request) => resolve(request)?.text,
            Parameter::Literal(resource) => resource.text.clone(),
        };
        self.bytes = self.bytes.checked_add(replacement.len())?;
        if self.bytes > MAX_BYTES {
            return None;
        }
        self.active.push(name.to_owned());
        Some(replacement)
    }

    fn markup(&self, raw: &str, depth: &mut usize) -> Option<usize> {
        let end = if let Some(comment) = raw.strip_prefix("<!--") {
            4 + comment.find("-->")? + 3
        } else if let Some(data) = raw.strip_prefix("<![CDATA[") {
            9 + data.find("]]>")? + 3
        } else if let Some(pi) = raw.strip_prefix("<?") {
            2 + pi.find("?>")? + 2
        } else {
            if raw.starts_with("<!") {
                return None;
            }
            let end = delimiter(raw, b">")?;
            if raw.starts_with("</") {
                *depth = depth.checked_sub(1)?;
            } else if !raw[..end].ends_with('/') {
                *depth += 1;
            }
            // An external entity is forbidden inside an attribute value.
            for part in raw[..end].split('&').skip(1) {
                let name = part.split_once(';')?.0;
                if matches!(
                    self.general.get(name),
                    Some(Some(Parameter::External(_)) | None)
                ) {
                    return None;
                }
            }
            end + 1
        };
        Some(end)
    }
}

fn primitive(name: &str) -> bool {
    name.starts_with('#') || matches!(name, "amp" | "quot" | "apos" | "lt" | "gt")
}

// A SAX reader must publish the parent's events before resolving its child.
// Keep only each active replacement and the position at which to resume it.
struct Frame {
    text: Arc<str>,
    offset: usize,
    depth: usize,
}

#[derive(Default)]
pub(in super::super) struct Stream {
    frames: Vec<Frame>,
    next: Option<String>,
}

impl Stream {
    pub(in super::super) fn chunk(
        &mut self,
        table: &mut Subset<'_>,
        raw: Option<&str>,
        resolve: &mut Resolve<'_>,
        lexical: Option<bool>,
    ) -> Option<(String, bool)> {
        let mut out = String::new();
        let deferred = self.next.take();
        let name = match raw {
            Some(text) => text.strip_prefix('&')?.strip_suffix(';')?,
            None => deferred.as_deref()?,
        };
        if primitive(name) {
            Self::primitive(&mut out, name, lexical);
            return Some((out, false));
        }
        let text = table.enter(name, resolve)?;
        self.frames.push(Frame {
            text,
            offset: 0,
            depth: 0,
        });
        if lexical.is_some() {
            out.push_str(&format!("<?jwc-sax +{name}?>"));
        }

        // Xerces can deliver the final run of text after endEntity. When
        // several replacements end together, keep that run after all ends.
        let mut pending = 0;
        while let Some(frame) = self.frames.last_mut() {
            let rest = &frame.text[frame.offset..];
            if let Some(pos) = rest.find(['<', '&']) {
                pending = 0;
                out.push_str(&rest[..pos]);
                let token = &rest[pos..];
                if let Some(reference) = token.strip_prefix('&') {
                    let name = reference.split_once(';')?.0;
                    frame.offset += pos + name.len() + 2;
                    if primitive(name) {
                        Self::primitive(&mut out, name, lexical);
                    } else {
                        self.next = Some(name.to_owned());
                        out.push_str(lexical::SEPARATOR);
                        return Some((out, true));
                    }
                } else {
                    let end = table.markup(token, &mut frame.depth)?;
                    if token.starts_with(lexical::PREFIX) {
                        out.push_str(lexical::PREFIX);
                        out.push('-');
                        out.push_str(&token[lexical::PREFIX.len()..end]);
                    } else {
                        out.push_str(&token[..end]);
                    }
                    frame.offset += pos + end;
                }
                continue;
            }
            if frame.depth != 0 {
                return None;
            }
            out.push_str(rest);
            if !rest.is_empty() {
                pending = if pending == 0 { rest.len() } else { 0 };
            }
            let name = table.active.pop()?;
            if lexical.is_some() {
                out.insert_str(out.len() - pending, &format!("<?jwc-sax -{name}?>"));
            } else if pending == 0 {
                out.push_str(lexical::SEPARATOR);
            }
            self.frames.pop();
        }
        Some((out, false))
    }

    fn primitive(out: &mut String, name: &str, lexical: Option<bool>) {
        if let Some(legacy) = lexical {
            lexical::reference(out, name, legacy);
        } else {
            out.push('&');
            out.push_str(name);
            out.push(';');
            out.push_str(lexical::SEPARATOR);
        }
    }
}
