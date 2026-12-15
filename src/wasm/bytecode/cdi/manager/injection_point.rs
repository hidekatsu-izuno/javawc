//! Programmatic injection points are independent of a declaring bean.
//! Read the supplied Annotated view so custom SPI implementations work too.
use super::*;
use crate::java::classfile::TRANSIENT;
use crate::wasm::bytecode::cdiliteral;
use spi::{Class as S, call};

pub(super) fn create<R: Read + Seek>(
    field: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MEMBER: u32 = 2;
    const ITEMS: u32 = 3;
    const INDEX: u32 = 4;
    const COUNT: u32 = 5;
    const QUALIFIERS: u32 = 6;
    nonnull(1, l, c);
    c.push(W::LocalGet(1));
    if !field {
        c.push(call(S::AnnotatedParameter, "getDeclaringCallable", l)?);
    }
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let annotation = Builtin::Annotation(crate::wasm::bytecode::annotation::Class::Annotation);
    let set = Builtin::by_name("java/util/Set").unwrap();
    c.extend([
        call(S::AnnotatedMember, "getJavaMember", l)?,
        W::LocalSet(MEMBER),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::CdiSpi(S::Annotated),
            "getAnnotations",
            "()Ljava/util/Set;",
            l,
        )?),
        W::Call(virtual_call(set, "toArray", "()[Ljava/lang/Object;", l)?),
        W::LocalSet(ITEMS),
        // Compact the private toArray copy to retain only qualifier annotations.
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(ITEMS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ITEMS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(virtual_call(
            annotation,
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(l.cdi_annotation_roles()),
        W::I32Const(injection::kinds::mask("isQualifier").unwrap()),
        W::I32And,
        W::If(E),
        W::LocalGet(ITEMS),
        cast(array),
        W::LocalGet(COUNT),
        W::LocalGet(ITEMS),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::ArraySet(array),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COUNT),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COUNT),
        W::If(E),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalTee(QUALIFIERS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(ITEMS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::Else,
    ]);
    cdiliteral::emit_constant(cdiliteral::Class::DefaultLiteral, "INSTANCE", l, c)?;
    let delegate = l.classes.load("jakarta/decorator/Delegate")?;
    c.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 1,
        },
        W::LocalSet(QUALIFIERS),
        W::End,
        NIL,
        W::LocalGet(1),
        call(S::Annotated, "getBaseType", l)?,
        W::LocalTee(ITEMS),
    ]);
    for name in FACADES {
        matches_type(ITEMS, name, l, c)?;
        c.push(W::If(E));
        spi::error(
            Builtin::IllegalArgumentException,
            "Missing injection type argument",
            l,
            c,
        );
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(MEMBER),
        W::LocalGet(1),
        W::LocalGet(QUALIFIERS),
        W::LocalGet(1),
        W::Call(l.class_mirror(delegate).1),
        call(S::Annotated, "isAnnotationPresent", l)?,
    ]);
    if field {
        c.extend([
            W::LocalGet(MEMBER),
            W::Call(virtual_call(Builtin::Field, "getModifiers", "()I", l)?),
            W::I32Const(i32::from(TRANSIENT)),
            W::I32And,
            W::I32Const(0),
            W::I32Ne,
        ]);
    } else {
        c.push(W::I32Const(0));
    }
    c.extend([NIL, W::StructNew(l.builtin_instance(B(Point)))]);
    Ok(vec![PAYLOAD, PAYLOAD, I, I, PAYLOAD])
}

const FACADES: [&str; 3] = [
    "jakarta/enterprise/inject/Instance",
    PROVIDER,
    "jakarta/enterprise/event/Event",
];

fn matches_type<R: Read + Seek>(
    local: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load(name)?;
    c.extend([
        W::LocalGet(local),
        W::Call(l.class_mirror(class).1),
        W::RefEq,
    ]);
    Ok(())
}

pub(super) fn resolve<R: Read + Seek>(
    validate: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    if !validate {
        nonnull(2, l, c);
    }
    let ty = if validate { 2 } else { 3 };
    let qualifiers = ty + 1;
    let raw = ty + 2;
    let annotations = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
    let set = Builtin::by_name("java/util/Set").unwrap();
    c.extend([
        W::LocalGet(1),
        call(S::InjectionPoint, "getType", l)?,
        W::LocalSet(ty),
        W::LocalGet(1),
        call(S::InjectionPoint, "getQualifiers", l)?,
        W::I32Const(0),
        W::ArrayNewDefault(annotations),
        W::Call(virtual_call(
            set,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(qualifiers),
    ]);
    // Instance, Provider and Event are injectable even when the selected
    // payload has zero or multiple candidates. Defer lookup to the caller.
    let parameterized = Builtin::by_name("java/lang/reflect/ParameterizedType").unwrap();
    let pt = l.classes.load_builtin(parameterized);
    c.push(W::LocalGet(ty));
    l.type_test(pt, c);
    c.extend([
        W::If(E),
        W::LocalGet(ty),
        W::Call(virtual_call(
            parameterized,
            "getRawType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
        W::LocalSet(raw),
    ]);
    // Bean<T> is metadata about the declaration, not a lookup for T.
    matches_type(raw, "jakarta/enterprise/inject/spi/Bean", l, c)?;
    c.extend([
        W::If(E),
        W::LocalGet(qualifiers),
        cast(annotations),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::If(E),
        W::LocalGet(qualifiers),
        cast(annotations),
        W::I32Const(0),
        W::ArrayGet(annotations),
        W::Call(virtual_call(
            Builtin::Annotation(crate::wasm::bytecode::annotation::Class::Annotation),
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
    ]);
    let default = l.classes.load("jakarta/enterprise/inject/Default")?;
    c.extend([W::Call(l.class_mirror(default).1), W::RefEq, W::If(E)]);
    if validate {
        c.extend([
            W::LocalGet(1),
            call(S::InjectionPoint, "getBean", l)?,
            W::RefIsNull,
            W::If(E),
        ]);
        spi::error(
            Builtin::CdiSpi(S::DefinitionException),
            "Bean metadata requires a declaring bean",
            l,
            c,
        );
        c.push(W::End);
    } else {
        // The context's owner can differ from the point's declaration.
        let creation = l.builtin_instance(B(Creation));
        let wrapper = l.builtin_instance(B(BeanMetadata));
        c.extend([
            W::LocalGet(2),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(creation)),
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        field(creation, 2, 2, c);
        c.extend([W::Else, NIL, W::End, W::LocalTee(raw)]);
        let bean = l.classes.load_builtin(Builtin::CdiSpi(S::Bean));
        l.type_test(bean, c);
        c.extend([W::I32Eqz, W::If(E)]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.extend([
            W::End,
            W::LocalGet(raw),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(wrapper)),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(raw),
            W::Else,
            W::LocalGet(raw),
        ]);
        field(l.builtin_instance(B(CdiManager)), 0, 0, c);
        c.extend([W::StructNew(wrapper), W::End]);
    }
    c.extend([W::Return, W::End, W::End, W::End]);
    for event in [false, true] {
        if event {
            matches_type(raw, FACADES[2], l, c)?;
        } else {
            matches_type(raw, FACADES[0], l, c)?;
            matches_type(raw, PROVIDER, l, c)?;
            c.push(W::I32Or);
        }
        c.push(W::If(E));
        if !validate {
            let types = l.classes.load("[Ljava/lang/reflect/Type;")?;
            let class = l.classes.load_builtin(Builtin::Class);
            c.extend([
                W::LocalGet(ty),
                W::Call(virtual_call(
                    parameterized,
                    "getActualTypeArguments",
                    "()[Ljava/lang/reflect/Type;",
                    l,
                )?),
                cast(types),
                W::I32Const(0),
                W::ArrayGet(types),
                W::LocalTee(raw),
            ]);
            l.type_test(class, c);
            c.extend([W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(ty),
                W::LocalGet(qualifiers),
                W::Call(l.cdi_typed_references()),
                W::Else,
                W::LocalGet(0),
                call(
                    S::BeanContainer,
                    if event { "getEvent" } else { "createInstance" },
                    l,
                )?,
                W::LocalGet(raw),
                W::LocalGet(qualifiers),
            ]);
            let target = if event {
                virtual_call(
                    Builtin::CdiEvent(crate::wasm::bytecode::cdievent::Class::Event),
                    "select",
                    "(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/event/Event;",
                    l,
                )?
            } else {
                virtual_call(
                    B(Instance),
                    "select",
                    "(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",
                    l,
                )?
            };
            c.extend([W::Call(target), W::End]);
            if !event {
                bind_context(l, c)?;
            }
        }
        c.extend([W::Return, W::End]);
    }
    c.push(W::End);
    // Built-in manager references have the default and universal qualifiers.
    c.extend([
        W::LocalGet(qualifiers),
        cast(annotations),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::If(E),
        W::LocalGet(qualifiers),
        cast(annotations),
        W::I32Const(0),
        W::ArrayGet(annotations),
        W::Call(virtual_call(
            Builtin::Annotation(crate::wasm::bytecode::annotation::Class::Annotation),
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(raw),
    ]);
    matches_type(raw, "jakarta/enterprise/inject/Default", l, c)?;
    matches_type(raw, "jakarta/enterprise/inject/Any", l, c)?;
    c.extend([W::I32Or, W::If(E)]);
    for name in [
        "jakarta/enterprise/inject/spi/BeanManager",
        "jakarta/enterprise/inject/spi/BeanContainer",
    ] {
        matches_type(ty, name, l, c)?;
        c.push(W::If(E));
        if !validate {
            c.push(W::LocalGet(0));
        }
        c.extend([W::Return, W::End]);
    }
    if validate {
        matches_type(ty, "jakarta/enterprise/inject/spi/InjectionPoint", l, c)?;
        c.extend([
            W::If(E),
            W::LocalGet(1),
            call(S::InjectionPoint, "getBean", l)?,
            W::RefIsNull,
            W::If(E),
        ]);
        spi::error(
            Builtin::CdiSpi(S::DefinitionException),
            "InjectionPoint requires a declaring bean",
            l,
            c,
        );
        c.extend([W::End, W::Return, W::End]);
    }
    c.extend([W::End, W::End]);
    if !validate {
        c.push(W::LocalGet(0));
    }
    c.extend([
        W::LocalGet(0),
        W::LocalGet(ty),
        W::LocalGet(qualifiers),
        W::Call(virtual_call(
            Builtin::CdiSpi(S::BeanContainer),
            "getBeans",
            "(Ljava/lang/reflect/Type;[Ljava/lang/annotation/Annotation;)Ljava/util/Set;",
            l,
        )?),
    ]);
    if validate {
        // Reuse resolve's candidate ranking and locals without creating a reference.
        c.extend([W::LocalSet(1), NIL, W::LocalSet(raw)]);
        return super::lookup::resolve(true, l, c);
    }
    c.extend([
        call(S::BeanContainer, "resolve", l)?,
        W::LocalTee(raw),
        W::RefIsNull,
        W::If(E),
    ]);
    throw(Builtin::UnsatisfiedResolutionException, l, c);
    let descriptor = l.builtin_instance(B(BeanDescriptor));
    let creation = l.builtin_instance(B(Creation));
    c.extend([
        W::End,
        W::LocalGet(raw),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(descriptor)),
        W::LocalGet(2),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(creation)),
        W::I32And,
        W::If(E),
    ]);
    field(descriptor, 16, raw, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
    // Never store the source on the manager's shared bean descriptor.
    field(descriptor, 0, raw, c);
    field(creation, 0, 2, c);
    copy_point(ty, qualifiers, l, c)?;
    c.extend([
        W::StructNew(injection::lookup::invocation(l)),
        W::Call(virtual_call(
            Builtin::by_name("java/util/function/Function").unwrap(),
            "apply",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(raw),
        W::LocalGet(ty),
        W::LocalGet(2),
        call(S::BeanContainer, "getReference", l)?,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, I])
}

// Read through the SPI so extension-supplied points retain their member,
// annotated declaration and bean identity too.
fn copy_point<R: Read + Seek>(
    ty: u32,
    qualifiers: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let getter = |name, l: &mut Linker<R>| call(S::InjectionPoint, name, l);
    c.extend([
        W::LocalGet(1),
        getter("getBean", l)?,
        W::LocalGet(ty),
        W::LocalGet(1),
        getter("getMember", l)?,
        W::LocalGet(1),
        getter("getAnnotated", l)?,
        W::LocalGet(qualifiers),
        W::LocalGet(1),
        getter("isDelegate", l)?,
        W::LocalGet(1),
        getter("isTransient", l)?,
        NIL,
        W::StructNew(l.builtin_instance(B(Point))),
    ]);
    Ok(())
}

// Both selection paths produce fresh descriptors. Bind every retained
// candidate, including lower ranks that a later select() can expose.
// Instance.destroy and CreationalContext.release then unlink from one queue.
fn bind_context<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    const CONTEXT: u32 = 2;
    const RESULT: u32 = 3;
    const QUALIFIERS: u32 = 4;
    const PAYLOAD_TYPE: u32 = 5;
    const REMAINING: u32 = 6;
    let creation = l.builtin_instance(B(Creation));
    let view = l.builtin_instance(B(View));
    let descriptor = l.builtin_instance(B(BeanDescriptor));
    let array = l.classes.load("[Ljava/lang/Object;")?;
    c.extend([
        W::LocalSet(RESULT),
        W::LocalGet(RESULT),
        cast(view),
        W::LocalGet(PAYLOAD_TYPE),
        W::StructSet {
            struct_type_index: view,
            field_index: 4,
        },
        W::LocalGet(RESULT),
        cast(view),
    ]);
    copy_point(PAYLOAD_TYPE, QUALIFIERS, l, c)?;
    c.extend([
        W::StructSet {
            struct_type_index: view,
            field_index: 5,
        },
        W::LocalGet(CONTEXT),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(creation)),
        W::If(E),
    ]);
    field(view, 2, RESULT, c);
    c.extend([
        W::LocalSet(REMAINING),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(REMAINING),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    field(view, 0, RESULT, c);
    c.extend([
        cast(array),
        W::LocalGet(REMAINING),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(REMAINING),
        W::ArrayGet(array),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        cast(descriptor),
    ]);
    field(creation, 0, CONTEXT, c);
    c.extend([
        W::StructSet {
            struct_type_index: descriptor,
            field_index: 1,
        },
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(())
}
