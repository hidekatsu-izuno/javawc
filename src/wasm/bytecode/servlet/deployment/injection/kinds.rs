//! CDI annotation roles for the linked deployment. Class mirrors can become
//! reachable after the manager methods, so build the table at final emission.
use super::*;
use crate::java::classfile::ANNOTATION;
use crate::wasm::bytecode::annotation::presence::platform_annotations;

const SCOPE: i32 = 1;
const NORMAL: i32 = 2;
const PASSIVATING: i32 = 4;
const QUALIFIER: i32 = 8;
const STEREOTYPE: i32 = 16;
const BINDING: i32 = 32;
const REPEATABLE_ROLE: i32 = 64;

pub(in crate::wasm::bytecode) fn mask(method: &str) -> Option<i32> {
    Some(match method {
        "isScope" => SCOPE,
        "isNormalScope" => NORMAL,
        "isPassivatingScope" => PASSIVATING,
        "isQualifier" => QUALIFIER,
        "isStereotype" => STEREOTYPE,
        "isInterceptorBinding" => BINDING,
        _ => return None,
    })
}

fn role(annotation: &RuntimeAnnotation) -> i32 {
    match annotation.descriptor.as_str() {
        "Ljakarta/inject/Scope;" => SCOPE,
        "Ljakarta/enterprise/context/NormalScope;" => {
            let passivating = matches!(
                annotation.elements.get("passivating"),
                Some(AnnotationValue::Boolean(true))
            );
            SCOPE | NORMAL | if passivating { PASSIVATING } else { 0 }
        }
        REPEATABLE => REPEATABLE_ROLE,
        "Ljakarta/inject/Qualifier;" => QUALIFIER,
        "Ljakarta/enterprise/inject/Stereotype;" => STEREOTYPE,
        "Ljakarta/interceptor/InterceptorBinding;" => BINDING,
        _ => 0,
    }
}

// A linked list keeps registrations local to this deployment. Class
// mirrors preserve class-loader identity. The runtime list includes calls
// whose arguments or control flow could not be resolved at link time.
fn registry<R: Read + Seek>(l: &mut Linker<R>, array: u32) -> u32 {
    if let Some(slot) = l.bean_discovery.registered_scopes {
        return slot;
    }
    let slot = l.global(Value::Ref(array));
    l.bean_discovery.registered_scopes = Some(slot);
    slot
}

pub(in crate::wasm::bytecode) fn add_scope<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::{
        cdi::spi::Class as S,
        documents::{nonnull, throw},
    };
    nonnull(1, l, c);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let head = registry(l, array);
    c.extend([
        W::LocalGet(2),
        W::I32Eqz,
        W::LocalGet(3),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::CdiSpi(S::DeploymentException), l, c);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::I32Const(SCOPE),
        W::I32Const(NORMAL),
        W::I32Const(0),
        W::LocalGet(2),
        W::Select,
        W::I32Or,
        W::I32Const(PASSIVATING),
        W::I32Const(0),
        W::LocalGet(3),
        W::Select,
        W::I32Or,
        W::RefI31,
        W::GlobalGet(head),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 3,
        },
        W::GlobalSet(head),
    ]);
    Ok(())
}

// Shared platform classes may be owned by the runtime image instead of
// the WAR. Link their mirrors explicitly while tasks can still be requested.
pub(in crate::wasm::bytecode) fn platform<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    use crate::wasm::bytecode::{annotation, documents::field, reflection::CLASS_ID};
    let mut code = vec![];
    if !l.bean_discovery.extensions.is_empty() {
        use crate::wasm::bytecode::documents::cast;
        let array = l.classes.load("[Ljava/lang/Object;")?;
        let head = registry(l, array);
        let item = |slot| {
            [
                W::LocalGet(2),
                cast(array),
                W::I32Const(slot),
                W::ArrayGet(array),
            ]
        };
        code.extend([
            W::GlobalGet(head),
            W::LocalSet(2),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        code.extend(item(0));
        code.extend([W::LocalGet(0), W::RefEq, W::If(BlockType::Empty)]);
        code.extend(item(1));
        code.extend([
            W::RefCastNonNull(HeapType::I31),
            W::I31GetU,
            W::LocalSet(3),
            W::Br(2),
            W::End,
        ]);
        code.extend(item(2));
        code.extend([W::LocalSet(2), W::Br(0), W::End, W::End]);
    }
    for kind in annotation::jakarta::Class::all() {
        let annotations =
            platform_annotations(annotation::Class::Jakarta(kind), l.classes.target_release())
                .unwrap_or_default();
        let flags = annotations
            .iter()
            .chain(l.bean_discovery.meta(kind.name()))
            .fold(0, |flags, a| flags | role(a));
        if flags != 0 {
            let class = l.classes.load(kind.name())?;
            code.extend([
                W::LocalGet(0),
                W::Call(l.class_mirror(class).1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(flags),
                W::LocalGet(3),
                W::I32Or,
                W::Return,
                W::End,
            ]);
        }
    }
    field(l.builtin_instance(Builtin::Class), CLASS_ID, 0, &mut code);
    code.push(W::LocalSet(1));
    Ok(code)
}

pub(in crate::wasm::bytecode) fn body<R: Read + Seek>(
    l: &Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<(Signature, Body)> {
    for class in 0..l.classes.count() {
        let Some(file) = l.classes.file(class) else {
            continue;
        };
        if file.access & ANNOTATION == 0 {
            continue;
        }
        let annotations = l.bean_discovery.annotations(class, &file, |_| true)?;
        let flags = annotations
            .iter()
            .chain(l.bean_discovery.meta(l.classes.name(class)))
            .fold(0, |flags, a| flags | role(a));
        if flags != 0 {
            code.extend([
                W::LocalGet(1),
                W::I32Const(l.classes.mirror_id(class)),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::I32Const(flags),
                W::LocalGet(3),
                W::I32Or,
                W::Return,
                W::End,
            ]);
        }
    }
    code.extend([W::LocalGet(3), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(crate::wasm::bytecode::classes::OBJECT)],
            result: Some(Value::Int),
        },
        Body::new([ValType::I32, PAYLOAD, ValType::I32], code),
    ))
}

// Emit replacement rows only for annotations changed during discovery.
// Untouched types use the same declared annotations as Java reflection.
pub(in crate::wasm::bytecode) fn definition_overrides<R: Read + Seek>(
    mask: i32,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for class in l.bean_discovery.modified_types(l) {
        if l.classes.access(class) & ANNOTATION == 0 {
            continue;
        }
        let mut annotations = if let Some(file) = l.classes.file(class) {
            l.bean_discovery.annotations(class, &file, |_| true)?
        } else if let Some(Builtin::Annotation(kind)) = l.classes.builtin(class) {
            platform_annotations(kind, l.classes.target_release()).unwrap_or_default()
        } else {
            continue;
        };
        for marker in l.bean_discovery.meta(l.classes.name(class)) {
            if !annotations
                .iter()
                .any(|a| a.descriptor == marker.descriptor)
            {
                annotations.push(marker.clone());
            }
        }
        if annotations.iter().any(|a| role(a) & mask != 0) {
            code.extend([
                W::LocalGet(1),
                W::Call(l.class_mirror(class).1),
                W::RefEq,
                W::If(BlockType::Empty),
            ]);
            emit_annotations(&annotations, l, code)?;
            code.extend([W::Br(1), W::End]);
        }
    }
    Ok(())
}

// Validate the varargs before searching, even if the candidate set is empty.
// Compare annotation types, independent of member values or literal classes.
pub(in crate::wasm::bytecode) fn validate_qualifiers<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<Body> {
    use crate::wasm::bytecode::{
        annotation,
        documents::{cast, nonnull, throw, virtual_call},
    };
    const INDEX: u32 = 1;
    const PRIOR: u32 = 2;
    const ITEM: u32 = 3;
    const TYPE: u32 = 4;
    const ROLES: u32 = 5;
    const E: BlockType = BlockType::Empty;
    let array = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
    let kind = virtual_call(
        Builtin::Annotation(annotation::Class::Annotation),
        "annotationType",
        "()Ljava/lang/Class;",
        l,
    )?;
    let mut c = vec![
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
    ];
    nonnull(ITEM, l, &mut c);
    c.extend([
        W::LocalGet(ITEM),
        W::Call(kind),
        W::LocalTee(TYPE),
        W::Call(l.cdi_annotation_roles()),
        W::LocalTee(ROLES),
        W::I32Const(QUALIFIER),
        W::I32And,
        W::I32Eqz,
        W::If(E),
    ]);
    throw(Builtin::IllegalArgumentException, l, &mut c);
    c.extend([
        W::End,
        W::LocalGet(ROLES),
        W::I32Const(REPEATABLE_ROLE),
        W::I32And,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(INDEX),
        W::LocalSet(PRIOR),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(PRIOR),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(PRIOR),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(PRIOR),
        W::ArrayGet(array),
        W::Call(kind),
        W::LocalGet(TYPE),
        W::RefEq,
        W::If(E),
    ]);
    throw(Builtin::IllegalArgumentException, l, &mut c);
    c.extend([
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(Body::new(
        [ValType::I32, ValType::I32, PAYLOAD, PAYLOAD, ValType::I32],
        c,
    ))
}

// Instance.select merges qualifiers as a set of Java annotations. Equality
// here includes @Nonbinding members, unlike candidate matching. Retain distinct
// repeatable values for InjectionPoint.getQualifiers().
pub(in crate::wasm::bytecode) fn merge_qualifiers<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<Body> {
    use crate::wasm::bytecode::{
        annotation,
        documents::{cast, throw, virtual_call},
    };
    const ADDED: u32 = 0;
    const PREVIOUS: u32 = 1;
    const INDEX: u32 = 2;
    const PRIOR: u32 = 3;
    const ITEM: u32 = 4;
    const TYPE: u32 = 5;
    const OLD: u32 = 6;
    const RESULT: u32 = 7;
    const E: BlockType = BlockType::Empty;
    let array = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
    let kind = virtual_call(
        Builtin::Annotation(annotation::Class::Annotation),
        "annotationType",
        "()Ljava/lang/Class;",
        l,
    )?;
    let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?;
    let mut c = vec![
        W::LocalGet(ADDED),
        W::Call(l.validate_cdi_qualifiers()),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(ADDED),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ADDED),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(ITEM),
        W::Call(kind),
        W::LocalSet(TYPE),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::ArrayLen,
        W::LocalSet(PRIOR),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(PRIOR),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::LocalGet(PRIOR),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(PRIOR),
        W::ArrayGet(array),
        W::LocalTee(OLD),
        W::Call(kind),
        W::LocalGet(TYPE),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(ITEM),
        W::LocalGet(OLD),
        W::Call(equals),
        W::BrIf(2),
        W::LocalGet(TYPE),
        W::Call(l.cdi_annotation_roles()),
        W::I32Const(REPEATABLE_ROLE),
        W::I32And,
        W::BrIf(0),
    ];
    throw(Builtin::IllegalArgumentException, l, &mut c);
    // Append only new values. An empty or redundant selection shares its
    // parent's immutable array and never retains caller-owned varargs.
    c.extend([
        W::End,
        W::End,
        W::LocalGet(PREVIOUS),
        cast(array),
        W::ArrayLen,
        W::LocalTee(PRIOR),
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(RESULT),
        cast(array),
        W::I32Const(0),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(PRIOR),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(RESULT),
        cast(array),
        W::LocalGet(PRIOR),
        W::LocalGet(ITEM),
        W::ArraySet(array),
        W::LocalGet(RESULT),
        W::LocalSet(PREVIOUS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PREVIOUS),
        W::End,
    ]);
    Ok(Body::new(
        [
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
        ],
        c,
    ))
}
