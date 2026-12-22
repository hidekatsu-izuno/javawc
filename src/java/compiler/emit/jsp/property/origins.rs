//! Extra receiver hints for dynamic EL keys. Walk backwards from a return
//! or setAttribute value, stopping at the last local definition on each
//! path. Nothing here replaces execution of the original method.
use super::*;
use crate::java::classfile::Method;
use crate::java::classfile::{Literal, MethodRef, Reader, image};
use crate::java::compiler::resolve::method_signature;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Origins {
    methods: HashMap<MethodRef, Values>,
    attributes: scopes::Bindings<usize>,
    values: Vec<Values>,
}

#[derive(Default)]
struct Values {
    types: BTreeSet<String>,
    calls: HashSet<MethodRef>,
}

impl Values {
    fn is_empty(&self) -> bool {
        self.types.is_empty() && self.calls.is_empty()
    }
}

fn object_type(desc: &str) -> Option<&str> {
    desc.strip_prefix('L')?.strip_suffix(';')
}

fn reference(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[1], bytes[2]])
}

fn local(bytes: &[u8], op: u8, short: u8) -> Option<u16> {
    match bytes[0] {
        b if b == op => Some(bytes[1].into()),
        b if (short..short + 4).contains(&b) => Some((b - short).into()),
        0xc4 if bytes[1] == op => Some(reference(&bytes[1..])),
        _ => None,
    }
}

struct Flow<'a> {
    bytes: &'a [u8],
    class: &'a ClassFile,
    method: &'a Method,
    handlers: &'a [crate::java::classfile::ExceptionHandler],
    previous: Vec<usize>,
    incoming: BTreeMap<usize, Vec<usize>>,
}

impl<'a> Flow<'a> {
    fn read(class: &'a ClassFile, method: &'a Method) -> Option<Self> {
        let code = method.code.as_ref()?;
        let bytes = &code.bytes;
        let mut flow = Self {
            bytes,
            class,
            method,
            handlers: &code.handlers,
            previous: vec![usize::MAX; bytes.len() + 1],
            incoming: BTreeMap::new(),
        };
        let mut input = Reader::new(bytes);
        while !input.is_empty() {
            let pc = input.offset();
            let op = input.u8().ok()?;
            image::operands(&mut input, op, pc).ok()?;
            flow.previous[input.offset()] = pc;
            let mut jump = |delta: i32| {
                if let Some(to) = pc.checked_add_signed(delta as isize) {
                    flow.incoming.entry(to).or_default().push(pc);
                }
            };
            match op {
                0x99..=0xa7 | 0xc6 | 0xc7 => jump(reference(&bytes[pc..]) as i16 as i32),
                0xc8 => jump(i32::from_be_bytes(bytes[pc + 1..pc + 5].try_into().ok()?)),
                0xaa | 0xab => {
                    let mut words = bytes[(pc + 4) & !3..input.offset()]
                        .chunks_exact(4)
                        .map(|v| i32::from_be_bytes(v.try_into().unwrap()));
                    jump(words.next()?);
                    if op == 0xaa {
                        words.skip(2).for_each(jump);
                    } else {
                        words.skip(2).step_by(2).for_each(jump);
                    }
                }
                _ => {}
            }
        }
        Some(flow)
    }

    fn before(&self, pc: usize) -> impl Iterator<Item = usize> + '_ {
        let previous = self.previous[pc];
        let fallthrough = previous != usize::MAX
            && !matches!(self.bytes[previous], 0xa7 | 0xa9..=0xb1 | 0xbf | 0xc8);
        fallthrough
            .then_some(previous)
            .into_iter()
            .chain(self.incoming.get(&pc).into_iter().flatten().copied())
    }

    // For a direct attribute value, locate the preceding key without
    // guessing how much stack an arbitrary argument expression consumed.
    fn call_start(&self, pc: usize, method: &MethodRef) -> Option<usize> {
        let (parameters, _) = method_signature(&method.descriptor)?;
        let mut start = pc;
        // Count logical argument values, so a long or double is one
        // producer. Stop at control flow or any ambiguous stack operation.
        let mut needed = parameters.len();
        while needed > 0 {
            if self.incoming.contains_key(&start) {
                return None;
            }
            start = self.previous[start];
            let value = self.bytes.get(start..)?;
            needed -= 1;
            match value[0] {
                0x01..=0x2d | 0xb2 => {}
                0xc4 if matches!(value[1], 0x15..=0x19) => {}
                0xb4 | 0xc0 => needed += 1,
                0xb6..=0xb9 => {
                    let (nested, _) = self.class.method_ref(reference(value)).ok()?;
                    let (args, ret) = method_signature(&nested.descriptor)?;
                    if ret == "V" {
                        return None;
                    }
                    needed += args.len() + usize::from(value[0] != 0xb8);
                }
                _ => return None,
            }
        }
        if self.bytes[pc] == 0xb8 {
            return Some(start);
        }
        let receiver = self.previous[start];
        if method.name == "<init>" {
            if self.bytes.get(receiver) != Some(&0x59) {
                return None;
            }
            let new = self.previous[receiver];
            if self.bytes.get(new) != Some(&0xbb)
                || self.class.class_ref(reference(&self.bytes[new..])).ok()? != method.class
            {
                return None;
            }
            Some(new)
        } else {
            local(self.bytes.get(receiver..)?, 0x19, 0x2a)?;
            Some(receiver)
        }
    }

    // A handler starts with a new operand stack but retains the locals
    // from the throwing instruction. Only expand handler edges for a
    // queried local, never build the full instruction x handler graph.
    fn trace(
        &self,
        ends: impl Iterator<Item = usize>,
        mut visit: impl FnMut(usize),
    ) -> BTreeSet<u16> {
        let mut parameters = BTreeSet::new();
        let mut work: Vec<_> = ends.map(|pc| (pc, None::<u16>)).collect();
        let mut seen = HashSet::new();
        while let Some((end, slot)) = work.pop() {
            if !seen.insert((end, slot)) {
                continue;
            }
            if let Some(index) = slot {
                if end == 0 {
                    parameters.insert(index);
                }
                for handler in self.handlers {
                    if handler.target != end {
                        continue;
                    }
                    let Some(range) = self.previous.get(handler.start..=handler.end) else {
                        continue;
                    };
                    work.push((handler.start, slot));
                    for &pc in range {
                        if pc != usize::MAX
                            && pc >= handler.start
                            && local(&self.bytes[pc..], 0x3a, 0x4b) == slot
                        {
                            work.push((pc, None));
                        }
                    }
                }
            }
            for pc in self.before(end) {
                let bytes = &self.bytes[pc..];
                if let Some(index) = slot {
                    let store = local(bytes, 0x3a, 0x4b);
                    work.push((pc, if store == Some(index) { None } else { slot }));
                } else if let Some(index) = local(bytes, 0x19, 0x2a) {
                    work.push((pc, Some(index)));
                } else if matches!(bytes[0], 0x00 | 0xa7 | 0xc0 | 0xc8) {
                    work.push((pc, None));
                } else {
                    visit(pc);
                }
            }
        }
        parameters
    }

    fn values(&self, ends: impl Iterator<Item = usize>) -> Values {
        let mut values = Values::default();
        let parameters = self.trace(ends, |pc| {
            let bytes = &self.bytes[pc..];
            match bytes[0] {
                0xb2 | 0xb4 => {
                    if let Ok(field) = self.class.field_ref(reference(bytes))
                        && let Some(ty) = object_type(&field.descriptor)
                    {
                        values.types.insert(ty.into());
                    }
                }
                0xb6..=0xb9 => {
                    let Ok((method, _)) = self.class.method_ref(reference(bytes)) else {
                        return;
                    };
                    if method.name == "<init>" && bytes[0] == 0xb7 {
                        if self.call_start(pc, &method).is_some() {
                            values.types.insert(method.class);
                        }
                    } else if let Some(ty) = method
                        .descriptor
                        .rsplit_once(')')
                        .and_then(|(_, ret)| object_type(ret))
                    {
                        if ty == OBJECT {
                            values.calls.insert(method);
                        } else {
                            values.types.insert(ty.into());
                        }
                    }
                }
                _ => {}
            }
        });
        if !parameters.is_empty()
            && let Some((args, _)) = method_signature(&self.method.descriptor)
        {
            let mut slot = u16::from(self.method.access & STATIC == 0);
            if slot == 1 && parameters.contains(&0) {
                values.types.insert(self.class.name.clone());
            }
            for arg in args {
                if parameters.contains(&slot)
                    && let Some(ty) = object_type(arg)
                {
                    values.types.insert(ty.to_owned());
                }
                slot += if matches!(arg, "D" | "J") { 2 } else { 1 };
            }
        }
        values
    }

    fn attribute(&self, pc: usize) -> Option<(Option<BTreeSet<String>>, Scope)> {
        let (method, true) = self.class.method_ref(reference(&self.bytes[pc..])).ok()? else {
            return None;
        };
        if method.name != "setAttribute"
            || method.descriptor != "(Ljava/lang/String;Ljava/lang/Object;)V"
        {
            return None;
        }
        let owner = method
            .class
            .strip_prefix("jakarta/")
            .or_else(|| method.class.strip_prefix("javax/"))?;
        let scope = match owner {
            "servlet/ServletRequest" | "servlet/http/HttpServletRequest" => Scope::Request,
            "servlet/http/HttpSession" => Scope::Session,
            "servlet/ServletContext" => Scope::Application,
            _ => return None,
        };
        Some((self.names(pc), scope))
    }

    fn names(&self, pc: usize) -> Option<BTreeSet<String>> {
        let mut pos = self.previous[pc];
        let value = self.bytes.get(pos..)?;
        match value[0] {
            0xb2 => {}
            0xb4 => {
                pos = self.previous[pos];
                local(self.bytes.get(pos..)?, 0x19, 0x2a)?;
            }
            0xb6..=0xb9 => {
                let (callee, _) = self.class.method_ref(reference(value)).ok()?;
                pos = self.call_start(pos, &callee)?;
            }
            _ => {
                local(value, 0x19, 0x2a)?;
            }
        }
        let mut names = BTreeSet::new();
        let mut unknown = false;
        let parameters = self.trace(std::iter::once(pos), |pc| {
            let key = &self.bytes[pc..];
            let index = match key[0] {
                0x12 => u16::from(key[1]),
                0x13 => reference(key),
                _ => {
                    unknown = true;
                    return;
                }
            };
            if let Ok(Literal::String(units)) = self.class.literal(index)
                && let Ok(name) = String::from_utf16(&units)
            {
                names.insert(name);
            } else {
                unknown = true;
            }
        });
        (!unknown && parameters.is_empty() && !names.is_empty()).then_some(names)
    }
}

impl Origins {
    pub(super) fn collect(&mut self, class: &ClassFile, attributes: bool) {
        for method in &class.methods {
            let Some(code) = &method.code else { continue };
            let bytes = &code.bytes;
            let attributes = attributes && bytes.contains(&0xb9);
            let declared = method
                .descriptor
                .rsplit_once(')')
                .and_then(|(_, ret)| object_type(ret))
                .filter(|ty| {
                    *ty == OBJECT
                        || (method.name.starts_with("get") && method.descriptor.starts_with("()"))
                });
            if declared.is_none() && !attributes {
                continue;
            }
            let Some(flow) = Flow::read(class, method) else {
                continue;
            };
            let offsets = || flow.previous.iter().copied().filter(|&pc| pc != usize::MAX);
            if let Some(ty) = declared {
                let mut values = flow.values(offsets().filter(|&pc| bytes[pc] == 0xb0));
                values.types.remove(ty);
                if !values.is_empty() {
                    self.methods.insert(
                        MethodRef {
                            class: class.name.clone(),
                            name: method.name.clone(),
                            descriptor: method.descriptor.clone(),
                        },
                        values,
                    );
                }
            }
            if attributes {
                for pc in offsets().filter(|&pc| bytes[pc] == 0xb9) {
                    if let Some((names, scope)) = flow.attribute(pc) {
                        let values = flow.values(std::iter::once(pc));
                        if !values.is_empty() {
                            let id = self.values.len();
                            self.values.push(values);
                            if let Some(names) = names {
                                for name in names {
                                    self.attributes.insert(Some(&name), Some(scope), id);
                                }
                            } else {
                                self.attributes.insert(None, Some(scope), id);
                            }
                        }
                    }
                }
            }
        }
    }

    // Resolve after the archive scan so JAR order cannot affect the result.
    // Traverse each method once even with recursive or mutually recursive factories.
    fn extend<'a>(&'a self, values: &'a Values, types: &mut BTreeSet<String>) {
        let mut work = vec![values];
        let mut visited = HashSet::new();
        while let Some(values) = work.pop() {
            types.extend(values.types.iter().cloned());
            for call in &values.calls {
                if visited.insert(call)
                    && let Some(target) = self.methods.get(call)
                {
                    work.push(target);
                }
            }
        }
    }

    pub(super) fn getter(&self, getter: &Accessor, types: &mut BTreeSet<String>) {
        let key = MethodRef {
            class: getter.owner.clone(),
            name: getter.name.clone(),
            descriptor: getter.descriptor.clone(),
        };
        if let Some(values) = self.methods.get(&key) {
            self.extend(values, types);
        }
    }

    pub(super) fn attribute(&self, name: Option<&str>, scope: Option<Scope>) -> BTreeSet<String> {
        let mut types = BTreeSet::new();
        let ids: BTreeSet<_> = self.attributes.candidates(name, scope).collect();
        for id in ids {
            self.extend(&self.values[id], &mut types);
        }
        types
    }
}
