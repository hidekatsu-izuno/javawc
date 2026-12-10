//! Live JAR attribute maps and case-insensitive attribute names.

use super::*;

pub(super) const ATTRIBUTES: Builtin = Builtin::ZipReader(Class::Attributes);
pub(super) const NAME: Builtin = Builtin::ZipReader(Class::AttributeName);
const NAME_ARG: &str = "(Ljava/util/jar/Attributes$Name;)Ljava/lang/String;";
const ATTRIBUTES_ARG: &str = "(Ljava/util/jar/Attributes;)V";
const TEXT_VALUE: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const TEXT_PAIR: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_ARG: &str = "(Ljava/util/Map;)V";
const KEY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const HAS: &str = "(Ljava/lang/Object;)Z";
pub(in crate::wasm::bytecode) const BACKING: u32 = 0;
pub(super) const NAME_TEXT: u32 = 0;
const NAME_HASH: u32 = 1;
pub(in crate::wasm::bytecode::zip_reader) const FIELDS: &[ValType] = &[PAYLOAD];
pub(in crate::wasm::bytecode::zip_reader) const NAME_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

const NAMES: &[&str] = &[
    "MANIFEST_VERSION",
    "SIGNATURE_VERSION",
    "CONTENT_TYPE",
    "CLASS_PATH",
    "MAIN_CLASS",
    "SEALED",
    "EXTENSION_LIST",
    "EXTENSION_NAME",
    "EXTENSION_INSTALLATION",
    "IMPLEMENTATION_TITLE",
    "IMPLEMENTATION_VERSION",
    "IMPLEMENTATION_VENDOR",
    "IMPLEMENTATION_VENDOR_ID",
    "IMPLEMENTATION_URL",
    "SPECIFICATION_TITLE",
    "SPECIFICATION_VERSION",
    "SPECIFICATION_VENDOR",
    "MULTI_RELEASE",
];
const SPELLINGS: &[&str] = &[
    "Manifest-Version",
    "Signature-Version",
    "Content-Type",
    "Class-Path",
    "Main-Class",
    "Sealed",
    "Extension-List",
    "Extension-Name",
    "Extension-Installation",
    "Implementation-Title",
    "Implementation-Version",
    "Implementation-Vendor",
    "Implementation-Vendor-Id",
    "Implementation-URL",
    "Specification-Title",
    "Specification-Version",
    "Specification-Vendor",
    "Multi-Release",
];

pub(in crate::wasm::bytecode) fn names(release: u16) -> &'static [&'static str] {
    &NAMES[..NAMES.len() - usize::from(release < 9)]
}

pub(in crate::wasm::bytecode) fn emit_constant<R: Read + Seek>(
    class: u32,
    ordinal: usize,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let text = SPELLINGS[ordinal];
    let legacy = linker.classes.target_release() == 8;
    let hash = text.bytes().fold(0i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(i32::from(if legacy {
            byte.to_ascii_lowercase()
        } else {
            byte.to_ascii_uppercase()
        }))
    });
    code.extend([
        W::Call(concat::word(text, linker)),
        W::I32Const(hash),
        W::StructNew(class),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(u8),
    Delegate(&'static str, &'static str, u8),
    GetText(bool),
    Put,
    PutText,
    PutAll,
    Clone,
    InitName,
    NameText,
    NameHash,
    NameEquals,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::zip_reader) fn] class, name, descriptor => Self;
        (Class::Attributes, "<init>", "()V") => Self::Init(0),
        (Class::Attributes, "<init>", "(I)V") => Self::Init(1),
        (Class::Attributes, "<init>", ATTRIBUTES_ARG) => Self::Init(2),
        (Class::Attributes, "get", KEY) => Self::Delegate("get", KEY, 1),
        (Class::Attributes, "remove", KEY) => Self::Delegate("remove", KEY, 1),
        (Class::Attributes, "containsKey", HAS) => Self::Delegate("containsKey", HAS, 1),
        (Class::Attributes, "containsValue", HAS) => Self::Delegate("containsValue", HAS, 1),
        (Class::Attributes, "equals", HAS) => Self::Delegate("equals", HAS, 1),
        (Class::Attributes, "hashCode", "()I") => Self::Delegate("hashCode", "()I", 0),
        (Class::Attributes, "size", "()I") => Self::Delegate("size", "()I", 0),
        (Class::Attributes, "isEmpty", "()Z") => Self::Delegate("isEmpty", "()Z", 0),
        (Class::Attributes, "clear", "()V") => Self::Delegate("clear", "()V", 0),
        (Class::Attributes, "keySet", "()Ljava/util/Set;") => Self::Delegate("keySet", "()Ljava/util/Set;", 0),
        (Class::Attributes, "entrySet", "()Ljava/util/Set;") => Self::Delegate("entrySet", "()Ljava/util/Set;", 0),
        (Class::Attributes, "values", "()Ljava/util/Collection;") => Self::Delegate("values", "()Ljava/util/Collection;", 0),
        (Class::Attributes, "getValue", TEXT_VALUE | NAME_ARG) => Self::GetText(descriptor == NAME_ARG),
        (Class::Attributes, "putValue", TEXT_PAIR) => Self::PutText,
        (Class::Attributes, "put", PAIR) => Self::Put,
        (Class::Attributes, "putAll", MAP_ARG) => Self::PutAll,
        (Class::Attributes, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (Class::AttributeName, "<init>", "(Ljava/lang/String;)V") => Self::InitName,
        (Class::AttributeName, "hashCode", "()I") => Self::NameHash,
        (Class::AttributeName, "toString", "()Ljava/lang/String;") => Self::NameText,
        (Class::AttributeName, "equals", HAS) => Self::NameEquals,
    }

    pub(in crate::wasm::bytecode::zip_reader) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(mode) => {
                let ordered = linker.classes.target_release() >= 11;
                let map = map_type(ordered);
                let new =
                    constructor(map, if mode == 2 { MAP_ARG } else { "(I)V" }, class, linker)?;
                let local = if mode == 0 { 1 } else { 2 };
                code.extend([
                    W::StructNewDefault(map_class(map, linker)),
                    W::LocalTee(local),
                ]);
                match mode {
                    0 => code.push(W::I32Const(11)),
                    1 => code.push(W::LocalGet(1)),
                    _ => {
                        let target = linker.classes.target_release();
                        let message = match target {
                            8 | 11 => W::RefNull(NULL_REF),
                            17 => W::Call(concat::word(
                                "Cannot invoke \"java.util.Map.size()\" because \"<parameter1>\" is null",
                                linker,
                            )),
                            _ => W::Call(concat::word(
                                "Cannot invoke \"java.util.Map.size()\" because \"m\" is null",
                                linker,
                            )),
                        };
                        null_message(1, message, linker, code);
                        code.push(W::LocalGet(1));
                    }
                }
                code.push(W::Call(new));
                set(class, 0, BACKING, [W::LocalGet(local)], code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Delegate(name, descriptor, arguments) => {
                field(class, BACKING, 0, code);
                code.extend((1..=u32::from(arguments)).map(W::LocalGet));
                code.push(W::Call(virtual_call(MAP, name, descriptor, linker)?));
            }
            Self::GetText(already_name) => {
                if !already_name {
                    if linker.classes.target_release() >= 17 {
                        let message = if linker.classes.target_release() == 17 {
                            "Cannot invoke \"Object.hashCode()\" because \"<parameter1>\" is null"
                        } else {
                            "Cannot invoke \"Object.hashCode()\" because \"pk\" is null"
                        };
                        let message = W::Call(concat::word(message, linker));
                        null_message(1, message, linker, code);
                    }
                    new_name(class, 1, 2, linker, code)?;
                } else {
                    code.push(W::LocalGet(1));
                    code.push(W::LocalSet(2));
                }
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::Call(virtual_call(ATTRIBUTES, "get", KEY, linker)?),
                ]);
                let string = linker.runtime_string();
                linker.checked_cast(string, 2, code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Put => {
                let name = linker.classes.load_builtin(NAME);
                let string = linker.runtime_string();
                field(class, BACKING, 0, code);
                code.push(W::LocalGet(1));
                linker.checked_cast(name, 1, code);
                code.push(W::LocalGet(2));
                linker.checked_cast(string, 2, code);
                code.push(W::Call(virtual_call(MAP, "put", PAIR, linker)?));
            }
            Self::PutText => {
                new_name(class, 1, 3, linker, code)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::Call(virtual_call(ATTRIBUTES, "put", PAIR, linker)?),
                ]);
                let string = linker.runtime_string();
                linker.checked_cast(string, 3, code);
                return Ok(vec![PAYLOAD]);
            }
            Self::PutAll => {
                code.push(W::LocalGet(1));
                linker.type_test(class, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::ClassCastException, linker, code);
                code.push(W::End);
                begin_entries(1, 2, MAP, linker, code)?;
                next_entry(2, 3, linker, code)?;
                code.push(W::LocalGet(0));
                entry_member(3, "getKey", linker, code)?;
                entry_member(3, "getValue", linker, code)?;
                code.extend([
                    W::Call(virtual_call(ATTRIBUTES, "put", PAIR, linker)?),
                    W::Drop,
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            Self::Clone => {
                let new = constructor(ATTRIBUTES, ATTRIBUTES_ARG, class, linker)?;
                code.extend([
                    W::StructNewDefault(class),
                    W::LocalTee(1),
                    W::LocalGet(0),
                    W::Call(new),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::InitName => return init_name(class, linker, code),
            Self::NameText => field(class, NAME_TEXT, 0, code),
            Self::NameHash => field(class, NAME_HASH, 0, code),
            Self::NameEquals => {
                code.push(W::LocalGet(1));
                linker.type_test(class, code);
                code.push(W::If(BlockType::Result(ValType::I32)));
                field(class, NAME_TEXT, 0, code);
                field(class, NAME_TEXT, 1, code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::String,
                        "equalsIgnoreCase",
                        TEXT_EQUALS,
                        linker,
                    )?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

const TEXT_EQUALS: &str = "(Ljava/lang/String;)Z";

fn new_name<R: Read + Seek>(
    caller: u32,
    text: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = linker.builtin_instance(NAME);
    let new = constructor(NAME, "(Ljava/lang/String;)V", caller, linker)?;
    code.extend([
        W::StructNewDefault(name),
        W::LocalTee(local),
        W::LocalGet(text),
        W::Call(new),
    ]);
    Ok(())
}

fn init_name<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let missing = W::Call(concat::word("name", linker));
    null_message(1, missing, linker, code);
    field(string, 0, 1, code);
    code.extend([
        W::LocalTee(2),
        cast(chars),
        W::ArrayLen,
        W::LocalTee(3),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(69),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    bad_name(linker, code);
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(3),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(2),
        cast(chars),
        W::LocalGet(4),
        W::ArrayGetU(chars),
        W::LocalSet(5),
    ]);
    for (lower, upper) in [(b'A', b'Z'), (b'a', b'z'), (b'0', b'9')] {
        in_range(5, lower, upper, code);
    }
    code.extend([
        W::I32Or,
        W::I32Or,
        W::LocalGet(5),
        W::I32Const(i32::from(b'-')),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(5),
        W::I32Const(i32::from(b'_')),
        W::I32Eq,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    bad_name(linker, code);
    let legacy = linker.classes.target_release() == 8;
    code.push(W::End);
    let (lower, upper, offset) = if legacy {
        (b'A', b'Z', 32)
    } else {
        (b'a', b'z', -32)
    };
    code.extend([W::LocalGet(6), W::I32Const(31), W::I32Mul, W::LocalGet(5)]);
    in_range(5, lower, upper, code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(offset),
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Add,
        W::I32Add,
        W::LocalSet(6),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let intern = virtual_call(Builtin::String, "intern", "()Ljava/lang/String;", linker)?;
    set(class, 0, NAME_TEXT, [W::LocalGet(1), W::Call(intern)], code);
    set(class, 0, NAME_HASH, [W::LocalGet(6)], code);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn in_range(local: u32, lower: u8, upper: u8, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(i32::from(lower)),
        W::I32Sub,
        W::I32Const(i32::from(upper - lower)),
        W::I32LeU,
    ]);
}

fn bad_name<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(1),
        code,
    );
}
