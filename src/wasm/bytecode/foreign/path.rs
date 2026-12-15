//! Memory layout paths. A fixed offset consumes indexed sequence steps,
//! whereas selection follows an open sequence step without advancing.
//! Handle factories retain dynamic strides and bounds alongside the fixed offset.
use super::*;
use crate::java::classfile::{SYNTHETIC, VARARGS};
use crate::wasm::bytecode::{
    Value as Slot, collections, concat::word, exceptions::throw_new_with_message,
};
use wasm_encoder::HeapType;

pub(super) const KIND: u32 = 0;
const NAME: u32 = 1;
const INDEX: u32 = 2;
const STEP: u32 = 3;
const GROUP_NAME: i32 = 0;
const GROUP_INDEX: i32 = 1;
const SEQUENCE_INDEX: i32 = 2;
const SEQUENCE_RANGE: i32 = 3;
const SEQUENCE_OPEN: i32 = 4;
pub(super) const DEREFERENCE: i32 = 5;
const INVALID: Builtin = Builtin::IllegalArgumentException;
pub(super) const ELEMENTS: &str = "[Ljava/lang/foreign/MemoryLayout$PathElement;";
const NULLARY: &str = "()Ljava/lang/foreign/MemoryLayout$PathElement;";
const INDEXED: &str = "(J)Ljava/lang/foreign/MemoryLayout$PathElement;";
const OFFSET_SIG: &str = "([Ljava/lang/foreign/MemoryLayout$PathElement;)J";
const SELECT_SIG: &str =
    "([Ljava/lang/foreign/MemoryLayout$PathElement;)Ljava/lang/foreign/MemoryLayout;";
const OFFSET_HELPER: &str =
    "(Ljava/lang/foreign/MemoryLayout;[Ljava/lang/foreign/MemoryLayout$PathElement;)J";
const SELECT_HELPER: &str = "(Ljava/lang/foreign/MemoryLayout;[Ljava/lang/foreign/MemoryLayout$PathElement;)Ljava/lang/foreign/MemoryLayout;";
const COMPILE_HELPER: &str = "(Ljava/lang/foreign/MemoryLayout;[Ljava/lang/foreign/MemoryLayout$PathElement;)[Ljava/lang/Object;";
const LAYOUT: Builtin = Builtin::Foreign(Layout);
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const OPTIONAL: Builtin = Builtin::Http(super::super::http::Class::Optional);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Factory(i32),
    Abstract,
    Walk(bool),
    Helper(bool),
    Compile,
    Equals,
    Hash,
    Text,
}

impl Op {
    runtime_methods! {
    [pub(super) fn] class, name, descriptor => Self;
    (Path, "groupElement", "(Ljava/lang/String;)Ljava/lang/foreign/MemoryLayout$PathElement;") => Self::Factory(GROUP_NAME),
    (Path, "groupElement", INDEXED) => Self::Factory(GROUP_INDEX),
    (Path, "sequenceElement", INDEXED) => Self::Factory(SEQUENCE_INDEX),
    (Path, "sequenceElement", "(JJ)Ljava/lang/foreign/MemoryLayout$PathElement;") => Self::Factory(SEQUENCE_RANGE),
    (Path, "sequenceElement", NULLARY) => Self::Factory(SEQUENCE_OPEN),
    (Path, "dereferenceElement", NULLARY) => Self::Factory(DEREFERENCE),
    (PathImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
    (PathImpl, "hashCode", "()I") => Self::Hash,
    (PathImpl, "toString", "()Ljava/lang/String;") => Self::Text,
    (Layout, "byteOffset", OFFSET_SIG) => Self::Abstract,
    (Layout, "select", SELECT_SIG) => Self::Abstract,
    (Impl(_) | PaddingImpl | SequenceImpl | StructImpl | UnionImpl | AddressImpl, "byteOffset", OFFSET_SIG) => Self::Walk(true),
    (Impl(_) | PaddingImpl | SequenceImpl | StructImpl | UnionImpl | AddressImpl, "select", SELECT_SIG) => Self::Walk(false),
    (PathImpl, "resolveOffset", OFFSET_HELPER) => Self::Helper(true),
    (PathImpl, "resolveLayout", SELECT_HELPER) => Self::Helper(false),
    (PathImpl, "compilePath", COMPILE_HELPER) => Self::Compile,
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory(_) => STATIC,
                Self::Abstract => ABSTRACT | VARARGS,
                Self::Walk(_) => VARARGS,
                Self::Helper(_) | Self::Compile => STATIC | SYNTHETIC,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.builtin_instance(Builtin::Foreign(PathImpl));
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Factory(kind) => return factory(kind, ty, class, l, c),
            Self::Walk(offset) => {
                // Share one traversal per operation among all concrete layout classes.
                let (name, desc) = if offset {
                    ("resolveOffset", OFFSET_HELPER)
                } else {
                    ("resolveLayout", SELECT_HELPER)
                };
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        Builtin::Foreign(PathImpl),
                        name,
                        desc,
                        l,
                    )?),
                ]);
            }
            Self::Helper(true) => return walk(Resolution::Offset, ty, l, c),
            Self::Helper(false) => return walk(Resolution::Select, ty, l, c),
            Self::Compile => return walk(Resolution::Plan, ty, l, c),
            Self::Equals => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for i in [KIND, INDEX, STEP] {
                    field(ty, i, 0, c);
                    field(ty, i, 1, c);
                    c.extend([
                        if i == KIND { W::I32Ne } else { W::I64Ne },
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                field(ty, NAME, 0, c);
                field(ty, NAME, 1, c);
                c.push(W::Call(static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?));
            }
            Self::Hash => {
                when_kind(ty, GROUP_NAME, c);
                field(ty, NAME, 0, c);
                c.extend([
                    W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                    W::Return,
                    W::End,
                ]);
                when_kind(ty, DEREFERENCE, c);
                c.extend([W::I32Const(31), W::Return, W::End]);
                long_hash(ty, INDEX, c);
                field(ty, KIND, 0, c);
                c.extend([
                    W::I32Const(SEQUENCE_RANGE),
                    W::I32Eq,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(31),
                    W::Else,
                    W::I32Const(1),
                    W::End,
                    W::I32Mul,
                ]);
                long_hash(ty, STEP, c);
                c.push(W::I32Add);
            }
            Self::Text => {
                let decimal = decimal(class, l)?;
                for (kind, name) in [
                    (SEQUENCE_OPEN, "sequenceElement()"),
                    (DEREFERENCE, "dereferenceElement()"),
                ] {
                    when_kind(ty, kind, c);
                    c.extend([W::Call(word(name, l)), W::Return, W::End]);
                }
                when_kind(ty, GROUP_NAME, c);
                c.push(W::Call(word("groupElement(\"", l)));
                field(ty, NAME, 0, c);
                c.extend([
                    W::Call(word("\")", l)),
                    W::Call(l.concatenate_strings(3)),
                    W::Return,
                    W::End,
                ]);
                field(ty, KIND, 0, c);
                c.extend([
                    W::I32Const(GROUP_INDEX),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("groupElement(", l)),
                    W::Else,
                    W::Call(word("sequenceElement(", l)),
                    W::End,
                ]);
                field(ty, INDEX, 0, c);
                c.push(W::Call(decimal));
                field(ty, KIND, 0, c);
                c.extend([
                    W::I32Const(SEQUENCE_RANGE),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word(", ", l)),
                ]);
                field(ty, STEP, 0, c);
                c.extend([
                    W::Call(decimal),
                    W::Call(word(")", l)),
                    W::Call(l.concatenate_strings(3)),
                    W::Else,
                    W::Call(word(")", l)),
                    W::End,
                    W::Call(l.concatenate_strings(3)),
                ]);
            }
        }
        Ok(vec![])
    }
}
fn decimal<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::String,
        "valueOf",
        "(J)Ljava/lang/String;",
        l,
    )
}
fn when_kind(ty: u32, kind: i32, c: &mut Vec<W<'static>>) {
    field(ty, KIND, 0, c);
    c.extend([W::I32Const(kind), W::I32Eq, W::If(BlockType::Empty)]);
}
fn long_hash(ty: u32, i: u32, c: &mut Vec<W<'static>>) {
    field(ty, i, 0, c);
    field(ty, i, 0, c);
    c.extend([W::I64Const(32), W::I64ShrU, W::I64Xor, W::I32WrapI64]);
}
fn factory<R: Read + Seek>(
    kind: i32,
    ty: u32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    match kind {
        GROUP_NAME => nonnull(0, l, c),
        GROUP_INDEX | SEQUENCE_INDEX => {
            c.extend([
                W::LocalGet(0),
                W::I64Const(0),
                W::I64LtS,
                W::If(BlockType::Empty),
            ]);
            throw_new_with_message(l.exception(INVALID), W::Call(word("Index < 0", l)), c);
            c.push(W::End);
        }
        SEQUENCE_RANGE => {
            locals.push(PAYLOAD);
            for (slot, message) in [
                (0, "Start index must be positive: "),
                (1, "Step must be != 0: "),
            ] {
                c.push(W::LocalGet(slot));
                if slot == 0 {
                    c.extend([W::I64Const(0), W::I64LtS]);
                } else {
                    c.push(W::I64Eqz);
                }
                c.extend([
                    W::If(BlockType::Empty),
                    W::Call(word(message, l)),
                    W::LocalGet(slot),
                    W::Call(decimal(class, l)?),
                    W::Call(l.concatenate_strings(2)),
                    W::LocalSet(2),
                ]);
                throw_new_with_message(l.exception(INVALID), W::LocalGet(2), c);
                c.push(W::End);
            }
        }
        _ => {
            let key = if kind == SEQUENCE_OPEN {
                "java/lang/foreign/MemoryLayout$PathElement/sequence"
            } else {
                "java/lang/foreign/MemoryLayout$PathElement/dereference"
            };
            let slot = l.builtin_global(key, Slot::Ref(ty));
            c.extend([
                W::GlobalGet(slot),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(kind),
                W::RefNull(NULL_REF),
                W::I64Const(0),
                W::I64Const(0),
                W::StructNew(ty),
                W::GlobalSet(slot),
                W::End,
                W::GlobalGet(slot),
            ]);
            return Ok(locals);
        }
    }
    c.extend([
        W::I32Const(kind),
        if kind == GROUP_NAME {
            W::LocalGet(0)
        } else {
            W::RefNull(NULL_REF)
        },
        if kind == GROUP_NAME {
            W::I64Const(0)
        } else {
            W::LocalGet(0)
        },
        if kind == SEQUENCE_RANGE {
            W::LocalGet(1)
        } else {
            W::I64Const(0)
        },
        W::StructNew(ty),
    ]);
    Ok(locals)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Resolution {
    Offset,
    Select,
    Plan,
}

// Local indices shared by the path walker and its plan emitter.
const CURRENT: u32 = 2;
const CURSOR: u32 = 3;
const PART: u32 = 4;
const TAG: u32 = 5;
const MEMBERS: u32 = 6;
const MEMBER: u32 = 7;
const MEMBER_INDEX: u32 = 8;
const MEMBER_COUNT: u32 = 9;
const STRUCT: u32 = 10;
const DISTANCE: u32 = 11;

const PLAN: u32 = 12;
const NEXT: u32 = 13;
const COUNT: u32 = 14;
const STRIDE: u32 = 15;
const BOUND: u32 = 16;

fn walk<R: Read + Seek>(
    mode: Resolution,
    path: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load(ELEMENTS)?;
    let sequence = l.builtin_instance(Builtin::Foreign(SequenceImpl));
    let structure = l.builtin_instance(Builtin::Foreign(StructImpl));
    let union = l.builtin_instance(Builtin::Foreign(UnionImpl));
    let size = virtual_call(LAYOUT, "byteSize", "()J", l)?;
    let members = virtual_call(
        Builtin::Foreign(Group),
        "memberLayouts",
        "()Ljava/util/List;",
        l,
    )?;
    let list_size = virtual_call(LIST, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    let name = virtual_call(LAYOUT, "name", "()Ljava/util/Optional;", l)?;
    let or_else = virtual_call(
        OPTIONAL,
        "orElse",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    nonnull(1, l, c);
    let plan = if mode == Resolution::Plan {
        let longs = l.classes.load("[J")?;
        // One pair per path element is an upper bound. Trim fixed steps at
        // the end, so each path element is fetched and validated only once.
        c.extend([
            W::LocalGet(1),
            cast(array),
            W::ArrayLen,
            W::I32Const(2),
            W::I32Mul,
            W::I32Const(1),
            W::I32Add,
            W::ArrayNewDefault(longs),
            W::LocalSet(PLAN),
            W::I32Const(1),
            W::LocalSet(NEXT),
        ]);
        Some(longs)
    } else {
        None
    };
    c.extend([
        W::LocalGet(0),
        W::LocalSet(CURRENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(CURSOR),
        W::ArrayGet(array),
        W::LocalSet(PART),
    ]);
    nonnull(PART, l, c);
    field(path, KIND, PART, c);
    c.extend([
        W::LocalTee(TAG),
        W::I32Const(GROUP_INDEX),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    // The offset of a union member is always zero. Struct offsets include
    // every preceding member, even explicit padding and unnamed layouts.
    c.extend([
        W::LocalGet(CURRENT),
        W::RefTestNonNull(HeapType::Concrete(structure)),
        W::LocalTee(STRUCT),
        W::LocalGet(CURRENT),
        W::RefTestNonNull(HeapType::Concrete(union)),
        W::I32Or,
        W::I32Eqz,
    ]);
    reject(INVALID, l, c);
    c.extend([
        W::LocalGet(CURRENT),
        W::Call(members),
        W::LocalTee(MEMBERS),
        W::Call(list_size),
        W::LocalSet(MEMBER_COUNT),
        W::I32Const(0),
        W::LocalSet(MEMBER_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(MEMBER_INDEX),
        W::LocalGet(MEMBER_COUNT),
        W::I32GeU,
    ]);
    reject(INVALID, l, c);
    c.extend([
        W::LocalGet(MEMBERS),
        W::LocalGet(MEMBER_INDEX),
        W::Call(get),
        W::LocalSet(MEMBER),
        W::LocalGet(TAG),
        W::I32Const(GROUP_NAME),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(path, NAME, PART, c);
    c.extend([
        W::LocalGet(MEMBER),
        W::Call(name),
        W::RefNull(NULL_REF),
        W::Call(or_else),
        W::Call(l.string_equals()),
        W::Else,
    ]);
    field(path, INDEX, PART, c);
    c.extend([
        W::LocalGet(MEMBER_INDEX),
        W::I64ExtendI32U,
        W::I64Eq,
        W::End,
        W::BrIf(1),
    ]);
    if mode != Resolution::Select {
        c.extend([
            W::LocalGet(STRUCT),
            W::If(BlockType::Empty),
            W::LocalGet(DISTANCE),
            W::LocalGet(MEMBER),
            W::Call(size),
            W::I64Add,
            W::LocalSet(DISTANCE),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(MEMBER_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(MEMBER_INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MEMBER),
        W::LocalSet(CURRENT),
        W::Else,
    ]);

    // Only handles accept ranges. VarHandle splits paths at dereferences before this walk.
    c.push(W::LocalGet(TAG));
    match mode {
        Resolution::Offset => c.extend([W::I32Const(SEQUENCE_INDEX), W::I32Ne]),
        Resolution::Select => c.extend([W::I32Const(SEQUENCE_OPEN), W::I32Ne]),
        Resolution::Plan => c.extend([W::I32Const(SEQUENCE_OPEN), W::I32GtU]),
    }
    c.extend([
        W::LocalGet(CURRENT),
        W::RefTestNonNull(HeapType::Concrete(sequence)),
        W::I32Eqz,
        W::I32Or,
    ]);
    reject(INVALID, l, c);
    if mode != Resolution::Select {
        if plan.is_some() {
            field(sequence, 4, CURRENT, c);
            c.extend([
                W::LocalSet(COUNT),
                W::LocalGet(TAG),
                W::I32Const(SEQUENCE_OPEN),
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
        }
        field(path, INDEX, PART, c);
        field(sequence, 4, CURRENT, c);
        c.push(W::I64GeU);
        reject(INVALID, l, c);
        if plan.is_some() {
            c.push(W::End);
        }
    }
    field(sequence, 3, CURRENT, c);
    c.push(W::LocalSet(CURRENT));
    if mode != Resolution::Select {
        // The start is zero for an open coordinate. Construction already
        // verified that sequence count times element size fits a Java long.
        field(path, INDEX, PART, c);
        c.extend([
            W::LocalGet(CURRENT),
            W::Call(size),
            W::I64Mul,
            W::LocalGet(DISTANCE),
            W::I64Add,
            W::LocalSet(DISTANCE),
        ]);
    }
    if let Some(longs) = plan {
        coordinate(path, longs, size, c);
    }
    c.extend([
        W::End,
        W::LocalGet(CURSOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(CURSOR),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let mut locals = vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I64,
    ];
    if let Some(longs) = plan {
        locals.extend([
            PAYLOAD,
            ValType::I32,
            ValType::I64,
            ValType::I64,
            ValType::I64,
        ]);
        finish_plan(longs, l.classes.load("[Ljava/lang/Object;")?, c);
    } else {
        c.push(W::LocalGet(if mode == Resolution::Offset {
            DISTANCE
        } else {
            CURRENT
        }));
    }
    Ok(locals)
}

// Each dynamic coordinate contributes a signed byte stride and an exclusive
// index bound, in outermost-to-innermost order.
fn coordinate(path: u32, longs: u32, size: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(TAG),
        W::I32Const(SEQUENCE_INDEX),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::Call(size),
        W::LocalSet(STRIDE),
        W::LocalGet(COUNT),
        W::LocalSet(BOUND),
        W::LocalGet(TAG),
        W::I32Const(SEQUENCE_RANGE),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(STRIDE),
    ]);
    field(path, STEP, PART, c);
    c.extend([W::I64Mul, W::LocalSet(STRIDE)]);
    // OpenJDK uses ceilDiv(remaining, abs(step)). For non-empty ranges use
    // 1 + (remaining - 1) / abs(step) to avoid overflowing at Long.MAX_VALUE.
    field(path, STEP, PART, c);
    c.extend([
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Result(ValType::I64)),
        W::LocalGet(COUNT),
    ]);
    field(path, INDEX, PART, c);
    c.extend([W::I64Sub, W::I64Const(1), W::I64Sub]);
    field(path, STEP, PART, c);
    c.extend([W::I64DivU, W::I64Const(1), W::I64Add, W::Else]);
    // Math.abs(Long.MIN_VALUE) remains negative. A positive remaining
    // length divided by that value rounds up to zero in the JDK.
    field(path, STEP, PART, c);
    c.extend([
        W::I64Const(i64::MIN),
        W::I64Eq,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(0),
        W::Else,
    ]);
    field(path, INDEX, PART, c);
    c.push(W::I64Const(0));
    field(path, STEP, PART, c);
    c.extend([
        W::I64Sub,
        W::I64DivU,
        W::I64Const(1),
        W::I64Add,
        W::End,
        W::End,
        W::LocalSet(BOUND),
        W::End,
    ]);
    for local in [STRIDE, BOUND] {
        c.extend([
            W::LocalGet(PLAN),
            cast(longs),
            W::LocalGet(NEXT),
            W::LocalGet(local),
            W::ArraySet(longs),
            W::LocalGet(NEXT),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(NEXT),
        ]);
    }
    c.push(W::End);
}

fn finish_plan(longs: u32, objects: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(PLAN),
        cast(longs),
        W::I32Const(0),
        W::LocalGet(DISTANCE),
        W::ArraySet(longs),
        W::LocalGet(0),
        W::LocalGet(CURRENT),
        W::LocalGet(NEXT),
        W::LocalGet(PLAN),
        cast(longs),
        W::ArrayLen,
        W::I32Ne,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(NEXT),
        W::ArrayNewDefault(longs),
        W::LocalTee(MEMBERS),
        cast(longs),
        W::I32Const(0),
        W::LocalGet(PLAN),
        cast(longs),
        W::I32Const(0),
        W::LocalGet(NEXT),
        W::ArrayCopy {
            array_type_index_dst: longs,
            array_type_index_src: longs,
        },
        W::LocalGet(MEMBERS),
        W::Else,
        W::LocalGet(PLAN),
        W::End,
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 3,
        },
    ]);
}
