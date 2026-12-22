//! Java-facing access to resources in a named archive.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, PROTECTED, PUBLIC},
    wasm::bytecode::{
        concat,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        http,
        link::Linker,
        nio, resource, streams,
    },
};

use super::{Class, layer::factory};
use crate::wasm::archive_runtime::Import;

const MODULE: u32 = 0;
const CLOSED: u32 = 1;
const REFERENCE_MODULE: u32 = 2;
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const READER: Builtin = Builtin::Language(Class::ModuleReader);
const BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const OPTIONAL_RESOURCE: &str = "(Ljava/lang/String;)Ljava/util/Optional;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    ReferenceInit,
    OpenReference,
    Find,
    Open,
    Read,
    Release,
    List,
    Close,
    DefaultOpen,
    DefaultRead,
}

impl Method {
    pub fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::ReferenceInit => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        nonnull(0, linker, code);
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::ReferenceInit => {
                nonnull(1, linker, code);
                set(class, 0, W::LocalGet(1), code);
                set(class, 1, W::LocalGet(2), code);
            }
            Self::OpenReference => {
                let reader = linker.builtin_instance(Builtin::Language(Class::ArchiveModuleReader));
                field(class, REFERENCE_MODULE, 0, code);
                code.push(W::I32Const(0));
                field(class, 3, 0, code);
                code.push(W::StructNew(reader));
            }
            Self::Find | Self::Open | Self::Read => {
                return self.archive_resource(class, linker, code);
            }
            Self::List => {
                check_open(class, linker, code);
                let chars = linker.classes.load("[C")?;
                linker.classes.load("[Ljava/lang/Object;")?;
                let array = linker.classes.reference_array().expect("Object array");
                field(class, 2, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                field(class, MODULE, 0, code);
                code.extend([W::Call(linker.module_resource_names()), W::Else]);
                field(class, 2, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::StructNewDefault(linker.runtime_string()),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Call(linker.import(Import::PathModuleNames)),
                    W::RefCastNonNull(HeapType::Concrete(array)),
                    W::End,
                    W::Call(factory(
                        Builtin::Streams(streams::Class::Arrays),
                        "stream",
                        "([Ljava/lang/Object;)Ljava/util/stream/Stream;",
                        linker,
                    )?),
                ]);
            }
            Self::Close => set(class, CLOSED, W::I32Const(1), code),
            Self::Release => nonnull(1, linker, code),
            Self::DefaultOpen => {
                load_optional("find", linker, code)?;
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Http(http::Class::Uri),
                        "toURL",
                        "()Ljava/net/URL;",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Url,
                        "openStream",
                        "()Ljava/io/InputStream;",
                        linker,
                    )?),
                    W::Call(present(linker)?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::DefaultRead => return default_read(linker, code),
        }
        Ok(Vec::new())
    }

    fn archive_resource<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const ENTRY: u32 = 6;
        check_open(class, linker, code);
        nonnull(1, linker, code);
        field(class, 2, 0, code);
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        match self {
            Self::Find => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                field(class, 2, 0, code);
                code.push(W::RefAsNonNull);
                field(string, 0, 1, code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::Call(linker.import(Import::PathModuleResource)),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Call(factory(
                        OPTIONAL,
                        "empty",
                        "()Ljava/util/Optional;",
                        linker,
                    )?),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::StructNew(string),
                    W::Call(factory(
                        Builtin::Http(http::Class::Uri),
                        "create",
                        "(Ljava/lang/String;)Ljava/net/URI;",
                        linker,
                    )?),
                    W::Call(present(linker)?),
                ]);
            }
            Self::Open => {
                Self::DefaultOpen.emit(class, linker, code)?;
            }
            Self::Read => {
                default_read(linker, code)?;
            }
            _ => unreachable!(),
        }
        code.extend([W::Return, W::End]);
        field(class, MODULE, 0, code);
        code.extend([
            W::LocalGet(1),
            W::RefNull(super::super::link::NULL_REF),
            W::I32Const(0),
            W::Call(linker.module_resource_entry()),
            W::LocalTee(ENTRY),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::Call(factory(
                OPTIONAL,
                "empty",
                "()Ljava/util/Optional;",
                linker,
            )?),
            W::Return,
            W::End,
        ]);
        match self {
            Self::Find => {
                code.push(W::LocalGet(ENTRY));
                resource::indexed_url(linker, code);
                code.push(W::Call(virtual_call(
                    Builtin::Url,
                    "toURI",
                    "()Ljava/net/URI;",
                    linker,
                )?));
            }
            Self::Open => linker.resource_table()?.open_stream(ENTRY, 7, true, code),
            Self::Read => {
                linker.resource_table()?.entry_bytes(ENTRY, code);
                code.push(W::Call(wrap_buffer(linker)?));
            }
            _ => unreachable!("archive resource operation"),
        }
        code.push(W::Call(present(linker)?));
        Ok(vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
        ])
    }
}

fn wrap_buffer<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    factory(BUFFER, "wrap", "([B)Ljava/nio/ByteBuffer;", linker)
}

fn present<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    factory(
        OPTIONAL,
        "of",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        linker,
    )
}

fn set(class: u32, slot: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}

fn check_open<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, CLOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    let io = linker.exception(Builtin::IOException);
    let message = concat::word("ModuleReader is closed", linker);
    exceptions::throw_new_with_message(io, W::Call(message), code);
    code.push(W::End);
}

fn load_optional<R: Read + Seek>(
    method: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const RESULT: u32 = 2;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(READER, method, OPTIONAL_RESOURCE, linker)?),
        W::LocalTee(RESULT),
        W::Call(virtual_call(OPTIONAL, "isPresent", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(RESULT),
        W::Call(virtual_call(
            OPTIONAL,
            "get",
            "()Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(())
}

fn default_read<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STREAM: u32 = 2;
    const BYTES: u32 = 3;
    const FAILURE: u32 = 4;
    const SUPPRESSED: u32 = 5;
    let close = virtual_call(Builtin::InputStream, "close", "()V", linker)?;
    let read = virtual_call(Builtin::InputStream, "readAllBytes", "()[B", linker)?;
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    load_optional("open", linker, code)?;
    code.extend([W::LocalSet(STREAM), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(STREAM),
        W::Call(read),
        W::LocalSet(BYTES),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(FAILURE), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(STREAM), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(SUPPRESSED),
        W::LocalGet(FAILURE),
        W::LocalGet(SUPPRESSED),
        W::Call(suppress),
        W::End,
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(STREAM),
        W::Call(close),
        W::LocalGet(BYTES),
        W::Call(wrap_buffer(linker)?),
        W::Call(present(linker)?),
    ]);
    Ok(vec![PAYLOAD; 4])
}
