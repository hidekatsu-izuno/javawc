//! Preserve the emitter's original annotations and add qualifiers from each
//! immutable Event.select() call when an observer asks for event metadata.
use super::*;
use crate::wasm::bytecode::instant::static_call;

const ANNOTATIONS: &str = "[Ljava/lang/annotation/Annotation;";

pub(super) fn inject<R: Read + Seek>(
    supplied: &Qualifiers,
    annotations: &[RuntimeAnnotation],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let annotations = expand_repeatable(annotations, l)?;
    let array = l.classes.load(ANNOTATIONS)?;
    qualifiers::point_annotations(supplied, &annotations, true, array, l, c)
}

pub(super) fn emit<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let emitter = l.builtin_instance(EMITTER);
    let set = l.allocate(emitter, "java/util/HashSet")?;
    let init = l
        .construct(
            emitter,
            &MethodRef {
                class: "java/util/HashSet".into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            set,
            set,
        )?
        .context("missing event qualifier set constructor")?;
    // Matching is complete, so both qualifier comparison locals are free.
    const RUNTIME_TYPE: u32 = EXPECTED;
    const SET: u32 = ACTUAL;
    c.extend([
        W::LocalGet(PAYLOAD_LOCAL),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(RUNTIME_TYPE),
    ]);
    // An injected parameterized type describes the payload only while
    // its raw class matches. A subclass needs its own runtime mirror.
    field(emitter, 3, SOURCE, c);
    c.push(W::RefEq);
    field(emitter, 6, SOURCE, c);
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(emitter, 6, SOURCE, c);
    c.extend([
        W::Else,
        W::LocalGet(RUNTIME_TYPE),
        W::End,
        W::Call(l.initialize(set)),
        l.new_object(set),
        W::LocalTee(SET),
        W::Call(init),
        W::LocalGet(SOURCE),
        W::LocalSet(PARENT),
    ]);
    let array = l.classes.load(ANNOTATIONS)?;
    let add = virtual_call(
        Builtin::by_name("java/util/Set").unwrap(),
        "add",
        "(Ljava/lang/Object;)Z",
        l,
    )?;
    // Process the static qualifiers once, then walk the selection chain.
    field(emitter, 4, SOURCE, c);
    c.extend([
        W::LocalSet(EXTRAS),
        W::Block(E),
        W::Loop(E),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(EXTRAS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SET),
        W::LocalGet(EXTRAS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(add),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    field(emitter, 2, PARENT, c);
    c.extend([W::LocalTee(EXTRAS), W::RefIsNull, W::BrIf(1)]);
    field(emitter, 1, PARENT, c);
    c.extend([
        W::LocalSet(PARENT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(SET),
        W::Call(static_call(
            emitter,
            Builtin::by_name("java/util/Collections").unwrap(),
            "unmodifiableSet",
            "(Ljava/util/Set;)Ljava/util/Set;",
            l,
        )?),
    ]);
    field(emitter, 5, SOURCE, c);
    c.extend([W::StructNew(l.builtin_instance(Builtin::Cdi(
        cdi::Class::SyntheticEventMetadata,
    )))]);
    Ok(())
}
