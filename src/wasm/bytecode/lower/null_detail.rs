//! Operand descriptions for implicit NullPointerExceptions (Java 14+).
//! Diagnostic provenance is independent of verifier types and non-null proofs.

use super::*;
use crate::wasm::bytecode::boxing::Primitive;

#[derive(Clone, Default)]
pub(super) struct Operands {
    // A slot is described only if a single instruction produced its value.
    // Two distinct loads of the same variable are ambiguous to HotSpot.
    values: BTreeMap<usize, (usize, Source)>,
    written: BTreeSet<u16>,
}

impl Operands {
    pub(super) fn merge(&mut self, incoming: &Self) {
        self.values.retain(|height, (origin, _)| {
            incoming
                .values
                .get(height)
                .is_some_and(|(other, _)| origin == other)
        });
        self.written.extend(&incoming.written);
    }

    pub(super) fn pop(&mut self, height: usize) {
        self.values.remove(&height);
    }

    pub(super) fn get(&self, height: usize) -> Option<Source> {
        self.values.get(&height).map(|(_, source)| source.clone())
    }
}

#[derive(Clone)]
enum Part {
    Name(String),
    Returned(String),
    Field(String),
    Index(String),
}

#[derive(Clone)]
pub(super) struct Source(Vec<Part>);

impl Source {
    pub(super) fn name(name: String) -> Self {
        Self(vec![Part::Name(name)])
    }

    pub(super) fn returned(name: String) -> Self {
        Self(vec![Part::Returned(name)])
    }

    fn append(base: Option<Self>, part: Part) -> Self {
        let mut path = base.unwrap_or_else(|| Self(Vec::new()));
        // HotSpot describes at most five nested operand producers.
        if path.0.len() == 5 {
            path.0.remove(0);
        }
        path.0.push(part);
        path
    }

    pub(super) fn field(base: Option<Self>, name: &str) -> Self {
        Self::append(base, Part::Field(name.to_owned()))
    }

    pub(super) fn array(base: Option<Self>, index: Option<Self>) -> Self {
        let index = index.map_or_else(|| "...".into(), |value| value.render());
        Self::append(base, Part::Index(index))
    }

    fn render(&self) -> String {
        let mut text = String::new();
        for part in &self.0 {
            match part {
                Part::Name(name) | Part::Returned(name) => text.push_str(name),
                Part::Field(name) => {
                    if !text.is_empty() {
                        text.push('.');
                    }
                    text.push_str(name);
                }
                Part::Index(index) => {
                    if text.is_empty() {
                        text.push_str("<array>");
                    }
                    text.push('[');
                    text.push_str(index);
                    text.push(']');
                }
            }
        }
        text
    }
}

impl Frame {
    pub(super) fn source(&self) -> Option<Source> {
        self.operands.get(self.stack.len())
    }

    pub(super) fn describe(&mut self, source: Source) {
        if let Some(offset) = self.producer {
            self.operands
                .values
                .insert(self.stack.len(), (offset, source));
        }
    }

    pub(super) fn describe_op(
        &mut self,
        method: &Code,
        offset: usize,
        operation: &Op,
        signature: &Signature,
        instance: bool,
    ) {
        match operation {
            Op::Load(_, slot) => self.describe(local(
                method,
                offset,
                *slot,
                signature,
                instance,
                self.operands.written.contains(slot),
            )),
            Op::Store(_, slot) | Op::Increment(slot, _) => {
                // Only parameters can change their fallback name after a write.
                if *slot < 256 {
                    self.operands.written.insert(*slot);
                }
            }
            Op::Null => self.describe(Source::name("null".into())),
            Op::Constant(crate::java::classfile::Number::Int(i)) => {
                self.describe(Source::name(i.to_string()))
            }
            _ => {}
        }
    }
}

fn local(
    method: &Code,
    offset: usize,
    slot: u16,
    signature: &Signature,
    instance: bool,
    written: bool,
) -> Source {
    if let Some((_, _, name)) = method
        .local_names
        .iter()
        .find(|(index, scope, _)| *index == slot && scope.contains(&offset))
    {
        return Source::name(name.clone());
    }
    if !written {
        if instance && slot == 0 {
            return Source::name("this".into());
        }
        let mut position = 0;
        for (index, param) in signature.params.iter().enumerate() {
            if position == slot {
                return Source::name(format!("<parameter{}>", index + usize::from(!instance)));
            }
            position += param.slots() as u16;
        }
    }
    Source::name(format!("<local{slot}>"))
}

fn short(name: &str) -> &str {
    match name.trim_end_matches("[]") {
        "java.lang.Object" | "java.lang.String" => &name["java.lang.".len()..],
        _ => name,
    }
}

pub(super) fn method_name(method: &MethodRef) -> Result<String> {
    let class = method.class.replace('/', ".");
    let mut descriptor = &method.descriptor[1..];
    let mut arguments = Vec::new();
    while !descriptor.starts_with(')') {
        let name = super::super::link::native_type_name(&mut descriptor)?;
        arguments.push(short(&name).to_owned());
    }
    Ok(format!(
        "{}.{}({})",
        short(&class),
        method.name,
        arguments.join(", ")
    ))
}

pub(super) fn element_name(element: Element) -> &'static str {
    match element {
        Element::Reference => "object",
        Element::Primitive(b'B') => "byte/boolean",
        Element::Primitive(tag) => Primitive::of(tag).unwrap().name(),
    }
}

pub(super) fn check<R: Read + Seek>(
    code: &mut Instructions,
    local: u32,
    link: &mut Linker<R>,
    action: impl FnOnce() -> String,
    source: Option<Source>,
) {
    let class = link.exception(Builtin::NullPointerException);
    if link.classes.target_release() < 17 {
        exceptions::check_nonnull(code, local, class);
        return;
    }
    let mut detail = action();
    if let Some(source) = source {
        if matches!(source.0.as_slice(), [Part::Returned(_)]) {
            detail.push_str(" because the return value of ");
        } else {
            detail.push_str(" because ");
        }
        detail.push_str(&format!("\"{}\" is null", source.render()));
    }
    // The VM's helpful text is visible via getMessage(), but isn't the
    // explicit Throwable.detailMessage saved for a failed class initializer.
    code.extend([W::LocalTee(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let message = W::Call(concat::word(&detail, link));
    if let Some(factory) = link.implicit_npe_factory() {
        code.extend([message, W::Call(factory)]);
    } else {
        code.extend(exceptions::implicit_npe(class, message));
    }
    // Stack capture and handler selection belong to the original bytecode site.
    code.extend([W::Throw(TAG), W::End, W::LocalGet(local)]);
}

pub(super) fn invocation<R: Read + Seek>(
    frame: &Frame,
    locals: &mut Locals,
    link: &mut Linker<R>,
    code: &mut Instructions,
    method: &MethodRef,
    params: &[Value],
) -> Result<()> {
    let name = method_name(method)?;
    // JVM evaluates all arguments before testing the receiver.
    let args: Vec<_> = params
        .iter()
        .enumerate()
        .map(|(i, &kind)| locals.index(Location::Temporary(i + 1), kind))
        .collect();
    code.extend(args.iter().rev().copied().map(W::LocalSet));
    let receiver = locals.index(Location::Temporary(0), Value::Ref(OBJECT));
    check(
        code,
        receiver,
        link,
        || format!("Cannot invoke \"{name}\""),
        frame.source(),
    );
    code.extend(args.into_iter().map(W::LocalGet));
    Ok(())
}
