//! Each descent holds a parent link. Visited beans are scoped to this path,
//! so siblings sharing the same instance still report separate violations.
use super::index::{CONVERT, DEFAULT_GROUP, INDEX};
use super::index::{CURRENT, RESULT, ROOT, ROOT_TYPE, TEMP};
use super::*;
use crate::java::classfile::AnnotationValue as A;

const PARENT: u32 = 0;
const ANCESTOR: u32 = 1;
const PREFIX: u32 = 2;
const BEAN: u32 = 3;
const TYPE: u32 = 4;
const VIOLATIONS: u32 = 5;
pub(super) const FRAME: u32 = 6;
const INVOCATION: u32 = 6;
const KIND: u32 = 7;

pub(super) fn invocation<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        W::LocalGet(FRAME),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    field(l.builtin_instance(B(Frame)), INVOCATION, FRAME, c);
    c.push(W::End);
}

pub(super) fn kind<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        W::LocalGet(FRAME),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    field(l.builtin_instance(B(Frame)), KIND, FRAME, c);
    c.push(W::End);
}

pub(super) fn begin<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let owner = l.builtin_instance(B(Engine));
    let (set, init) = collections::constructor(owner, J(C::HashSet), "()V", l)?;
    let frame = l.builtin_instance(B(Frame));
    c.extend([
        W::LocalGet(FRAME),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(1),
        W::LocalSet(ROOT),
        W::LocalGet(2),
        W::LocalSet(ROOT_TYPE),
        W::StructNewDefault(set),
        W::LocalTee(RESULT),
        W::Call(init),
        W::Else,
    ]);
    for (slot, local) in [(BEAN, ROOT), (TYPE, ROOT_TYPE), (VIOLATIONS, RESULT)] {
        field(frame, slot, FRAME, c);
        c.push(W::LocalSet(local));
    }
    c.push(W::End);
    Ok(())
}

// A converted sequence must not stop at a violation from an earlier
// sibling. Reuse an empty sink, otherwise preserve the path, ancestry and
// invocation in a private frame. RESULT still points to the caller's sink.
pub(super) fn sequence_frame<R: Read + Seek>(
    empty: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let frame = l.builtin_instance(B(Frame));
    c.extend([
        W::LocalGet(FRAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(RESULT),
        W::Call(empty),
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    custom::metadata::collection(J(C::HashSet), TEMP, l, c)?;
    for slot in [PARENT, ANCESTOR, PREFIX, BEAN, TYPE] {
        field(frame, slot, FRAME, c);
    }
    c.push(W::LocalGet(TEMP));
    for slot in [INVOCATION, KIND] {
        field(frame, slot, FRAME, c);
    }
    c.extend([W::StructNew(frame), W::LocalSet(FRAME), W::End, W::End]);
    Ok(())
}

pub(super) fn path<R: Read + Seek>(
    key: Option<PathName>,
    layers: &[container::Layer],
    cascade: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::LocalGet(FRAME),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    field(l.builtin_instance(B(Frame)), PREFIX, FRAME, c);
    c.push(W::End);
    if let Some(key) = key {
        return container::path(key, layers, cascade, l, c);
    }
    c.extend([
        W::RefNull(NULL_REF),
        W::Call(concat::word("", l)),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(2),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(B(BeanPath))),
    ]);
    Ok(())
}

pub(super) fn descend<R: Read + Seek>(
    registry: &custom::Registry,
    key: PathName,
    constraints: &[index::Rule],
    layers: &[container::Layer],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let frame = l.builtin_instance(B(Frame));
    let engine = l.builtin_instance(B(Engine));
    c.extend([
        W::Block(EMPTY),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(CURRENT),
        W::LocalGet(1),
        W::RefEq,
    ]);
    // A receiver can also be its own argument or constructor result.
    kind(l, c);
    c.extend([
        W::I32Eqz,
        W::I32And,
        W::BrIf(0),
        W::LocalGet(FRAME),
        W::LocalSet(TEMP),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(TEMP),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(frame, ANCESTOR, TEMP, c);
    c.extend([W::LocalGet(CURRENT), W::RefEq, W::BrIf(2)]);
    field(frame, PARENT, TEMP, c);
    c.extend([
        W::LocalSet(TEMP),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(CURRENT),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(Builtin::Object, "getClass", CLASS, l)?),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    groups(constraints, l, c)?;
    c.extend([W::LocalGet(FRAME), W::LocalGet(1)]);
    path(Some(key), layers, true, l, c)?;
    c.extend([
        W::LocalGet(ROOT),
        W::LocalGet(ROOT_TYPE),
        W::LocalGet(RESULT),
    ]);
    invocation(l, c);
    c.extend([W::I32Const(0), W::StructNew(frame)]);
    visits::child(registry, layers, l, c)?;
    c.extend([
        W::Call(virtual_call_from(
            engine,
            B(Engine),
            "javawcCheck",
            SCAN,
            l,
        )?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

pub(super) fn display<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        l,
    )?;
    field(class, 0, 0, c);
    c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    field(class, 2, 0, c);
    c.push(W::Else);
    field(class, 0, 0, c);
    c.extend([W::Call(virtual_call_from(
        class,
        B(BeanPath),
        "toString",
        STRING,
        l,
    )?)]);
    field(class, 7, 0, c);
    c.extend([
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("", l)),
        W::Else,
        W::Call(concat::word(".", l)),
        W::End,
        W::Call(concat),
    ]);
    field(class, 2, 0, c);
    c.extend([W::Call(concat), W::End]);
    Ok(())
}

pub(super) fn iterator<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (list, init) = collections::constructor(class, J(C::ArrayList), "()V", l)?;
    c.extend([
        W::StructNewDefault(list),
        W::LocalTee(1),
        W::Call(init),
        W::LocalGet(0),
        W::LocalSet(2),
        W::Loop(EMPTY),
        W::LocalGet(1),
    ]);
    for (tag, node) in [
        (7, ParameterSegment),
        (6, CrossParameterSegment),
        (5, ReturnValueSegment),
        (4, ConstructorSegment),
        (3, MethodSegment),
        (2, BeanSegment),
        (1, ElementSegment),
        (0, Segment),
    ] {
        if tag != 7 {
            c.push(W::Else);
        }
        if tag != 0 {
            field(class, 7, 2, c);
            c.extend([
                W::I32Const(tag),
                if tag == 7 { W::I32GeU } else { W::I32Eq },
                W::If(BlockType::Result(PAYLOAD)),
            ]);
        }
        for slot in [1, 2, 0] {
            field(class, slot, 2, c);
        }
        if tag == 7 {
            field(class, 7, 2, c);
            c.extend([W::I32Const(7), W::I32Sub]);
        } else if tag == 3 || tag == 4 {
            field(class, 6, 2, c);
        }
        c.push(W::StructNew(l.builtin_instance(B(node))));
    }
    c.extend((0..7).map(|_| W::End));
    c.extend([
        W::Call(virtual_call(J(C::List), "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
    ]);
    field(class, 0, 2, c);
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(1),
        W::Call(static_call(
            class,
            J(C::Collections),
            "reverse",
            "(Ljava/util/List;)V",
            l,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(
            J(C::List),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
    ]);
    Ok(())
}

// Apply a conversion once at this edge. Never update the caller's group array
// or feed a converted group through a second mapping on the same member.
fn groups<R: Read + Seek>(
    annotations: &[index::Rule],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let mut pairs = Vec::new();
    for a in annotations.iter().filter(|a| a.descriptor == CONVERT) {
        let class = |key: &str| match a.elements.get(key) {
            Some(A::Class(desc)) => desc.strip_prefix('L')?.strip_suffix(';'),
            _ => None,
        };
        let from = class("from").unwrap_or(DEFAULT_GROUP);
        let Some(to) = class("to") else {
            throw(B(DeclarationException), l, c);
            return Ok(());
        };
        if pairs.iter().any(|&(name, _)| name == from) {
            throw(B(DeclarationException), l, c);
            return Ok(());
        }
        pairs.push((from, to));
    }
    if pairs.is_empty() {
        c.push(W::LocalGet(sequence_default::REQUESTED));
        return Ok(());
    }
    let array = l.classes.load("[Ljava/lang/Class;")?;
    let len = || {
        [
            W::LocalGet(sequence_default::REQUESTED),
            cast(array),
            W::ArrayLen,
        ]
    };
    let item = || {
        [
            W::LocalGet(sequence_default::REQUESTED),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
        ]
    };
    c.extend(len());
    c.extend([W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
    if let Some(&(_, to)) = pairs.iter().find(|&&(name, _)| name == DEFAULT_GROUP) {
        let target = l.classes.load(to)?;
        c.extend([
            W::Call(l.class_mirror(target).1),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 1,
            },
        ]);
    } else {
        c.push(W::LocalGet(sequence_default::REQUESTED));
    }
    c.push(W::Else);
    c.extend(len());
    c.extend([
        W::ArrayNewDefault(array),
        W::LocalSet(TEMP),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(EMPTY),
        W::LocalGet(TEMP),
        cast(array),
        W::LocalGet(INDEX),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (from, to) in pairs {
        let source = l.classes.load(from)?;
        let target = l.classes.load(to)?;
        c.extend(item());
        c.extend([
            W::Call(l.class_mirror(source).1),
            W::RefEq,
            W::If(EMPTY),
            W::Call(l.class_mirror(target).1),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend(item());
    c.extend([
        W::End,
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
    ]);
    c.extend(len());
    c.extend([W::I32LtU, W::BrIf(0), W::End, W::LocalGet(TEMP), W::End]);
    Ok(())
}

// TraversableResolver receives the path to the owning bean, excluding the
// property under consideration. At the root that path has an unnamed node.
pub(super) fn parent_path<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        W::LocalGet(FRAME),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::Call(concat::word("", l)),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(2),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(B(BeanPath))),
        W::Else,
    ]);
    field(l.builtin_instance(B(Frame)), PREFIX, FRAME, c);
    c.push(W::End);
}
