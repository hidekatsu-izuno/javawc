//! Charset lookup outcomes and Java charset-name validation.

use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::word,
    exceptions::{self, TAG, throw_new_with_message},
    instant::static_call,
    link::NULL_REF,
};

const NAME: u32 = 1;
const LENGTH: u32 = 2;
const INDEX: u32 = 3;
const UNIT: u32 = 4;
const CHARSET: &str = "()Ljava/nio/charset/Charset;";
const ALIASES: u32 = 1;
const HASH_SET: Builtin = Builtin::Collections(Collection::HashSet);
const ALIAS_DATA: &str = include_str!("../../../../runtime_data/charset-aliases.tsv");

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/String;")?;
    nonnull(1, linker, code);
    let supported = static_call(
        class,
        Builtin::Document(Charset),
        "isSupported",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(supported),
        W::Drop,
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::LocalSet(2),
        W::End,
    ]);
    for_alias(array, 2, 3, code, |code| {
        nonnull(5, linker, code);
        code.extend([W::LocalGet(5), W::Call(supported), W::Drop]);
    });
    if linker.classes.target_release() >= 17 {
        let copy = static_call(
            class,
            Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays),
            "copyOf",
            "([Ljava/lang/Object;I)[Ljava/lang/Object;",
            linker,
        )?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(copy),
            W::LocalSet(2),
        ]);
    }
    store(class, 0, 1, code);
    store(class, ALIASES, 2, code);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

pub(super) fn aliases<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INPUT: u32 = 1;
    const SET: u32 = 2;
    const NAME: u32 = 3;
    const LOCALS: u32 = 4;
    let array = linker.classes.load("[Ljava/lang/String;")?;
    field(class, ALIASES, 0, code);
    code.extend([
        W::LocalTee(INPUT),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(INPUT),
        W::RefTestNonNull(HeapType::Concrete(array)),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(INPUT),
        W::Return,
        W::End,
    ]);
    if linker.classes.target_release() >= 21 {
        let of = static_call(
            class,
            Builtin::Collections(Collection::Set),
            "of",
            "([Ljava/lang/Object;)Ljava/util/Set;",
            linker,
        )?;
        code.extend([
            W::LocalGet(INPUT),
            W::RefTestNonNull(HeapType::Concrete(array)),
            W::If(BlockType::Empty),
            W::LocalGet(INPUT),
            W::Call(of),
            W::LocalSet(SET),
        ]);
        store(class, ALIASES, SET, code);
        code.extend([W::LocalGet(SET), W::Return, W::End]);
    }
    let (set, init) = collections::constructor(class, HASH_SET, "()V", linker)?;
    let add = virtual_call(HASH_SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::StructNewDefault(set),
        W::LocalTee(SET),
        W::Call(init),
        W::LocalGet(INPUT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    field(class, 0, 0, code);
    code.push(W::LocalSet(NAME));
    let release = linker.classes.target_release().to_string();
    let equals = linker.string_equals();
    for line in ALIAS_DATA.lines().filter(|line| !line.starts_with('#')) {
        let mut fields = line.split('\t');
        let Some(releases) = fields.next() else {
            continue;
        };
        if !releases.split(',').any(|candidate| candidate == release) {
            continue;
        }
        let name = fields
            .next()
            .expect("charset alias data contains the canonical name");
        let label = match name {
            "x-MacRoman" => "macintosh",
            "x-MacCyrillic" => "x-mac-cyrillic",
            "x-windows-874" => "windows-874",
            _ => name,
        };
        code.extend([
            W::LocalGet(NAME),
            W::Call(word(label, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        for alias in fields {
            code.extend([
                W::LocalGet(SET),
                W::Call(word(alias, linker)),
                W::Call(add),
                W::Drop,
            ]);
        }
        code.push(W::End);
    }
    code.push(W::Else);
    for_alias(array, INPUT, LOCALS, code, |code| {
        code.extend([
            W::LocalGet(SET),
            W::LocalGet(LOCALS + 2),
            W::Call(add),
            W::Drop,
        ]);
    });
    code.push(W::End);
    let immutable = static_call(
        class,
        Builtin::Collections(Collection::Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    code.extend([W::LocalGet(SET), W::Call(immutable), W::LocalSet(SET)]);
    store(class, ALIASES, SET, code);
    code.push(W::LocalGet(SET));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn for_alias(
    array: u32,
    source: u32,
    locals: u32,
    code: &mut Vec<W<'static>>,
    visit: impl FnOnce(&mut Vec<W<'static>>),
) {
    let (length, index, element) = (locals, locals + 1, locals + 2);
    code.extend([
        W::LocalGet(source),
        cast(array),
        W::ArrayLen,
        W::LocalSet(length),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(source),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(element),
    ]);
    visit(code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn store(class: u32, slot: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}

pub(super) fn lookup<R: Read + Seek>(
    supported: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word("Null charset name", linker)),
        code,
    );
    code.push(W::End);
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::LocalTee(NAME),
        cast(chars),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    validate_name(chars, linker, code);

    code.extend([W::LocalGet(NAME), cast(chars)]);
    template("[C", linker, code)?;
    code.push(W::Call(linker.import(Import::TextCharsetName)));
    if supported {
        code.extend([W::RefIsNull, W::I32Eqz]);
    } else {
        code.extend([W::LocalTee(NAME), W::RefIsNull, W::If(BlockType::Empty)]);
        reject_name(Builtin::UnsupportedCharsetException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(NAME),
            W::StructNew(string),
            W::LocalSet(NAME),
        ]);
        resolved(NAME, Some(5), linker, code)?;
    }
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32];
    if !supported {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

pub(super) fn default_charset<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let slot = linker.default_charset();
    let string = linker.runtime_string();
    code.extend([W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
    template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::TextDefaultCharset)),
        W::StructNew(string),
        W::LocalSet(0),
    ]);
    resolved(0, None, linker, code)?;
    code.extend([W::GlobalSet(slot), W::End, W::GlobalGet(slot)]);
    Ok(vec![PAYLOAD])
}

fn resolved<R: Read + Seek>(
    name: u32,
    default: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let equals = linker.string_equals();
    let charset = instance(Charset, linker);
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    for standard in CHARSETS {
        let constant = linker.object_constant(Builtin::Document(StandardCharsets), standard);
        code.extend([
            W::LocalGet(name),
            W::Call(word(&standard.replace('_', "-"), linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::Call(linker.initialize(constant.owner)),
            W::GlobalGet(constant.index),
            W::Br(1),
            W::End,
        ]);
    }
    if let Some(default) = default {
        let method = linker.call(
            charset,
            &crate::java::classfile::MethodRef {
                class: Charset.name().into(),
                name: "defaultCharset".into(),
                descriptor: CHARSET.into(),
            },
            false,
        )?;
        code.extend([W::Call(method), W::LocalSet(default)]);
        field(charset, 0, default, code);
        code.extend([
            W::LocalGet(name),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::LocalGet(default),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(name),
        W::RefNull(NULL_REF),
        W::StructNew(charset),
        W::End,
    ]);
    Ok(())
}

fn validate_name<R: Read + Seek>(chars: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::LocalGet(LENGTH),
        W::I32Eqz,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(2),
        W::LocalGet(NAME),
        cast(chars),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
        W::LocalSet(UNIT),
        W::LocalGet(UNIT),
        W::I32Const(i32::from(b' ')),
        W::I32Or,
        W::I32Const(i32::from(b'a')),
        W::I32Sub,
        W::I32Const(i32::from(b'z' - b'a')),
        W::I32LeU,
        W::LocalGet(UNIT),
        W::I32Const(i32::from(b'0')),
        W::I32Sub,
        W::I32Const(9),
        W::I32LeU,
        W::I32Or,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    for (index, &punctuation) in b"-+._:".iter().enumerate() {
        code.extend([
            W::LocalGet(UNIT),
            W::I32Const(i32::from(punctuation)),
            W::I32Eq,
        ]);
        if index != 0 {
            code.push(W::I32Or);
        }
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::I32GtU,
        W::I32And,
        W::End,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    reject_name(Builtin::IllegalCharsetNameException, linker, code);
    code.push(W::End);
}

fn reject_name<R: Read + Seek>(
    builtin: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(builtin);
    let [cause, suppress, detail, flags, trace, allocate] =
        exceptions::new_throwable(class, W::RefNull(NULL_REF), W::LocalGet(0), false);
    code.extend([
        cause,
        suppress,
        detail,
        flags,
        trace,
        W::LocalGet(0),
        allocate,
        W::Throw(TAG),
    ]);
}
