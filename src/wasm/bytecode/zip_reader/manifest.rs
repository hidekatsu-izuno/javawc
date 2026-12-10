//! JAR manifests and their live attributes, using the application streams and maps.

pub(in crate::wasm::bytecode) mod attributes;
mod stream;

use wasm_encoder::{BlockType, RefType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, jar_manifest as abi},
        bytecode::{
            collections, concat,
            documents::{cast, field, nonnull, throw, virtual_call},
            exceptions::{self, PAYLOAD},
            link::NULL_REF,
        },
    },
};

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W, set};

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];

const MANIFEST: Builtin = Builtin::ZipReader(Class::Manifest);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const MAP_ENTRY: Builtin = Builtin::Collections(collections::Class::MapEntry);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const INPUT: &str = "(Ljava/io/InputStream;)V";
const OUTPUT: &str = "(Ljava/io/OutputStream;)V";
const COPY: &str = "(Ljava/util/jar/Manifest;)V";
const MAIN_ACCESS: &str = "()Ljava/util/jar/Attributes;";
const SECTION_ACCESS: &str = "(Ljava/lang/String;)Ljava/util/jar/Attributes;";
const MAP_ACCESS: &str = "()Ljava/util/Map;";
const KEY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const MAIN: u32 = 0;
const ENTRIES: u32 = 1;

use attributes::ATTRIBUTES;

pub(super) fn attribute_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    attributes::Method::operation_signatures(class)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    InitStream,
    Copy,
    Main,
    Entries,
    Section,
    Clear,
    Read,
    Write,
    Equals,
    Hash,
    Clone,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Manifest, "<init>", "()V") => Self::Init,
        (Class::Manifest, "<init>", INPUT) => Self::InitStream,
        (Class::Manifest, "<init>", COPY) => Self::Copy,
        (Class::Manifest, "getMainAttributes", MAIN_ACCESS) => Self::Main,
        (Class::Manifest, "getEntries", MAP_ACCESS) => Self::Entries,
        (Class::Manifest, "getAttributes", SECTION_ACCESS) => Self::Section,
        (Class::Manifest, "clear", "()V") => Self::Clear,
        (Class::Manifest, "read", INPUT) => Self::Read,
        (Class::Manifest, "write", OUTPUT) => Self::Write,
        (Class::Manifest, "equals", EQUALS) => Self::Equals,
        (Class::Manifest, "hashCode", "()I") => Self::Hash,
        (Class::Manifest, "clone", "()Ljava/lang/Object;") => Self::Clone,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init | Self::InitStream | Self::Copy => {
                let local = match self {
                    Self::Init => 1,
                    Self::InitStream | Self::Copy => 2,
                    _ => unreachable!(),
                };
                let copy = matches!(self, Self::Copy);
                let init = constructor(ATTRIBUTES, "()V", class, linker)?;
                let attributes = linker.builtin_instance(ATTRIBUTES);
                code.extend([
                    W::StructNewDefault(attributes),
                    W::LocalTee(local),
                    W::Call(init),
                ]);
                set(class, 0, MAIN, [W::LocalGet(local)], code);
                let map = map_type(false);
                let init = constructor(map, "()V", class, linker)?;
                code.extend([
                    W::StructNewDefault(map_class(map, linker)),
                    W::LocalTee(local),
                    W::Call(init),
                ]);
                set(class, 0, ENTRIES, [W::LocalGet(local)], code);
                if copy {
                    nonnull(1, linker, code);
                    for (slot, getter, descriptor, destination) in [
                        (MAIN, "getMainAttributes", MAIN_ACCESS, ATTRIBUTES),
                        (ENTRIES, "getEntries", MAP_ACCESS, MAP),
                    ] {
                        field(class, slot, 0, code);
                        code.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(MANIFEST, getter, descriptor, linker)?),
                            W::Call(virtual_call(
                                destination,
                                "putAll",
                                "(Ljava/util/Map;)V",
                                linker,
                            )?),
                        ]);
                    }
                }
                if matches!(self, Self::InitStream) {
                    let read = virtual_call(MANIFEST, "read", INPUT, linker)?;
                    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(read)]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Main => field(class, MAIN, 0, code),
            Self::Entries => field(class, ENTRIES, 0, code),
            Self::Section => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(MANIFEST, "getEntries", MAP_ACCESS, linker)?),
                ]);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "get", KEY, linker)?),
                ]);
                let attributes = linker.classes.load_builtin(ATTRIBUTES);
                linker.checked_cast(attributes, 1, code);
            }
            Self::Clear => {
                let clear = virtual_call(MAP, "clear", "()V", linker)?;
                field(class, MAIN, 0, code);
                code.push(W::Call(clear));
                field(class, ENTRIES, 0, code);
                code.push(W::Call(clear));
            }
            Self::Read => return stream::read(class, linker, code),
            Self::Write => return stream::write(class, linker, code),
            Self::Equals => {
                code.push(W::LocalGet(1));
                linker.type_test(class, code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                let equals = virtual_call(MAP, "equals", EQUALS, linker)?;
                for slot in [MAIN, ENTRIES] {
                    field(class, slot, 0, code);
                    field(class, slot, 1, code);
                    code.push(W::Call(equals));
                    if slot == MAIN {
                        code.extend([
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::I32Const(0),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
            }
            Self::Hash => {
                let hash = virtual_call(MAP, "hashCode", "()I", linker)?;
                for slot in [MAIN, ENTRIES] {
                    field(class, slot, 0, code);
                    code.push(W::Call(hash));
                }
                code.push(W::I32Add);
            }
            Self::Clone => {
                let init = constructor(MANIFEST, COPY, class, linker)?;
                code.extend([
                    W::StructNewDefault(class),
                    W::LocalTee(1),
                    W::LocalGet(0),
                    W::Call(init),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

fn map_type(ordered: bool) -> Builtin {
    Builtin::Collections(if ordered {
        collections::Class::LinkedHashMap
    } else {
        collections::Class::HashMap
    })
}

fn map_class<R: Read + Seek>(map: Builtin, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(map)
}

fn constructor<R: Read + Seek>(
    builtin: Builtin,
    descriptor: &str,
    caller: u32,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let class = linker.classes.load_builtin(builtin);
    Ok(linker.construct(caller, &target, class, class)?.unwrap())
}

fn null_message<R: Read + Seek>(
    local: u32,
    message: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        message,
        code,
    );
    code.push(W::End);
}

fn begin_entries<R: Read + Seek>(
    map: u32,
    iterator: u32,
    class: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(map),
        W::Call(virtual_call(
            class,
            "entrySet",
            "()Ljava/util/Set;",
            linker,
        )?),
        W::Call(virtual_call(
            SET,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    Ok(())
}

fn next_entry<R: Read + Seek>(
    iterator: u32,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(iterator),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(virtual_call(
            ITERATOR,
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(entry),
    ]);
    Ok(())
}

fn entry_member<R: Read + Seek>(
    entry: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(entry),
        W::Call(virtual_call(
            MAP_ENTRY,
            name,
            "()Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(())
}
