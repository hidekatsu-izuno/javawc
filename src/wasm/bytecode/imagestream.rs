//! Java ImageIO streams. Cache-backed and direct streams share the cursor,
//! byte order, bit-level operations and nested marks defined by the JDK.
mod api;
mod bits;
mod scalar;
mod storage;
use super::{
    Body,
    collections::{self, Class as Coll},
    concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    resource::data_output,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PROTECTED, PUBLIC};
use Class::*;
use anyhow::Result;
pub(super) use api::{Class, method_exceptions};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const LONG: ValType = ValType::I64;
const INPUT: Builtin = Builtin::ImageStream(ImageInputStreamImpl);
const OUTPUT: Builtin = Builtin::ImageStream(ImageOutputStreamImpl);
const BUFFER: Builtin = Builtin::ImageStream(IIOByteBuffer);
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
const BOUNDS: Builtin = Builtin::IndexOutOfBoundsException;
const BAD: Builtin = Builtin::IllegalArgumentException;
const IO: Builtin = Builtin::IOException;
const ORDER: u32 = 0;
const POS: u32 = 1;
const BIT: u32 = 2;
const FLUSHED: u32 = 3;
const CLOSED: u32 = 4;
const MARKS: u32 = 5;
const CACHE: u32 = 6;
const SIZE: u32 = 7;
const STREAM: u32 = 8;
const FILE: u32 = 9;
const TEMP: u32 = 10;
const SCRATCH: u32 = 11;
fn contract(name: &str) -> Builtin {
    Builtin::by_name(name).expect("ImageIO dependency")
}
impl Class {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            ImageOutputStreamImpl
            | MemoryCacheImageInputStream
            | FileImageInputStream
            | FileCacheImageInputStream => INPUT,
            MemoryCacheImageOutputStream | FileImageOutputStream | FileCacheImageOutputStream => {
                OUTPUT
            }
            _ => Builtin::Object,
        }
    }
    pub(super) fn instance_fields(self) -> &'static [(u16, &'static str, &'static str)] {
        if self == ImageInputStreamImpl {
            &[
                (PROTECTED, "byteOrder", "Ljava/nio/ByteOrder;"),
                (PROTECTED, "streamPos", "J"),
                (PROTECTED, "bitOffset", "I"),
                (PROTECTED, "flushedPos", "J"),
            ]
        } else {
            &[]
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            ImageInputStreamImpl => &[
                PAYLOAD, LONG, INT, LONG, INT, PAYLOAD, PAYLOAD, LONG, PAYLOAD, PAYLOAD, PAYLOAD,
                PAYLOAD,
            ],
            IIOByteBuffer => &[PAYLOAD, INT, INT],
            _ => &[],
        }
    }
    fn memory(self) -> bool {
        matches!(
            self,
            MemoryCacheImageInputStream | MemoryCacheImageOutputStream
        )
    }
    fn cached_file(self) -> bool {
        matches!(self, FileCacheImageInputStream | FileCacheImageOutputStream)
    }
    fn output(self) -> bool {
        matches!(
            self,
            MemoryCacheImageOutputStream | FileCacheImageOutputStream | FileImageOutputStream
        )
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str, u16);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        let &(n, d, a) = api::entries(owner)
            .iter()
            .find(|&&(n, d, _)| n == name && desc == d)?;
        Some(Self(owner, n, d, a))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        self.3
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Method(k, n, d, flags) = self;
        let locals = if flags & ABSTRACT != 0 {
            c.push(W::Unreachable);
            vec![]
        } else if k == IIOByteBuffer {
            if n == "<init>" {
                for i in 0..3 {
                    set(class, i, W::LocalGet(i + 1), c)
                }
            } else {
                let slot = match &n[3..] {
                    "Data" => 0,
                    "Offset" => 1,
                    _ => 2,
                };
                if n.starts_with("get") {
                    field(class, slot, 0, c)
                } else {
                    set(class, slot, W::LocalGet(1), c)
                }
            }
            vec![]
        } else {
            match n {
                "<init>" => storage::init(k, d, class, l, c)?,
                "getByteOrder" | "getStreamPosition" | "getBitOffset" | "getFlushedPosition" => {
                    if matches!(n, "getStreamPosition" | "getBitOffset") {
                        check(class, l, c)
                    }
                    field(
                        class,
                        match n {
                            "getByteOrder" => ORDER,
                            "getStreamPosition" => POS,
                            "getBitOffset" => BIT,
                            _ => FLUSHED,
                        },
                        0,
                        c,
                    );
                    vec![]
                }
                "setByteOrder" => {
                    set(class, ORDER, W::LocalGet(1), c);
                    vec![]
                }
                "setBitOffset" => {
                    check(class, l, c);
                    c.extend([W::LocalGet(1), W::I32Const(7), W::I32GtU]);
                    reject(BAD, l, c);
                    set(class, BIT, W::LocalGet(1), c);
                    vec![]
                }
                "checkClosed" => {
                    check(class, l, c);
                    vec![]
                }
                "isCached" | "isCachedMemory" | "isCachedFile" => {
                    c.push(W::I32Const(match n {
                        "isCachedMemory" => k.memory(),
                        "isCachedFile" => k.cached_file(),
                        _ => k.memory() || k.cached_file(),
                    } as i32));
                    vec![]
                }
                "mark" | "reset" => mark(class, n, l, c)?,
                "readBit" | "readBits" | "writeBit" | "writeBits" | "flushBits" => {
                    bits::emit(n, class, l, c)?
                }
                "read" | "write" | "seek" | "skipBytes" | "length" | "flush" | "flushBefore"
                | "close" | "finalize" => storage::emit(self, class, l, c)?,
                _ => scalar::emit(self, class, l, c)?,
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn call<R: Read + Seek>(owner: Builtin, n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(owner, n, d, l)?))
}
fn set(class: u32, slot: u32, v: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class), v, store(class, slot)])
}
fn store(class: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}
fn reject<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}
fn check<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    field(class, CLOSED, 0, c);
    reject(IO, l, c)
}
fn order<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let owner = contract("java/nio/ByteOrder");
    let t = l.builtin_instance(owner);
    c.extend([
        W::Call(l.initialize(t)),
        W::GlobalGet(l.object_constant(owner, "BIG_ENDIAN").index),
    ])
}
fn mark<R: Read + Seek>(
    class: u32,
    n: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[J")?;
    if n == "mark" {
        field(class, CLOSED, 0, c);
        c.extend([W::If(BlockType::Empty), W::Return, W::End]);
        field(class, MARKS, 0, c);
        field(class, POS, 0, c);
        field(class, BIT, 0, c);
        c.extend([
            W::I64ExtendI32U,
            W::ArrayNewFixed {
                array_type_index: a,
                array_size: 2,
            },
            call(LIST, "add", "(Ljava/lang/Object;)Z", l)?,
            W::Drop,
        ]);
        Ok(vec![])
    } else {
        check(class, l, c);
        field(class, MARKS, 0, c);
        c.extend([
            call(LIST, "size", "()I", l)?,
            W::LocalTee(2),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        field(class, MARKS, 0, c);
        c.extend([
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Sub,
            call(LIST, "remove", "(I)Ljava/lang/Object;", l)?,
            W::LocalTee(1),
            cast(a),
            W::I32Const(0),
            W::ArrayGet(a),
        ]);
        field(class, FLUSHED, 0, c);
        c.push(W::I64LtS);
        reject(contract("javax/imageio/IIOException"), l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            cast(a),
            W::I32Const(0),
            W::ArrayGet(a),
            call(INPUT, "seek", "(J)V", l)?,
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            cast(a),
            W::I32Const(1),
            W::ArrayGet(a),
            W::I32WrapI64,
            store(class, BIT),
        ]);
        Ok(vec![PAYLOAD, INT])
    }
}
