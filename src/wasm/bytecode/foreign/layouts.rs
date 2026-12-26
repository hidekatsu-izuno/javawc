//! Primitive layouts carry their byte alignment and byte order. Heap byte
//! arrays guarantee only one-byte alignment, even at an even offset.
use super::*;
use Primitive::*;
type Entry = (&'static str, &'static str, Op);
pub(super) struct Info {
    p: Primitive,
    name: &'static str,
    size: i64,
    pub(super) interface: &'static str,
    pub(super) implementation: &'static str,
    pub(super) interfaces: &'static [Builtin],
    get: &'static str,
    set: &'static str,
    array: &'static str,
    with_name: &'static str,
    without_name: &'static str,
    with_order: &'static str,
    with_alignment: &'static str,
}
// Share descriptors between reflection, constant lookup and bytecode dispatch.
macro_rules! primitives{
    ($(($kind:ident,$name:literal,$size:literal,$desc:literal)),*)=>{
        impl Class{
            pub(in crate::wasm::bytecode) const ALL:&'static [Self]=&[
                Segment,Heap,Scope,HeapScope,Layout,Value,Arena,Allocator,ArenaImpl,SliceAllocator,Padding,PaddingImpl,Sequence,SequenceImpl,Group,Struct,Union,StructImpl,UnionImpl,Path,PathImpl,Descriptor,DescriptorImpl,Address,AddressImpl,AddressEntry,CleanupEntry,AutoCleanup,LiveEntry,SegmentSplit,NativeLinker,NativeLinkerImpl,LinkOption,OptionImpl,Lookup,LookupChain,EmptyLookup,$(Of($kind),Impl($kind)),*
            ];
        }
        const TYPES:&[Info]=&[$(Info{
            p:$kind,name:$name,size:$size,
            interface:concat!("java/lang/foreign/ValueLayout$Of",stringify!($kind)),
            implementation:concat!("unjw/internal/",stringify!($kind),"Layout"),
            interfaces:&[Builtin::Foreign(Of($kind))],
            get:concat!("(Ljava/lang/foreign/ValueLayout$Of", stringify!($kind), ";J)",$desc),
            set:concat!("(Ljava/lang/foreign/ValueLayout$Of", stringify!($kind), ";J",$desc,")V"),
            array:concat!("(Ljava/lang/foreign/ValueLayout$Of", stringify!($kind), ";)[",$desc),
            with_name:concat!("(Ljava/lang/String;)Ljava/lang/foreign/ValueLayout$Of",stringify!($kind),";"),
            without_name:concat!("()Ljava/lang/foreign/ValueLayout$Of",stringify!($kind),";"),
            with_order:concat!("(Ljava/nio/ByteOrder;)Ljava/lang/foreign/ValueLayout$Of",stringify!($kind),";"),
            with_alignment:concat!("(J)Ljava/lang/foreign/ValueLayout$Of",stringify!($kind),";"),
        }),*];
    }
}
primitives!(
    (Byte, "JAVA_BYTE", 1, "B"),
    (Boolean, "JAVA_BOOLEAN", 1, "Z"),
    (Char, "JAVA_CHAR", 2, "C"),
    (Short, "JAVA_SHORT", 2, "S"),
    (Int, "JAVA_INT", 4, "I"),
    (Long, "JAVA_LONG", 8, "J"),
    (Float, "JAVA_FLOAT", 4, "F"),
    (Double, "JAVA_DOUBLE", 8, "D")
);
pub(in crate::wasm::bytecode) const CONSTANTS: &[&str] = &[
    "JAVA_BYTE",
    "ADDRESS",
    "ADDRESS_UNALIGNED",
    "JAVA_BOOLEAN",
    "JAVA_CHAR",
    "JAVA_SHORT",
    "JAVA_INT",
    "JAVA_LONG",
    "JAVA_FLOAT",
    "JAVA_DOUBLE",
    "JAVA_CHAR_UNALIGNED",
    "JAVA_SHORT_UNALIGNED",
    "JAVA_INT_UNALIGNED",
    "JAVA_LONG_UNALIGNED",
    "JAVA_FLOAT_UNALIGNED",
    "JAVA_DOUBLE_UNALIGNED",
];
pub(super) fn info(p: Primitive) -> &'static Info {
    TYPES.iter().find(|i| i.p == p).unwrap()
}
fn named(name: &str) -> &'static Info {
    TYPES
        .iter()
        .find(|i| i.name == name.trim_end_matches("_UNALIGNED"))
        .unwrap()
}
pub(in crate::wasm::bytecode) fn constant_type(name: &str) -> Builtin {
    if name.starts_with("ADDRESS") {
        return Builtin::Foreign(Address);
    }
    Builtin::Foreign(Of(named(name).p))
}
pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if name.starts_with("ADDRESS") {
        c.extend([
            W::I64Const(if name == "ADDRESS" { 8 } else { 1 }),
            W::I32Const(1),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::StructNew(l.builtin_instance(Builtin::Foreign(AddressImpl))),
        ]);
        return;
    }
    let ty = named(name);
    let alignment = if name.ends_with("_UNALIGNED") {
        1
    } else {
        ty.size
    };
    let class = l.builtin_instance(Builtin::Foreign(Impl(ty.p)));
    c.extend([
        W::I64Const(alignment),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Size(Primitive),
    Alignment(Primitive),
    Order(Primitive),
    Carrier(Primitive),
    WithOrder(Primitive),
    WithAlignment(Primitive),
    Access {
        p: Primitive,
        write: bool,
        indexed: bool,
    },
    ToArray(Primitive),
    Name(Primitive),
    Rename(Primitive, bool),
    Equals(Primitive),
    Hash(Primitive),
    Text(Primitive),
}
pub(super) fn entries(class: Class) -> impl Iterator<Item = Entry> {
    let mut out = Vec::new();
    if matches!(class, Segment | Heap) {
        for ty in TYPES {
            let p = ty.p;
            for (name, write, indexed) in [
                ("get", false, false),
                ("set", true, false),
                ("getAtIndex", false, true),
                ("setAtIndex", true, true),
            ] {
                out.push((
                    name,
                    if write { ty.set } else { ty.get },
                    Op::Access { p, write, indexed },
                ));
            }
            if p != Boolean {
                out.push(("toArray", ty.array, Op::ToArray(p)));
            }
        }
    }
    // Interface bodies are replaced by abstract declarations at lookup.
    let p = match class {
        Of(p) | Impl(p) => p,
        _ => Byte,
    };
    if matches!(class, Layout | Impl(_)) {
        out.extend([
            ("name", "()Ljava/util/Optional;", Op::Name(p)),
            ("equals", "(Ljava/lang/Object;)Z", Op::Equals(p)),
            ("hashCode", "()I", Op::Hash(p)),
            ("toString", "()Ljava/lang/String;", Op::Text(p)),
            ("byteSize", "()J", Op::Size(p)),
            ("byteAlignment", "()J", Op::Alignment(p)),
        ]);
    }
    if matches!(class, Value | Impl(_)) {
        out.extend([
            ("order", "()Ljava/nio/ByteOrder;", Op::Order(p)),
            ("carrier", "()Ljava/lang/Class;", Op::Carrier(p)),
        ]);
    }
    if matches!(class, Layout | Value | Of(_) | Impl(_)) {
        out.extend([
            (
                "withName",
                "(Ljava/lang/String;)Ljava/lang/foreign/MemoryLayout;",
                Op::Rename(p, true),
            ),
            (
                "withoutName",
                "()Ljava/lang/foreign/MemoryLayout;",
                Op::Rename(p, false),
            ),
        ]);
        out.push((
            "withByteAlignment",
            "(J)Ljava/lang/foreign/MemoryLayout;",
            Op::WithAlignment(p),
        ));
    }
    if matches!(class, Value | Of(_) | Impl(_)) {
        out.extend([
            (
                "withName",
                "(Ljava/lang/String;)Ljava/lang/foreign/ValueLayout;",
                Op::Rename(p, true),
            ),
            (
                "withoutName",
                "()Ljava/lang/foreign/ValueLayout;",
                Op::Rename(p, false),
            ),
            (
                "withOrder",
                "(Ljava/nio/ByteOrder;)Ljava/lang/foreign/ValueLayout;",
                Op::WithOrder(p),
            ),
            (
                "withByteAlignment",
                "(J)Ljava/lang/foreign/ValueLayout;",
                Op::WithAlignment(p),
            ),
        ]);
    }
    if matches!(class, Of(_) | Impl(_)) {
        out.extend([
            ("withName", info(p).with_name, Op::Rename(p, true)),
            ("withoutName", info(p).without_name, Op::Rename(p, false)),
            ("withOrder", info(p).with_order, Op::WithOrder(p)),
            (
                "withByteAlignment",
                info(p).with_alignment,
                Op::WithAlignment(p),
            ),
        ]);
    }
    out.into_iter()
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        heap: u32,
        array: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let p = match self {
            Self::Name(p)
            | Self::Rename(p, _)
            | Self::Equals(p)
            | Self::Text(p)
            | Self::Hash(p)
            | Self::Size(p)
            | Self::Alignment(p)
            | Self::Order(p)
            | Self::WithOrder(p)
            | Self::Carrier(p)
            | Self::WithAlignment(p)
            | Self::Access { p, .. }
            | Self::ToArray(p) => p,
        };
        let width = info(p).size;
        let layout = l.classes.load_builtin(Builtin::Foreign(Impl(p)));
        let mut locals = vec![];
        match self {
            Self::Name(_) => {
                field(layout, 2, 0, c);
                c.push(W::Call(static_call(
                    layout,
                    Builtin::Http(super::super::http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    l,
                )?));
            }
            Self::Rename(_, named) => {
                if named {
                    nonnull(1, l, c);
                } else {
                    field(layout, 2, 0, c);
                    c.extend([
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                    ]);
                }
                field(layout, 0, 0, c);
                field(layout, 1, 0, c);
                c.push(if named {
                    W::LocalGet(1)
                } else {
                    W::RefNull(NULL_REF)
                });
                c.push(W::StructNew(layout));
            }
            Self::Equals(_) => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(layout)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for i in 0..3 {
                    field(layout, i, 0, c);
                    field(layout, i, 1, c);
                    c.push(match i {
                        0 => W::I64Eq,
                        1 => W::I32Eq,
                        _ => W::Call(static_call(
                            layout,
                            Builtin::Objects,
                            "equals",
                            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                            l,
                        )?),
                    });
                    if i != 0 {
                        c.push(W::I32And);
                    }
                }
                c.extend([W::Else, W::I32Const(0), W::End]);
            }
            Self::Hash(_) => {
                // Hash the same four attributes that participate in equality.
                c.push(W::I32Const(p.descriptor().as_bytes()[0] as i32));
                for i in 0..3 {
                    c.extend([W::I32Const(31), W::I32Mul]);
                    field(layout, i, 0, c);
                    if i == 0 {
                        field(layout, 0, 0, c);
                        c.extend([W::I64Const(32), W::I64ShrU, W::I64Xor, W::I32WrapI64]);
                    }
                    if i == 2 {
                        c.push(W::Call(static_call(
                            layout,
                            Builtin::Objects,
                            "hashCode",
                            "(Ljava/lang/Object;)I",
                            l,
                        )?));
                    }
                    c.push(W::I32Add);
                }
            }
            Self::Text(_) => {
                use super::super::concat::word;
                let concat = virtual_call(
                    Builtin::String,
                    "concat",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?;
                let symbol = format!("{}{width}", p.descriptor());
                field(layout, 1, 0, c);
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word(&symbol.to_ascii_lowercase(), l)),
                    W::Else,
                    W::Call(word(&symbol, l)),
                    W::End,
                    W::LocalSet(1),
                ]);
                locals.push(PAYLOAD);
                field(layout, 0, 0, c);
                c.extend([W::I64Const(width), W::I64Ne, W::If(BlockType::Empty)]);
                field(layout, 0, 0, c);
                c.extend([
                    W::Call(static_call(
                        layout,
                        Builtin::Wrapper(Long),
                        "toString",
                        "(J)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(word("%", l)),
                    W::Call(concat),
                    W::LocalGet(1),
                    W::Call(concat),
                    W::LocalSet(1),
                    W::End,
                ]);
                field(layout, 2, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(word("(", l)),
                    W::Call(concat),
                ]);
                field(layout, 2, 0, c);
                c.extend([
                    W::Call(concat),
                    W::Call(word(")", l)),
                    W::Call(concat),
                    W::End,
                ]);
            }
            Self::Size(_) => c.push(W::I64Const(width)),
            Self::Alignment(_) => field(layout, 0, 0, c),
            Self::Carrier(_) => c.push(W::Call(l.primitive_mirror(p).1)),
            Self::WithAlignment(_) => {
                c.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LeS,
                    W::LocalGet(1),
                    W::I64Popcnt,
                    W::I64Const(1),
                    W::I64Ne,
                    W::I32Or,
                ]);
                locals.push(PAYLOAD);
                reject_layout(Error::InvalidAlignment, heap, 2, l, c)?;
                c.push(W::LocalGet(1));
                field(layout, 1, 0, c);
                field(layout, 2, 0, c);
                c.push(W::StructNew(layout));
            }
            Self::Order(_) | Self::WithOrder(_) => {
                let order = Builtin::Nio(super::super::nio::Class::ByteOrder);
                let class = l.classes.load_builtin(order);
                c.push(W::Call(l.initialize(class)));
                let little = l.object_constant(order, "LITTLE_ENDIAN").index;
                if matches!(self, Self::WithOrder(_)) {
                    nonnull(1, l, c);
                    field(layout, 0, 0, c);
                    c.extend([W::LocalGet(1), W::GlobalGet(little), W::RefEq]);
                    field(layout, 2, 0, c);
                    c.push(W::StructNew(layout));
                } else {
                    let big = l.object_constant(order, "BIG_ENDIAN").index;
                    field(layout, 1, 0, c);
                    c.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::GlobalGet(little),
                        W::Else,
                        W::GlobalGet(big),
                        W::End,
                    ]);
                }
            }
            Self::Access { write, indexed, .. } => {
                let pos = if write { 4 } else { 3 };
                nonnull(1, l, c);
                if indexed {
                    field(layout, 0, 1, c);
                    c.extend([W::I64Const(width), W::I64GtU]);
                    reject_message(
                        Builtin::IllegalArgumentException,
                        "Layout alignment greater than its size",
                        l,
                        c,
                    );
                    // Keep the byte offset for diagnostics, but reject overflow
                    // even when the wrapped offset would be in bounds.
                    c.extend([
                        W::LocalGet(2),
                        W::I64Const(i64::MAX / width),
                        W::I64GtU,
                        W::LocalSet(pos),
                        W::LocalGet(2),
                        W::I64Const(width),
                        W::I64Mul,
                        W::LocalSet(2),
                    ]);
                }
                if write {
                    field(heap, READ_ONLY, 0, c);
                    reject_message(
                        Builtin::IllegalArgumentException,
                        "Attempt to write a read-only segment",
                        l,
                        c,
                    );
                }
                locals.extend([ValType::I32, PAYLOAD]);
                // Reject undersized segments even if size - width wraps.
                field(heap, SIZE, 0, c);
                c.extend([W::I32Const(width as i32), W::I32LtU, W::LocalGet(2)]);
                field(heap, SIZE, 0, c);
                c.extend([
                    W::I64ExtendI32U,
                    W::I64Const(width),
                    W::I64Sub,
                    W::I64GtU,
                    W::I32Or,
                ]);
                if indexed {
                    c.extend([W::LocalGet(pos), W::I32Or]);
                }
                reject_layout(Error::Bounds(width), heap, pos + 1, l, c)?;
                check_alignment(heap, layout, Some(pos + 1), l, c)?;
                check_segment(heap, 0, l, c)?;
                field(heap, OFFSET, 0, c);
                c.extend([W::LocalGet(2), W::I32WrapI64, W::I32Add, W::LocalSet(pos)]);
                transfer(p, write, heap, layout, array, pos, l, c)?;
            }
            Self::ToArray(_) => {
                nonnull(1, l, c);
                let dst = l.classes.load(&format!("[{}", p.descriptor()))?;
                field(heap, SIZE, 0, c);
                c.extend([W::I32Const(width as i32 - 1), W::I32And]);
                reject_layout(Error::Size(width), heap, 2, l, c)?;
                field(layout, 0, 1, c);
                c.extend([W::I64Const(width), W::I64GtU]);
                reject_message(
                    Builtin::IllegalArgumentException,
                    "Source layout alignment greater than its size",
                    l,
                    c,
                );
                field(heap, SIZE, 0, c);
                c.push(W::If(BlockType::Empty));
                check_alignment(heap, layout, None, l, c)?;
                check_segment(heap, 0, l, c)?;
                c.push(W::End);
                locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
                field(heap, SIZE, 0, c);
                c.extend([
                    W::I32Const(width as i32),
                    W::I32DivU,
                    W::ArrayNewDefault(dst),
                    W::LocalSet(2),
                ]);
                field(heap, OFFSET, 0, c);
                c.push(W::LocalSet(4));
                if p == Byte {
                    c.extend([W::LocalGet(2), cast(dst), W::I32Const(0)]);
                    field(heap, 0, 0, c);
                    c.extend([W::LocalGet(4)]);
                    field(heap, SIZE, 0, c);
                    c.push(storage::copy(l)?);
                } else {
                    c.extend([
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(3),
                        W::LocalGet(2),
                        cast(dst),
                        W::ArrayLen,
                        W::I32GeU,
                        W::BrIf(1),
                        W::LocalGet(2),
                        cast(dst),
                        W::LocalGet(3),
                    ]);
                    transfer(p, false, heap, layout, array, 4, l, c)?;
                    c.extend([
                        W::ArraySet(dst),
                        W::LocalGet(3),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(3),
                        W::LocalGet(4),
                        W::I32Const(width as i32),
                        W::I32Add,
                        W::LocalSet(4),
                        W::Br(0),
                        W::End,
                        W::End,
                    ]);
                }
                c.push(W::LocalGet(2));
            }
        }
        Ok(locals)
    }
}
fn check_alignment<R: Read + Seek>(
    heap: u32,
    layout: u32,
    message_temp: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    address(heap, 0, c);
    if message_temp.is_some() {
        c.extend([W::LocalGet(2), W::I64Add]);
    }
    storage::limit_alignment(0, l, c)?;

    field(layout, 0, 1, c);
    c.extend([W::I64Const(1), W::I64Sub, W::I64And, W::I64Eqz, W::I32Eqz]);
    if let Some(temp) = message_temp {
        reject_layout(Error::Alignment(layout), heap, temp, l, c)?;
    } else {
        reject_message(
            Builtin::IllegalArgumentException,
            "Source segment incompatible with alignment constraints",
            l,
            c,
        );
    }
    Ok(())
}

// Assemble raw bits in address order. Reinterpret floating-point bits only
// at the boundary so signed zeros and NaN payloads survive a round trip.
pub(super) fn transfer<R: Read + Seek>(
    p: Primitive,
    write: bool,
    heap: u32,
    layout: u32,
    array: u32,
    pos: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    transfer_at(p, write, heap, layout, array, pos, (0, 1, 3), l, c)
}

pub(super) fn transfer_at<R: Read + Seek>(
    p: Primitive,
    write: bool,
    heap: u32,
    layout: u32,
    array: u32,
    pos: u32,
    (segment_local, layout_local, value_local): (u32, u32, u32),
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let n = info(p).size;
    use crate::wasm::{archive_runtime::Import, bytecode::nio};
    let push_bits = |c: &mut Vec<W<'static>>| {
        c.push(W::LocalGet(value_local));
        match p {
            Double => c.push(W::I64ReinterpretF64),
            Float => c.extend([W::I32ReinterpretF32, W::I64ExtendI32U]),
            Long => {}
            _ => c.push(W::I64ExtendI32U),
        }
    };
    let mapped = l
        .classes
        .load_builtin(Builtin::Nio(nio::Class::MappedStorage));
    field(heap, 0, segment_local, c);
    c.extend([
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(mapped)),
        W::If(if write {
            BlockType::Empty
        } else {
            BlockType::Result(ValType::I64)
        }),
    ]);
    field(heap, 0, segment_local, c);
    c.extend([
        cast(mapped),
        W::StructGet {
            struct_type_index: mapped,
            field_index: 0,
        },
        W::RefAsNonNull,
        W::LocalGet(pos),
        W::I32Const(n as i32),
    ]);
    field(layout, 1, layout_local, c);
    c.push(W::I32Const(write as i32));
    if write {
        push_bits(c);
    } else {
        c.push(W::I64Const(0));
    }
    c.push(W::Call(l.import(Import::NioMappedBits)));
    nio::mapping::reject_status(l, c);
    if write {
        c.push(W::Drop);
    }
    c.push(W::Else);
    field(heap, 0, segment_local, c);
    c.extend([
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(array)),
        W::If(if write {
            BlockType::Empty
        } else {
            BlockType::Result(ValType::I64)
        }),
    ]);
    // Keep packed byte arrays on the direct WasmGC path.
    for packed in [true, false] {
        for i in 0..n {
            field(heap, 0, segment_local, c);
            if packed {
                c.push(cast(array));
            }
            c.extend([W::LocalGet(pos), W::I32Const(i as i32), W::I32Add]);
            if write {
                push_bits(c);
            } else {
                c.extend([
                    if packed {
                        W::ArrayGetU(array)
                    } else {
                        storage::read(l)?
                    },
                    W::I64ExtendI32U,
                ]);
            }
            if n > 1 {
                c.extend([W::I64Const(i * 8), W::I64Const((n - 1 - i) * 8)]);
                field(layout, 1, layout_local, c);
                c.push(W::Select);
                c.push(if write { W::I64ShrU } else { W::I64Shl });
            }
            if write {
                c.extend([
                    W::I32WrapI64,
                    if packed {
                        W::ArraySet(array)
                    } else {
                        storage::write(l)?
                    },
                ]);
            } else if i != 0 {
                c.push(W::I64Or);
            }
        }
        c.push(if packed { W::Else } else { W::End });
    }
    c.push(W::End);
    if !write {
        match p {
            Long => {}
            Double => c.push(W::F64ReinterpretI64),
            Float => c.extend([W::I32WrapI64, W::F32ReinterpretI32]),
            Short => c.extend([W::I32WrapI64, W::I32Extend16S]),
            Byte => c.extend([W::I32WrapI64, W::I32Extend8S]),
            Boolean => c.extend([W::I64Eqz, W::I32Eqz]),
            _ => c.push(W::I32WrapI64),
        }
    }
    Ok(())
}
