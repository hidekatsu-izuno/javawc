use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PROTECTED, PUBLIC},
    wasm::archive_runtime::{Import, crypto as jca},
    wasm::bytecode::{arrays::Helper as ArrayHelper, classes::OBJECT, collections},
};

use super::{
    Builtin, Class,
    Class::*,
    Linker, PAYLOAD, cast, fail_if, field, instance, nonnull,
    session::{array, string_witness},
    set_field,
};

const KIND: u32 = 0;
const ENCODED: u32 = 1;
const ASCII: u32 = 2;
const PARAMETERS_SERVER_NAMES: u32 = jca::PARAMETERS_SERVER_NAMES as u32;
const PARAMETERS_MATCHERS: u32 = jca::PARAMETERS_SNI_MATCHERS as u32;
const NULL: W<'static> = W::RefNull(wasm_encoder::RefType::EQREF.heap_type);
const NULL_ARRAY: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: wasm_encoder::AbstractHeapType::Array,
});

#[derive(Clone, Copy)]
pub(super) enum Op {
    Base,
    Host(bool),
    Kind,
    Encoded,
    Ascii,
    Equals(bool),
    Hash(bool),
    Text(bool),
    GetNames,
    SetNames,
    GetMatchers,
    SetMatchers,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (SniServerName, "<init>", "(I[B)V") => Self::Base,
        (SniServerName, "getType", "()I") => Self::Kind,
        (SniServerName, "getEncoded", "()[B") => Self::Encoded,
        (SniServerName, "equals", "(Ljava/lang/Object;)Z") => Self::Equals(false),
        (SniServerName, "hashCode", "()I") => Self::Hash(false),
        (SniServerName, "toString", "()Ljava/lang/String;") => Self::Text(false),
        (SniHostName, "<init>", "(Ljava/lang/String;)V") => Self::Host(false),
        (SniHostName, "<init>", "([B)V") => Self::Host(true),
        (SniHostName, "getAsciiName", "()Ljava/lang/String;") => Self::Ascii,
        (SniHostName, "equals", "(Ljava/lang/Object;)Z") => Self::Equals(true),
        (SniHostName, "hashCode", "()I") => Self::Hash(true),
        (SniHostName, "toString", "()Ljava/lang/String;") => Self::Text(true),
        (SslParameters, "getServerNames", "()Ljava/util/List;") => Self::GetNames,
        (SslParameters, "setServerNames", "(Ljava/util/List;)V") => Self::SetNames,
        (SslParameters, "getSNIMatchers", "()Ljava/util/Collection;") => Self::GetMatchers,
        (SslParameters, "setSNIMatchers", "(Ljava/util/Collection;)V") => Self::SetMatchers,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Base => PROTECTED,
            Self::Kind
            | Self::Encoded
            | Self::GetNames
            | Self::SetNames
            | Self::GetMatchers
            | Self::SetMatchers => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        match self {
            Self::Base => {
                code.extend([W::LocalGet(1), W::I32Const(255), W::I32GtU]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                nonnull(2, linker, code);
                let clone = linker.array_helper(ArrayHelper::Clone);
                set_field(class, KIND, [W::LocalGet(1)], code);
                set_field(class, ENCODED, [W::LocalGet(2), W::Call(clone)], code);
            }
            Self::Host(encoded) => {
                locals.extend([PAYLOAD, PAYLOAD]);
                nonnull(1, linker, code);
                code.extend([W::I32Const(i32::from(encoded)), W::LocalGet(1)]);
                let input = if encoded {
                    "[B"
                } else {
                    let string = linker.runtime_string();
                    code.extend([
                        cast(string),
                        W::StructGet {
                            struct_type_index: string,
                            field_index: 0,
                        },
                    ]);
                    "[C"
                };
                code.push(cast(linker.classes.load(input)?));
                array("[B", linker, code)?;
                string_witness(linker, code)?;
                code.extend([
                    W::Call(linker.import(Import::SniHostName)),
                    W::LocalSet(3),
                    W::LocalTee(2),
                    W::RefIsNull,
                ]);
                fail_if(Builtin::IllegalArgumentException, linker, code);
                set_field(class, KIND, [W::I32Const(0)], code);
                set_field(class, ENCODED, [W::LocalGet(2)], code);
                set_field(class, ASCII, [W::LocalGet(3)], code);
            }
            Self::Kind => field(class, KIND, 0, code),
            Self::Encoded => {
                field(class, ENCODED, 0, code);
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
            }
            Self::Ascii => field(class, ASCII, 0, code),
            Self::GetNames => field(class, PARAMETERS_SERVER_NAMES, 0, code),
            Self::GetMatchers => field(class, PARAMETERS_MATCHERS, 0, code),
            Self::SetNames | Self::SetMatchers => {
                locals = set_collection(matches!(self, Self::SetMatchers), class, linker, code)?;
            }
            Self::Equals(host) => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                ]);
                return_false_if(code);
                if !host {
                    let get_class = linker
                        .virtual_call(
                            OBJECT,
                            &MethodRef {
                                class: Builtin::Object.name().into(),
                                name: "getClass".into(),
                                descriptor: "()Ljava/lang/Class;".into(),
                            },
                            false,
                        )?
                        .0;
                    code.extend([
                        W::LocalGet(0),
                        W::Call(get_class),
                        W::LocalGet(1),
                        W::Call(get_class),
                        W::RefEq,
                        W::I32Eqz,
                    ]);
                    return_false_if(code);
                    field(class, KIND, 0, code);
                    field(class, KIND, 1, code);
                    code.push(W::I32Ne);
                    return_false_if(code);
                }
                code.push(W::I32Const(jca::SNI_EQUALS));
                name_kind(class, host, code);
                name_array(class, host, 0, linker, code)?;
                name_array(class, host, 1, linker, code)?;
                code.extend([
                    NULL_ARRAY.clone(),
                    W::Call(linker.import(Import::SniNameValue)),
                    W::Drop,
                ]);
            }
            Self::Hash(host) | Self::Text(host) => {
                let text = matches!(self, Self::Text(_));
                code.push(W::I32Const(if text {
                    jca::SNI_TEXT
                } else {
                    jca::SNI_HASH
                }));
                name_kind(class, host, code);
                name_array(class, host, 0, linker, code)?;
                code.push(NULL_ARRAY.clone());
                if text {
                    array("[C", linker, code)?;
                } else {
                    code.push(NULL_ARRAY.clone());
                }
                code.push(W::Call(linker.import(Import::SniNameValue)));
                if text {
                    locals.push(PAYLOAD);
                    code.extend([
                        W::LocalSet(1),
                        W::Drop,
                        W::LocalGet(1),
                        W::StructNew(linker.runtime_string()),
                    ]);
                } else {
                    code.push(W::Drop);
                }
            }
        }
        Ok(locals)
    }
}

fn set_collection<R: Read + Seek>(
    matchers: bool,
    parameters: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 2;
    const COPIED: u32 = 3;
    const SEEN: u32 = 4;
    const INDEX: u32 = 5;
    const ENTRY: u32 = 6;
    const TYPE: u32 = 7;
    const ITERATOR: u32 = 8;
    let size = interface_call("java/util/Collection", "size", "()I", linker)?;
    let slot = if matchers {
        PARAMETERS_MATCHERS
    } else {
        PARAMETERS_SERVER_NAMES
    };
    let entry_type = instance(if matchers { SniMatcher } else { SniServerName }, linker);
    let copied = linker.classes.load("[Ljava/lang/Object;")?;
    let seen = linker.classes.load("[Z")?;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    set_field(parameters, slot, [NULL.clone()], code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(size),
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(copied),
        W::LocalSet(COPIED),
        W::I32Const(256),
        W::ArrayNewDefault(seen),
        W::LocalSet(SEEN),
    ]);
    if matchers {
        let iterator = interface_call(
            "java/util/Collection",
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?;
        code.extend([W::LocalGet(1), W::Call(iterator), W::LocalSet(ITERATOR)]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    if matchers {
        let next = interface_call("java/util/Iterator", "next", "()Ljava/lang/Object;", linker)?;
        code.extend([W::LocalGet(ITERATOR), W::Call(next)]);
    } else {
        let get = interface_call("java/util/List", "get", "(I)Ljava/lang/Object;", linker)?;
        code.extend([W::LocalGet(1), W::LocalGet(INDEX), W::Call(get)]);
    }
    code.push(W::LocalSet(ENTRY));
    nonnull(ENTRY, linker, code);
    code.extend([
        W::LocalGet(ENTRY),
        W::RefTestNonNull(HeapType::Concrete(entry_type)),
        W::I32Eqz,
    ]);
    fail_if(Builtin::ClassCastException, linker, code);
    code.extend([W::LocalGet(SEEN), cast(seen)]);
    field(entry_type, KIND, ENTRY, code);
    code.extend([W::LocalTee(TYPE), W::ArrayGetU(seen)]);
    fail_if(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(SEEN),
        cast(seen),
        W::LocalGet(TYPE),
        W::I32Const(1),
        W::ArraySet(seen),
        W::LocalGet(COPIED),
        cast(copied),
        W::LocalGet(INDEX),
        W::LocalGet(ENTRY),
        W::ArraySet(copied),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(parameters),
    ]);
    collections::snapshot_list(linker, code, |_, code| {
        code.push(W::LocalGet(COPIED));
        Ok(())
    })?;
    code.push(W::StructSet {
        struct_type_index: parameters,
        field_index: slot,
    });
    let mut locals = vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ];
    if matchers {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn interface_call<R: Read + Seek>(
    class: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            OBJECT,
            &MethodRef {
                class: class.into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            true,
        )?
        .0)
}

pub(super) fn copy_requested_names(
    owner: u32,
    names: u32,
    parameters: u32,
    code: &mut Vec<W<'static>>,
) {
    copy_setting(owner, names, parameters, PARAMETERS_SERVER_NAMES, code);
}

pub(super) fn copy_matchers(
    owner: u32,
    matchers: u32,
    parameters: u32,
    code: &mut Vec<W<'static>>,
) {
    copy_setting(owner, matchers, parameters, PARAMETERS_MATCHERS, code);
}

fn copy_setting(owner: u32, index: u32, parameters: u32, slot: u32, code: &mut Vec<W<'static>>) {
    field(parameters, slot, 1, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(owner),
    ]);
    field(parameters, slot, 1, code);
    code.extend([
        W::StructSet {
            struct_type_index: owner,
            field_index: index,
        },
        W::End,
    ]);
}

pub(super) fn configured_names<R: Read + Seek>(
    owner: u32,
    names: u32,
    temporary: u32,
    default: Import,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(owner, names, 0, code);
    code.extend([
        W::LocalTee(temporary),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    super::native(owner, code);
    host_witness(linker, code)?;
    code.extend([
        W::Call(linker.import(default)),
        W::LocalTee(temporary),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL.clone(),
        W::Else,
    ]);
    collections::singleton_list(linker, code, |code| code.push(W::LocalGet(temporary)))?;
    code.extend([W::End, W::Else, W::LocalGet(temporary), W::End]);
    Ok(())
}

fn name_kind(class: u32, host: bool, code: &mut Vec<W<'static>>) {
    if host {
        code.push(W::I32Const(jca::SNI_HOST));
    } else {
        field(class, KIND, 0, code);
    }
}

fn name_array<R: Read + Seek>(
    class: u32,
    host: bool,
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let descriptor = if host {
        field(class, ASCII, receiver, code);
        let string = linker.runtime_string();
        code.extend([
            cast(string),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
        ]);
        "[C"
    } else {
        field(class, ENCODED, receiver, code);
        "[B"
    };
    code.push(cast(linker.classes.load(descriptor)?));
    Ok(())
}

fn return_false_if(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

pub(super) fn witnesses<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::I32Const(0));
    array("[B", linker, code)?;
    code.push(W::StructNew(instance(RawSniServerName, linker)));
    host_witness(linker, code)
}

fn host_witness<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.push(W::I32Const(0));
    array("[B", linker, code)?;
    string_witness(linker, code)?;
    code.push(W::StructNew(instance(SniHostName, linker)));
    Ok(())
}
