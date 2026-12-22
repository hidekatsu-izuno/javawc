//! Extra receiver hints for dynamic EL keys. Walk backwards from a return
//! or setAttribute value, stopping at the last local definition on each
//! path. Nothing here replaces execution of the original method.
use super::*;
use crate::java::classfile::{FieldRef, Method};
use crate::java::classfile::{Literal, MethodRef, Reader, image};
use crate::java::compiler::resolve::method_signature;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Origins {
    methods: HashMap<MethodRef, Values>,
    sites: Vec<Invocation>,
    callers: HashMap<MethodRef, Vec<usize>>,
    declarations: HashSet<FieldRef>,
    writes: HashMap<FieldRef, Values>,
    parents: HashMap<String, Vec<String>>,
    children: HashMap<String, Vec<String>>,
    attributes: scopes::Bindings<usize>,
    values: Vec<Values>,
}

// Arguments belong to a particular caller instruction, not to a method
// signature. Two uses of identity(Object) can supply unrelated beans.
struct Invocation {
    target: MethodRef,
    dispatch: bool,
    inputs: Vec<(usize, Values)>,
}

#[derive(Default)]
struct Sites {
    ids: HashMap<usize, usize>,
    pending: Vec<(usize, usize)>,
    owner: Option<Arc<ParameterOwner>>,
}

struct ParameterOwner {
    key: MethodRef,
    virtual_method: bool,
}

impl Sites {
    fn register(
        &mut self,
        pc: usize,
        target: MethodRef,
        opcode: u8,
        calls: &mut Vec<Invocation>,
    ) -> usize {
        *self.ids.entry(pc).or_insert_with(|| {
            let id = calls.len();
            calls.push(Invocation {
                target,
                dispatch: matches!(opcode, 0xb6 | 0xb9),
                inputs: Vec::new(),
            });
            self.pending.push((pc, id));
            id
        })
    }
}

#[derive(Default)]
struct Values {
    types: BTreeSet<String>,
    calls: Vec<usize>,
    parameters: Vec<(Arc<ParameterOwner>, usize)>,
    fields: Vec<FieldRef>,
    // Private calls can use invokevirtual in recent class files.
    non_virtual: bool,
}

impl Values {
    fn merge(&mut self, other: Values) {
        self.types.extend(other.types);
        self.calls.extend(other.calls);
        self.fields.extend(other.fields);
        self.parameters.extend(other.parameters);
    }

    fn is_empty(&self) -> bool {
        self.types.is_empty()
            && self.calls.is_empty()
            && self.fields.is_empty()
            && self.parameters.is_empty()
    }
}

fn object_type(desc: &str) -> Option<&str> {
    desc.strip_prefix('L')?.strip_suffix(';')
}

fn bean_field(desc: &str, classes: &HashSet<String>) -> bool {
    object_type(desc).is_some_and(|ty| ty == OBJECT || classes.contains(ty))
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

    fn stack_start(&self, pc: usize, count: usize) -> Option<usize> {
        // A long or double is one logical value. Trace each branch back
        // to the same argument boundary. Only allocate for branching code.
        let mut work = Vec::new();
        let mut joins = HashMap::new();
        let mut boundary = None;
        let edges = |end: usize, depth: usize, work: &mut Vec<_>| {
            let mut edges = self.before(end);
            let first = edges.next()?;
            work.extend(edges.map(|from| (from, end, depth)));
            Some((first, end, depth))
        };
        if count == 0 {
            return Some(pc);
        }
        let mut next = edges(pc, count, &mut work);
        while let Some((from, to, depth)) = next.take().or_else(|| work.pop()) {
            if from >= to {
                return None;
            }
            let value = &self.bytes[from..];
            let op = value[0];
            let control = matches!(op, 0x00 | 0x99..=0xa7 | 0xaa | 0xab | 0xc6..=0xc8);
            if depth == 0 && !control {
                if boundary.replace(to).is_some_and(|old| old != to) {
                    return None;
                }
                continue;
            }
            let mut outputs = usize::from(!control);
            let inputs = match op {
                0x00 | 0xa7 | 0xc8 => 0,
                0x99..=0x9e | 0xaa | 0xab | 0xc6 | 0xc7 => 1,
                0x9f..=0xa6 => 2,
                0x01..=0x2d | 0xb2 | 0xbb => 0,
                // javac leaves one copy of a freshly allocated reference
                // below the receiver consumed by invokespecial <init>.
                0x59 if depth >= 2 && self.bytes.get(self.previous[from]) == Some(&0xbb) => {
                    outputs = 2;
                    1
                }
                0xc4 if matches!(value[1], 0x15..=0x19) => 0,
                0x74..=0x77 | 0x85..=0x93 | 0xb4 | 0xbe | 0xc0 | 0xc1 => 1,
                0x2e..=0x35 | 0x60..=0x73 | 0x78..=0x83 | 0x94..=0x98 => 2,
                0xb6..=0xb9 => {
                    let (nested, _) = self.class.method_ref(reference(value)).ok()?;
                    let (args, ret) = method_signature(&nested.descriptor)?;
                    if ret == "V" {
                        if op != 0xb7 || nested.name != "<init>" {
                            return None;
                        }
                        outputs = 0;
                    }
                    args.len() + usize::from(op != 0xb8)
                }
                0xba => {
                    // Only the descriptor matters, including for StringConcatFactory.
                    let call = self.class.dynamic_call(reference(value)).ok()?;
                    let (args, ret) = method_signature(&call.descriptor)?;
                    if ret == "V" {
                        return None;
                    }
                    args.len()
                }
                _ => return None,
            };
            let needed = depth + inputs - outputs;
            // A conditional can be reached from both successors. Do
            // not rescan the shared prefix for each combination of arms.
            if control && let Some(previous) = joins.insert(from, needed) {
                if previous != needed {
                    return None;
                }
                continue;
            }
            next = Some(edges(from, needed, &mut work)?);
        }
        boundary
    }

    fn call_start(&self, pc: usize, method: &MethodRef) -> Option<usize> {
        let (parameters, _) = method_signature(&method.descriptor)?;
        let start = self.stack_start(pc, parameters.len())?;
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

    fn values(
        &self,
        ends: impl Iterator<Item = usize>,
        classes: &HashSet<String>,
        sites: &mut Sites,
        calls: &mut Vec<Invocation>,
    ) -> Values {
        let mut values = Values::default();
        let parameters = self.trace(ends, |pc| {
            let bytes = &self.bytes[pc..];
            match bytes[0] {
                0xb2 | 0xb4 => {
                    if let Ok(field) = self.class.field_ref(reference(bytes))
                        && let Some(ty) = object_type(&field.descriptor)
                    {
                        values.types.insert(ty.into());
                        if classes.contains(&field.class) && bean_field(&field.descriptor, classes)
                        {
                            values.fields.push(field);
                        }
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
                        if ty != OBJECT {
                            values.types.insert(ty.into());
                        }
                        if classes.contains(&method.class) && (ty == OBJECT || classes.contains(ty))
                        {
                            values
                                .calls
                                .push(sites.register(pc, method, bytes[0], calls));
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
            for (index, arg) in args.into_iter().enumerate() {
                if parameters.contains(&slot)
                    && let Some(ty) = object_type(arg)
                {
                    values.types.insert(ty.to_owned());
                    if ty == OBJECT || classes.contains(ty) {
                        let owner = sites.owner.get_or_insert_with(|| {
                            Arc::new(ParameterOwner {
                                key: MethodRef {
                                    class: self.class.name.clone(),
                                    name: self.method.name.clone(),
                                    descriptor: self.method.descriptor.clone(),
                                },
                                virtual_method: self.method.access & (PRIVATE | STATIC) == 0
                                    && self.method.name != "<init>",
                            })
                        });
                        values.parameters.push((owner.clone(), index));
                    }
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
    pub(super) fn collect(
        &mut self,
        class: &ClassFile,
        attributes: bool,
        classes: &HashSet<String>,
    ) {
        // Field resolution visits direct superinterfaces before the superclass.
        let parents = class
            .interfaces
            .iter()
            .chain(&class.super_class)
            .filter(|name| name.as_str() != OBJECT);
        for name in parents.clone() {
            self.children
                .entry(name.clone())
                .or_default()
                .push(class.name.clone());
        }
        self.parents
            .insert(class.name.clone(), parents.cloned().collect());
        for field in &class.fields {
            if bean_field(&field.descriptor, classes) {
                self.declarations.insert(FieldRef {
                    class: class.name.clone(),
                    name: field.name.clone(),
                    descriptor: field.descriptor.clone(),
                });
            }
        }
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
                        || classes.contains(*ty)
                        || (method.name.starts_with("get") && method.descriptor.starts_with("()"))
                });
            let writes = memchr::memchr2(0xb3, 0xb5, bytes).is_some();
            // A void helper, setter or constructor can store its argument
            // even though no JSP-visible return value refers to this call.
            let invokes = bytes.iter().any(|op| matches!(*op, 0xb6..=0xb9));
            if declared.is_none() && !attributes && !writes && !invokes {
                continue;
            }
            let Some(flow) = Flow::read(class, method) else {
                continue;
            };
            let mut sites = Sites::default();
            let offsets = || flow.previous.iter().copied().filter(|&pc| pc != usize::MAX);
            if let Some(ty) = declared {
                let mut values = flow.values(
                    offsets().filter(|&pc| bytes[pc] == 0xb0),
                    classes,
                    &mut sites,
                    &mut self.sites,
                );
                values.types.remove(ty);
                values.non_virtual = method.access & (STATIC | PRIVATE) != 0;
                if !values.is_empty() || method.access & PRIVATE != 0 {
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
            if writes {
                for pc in offsets().filter(|&pc| matches!(bytes[pc], 0xb3 | 0xb5)) {
                    let Ok(field) = class.field_ref(reference(&bytes[pc..])) else {
                        continue;
                    };
                    if !classes.contains(&field.class) || !bean_field(&field.descriptor, classes) {
                        continue;
                    }
                    let mut values =
                        flow.values(std::iter::once(pc), classes, &mut sites, &mut self.sites);
                    // The declared type is already supplied by getfield/getstatic.
                    if let Some(ty) = object_type(&field.descriptor) {
                        values.types.remove(ty);
                    }
                    if !values.is_empty() {
                        self.writes.entry(field).or_default().merge(values);
                    }
                }
            }
            if attributes {
                for pc in offsets().filter(|&pc| bytes[pc] == 0xb9) {
                    if let Some((names, scope)) = flow.attribute(pc) {
                        let values =
                            flow.values(std::iter::once(pc), classes, &mut sites, &mut self.sites);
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
            if invokes {
                for pc in offsets().filter(|&pc| matches!(bytes[pc], 0xb6..=0xb9)) {
                    if sites.ids.contains_key(&pc) {
                        continue;
                    }
                    let Ok((target, _)) = class.method_ref(reference(&bytes[pc..])) else {
                        continue;
                    };
                    if classes.contains(&target.class)
                        && let Some((args, _)) = method_signature(&target.descriptor)
                        && args.iter().any(|arg| bean_field(arg, classes))
                    {
                        sites.register(pc, target, bytes[pc], &mut self.sites);
                    }
                }
            }
            // Follow argument producers iteratively. Shared prefixes and
            // loops cannot recursively expand the same invocation site.
            while let Some((pc, id)) = sites.pending.pop() {
                let descriptor = self.sites[id].target.descriptor.clone();
                let Some((args, _)) = method_signature(&descriptor) else {
                    continue;
                };
                let mut end = pc;
                for (index, arg) in args.into_iter().enumerate().rev() {
                    if bean_field(arg, classes) {
                        let input =
                            flow.values(std::iter::once(end), classes, &mut sites, &mut self.sites);
                        if !input.is_empty() {
                            self.sites[id].inputs.push((index, input));
                        }
                    }
                    if index == 0 {
                        break;
                    }
                    let Some(start) = flow.stack_start(end, 1) else {
                        break;
                    };
                    end = start;
                }
                if !self.sites[id].inputs.is_empty() {
                    self.callers
                        .entry(self.sites[id].target.clone())
                        .or_default()
                        .push(id);
                }
            }
        }
    }

    // A constant pool reference may use a subclass even for an inherited
    // field. Stop at the first declaration so a hidden field stays separate.
    fn declaration<'a>(&'a self, field: &FieldRef) -> Option<&'a FieldRef> {
        if let Some(found) = self.declarations.get(field) {
            return Some(found);
        }
        let mut key = field.clone();
        let mut pending = vec![&field.class];
        let mut seen = HashSet::new();
        while let Some(owner) = pending.pop() {
            if !seen.insert(owner) {
                continue;
            }
            key.class.clone_from(owner);
            if let Some(found) = self.declarations.get(&key) {
                return Some(found);
            }
            if let Some(parents) = self.parents.get(owner) {
                pending.extend(parents.iter().rev());
            }
        }
        None
    }

    // Writers and declarations can occur in either order in the archive.
    pub(super) fn finish_fields(&mut self) {
        let aliases: Vec<_> = self
            .writes
            .keys()
            .filter(|key| !self.declarations.contains(*key))
            .cloned()
            .collect();
        for alias in aliases {
            let values = self.writes.remove(&alias).unwrap();
            if let Some(key) = self.declaration(&alias).cloned() {
                self.writes.entry(key).or_default().merge(values);
            }
        }
    }

    // Follow only overrides of a WAR-local symbolic owner. A class may
    // implement an interface with a method inherited from a superclass
    // that does not itself implement the interface. Walk up from possible
    // receivers, never down again from their ancestors into sibling types.
    fn related_owners(&self, call: &MethodRef, mut visit: impl FnMut(&MethodRef)) {
        if !self.parents.contains_key(&call.class) {
            return;
        }
        let mut owners = HashSet::new();
        let mut pending = vec![&call.class];
        while let Some(owner) = pending.pop() {
            if owners.insert(owner)
                && let Some(children) = self.children.get(owner)
            {
                pending.extend(children);
            }
        }
        pending.extend(owners.iter().copied());
        let mut key = call.clone();
        while let Some(owner) = pending.pop() {
            key.class.clone_from(owner);
            visit(&key);
            if let Some(parents) = self.parents.get(owner) {
                pending.extend(parents.iter().filter(|parent| owners.insert(*parent)));
            }
        }
    }

    // Field and attribute writes can be roots of the search, with no
    // enclosing call site. Resolve their parameters against WAR callers.
    fn stored_inputs<'a>(
        &'a self,
        owner: &ParameterOwner,
        index: usize,
        work: &mut Vec<(&'a Values, Option<usize>)>,
    ) {
        let mut add = |key: &MethodRef| {
            if let Some(ids) = self.callers.get(key) {
                for &id in ids {
                    let site = &self.sites[id];
                    if (key == &owner.key || site.dispatch)
                        && let Some((_, input)) = site.inputs.iter().find(|&&(i, _)| i == index)
                    {
                        work.push((input, None));
                    }
                }
            }
        };
        if owner.virtual_method {
            self.related_owners(&owner.key, add);
        } else {
            add(&owner.key);
        }
    }

    // Propagate only the argument positions a callee can return. Inputs
    // to a call are evaluated in the caller's scope. A shared instruction
    // can serve several callers, including callers reached through recursion.
    fn extend<'a>(&'a self, values: &'a Values, types: &mut BTreeSet<String>) {
        #[derive(Default)]
        struct Returns<'a> {
            callers: Vec<Option<usize>>,
            inputs: Vec<(usize, &'a Values)>,
        }
        let mut work = vec![(values, None::<usize>)];
        let mut returns = HashMap::<usize, Returns>::new();
        let mut edges = HashSet::new();
        let mut fields = HashSet::new();
        let mut stored = HashSet::new();
        while let Some((values, caller)) = work.pop() {
            types.extend(values.types.iter().cloned());
            if let Some(id) = caller {
                let state = returns.get_mut(&id).expect("invocation was visited");
                for &(_, index) in &values.parameters {
                    if state.inputs.iter().any(|&(i, _)| i == index) {
                        continue;
                    }
                    if let Some((_, input)) =
                        self.sites[id].inputs.iter().find(|&&(i, _)| i == index)
                    {
                        state.inputs.push((index, input));
                        work.extend(state.callers.iter().map(|&parent| (input, parent)));
                    }
                }
            } else {
                for (owner, index) in &values.parameters {
                    if stored.insert((&owner.key, *index)) {
                        self.stored_inputs(owner, *index, &mut work);
                    }
                }
            }
            for field in &values.fields {
                if let Some(key) = self.declaration(field)
                    && fields.insert(key)
                    && let Some(source) = self.writes.get(key)
                {
                    // A write may occur in a completely different method.
                    work.push((source, None));
                }
            }
            for &id in &values.calls {
                if !edges.insert((id, caller)) {
                    continue;
                }
                let state = returns.entry(id).or_default();
                state.callers.push(caller);
                if state.callers.len() > 1 {
                    // Replay known inputs for the new caller. Newly discovered
                    // inputs will reach all callers in the parameter loop.
                    work.extend(state.inputs.iter().map(|&(_, input)| (input, caller)));
                    continue;
                }
                let site = &self.sites[id];
                let exact = self.methods.get(&site.target);
                if site.dispatch && !exact.is_some_and(|v| v.non_virtual) {
                    self.related_owners(&site.target, |key| {
                        if let Some(target) = self.methods.get(key)
                            && !target.non_virtual
                        {
                            work.push((target, Some(id)));
                        }
                    });
                } else if let Some(target) = exact {
                    work.push((target, Some(id)));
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
