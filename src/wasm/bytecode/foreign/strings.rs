//! NUL-terminated segment strings. Encoders, decoders and replacement
//! characters are shared with String.getBytes and the String constructors.
use super::*;
use crate::java::classfile::MethodRef;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Read(bool),
    Write(bool),
    Allocate(bool),
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Segment | Heap, "getString", "(J)Ljava/lang/String;" | "(JLjava/nio/charset/Charset;)Ljava/lang/String;") => Self::Read(descriptor.contains("Charset")),
        (Segment | Heap, "setString", "(JLjava/lang/String;)V" | "(JLjava/lang/String;Ljava/nio/charset/Charset;)V") => Self::Write(descriptor.contains("Charset")),
        (Allocator | ArenaImpl | SliceAllocator | Heap, "allocateFrom", "(Ljava/lang/String;)Ljava/lang/foreign/MemorySegment;" | "(Ljava/lang/String;Ljava/nio/charset/Charset;)Ljava/lang/foreign/MemorySegment;") => Self::Allocate(descriptor.contains("Charset")),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        heap: u32,
        array: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (charset, explicit) = match self {
            Self::Read(b) | Self::Allocate(b) => (2, b),
            Self::Write(b) => (3, b),
        };
        let mut locals = vec![];
        if explicit {
            nonnull(charset, l, c);
        } else {
            locals.push(PAYLOAD);
            let owner = Builtin::Document(super::super::documents::Class::StandardCharsets);
            let ty = l.classes.load_builtin(owner);
            c.extend([
                W::Call(l.initialize(ty)),
                W::GlobalGet(l.object_constant(owner, "UTF_8").index),
                W::LocalSet(charset),
            ]);
        }
        if !matches!(self, Self::Read(_)) {
            nonnull(charset - 1, l, c);
        }
        let width = charset + 1;
        locals.push(ValType::I32);
        if explicit {
            terminator_width(charset, width, l, c)?;
        } else {
            c.extend([W::I32Const(1), W::LocalSet(width)]);
        }
        let start = width + 1;
        let len = start + 1;
        let buf = len + 1;
        locals.extend([ValType::I32, ValType::I32, PAYLOAD]);
        let bounds = Builtin::IndexOutOfBoundsException;
        if matches!(self, Self::Read(_)) {
            range(heap, 0, 1, None, l, c);
            check_segment(heap, 0, l, c)?;
            field(heap, OFFSET, 0, c);
            c.extend([W::LocalGet(1), W::I32WrapI64, W::I32Add, W::LocalSet(start)]);
            field(heap, 0, 0, c);
            c.push(W::LocalSet(buf));
            // Advance by whole code units relative to the requested start,
            // even when the offset is odd or a multibyte character contains 0.
            let i = buf + 1;
            let result = i + 1;
            locals.extend([ValType::I32, PAYLOAD]);
            c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
            field(heap, SIZE, 0, c);
            c.extend([
                W::LocalGet(1),
                W::I32WrapI64,
                W::I32Sub,
                W::LocalGet(len),
                W::I32Sub,
                W::LocalGet(width),
                W::I32LtU,
            ]);
            reject(bounds, l, c);
            c.extend([
                W::I32Const(0),
                W::LocalSet(i),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(buf),
                W::LocalGet(start),
                W::LocalGet(len),
                W::I32Add,
                W::LocalGet(i),
                W::I32Add,
                storage::read(l)?,
                W::BrIf(1),
                W::LocalGet(i),
                W::I32Const(1),
                W::I32Add,
                W::LocalTee(i),
                W::LocalGet(width),
                W::I32LtU,
                W::BrIf(0),
                W::Br(3),
                W::End,
                W::End,
                W::LocalGet(len),
                W::LocalGet(width),
                W::I32Add,
                W::LocalSet(len),
                W::Br(0),
                W::End,
                W::End,
            ]);
            // String's byte-range constructor needs a packed byte array.
            c.extend([
                W::LocalGet(buf),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(array)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(len),
                W::ArrayNewDefault(array),
                W::LocalTee(result),
                W::I32Const(0),
                W::LocalGet(buf),
                W::LocalGet(start),
                W::LocalGet(len),
                storage::copy(l)?,
                W::LocalGet(result),
                W::LocalSet(buf),
                W::I32Const(0),
                W::LocalSet(start),
                W::End,
            ]);
            let string = l.builtin_instance(Builtin::String);
            let constructor = l
                .construct(
                    class,
                    &MethodRef {
                        class: Builtin::String.name().into(),
                        name: "<init>".into(),
                        descriptor: "([BIILjava/nio/charset/Charset;)V".into(),
                    },
                    string,
                    string,
                )?
                .expect("String byte range constructor");
            c.extend([
                W::StructNewDefault(string),
                W::LocalTee(result),
                W::LocalGet(buf),
                W::LocalGet(start),
                W::LocalGet(len),
                W::LocalGet(charset),
                W::Call(constructor),
                W::LocalGet(result),
            ]);
        } else {
            c.extend([
                W::LocalGet(charset - 1),
                W::LocalGet(charset),
                W::Call(virtual_call(
                    Builtin::String,
                    "getBytes",
                    "(Ljava/nio/charset/Charset;)[B",
                    l,
                )?),
                W::LocalTee(buf),
                cast(array),
                W::ArrayLen,
                W::LocalSet(len),
            ]);
            let allocate = matches!(self, Self::Allocate(_));
            let dst = if allocate { buf + 1 } else { 0 };
            if allocate {
                locals.push(PAYLOAD);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(len),
                    W::I64ExtendI32U,
                    W::LocalGet(width),
                    W::I64ExtendI32U,
                    W::I64Add,
                    W::Call(virtual_call(
                        Builtin::Foreign(Allocator),
                        "allocate",
                        "(J)Ljava/lang/foreign/MemorySegment;",
                        l,
                    )?),
                    W::LocalSet(dst),
                ]);
                nonnull(dst, l, c);
            }
            field(heap, READ_ONLY, dst, c);
            reject(Builtin::IllegalArgumentException, l, c);
            if !allocate {
                range(heap, dst, 1, None, l, c);
            }
            check_segment(heap, dst, l, c)?;
            field(heap, OFFSET, dst, c);
            if !allocate {
                c.extend([W::LocalGet(1), W::I32WrapI64, W::I32Add]);
            }
            c.push(W::LocalSet(start));
            // The JDK writes the payload before validating the terminator.
            // A missing trailing byte leaves the copied prefix visible.
            for terminator in [false, true] {
                field(heap, SIZE, dst, c);
                if !allocate {
                    c.extend([W::LocalGet(1), W::I32WrapI64, W::I32Sub]);
                }
                if terminator {
                    c.extend([W::LocalGet(len), W::I32Sub]);
                }
                c.extend([W::LocalGet(if terminator { width } else { len }), W::I32LtU]);
                reject(bounds, l, c);
                field(heap, 0, dst, c);
                c.extend([W::LocalGet(start)]);
                if terminator {
                    c.extend([
                        W::LocalGet(len),
                        W::I32Add,
                        W::I32Const(0),
                        W::LocalGet(width),
                        storage::fill(l)?,
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(buf),
                        cast(array),
                        W::I32Const(0),
                        W::LocalGet(len),
                        storage::copy(l)?,
                    ]);
                }
            }
            if allocate {
                c.push(W::LocalGet(dst));
            }
        }
        Ok(locals)
    }
}

fn terminator_width<R: Read + Seek>(
    charset: u32,
    width: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    let ty = l
        .classes
        .load_builtin(Builtin::Document(super::super::documents::Class::Charset));
    c.push(W::Block(BlockType::Empty));
    for (n, names) in [
        (1, ["UTF-8", "US-ASCII", "ISO-8859-1"]),
        (2, ["UTF-16", "UTF-16LE", "UTF-16BE"]),
        (4, ["UTF-32", "UTF-32LE", "UTF-32BE"]),
    ] {
        c.extend([W::I32Const(n), W::LocalSet(width)]);
        for name in names {
            field(ty, 0, charset, c);
            c.extend([
                W::Call(super::super::concat::word(name, l)),
                W::Call(equals),
                W::BrIf(0),
            ]);
        }
    }
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    Ok(())
}
