//! Image I/O providers and listener dispatch over guest-owned objects.
mod api;
mod codecs;
mod events;
mod providers;
mod registry;
mod streams;
use super::{
    Body, Value,
    collections::{self, Class as Coll},
    concat,
    documents::{cast, field, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    threads,
};
use Class::*;
use anyhow::Result;
pub(super) use api::Class;
pub(super) use codecs::FORMATS;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const INT: ValType = ValType::I32;
const NIL: W<'static> = W::RefNull(NULL_REF);
const BAD: Builtin = Builtin::IllegalArgumentException;
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
const MAP: Builtin = Builtin::Collections(Coll::Map);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const ITERATOR: &str = "()Ljava/util/Iterator;";
const HAS: &str = "(Ljava/lang/Object;)Z";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const AT: &str = "(I)Ljava/lang/Object;";
type Entry = (&'static str, &'static str, u16, &'static [&'static str]);
type Code = Vec<W<'static>>;
fn api(n: &str) -> Builtin {
    Builtin::by_name(n).unwrap_or_else(|| panic!("missing Image I/O dependency {n}"))
}
fn io(k: Class) -> Builtin {
    Builtin::ImageSpi(k)
}
impl Class {
    pub(super) fn since(self) -> u16 {
        if matches!(self, CodecSpi(0, _)) { 9 } else { 8 }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            IIOImage => &[PAYLOAD; 4],
            ImageReader => &[
                PAYLOAD, PAYLOAD, INT, INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
                PAYLOAD, INT,
            ],
            ImageWriter => &[
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT,
            ],
            ServiceRegistry | IIOServiceProvider | ImageReaderSpi | ImageWriterSpi => &[PAYLOAD; 2],
            ImageInputStreamSpi | ImageOutputStreamSpi => &[PAYLOAD],
            ImageReaderWriterSpi => &[
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT,
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
            ],
            _ => &[],
        }
    }
    pub(super) fn offset(self) -> usize {
        match self {
            ImageInputStreamSpi | ImageOutputStreamSpi | ImageReaderWriterSpi => 2,
            ImageReaderSpi | ImageWriterSpi => 16,
            _ => 0,
        }
    }
    pub(super) fn standard(self) -> Option<&'static [&'static str]> {
        match self {
            ImageReaderSpi => Some(&["STANDARD_INPUT_TYPE"]),
            ImageWriterSpi => Some(&["STANDARD_OUTPUT_TYPE"]),
            _ => None,
        }
    }
}
pub(super) fn method_exceptions(owner: &str, n: &str, d: &str) -> &'static [&'static str] {
    Class::ALL
        .iter()
        .find(|k| k.name() == owner)
        .and_then(|k| k.entries().iter().find(|e| e.0 == n && e.1 == d))
        .map_or(&[], |e| e.3)
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str, u16);
impl Method {
    pub(super) fn since(self) -> u16 {
        self.0.since()
    }
    pub(super) fn signatures(k: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        k.entries().iter().map(|e| (e.0, e.1))
    }
    pub(super) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        k.entries()
            .iter()
            .find(|e| e.0 == n && e.1 == d)
            .map(|e| Self(k, e.0, e.1, e.2))
    }
    pub(super) fn access(self) -> u16 {
        self.3
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Code,
    ) -> Result<Body> {
        let locals = match self.0 {
            CodecSpi(id, read) => codecs::emit(id, read, self.1, l, &mut code)?,
            ServiceRegistry | IIORegistry => registry::emit(self, class, l, &mut code)?,
            ImageReader | ImageWriter | IIOImage => events::emit(self, class, l, &mut code)?,
            _ => providers::emit(self, class, l, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn call<R: Read + Seek>(b: Builtin, n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(b, n, d, l)?))
}
fn store(class: u32, i: u32, local: u32, c: &mut Code) {
    threads::store(class, 0, i, W::LocalGet(local), c)
}
fn reject<R: Read + Seek>(bad: Builtin, l: &mut Linker<R>, c: &mut Code) {
    c.push(W::If(BlockType::Empty));
    throw(bad, l, c);
    c.push(W::End)
}
fn required<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([W::LocalGet(slot), W::RefIsNull]);
    reject(BAD, l, c)
}
fn create<R: Read + Seek>(
    class: u32,
    b: Builtin,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (t, ctor) = collections::constructor(class, b, "()V", l)?;
    c.extend([W::StructNewDefault(t), W::LocalTee(tmp), W::Call(ctor)]);
    Ok(())
}
pub(super) use registry::{codecs, names, scan};
pub(super) use streams::create_stream;
