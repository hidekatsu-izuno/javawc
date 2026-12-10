//! The logging Level values and their per-runtime registry.

mod decimal;
pub(super) mod jul;
mod labels;
pub(super) mod system;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED};

use super::{
    Body, concat,
    documents::nonnull,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
};

pub(super) const CONSTANTS: &[&str] = &[
    "OFF", "SEVERE", "WARNING", "INFO", "CONFIG", "FINE", "FINER", "FINEST", "ALL",
];
const VALUES: &[i32] = &[i32::MAX, 1000, 900, 800, 700, 500, 400, 300, i32::MIN];
const DEFAULT_BUNDLE: &str = "sun.util.logging.resources.logging";
const NAME: u32 = 0;
const VALUE: u32 = 1;
const BUNDLE: u32 = 2;
const NEXT: u32 = 3;
const MIRROR: u32 = 4;
const STRING: &str = "()Ljava/lang/String;";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Constructor(bool),
    Name(bool),
    InternalName,
    Bundle,
    Value(bool),
    Equal,
    Localized(bool),
    Parse,
    Find,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "(Ljava/lang/String;I)V", Self::Constructor(false)),
        (
            "<init>",
            "(Ljava/lang/String;ILjava/lang/String;)V",
            Self::Constructor(true),
        ),
        ("getName", STRING, Self::Name(false)),
        ("getLevelName", STRING, Self::InternalName),
        ("toString", STRING, Self::Name(true)),
        ("getResourceBundleName", STRING, Self::Bundle),
        ("intValue", "()I", Self::Value(true)),
        ("hashCode", "()I", Self::Value(false)),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equal),
        ("getLocalizedName", STRING, Self::Localized(false)),
        ("getLocalizedLevelName", STRING, Self::Localized(true)),
        (
            "parse",
            "(Ljava/lang/String;)Ljava/util/logging/Level;",
            Self::Parse,
        ),
        (
            "findLevel",
            "(Ljava/lang/String;)Ljava/util/logging/Level;",
            Self::Find,
        ),
    ];

    pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, operation)| operation)
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Constructor(_) => PROTECTED,
            Self::Name(true) | Self::Value(true) => PUBLIC | FINAL,
            Self::InternalName => FINAL,
            Self::Localized(true) => FINAL | SYNCHRONIZED,
            Self::Parse => PUBLIC | STATIC | SYNCHRONIZED,
            Self::Find => STATIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Constructor(bundle) => {
                nonnull(1, linker, &mut code);
                let head = linker.known_levels();
                for (field, value) in [
                    (NAME, W::LocalGet(1)),
                    (VALUE, W::LocalGet(2)),
                    (
                        BUNDLE,
                        if bundle {
                            W::LocalGet(3)
                        } else {
                            W::RefNull(NULL_REF)
                        },
                    ),
                    (NEXT, W::GlobalGet(head)),
                ] {
                    code.extend([W::LocalGet(0), cast(class), value, set(class, field)]);
                }
                code.extend([W::LocalGet(0), W::GlobalSet(head)]);
                Vec::new()
            }
            Self::Name(_) | Self::InternalName | Self::Bundle | Self::Value(_) => {
                let field = match self {
                    Self::Name(_) | Self::InternalName => NAME,
                    Self::Bundle => BUNDLE,
                    _ => VALUE,
                };
                code.extend(get(class, 0, field));
                Vec::new()
            }
            Self::Equal => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                code.extend(get(class, 0, VALUE));
                code.extend(get(class, 1, VALUE));
                code.extend([W::I32Eq, W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
            Self::Localized(false) => {
                code.extend([W::LocalGet(0), W::Call(localized_method(class, linker)?)]);
                Vec::new()
            }
            Self::Localized(true) => labels::localized(class, linker, &mut code)?,
            Self::Parse | Self::Find => {
                parse(class, matches!(self, Self::Find), linker, &mut code)?
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn constant<R: Read + Seek>(
    class: u32,
    ordinal: usize,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let head = linker.known_levels();
    code.extend([
        W::Call(concat::word(CONSTANTS[ordinal], linker)),
        W::I32Const(VALUES[ordinal]),
        W::Call(concat::word(DEFAULT_BUNDLE, linker)),
        W::GlobalGet(head),
        W::RefNull(NULL_REF),
        W::StructNew(class),
        W::LocalTee(0),
        W::GlobalSet(head),
        W::LocalGet(0),
    ]);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, local: u32, field_index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

const CURRENT: u32 = 1;
const MATCHED: u32 = 2;
const NUMBER: u32 = 3;

fn parse<R: Read + Seek>(
    class: u32,
    mirrored: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let head = linker.known_levels();
    let equals = linker.string_equals();
    let mut by_name = get(class, CURRENT, NAME).to_vec();
    by_name.extend([W::LocalGet(0), W::Call(equals)]);
    scan(class, head, by_name, mirrored, linker, code);

    let decimal_locals = decimal::parse(0, NUMBER, linker, code)?;
    code.extend([
        W::LocalGet(NUMBER),
        W::I64Const(decimal::INVALID),
        W::I64Ne,
        W::If(BlockType::Empty),
    ]);
    let mut by_value = get(class, CURRENT, VALUE).to_vec();
    by_value.extend([W::LocalGet(NUMBER), W::I32WrapI64, W::I32Eq]);
    scan(class, head, by_value, mirrored, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(NUMBER),
        W::I32WrapI64,
        W::RefNull(NULL_REF),
        W::GlobalGet(head),
        W::RefNull(NULL_REF),
        W::StructNew(class),
        W::LocalTee(MATCHED),
        W::GlobalSet(head),
        W::LocalGet(MATCHED),
        W::Return,
        W::End,
    ]);

    let localized = localized_method(class, linker)?;
    scan(
        class,
        head,
        [
            W::LocalGet(CURRENT),
            W::Call(localized),
            W::LocalGet(0),
            W::Call(equals),
        ],
        mirrored,
        linker,
        code,
    );
    if mirrored {
        code.push(W::RefNull(NULL_REF));
    } else {
        code.extend([
            W::Call(concat::word("Bad level \"", linker)),
            W::LocalGet(0),
            W::Call(concat::word("\"", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(MATCHED),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::IllegalArgumentException),
            W::RefNull(NULL_REF),
            W::LocalGet(MATCHED),
            true,
        ));
        code.push(W::Throw(TAG));
    }
    let mut locals = vec![PAYLOAD; 2];
    locals.extend(decimal_locals);
    Ok(locals)
}

fn localized_method<R: Read + Seek>(caller: u32, linker: &mut Linker<R>) -> Result<u32> {
    let reference = crate::java::classfile::MethodRef {
        class: Builtin::LoggingLevel.name().into(),
        name: "getLocalizedLevelName".into(),
        descriptor: STRING.into(),
    };
    Ok(linker.virtual_call(caller, &reference, false)?.0)
}

fn scan<R: Read + Seek>(
    class: u32,
    head: u32,
    test: impl IntoIterator<Item = W<'static>>,
    mirrored: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::GlobalGet(head),
        W::LocalSet(CURRENT),
        W::RefNull(NULL_REF),
        W::LocalSet(MATCHED),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend(test);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::LocalSet(MATCHED),
        W::End,
    ]);
    code.extend(get(class, CURRENT, NEXT));
    code.extend([
        W::LocalSet(CURRENT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MATCHED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if mirrored {
        mirror_level(class, linker, code);
    } else {
        code.push(W::LocalGet(MATCHED));
    }
    code.extend([W::Return, W::End]);
}

fn mirror_level<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    // Management returns a stable base Level for each registered subclass instance.
    code.extend(get(class, MATCHED, MIRROR));
    code.extend([
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(MATCHED),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(class).1),
        W::RefEq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(MATCHED),
        W::Else,
        W::LocalGet(MATCHED),
        cast(class),
    ]);
    for field in [NAME, VALUE, BUNDLE] {
        code.extend(get(class, MATCHED, field));
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(Builtin::LoggingLevel)),
        set(class, MIRROR),
    ]);
    code.extend(get(class, MATCHED, MIRROR));
    code.extend([W::End, W::Else, W::LocalGet(CURRENT), W::End]);
}
