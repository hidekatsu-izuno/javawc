//! Layout method handles share the usual MethodType and boxed invocation
//! boundary. The target holds only the immutable layout or compiled path.
use super::*;
use crate::java::classfile::VARARGS;
use crate::wasm::bytecode::{
    language::{self, method_handle, method_type},
    reflection::{InvokeHelper, Type},
};

const NO_ARGS: &str = "()Ljava/lang/invoke/MethodHandle;";
const PATH_ARGS: &str =
    "([Ljava/lang/foreign/MemoryLayout$PathElement;)Ljava/lang/invoke/MethodHandle;";
pub(super) const PLAN: &str = "(Ljava/lang/foreign/MemoryLayout;[Ljava/lang/foreign/MemoryLayout$PathElement;)[Ljava/lang/Object;";
const SEGMENT: Builtin = Builtin::Foreign(Segment);
const LAYOUT: Builtin = Builtin::Foreign(Layout);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Op {
    Scale,
    Offset,
    Slice,
    AbstractScale,
    AbstractPath,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Layout, "scaleHandle", NO_ARGS) => Self::AbstractScale,
        (Layout, "byteOffsetHandle" | "sliceHandle", PATH_ARGS) => Self::AbstractPath,
        (Impl(_) | PaddingImpl | SequenceImpl | StructImpl | UnionImpl | AddressImpl, "scaleHandle", NO_ARGS) => Self::Scale,
        (Impl(_) | PaddingImpl | SequenceImpl | StructImpl | UnionImpl | AddressImpl, "byteOffsetHandle", PATH_ARGS) => Self::Offset,
        (Impl(_) | PaddingImpl | SequenceImpl | StructImpl | UnionImpl | AddressImpl, "sliceHandle", PATH_ARGS) => Self::Slice,
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::AbstractScale => ABSTRACT,
                Self::AbstractPath => ABSTRACT | VARARGS,
                Self::Scale => 0,
                _ => VARARGS,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::AbstractPath | Self::AbstractScale) {
            c.push(W::Unreachable);
            return Ok(vec![]);
        }
        l.handle_features.layout_handles |= 1 << self as u8;
        let classes = l.classes.load("[Ljava/lang/Class;")?;
        let long = l.primitive_mirror(Primitive::Long).1;
        let handle = l.builtin_instance(method_handle::HANDLE);
        let target = if self == Self::Scale { 0 } else { 2 };
        let params = target + 1;
        let arity = params + 1;
        if self == Self::Scale {
            c.extend([W::Call(long), W::I32Const(2)]);
        } else {
            let owner = Builtin::Foreign(PathImpl);
            let caller = l.classes.load_builtin(owner);
            let objects = l.classes.load("[Ljava/lang/Object;")?;
            let longs = l.classes.load("[J")?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(static_call(caller, owner, "compilePath", PLAN, l)?),
                W::LocalSet(target),
                W::Call(long),
                W::LocalGet(target),
                cast(objects),
                W::I32Const(2),
                W::ArrayGet(objects),
                cast(longs),
                W::ArrayLen,
                W::I32Const(1),
                W::I32ShrU,
                W::I32Const(if self == Self::Slice { 2 } else { 1 }),
                W::I32Add,
                // OpenJDK builds the handle before binding the fixed offset
                // or folding the enclosing-layout check. Those intermediate
                // signatures limit both final handles to 126 parameters.
                W::LocalTee(arity),
                W::I32Const(126),
                W::I32GtU,
            ]);
            reject(Builtin::IllegalArgumentException, l, c);
            c.push(W::LocalGet(arity));
        }
        c.extend([W::ArrayNew(classes), W::LocalSet(params)]);
        if self == Self::Slice {
            let segment = l.classes.load_builtin(SEGMENT);
            let mirror = l.class_mirror(segment).1;
            c.extend([
                W::LocalGet(params),
                cast(classes),
                W::I32Const(0),
                W::Call(mirror),
                W::ArraySet(classes),
                W::Call(mirror),
            ]);
        } else {
            c.push(W::Call(long));
        }
        c.extend([
            W::LocalGet(params),
            W::Call(static_call(
                class,
                method_type::BUILTIN,
                "methodType",
                "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                l,
            )?),
            W::LocalGet(target),
            W::I32Const(method_handle::LAYOUT_BASE + self as i32),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::StructNew(handle),
        ]);
        Ok(if self == Self::Scale {
            vec![PAYLOAD]
        } else {
            vec![PAYLOAD, PAYLOAD, ValType::I32]
        })
    }
}

pub(in crate::wasm::bytecode) fn dispatch<R: Read + Seek>(
    enabled: u8,
    class: u32,
    kind: u32,
    target: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let args = l.classes.reference_array().expect("boxed handle arguments");
    let unbox = l.reflect_helper(InvokeHelper::HandleArgument(Type::Primitive(
        Primitive::Long,
    )));
    let arg = |i| {
        [
            W::LocalGet(1),
            cast(args),
            W::I32Const(i),
            W::ArrayGet(args),
        ]
    };
    let plan = 3 + locals.len() as u32;
    let cursor = plan + 1;
    let offset = plan + 2;
    let index = plan + 3;
    let base = plan + 4;
    let segment = plan + 5;
    locals.extend([
        PAYLOAD,
        ValType::I32,
        ValType::I64,
        ValType::I64,
        ValType::I64,
        PAYLOAD,
    ]);
    for op in [Op::Scale, Op::Offset, Op::Slice] {
        if enabled & (1 << op as u8) == 0 {
            continue;
        }
        field(class, kind, 0, c);
        c.extend([
            W::I32Const(method_handle::LAYOUT_BASE + op as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        if op == Op::Scale {
            field(class, target, 0, c);
            for i in 0..2 {
                c.extend(arg(i));
                c.push(W::Call(unbox));
            }
            c.extend([
                W::Call(virtual_call(LAYOUT, "scale", "(JJ)J", l)?),
                W::Call(l.wrapper_factory(Primitive::Long)),
                W::Return,
                W::End,
            ]);
            continue;
        }
        let slice = op == Op::Slice;
        let longs = l.classes.load("[J")?;
        let component = |i, c: &mut Vec<W<'static>>| {
            field(class, target, 0, c);
            c.extend([cast(args), W::I32Const(i), W::ArrayGet(args)]);
        };
        c.extend(arg(slice as i32));
        c.extend([W::Call(unbox), W::LocalSet(base)]);
        if slice {
            // Check the enclosing layout before evaluating any open indices.
            c.extend(arg(0));
            c.push(W::LocalSet(segment));
            nonnull(segment, l, c);
            c.extend([W::LocalGet(segment), W::LocalGet(base)]);
            component(0, c);
            c.extend([
                W::Call(virtual_call(
                    SEGMENT,
                    "asSlice",
                    "(JLjava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/MemorySegment;",
                    l,
                )?),
                W::LocalSet(segment),
            ]);
        }
        component(2, c);
        evaluate(
            args,
            longs,
            unbox,
            plan,
            cursor,
            offset,
            index,
            W::I32Const(1 + slice as i32),
            l,
            c,
        );
        if slice {
            c.extend([W::LocalGet(segment), W::LocalGet(offset)]);
            component(1, c);
            c.extend([
                W::Call(virtual_call(LAYOUT, "byteSize", "()J", l)?),
                W::Call(virtual_call(
                    SEGMENT,
                    "asSlice",
                    "(JJ)Ljava/lang/foreign/MemorySegment;",
                    l,
                )?),
            ]);
        } else {
            c.extend([
                W::LocalGet(base),
                W::LocalGet(offset),
                W::Call(static_call(
                    class,
                    Builtin::Language(language::Class::Math),
                    "addExact",
                    "(JJ)J",
                    l,
                )?),
                W::Call(l.wrapper_factory(Primitive::Long)),
            ]);
        }
        c.extend([W::Return, W::End]);
    }
    Ok(())
}

// The compiled long[] is on the operand stack. All paths receive boxed
// coordinates in argument array 1, after the owner and base arguments.
pub(super) fn evaluate<R: Read + Seek>(
    args: u32,
    longs: u32,
    unbox: u32,
    plan: u32,
    cursor: u32,
    offset: u32,
    index: u32,
    first: W<'static>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    // plan = [fixed displacement, stride0, bound0, stride1, bound1, ...].
    c.extend([
        W::LocalTee(plan),
        cast(longs),
        W::I32Const(0),
        W::ArrayGet(longs),
        W::LocalSet(offset),
        W::I32Const(1),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(plan),
        cast(longs),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(args),
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32ShrU,
        first,
        W::I32Add,
        W::ArrayGet(args),
        W::Call(unbox),
        W::LocalTee(index),
        W::LocalGet(plan),
        cast(longs),
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(longs),
        W::I64GeU,
    ]);
    reject(Builtin::IndexOutOfBoundsException, l, c);
    c.extend([
        W::LocalGet(offset),
        W::LocalGet(plan),
        cast(longs),
        W::LocalGet(cursor),
        W::ArrayGet(longs),
        W::LocalGet(index),
        W::I64Mul,
        W::I64Add,
        W::LocalSet(offset),
        W::LocalGet(cursor),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
