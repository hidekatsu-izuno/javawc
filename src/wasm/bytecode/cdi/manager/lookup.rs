//! BeanContainer lookup exposes all eligible descriptors, including beans
//! hidden by a higher-priority alternative until resolve() is called.
use super::super::*;
use crate::wasm::bytecode::cdiliteral;

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    match name {
        "getBeans" => beans(descriptor.starts_with("(Ljava/lang/String;"), false, l, c),
        "getPassivationCapableBean" => beans(false, true, l, c),
        "resolve" => resolve(false, l, c),
        _ => unreachable!(),
    }
}

fn beans<R: Read + Seek>(
    named: bool,
    by_id: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 3;
    const INDEX: u32 = 4;
    const BEAN: u32 = 5;
    const RESULTS: u32 = 6;
    const COUNT: u32 = 7;
    const REFLECTIVE: u32 = 8;
    let view = l.builtin_instance(B(View));
    let bean = l.builtin_instance(B(BeanDescriptor));
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let mut locals = Vec::new();
    if named || by_id {
        // Reserve the slot occupied by the qualifier array in the other overload.
        locals.push(PAYLOAD);
    } else {
        nonnull(2, l, c);
        let annotations = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
        c.extend([
            W::LocalGet(2),
            cast(annotations),
            W::ArrayLen,
            W::I32Eqz,
            W::If(E),
        ]);
        cdiliteral::emit_constant(cdiliteral::Class::DefaultLiteral, "INSTANCE", l, c)?;
        c.extend([
            W::ArrayNewFixed {
                array_type_index: annotations,
                array_size: 1,
            },
            W::LocalSet(2),
            W::End,
        ]);
    }
    locals.extend([PAYLOAD, I, PAYLOAD, PAYLOAD, I, I]);
    // getBeans and ID lookup must return the same descriptor. Keep the
    // manager's unfiltered view private so user-created Instance handles
    // continue to own their independent dependent queues.
    let manager = l.builtin_instance(B(CdiManager));
    field(manager, 1, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(E),
        W::LocalGet(0),
        cast(manager),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::CdiSpi(spi::Class::BeanContainer),
            "createInstance",
            "()Ljakarta/enterprise/inject/Instance;",
            l,
        )?),
        W::StructSet {
            struct_type_index: manager,
            field_index: 1,
        },
        W::End,
    ]);
    field(manager, 1, 0, c);
    c.push(W::LocalSet(SOURCE));
    if !named && !by_id {
        c.push(W::LocalGet(1));
        let class = l.classes.load_builtin(Builtin::Class);
        l.type_test(class, c);
        c.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(SOURCE), W::LocalGet(1), W::LocalGet(2),
            W::Call(virtual_call(B(Instance),"select","(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",l)?),
            W::Else,
            // A Type object supplied by reflection may carry generic arguments.
            // Compare against the exposed bean types, including wildcard bounds.
            W::I32Const(1), W::LocalSet(REFLECTIVE),
            W::LocalGet(SOURCE), W::LocalGet(2),
            W::Call(virtual_call(B(Instance),"select","([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",l)?),
            W::End, W::LocalSet(SOURCE),
        ]);
    }
    if !by_id {
        field(view, 2, SOURCE, c);
        c.extend([W::ArrayNewDefault(array), W::LocalSet(RESULTS)]);
    }
    c.extend([W::Block(E), W::Loop(E), W::LocalGet(INDEX)]);
    field(view, 2, SOURCE, c);
    c.extend([W::I32GeU, W::BrIf(1)]);
    field(view, 0, SOURCE, c);
    c.extend([
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(BEAN),
    ]);
    if named || by_id {
        c.push(W::LocalGet(1));
        field(bean, if by_id { 14 } else { 4 }, BEAN, c);
        c.push(W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?));
    } else {
        c.extend([W::LocalGet(REFLECTIVE), W::If(BlockType::Result(I))]);
        matches_type(BEAN, 1, l, c)?;
        c.extend([W::Else, W::I32Const(1), W::End]);
    }
    c.push(W::If(E));
    if by_id {
        c.extend([W::LocalGet(BEAN), W::Return]);
    } else {
        c.extend([
            W::LocalGet(RESULTS),
            cast(array),
            W::LocalGet(COUNT),
            W::LocalGet(BEAN),
            W::ArraySet(array),
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COUNT),
        ]);
    }
    c.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if by_id {
        c.push(super::NIL);
        return Ok(locals);
    }
    c.extend([
        // Set.of rejects nulls. Copy only the populated prefix.
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalTee(SOURCE),
        cast(array),
        W::I32Const(0),
        W::LocalGet(RESULTS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(SOURCE),
    ]);
    points::set(view, l, c)?;
    Ok(locals)
}

pub(super) fn resolve<R: Read + Seek>(
    validate: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURSOR: u32 = 2;
    const CURRENT: u32 = 3;
    const BEST: u32 = 4;
    const RANK: u32 = 5;
    const MAX: u32 = 6;
    const TIE: u32 = 7;
    let iter = Builtin::by_name("java/util/Iterator").unwrap();
    let set = Builtin::by_name("java/util/Set").unwrap();
    let bean = l.builtin_instance(B(BeanDescriptor));
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(set, "iterator", ITER, l)?),
        W::LocalSet(CURSOR),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(virtual_call(iter, "next", GET, l)?),
        W::LocalSet(CURRENT),
    ]);
    // Absolute priorities allow resolve to work even for an unordered subset
    // or a set assembled from several independent lookups.
    c.extend([
        W::LocalGet(CURRENT),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(bean)),
        W::If(BlockType::Result(ValType::I64)),
    ]);
    field(bean, 12, CURRENT, c);
    c.extend([
        W::Else,
        W::LocalGet(CURRENT),
        W::Call(virtual_call(
            Builtin::CdiSpi(spi::Class::BeanAttributes),
            "isAlternative",
            "()Z",
            l,
        )?),
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(0),
        W::Else,
        W::I64Const(i64::MIN),
        W::End,
        W::End,
        W::LocalSet(RANK),
        // An unprioritized XML alternative ties with any other alternative.
        W::LocalGet(BEST),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(RANK),
        W::I64Const(i64::MAX),
        W::I64Eq,
        W::LocalGet(MAX),
        W::I64Const(i64::MAX),
        W::I64Eq,
        W::I32Or,
        W::I32And,
        W::LocalGet(MAX),
        W::I64Const(i64::MIN),
        W::I64Ne,
        W::I32And,
        W::LocalGet(RANK),
        W::I64Const(i64::MIN),
        W::I64Ne,
        W::I32And,
        W::If(E),
        W::I32Const(1),
        W::LocalSet(TIE),
        W::I64Const(i64::MAX),
        W::LocalSet(MAX),
        W::Br(1),
        W::End,
        W::LocalGet(BEST),
        W::RefIsNull,
        W::LocalGet(RANK),
        W::LocalGet(MAX),
        W::I64GtS,
        W::I32Or,
        W::If(E),
        W::LocalGet(CURRENT),
        W::LocalSet(BEST),
        W::LocalGet(RANK),
        W::LocalSet(MAX),
        W::I32Const(0),
        W::LocalSet(TIE),
        W::Else,
        W::LocalGet(RANK),
        W::LocalGet(MAX),
        W::I64Eq,
        W::LocalGet(TIE),
        W::I32Or,
        W::LocalSet(TIE),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TIE),
        W::If(E),
    ]);
    if validate {
        spi::error(
            Builtin::InjectionException,
            "Ambiguous dependencies for injection point",
            l,
            c,
        );
        c.extend([W::End, W::LocalGet(BEST), W::RefIsNull, W::If(E)]);
        spi::error(
            Builtin::InjectionException,
            "Unsatisfied dependencies for injection point",
            l,
            c,
        );
        c.push(W::End);
    } else {
        throw(Builtin::AmbiguousResolutionException, l, c);
        c.extend([W::End, W::LocalGet(BEST)]);
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        I,
    ])
}

// First try exact Type equality, including custom Bean implementations.
// Linked descriptors also retain a closure ID for wildcard assignability.
pub(super) fn matches_type<R: Read + Seek>(
    bean: u32,
    ty: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let descriptor = l.builtin_instance(B(BeanDescriptor));
    c.extend([
        W::LocalGet(bean),
        spi::call(spi::Class::BeanAttributes, "getTypes", l)?,
        W::LocalGet(ty),
        W::Call(virtual_call(
            Builtin::by_name("java/util/Set").unwrap(),
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Result(I)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(bean),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(descriptor)),
        W::If(BlockType::Result(I)),
        W::LocalGet(ty),
    ]);
    field(descriptor, 11, bean, c);
    c.extend([
        W::Call(l.instance_wildcards()),
        W::Else,
        W::I32Const(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
