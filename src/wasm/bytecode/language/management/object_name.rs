//! JMX ObjectName construction and inspection over the native immutable name.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{MethodRef, PUBLIC, STATIC},
    wasm::{
        archive_runtime::{Import, jmx_name as abi},
        bytecode::{
            arrays::ARRAY_HEAP,
            collections,
            concat::word,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
            standard,
        },
    },
};

use super::{Class, NAME, jmx};

const HASHTABLE: Builtin = Builtin::Collections(collections::Class::Hashtable);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const ENTRY: Builtin = Builtin::Collections(collections::Class::MapEntry);
const STRING: &str = "()Ljava/lang/String;";
const BOOLEAN: &str = "()Z";
const TEXT: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const TABLE: &str = "()Ljava/util/Hashtable;";
const NAME_STRING: &str = "(Ljava/lang/String;)Ljavax/management/ObjectName;";
const NAME_PAIR: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/management/ObjectName;";
const NAME_TABLE: &str = "(Ljava/lang/String;Ljava/util/Hashtable;)Ljavax/management/ObjectName;";
const NAME_NAME: &str = "(Ljavax/management/ObjectName;)Ljavax/management/ObjectName;";
const INIT_STRING: &str = "(Ljava/lang/String;)V";
const INIT_PAIR: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const INIT_TABLE: &str = "(Ljava/lang/String;Ljava/util/Hashtable;)V";
const ITEM: &str = "()Ljava/lang/Object;";

pub(super) const FIELDS: &[ValType] = &[ValType::Ref(RefType::EXTERNREF)];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Input {
    Text,
    Property,
    Table,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(Input),
    New(Input),
    Copy,
    Text(i32),
    Property,
    Properties,
    Flags(i32),
    PatternValue,
    Compare(i32, bool),
    Hash,
    Quote(bool),
    Noop,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::ObjectName, "<init>", INIT_STRING) => Self::Init(Input::Text),
        (Class::ObjectName, "<init>", INIT_PAIR) => Self::Init(Input::Property),
        (Class::ObjectName, "<init>", INIT_TABLE) => Self::Init(Input::Table),
        (Class::ObjectName, "getInstance", NAME_STRING) => Self::New(Input::Text),
        (Class::ObjectName, "getInstance", NAME_PAIR) => Self::New(Input::Property),
        (Class::ObjectName, "getInstance", NAME_TABLE) => Self::New(Input::Table),
        (Class::ObjectName, "getInstance", NAME_NAME) => Self::Copy,
        (Class::ObjectName, "toString", STRING) => Self::Text(abi::TEXT),
        (Class::ObjectName, "getCanonicalName", STRING) => Self::Text(abi::CANONICAL),
        (Class::ObjectName, "getDomain", STRING) => Self::Text(abi::DOMAIN),
        (Class::ObjectName, "getKeyPropertyListString", STRING) => Self::Text(abi::KEYS),
        (Class::ObjectName, "getCanonicalKeyPropertyListString", STRING) => Self::Text(abi::CANONICAL_KEYS),
        (Class::ObjectName, "getKeyProperty", TEXT) => Self::Property,
        (Class::ObjectName, "getKeyPropertyList", TABLE) => Self::Properties,
        (Class::ObjectName, "isPattern", BOOLEAN) => Self::Flags(abi::DOMAIN_PATTERN | abi::LIST_PATTERN | abi::VALUE_PATTERN),
        (Class::ObjectName, "isDomainPattern", BOOLEAN) => Self::Flags(abi::DOMAIN_PATTERN),
        (Class::ObjectName, "isPropertyPattern", BOOLEAN) => Self::Flags(abi::LIST_PATTERN | abi::VALUE_PATTERN),
        (Class::ObjectName, "isPropertyListPattern", BOOLEAN) => Self::Flags(abi::LIST_PATTERN),
        (Class::ObjectName, "isPropertyValuePattern", BOOLEAN) => Self::Flags(abi::VALUE_PATTERN),
        (Class::ObjectName, "isPropertyValuePattern", "(Ljava/lang/String;)Z") => Self::PatternValue,
        (Class::ObjectName, "hashCode", "()I") => Self::Hash,
        (Class::ObjectName, "equals", "(Ljava/lang/Object;)Z") => Self::Compare(abi::EQUALS, false),
        (Class::ObjectName, "compareTo", "(Ljavax/management/ObjectName;)I") => Self::Compare(abi::COMPARE, false),
        (Class::ObjectName, "compareTo", "(Ljava/lang/Object;)I") => Self::Compare(abi::COMPARE, true),
        (Class::ObjectName, "apply", "(Ljavax/management/ObjectName;)Z") => Self::Compare(abi::APPLY, false),
        (Class::ObjectName, "quote", TEXT) => Self::Quote(true),
        (Class::ObjectName, "unquote", TEXT) => Self::Quote(false),
        (Class::ObjectName, "setMBeanServer", "(Ljavax/management/MBeanServer;)V") => Self::Noop,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::New(_) | Self::Copy | Self::Quote(_)) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(input) | Self::New(input) => {
                let constructor = matches!(self, Self::Init(_));
                let start = u32::from(constructor);
                if constructor {
                    code.extend([W::LocalGet(0), cast(class)]);
                }
                let locals = parse(input, start, linker, code)?;
                if constructor {
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    });
                } else {
                    code.push(W::StructNew(linker.builtin_instance(NAME)));
                }
                return Ok(locals);
            }
            Self::Copy => {
                nonnull(0, linker, code);
                let get_class =
                    virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
                let named = linker.classes.load_builtin(NAME);
                code.extend([
                    W::LocalGet(0),
                    W::Call(get_class),
                    W::Call(linker.class_mirror(named).1),
                    W::RefEq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(0),
                    W::Else,
                ]);
                field(class, 0, 0, code);
                code.extend([W::StructNew(linker.builtin_instance(NAME)), W::End]);
            }
            Self::Text(operation) => {
                state(class, 0, code);
                text(operation, None, None, 1, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Property => {
                state(class, 0, code);
                text(abi::PROPERTY, Some(1), None, 2, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Properties => return properties(class, linker, code),
            Self::Flags(mask) => {
                integer(class, abi::FLAGS, None, None, linker, code)?;
                code.extend([W::I32Const(mask), W::I32And, W::I32Const(0), W::I32Ne]);
            }
            Self::PatternValue => {
                nonnull(1, linker, code);
                integer(class, abi::MEMBER_PATTERN, None, Some(1), linker, code)?;
                code.extend([
                    W::LocalTee(2),
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
                code.extend([W::End, W::LocalGet(2)]);
                return Ok(vec![ValType::I32]);
            }
            Self::Hash => integer(class, abi::HASH, None, None, linker, code)?,
            Self::Compare(operation, erased) => {
                if operation == abi::EQUALS {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                } else {
                    nonnull(1, linker, code);
                    if erased {
                        code.push(W::LocalGet(1));
                        linker.checked_cast(class, 1, code);
                        code.push(W::Drop);
                    }
                }
                integer(class, operation, Some(1), None, linker, code)?;
            }
            Self::Quote(quote) => {
                nonnull(0, linker, code);
                code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                text(
                    if quote { abi::QUOTE } else { abi::UNQUOTE },
                    Some(0),
                    None,
                    1,
                    linker,
                    code,
                )?;
                if !quote {
                    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.extend([W::End, W::LocalGet(1)]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Noop => {}
        }
        Ok(Vec::new())
    }
}

fn parse<R: Read + Seek>(
    input: Input,
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    nonnull(base, linker, code);
    code.extend(standard::text(base, string, chars));
    let locals = match input {
        Input::Text => {
            code.push(W::RefNull(ARRAY_HEAP));
            Vec::new()
        }
        Input::Property => {
            nonnull(base + 1, linker, code);
            nonnull(base + 2, linker, code);
            code.extend(standard::text(base + 1, string, chars));
            code.extend(standard::text(base + 2, string, chars));
            code.push(W::ArrayNewFixed {
                array_type_index: linker.classes.load("[[C")?,
                array_size: 2,
            });
            Vec::new()
        }
        Input::Table => table_entries(base + 1, string, chars, linker, code)?,
    };
    code.extend([W::Call(linker.import(Import::JmxNameParse))]);
    let handle =
        base + match input {
            Input::Text => 1,
            Input::Property => 3,
            Input::Table => 2,
        } + locals.len() as u32;
    code.extend([W::LocalTee(handle), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(jmx::builtin(jmx::Class::MalformedName)),
        W::LocalGet(base),
        code,
    );
    code.extend([W::End, W::LocalGet(handle)]);
    Ok(locals.into_iter().chain(FIELDS.iter().copied()).collect())
}

pub(in crate::wasm::bytecode) fn known<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::Call(word(name, linker))]);
    code.extend(standard::backing(
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    code.extend([
        W::RefNull(ARRAY_HEAP),
        W::Call(linker.import(Import::JmxNameParse)),
        W::StructNew(linker.builtin_instance(NAME)),
    ]);
    Ok(())
}

fn table_entries<R: Read + Seek>(
    map: u32,
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (array, cursor, entry, offset) = (map + 1, map + 2, map + 3, map + 4);
    let pairs = linker.classes.load("[[C")?;
    let size = virtual_call(MAP, "size", "()I", linker)?;
    let entries = virtual_call(MAP, "entrySet", "()Ljava/util/Set;", linker)?;
    let iterator = virtual_call(SET, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", ITEM, linker)?;
    let key = virtual_call(ENTRY, "getKey", ITEM, linker)?;
    let value = virtual_call(ENTRY, "getValue", ITEM, linker)?;
    nonnull(map, linker, code);
    code.extend([
        W::LocalGet(map),
        W::Call(size),
        W::I32Const(2),
        W::I32Mul,
        W::ArrayNewDefault(pairs),
        W::LocalSet(array),
        W::LocalGet(map),
        W::Call(entries),
        W::Call(iterator),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(next),
        W::LocalSet(entry),
    ]);
    for (position, read) in [key, value].into_iter().enumerate() {
        code.extend([
            W::LocalGet(array),
            cast(pairs),
            W::LocalGet(offset),
            W::I32Const(position as i32),
            W::I32Add,
            W::LocalGet(entry),
            W::Call(read),
        ]);
        code.extend(standard::backing(string, chars));
        code.push(W::ArraySet(pairs));
    }
    code.extend([
        W::LocalGet(offset),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(offset),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(array),
        cast(pairs),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn state(class: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, 0, local, code);
    code.push(W::RefAsNonNull);
}

fn text<R: Read + Seek>(
    operation: i32,
    argument: Option<u32>,
    index: Option<u32>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.push(W::I32Const(operation));
    argument_chars(argument, linker, code)?;
    code.push(index.map_or(W::I32Const(0), W::LocalGet));
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::JmxNameText)),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(result),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    Ok(())
}

fn integer<R: Read + Seek>(
    class: u32,
    operation: i32,
    peer: Option<u32>,
    argument: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    state(class, 0, code);
    code.push(W::I32Const(operation));
    if let Some(peer) = peer {
        state(class, peer, code);
    } else {
        code.push(W::RefNull(RefType::EXTERNREF.heap_type));
    }
    argument_chars(argument, linker, code)?;
    code.push(W::Call(linker.import(Import::JmxNameInt)));
    Ok(())
}

fn argument_chars<R: Read + Seek>(
    argument: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Some(argument) = argument {
        code.extend([
            W::LocalGet(argument),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
            W::RefNull(ARRAY_HEAP),
            W::Else,
        ]);
        code.extend(standard::text(
            argument,
            linker.runtime_string(),
            linker.classes.load("[C")?,
        ));
        code.push(W::End);
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    Ok(())
}

fn properties<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (table, count, index, scratch) = (1, 2, 3, 4);
    let hashtable = linker.builtin_instance(HASHTABLE);
    let ctor = MethodRef {
        class: HASHTABLE.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let init = linker
        .construct(class, &ctor, hashtable, hashtable)?
        .context("Hashtable constructor")?;
    let put = virtual_call(
        HASHTABLE,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    integer(class, abi::SIZE, None, None, linker, code)?;
    code.extend([
        W::LocalSet(count),
        W::StructNewDefault(hashtable),
        W::LocalTee(table),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(table),
    ]);
    for operation in [abi::KEY, abi::VALUE] {
        state(class, 0, code);
        text(operation, None, Some(index), scratch, linker, code)?;
    }
    code.extend([
        W::Call(put),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(table),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}
