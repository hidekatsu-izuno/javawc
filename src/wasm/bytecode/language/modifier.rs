//! java.lang.reflect.Modifier flag tests, masks, and source spelling.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{
    ABSTRACT, FINAL, INTERFACE, PRIVATE, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED, TRANSIENT,
    VOLATILE,
};

use super::super::{
    concat,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

const NATIVE: u16 = 0x0100;
const STRICT: u16 = 0x0800;
const PRIVATE_CONSTRUCTOR_SINCE: u16 = 15;
const VISIBILITY: u16 = PUBLIC | PRIVATE | PROTECTED;
const INTERFACE_MODIFIERS: u16 = VISIBILITY | ABSTRACT | STATIC | STRICT;
const CLASS_MODIFIERS: u16 = INTERFACE_MODIFIERS | FINAL;
const METHOD_MODIFIERS: u16 = CLASS_MODIFIERS | SYNCHRONIZED | NATIVE;
const FIELD_MODIFIERS: u16 = VISIBILITY | STATIC | FINAL | TRANSIENT | VOLATILE;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Test(u16),
    InternalTest(u16),
    Mask(u16),
    Text,
}

impl Method {
    pub(super) const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "()V", Self::Constructor),
        ("isPublic", "(I)Z", Self::Test(PUBLIC)),
        ("isPrivate", "(I)Z", Self::Test(PRIVATE)),
        ("isProtected", "(I)Z", Self::Test(PROTECTED)),
        ("isStatic", "(I)Z", Self::Test(STATIC)),
        ("isFinal", "(I)Z", Self::Test(FINAL)),
        ("isSynchronized", "(I)Z", Self::Test(SYNCHRONIZED)),
        ("isVolatile", "(I)Z", Self::Test(VOLATILE)),
        ("isTransient", "(I)Z", Self::Test(TRANSIENT)),
        ("isNative", "(I)Z", Self::Test(NATIVE)),
        ("isInterface", "(I)Z", Self::Test(INTERFACE)),
        ("isAbstract", "(I)Z", Self::Test(ABSTRACT)),
        ("isStrict", "(I)Z", Self::Test(STRICT)),
        (
            "isSynthetic",
            "(I)Z",
            Self::InternalTest(crate::java::classfile::SYNTHETIC),
        ),
        ("isMandated", "(I)Z", Self::InternalTest(0x8000)),
        ("toString", "(I)Ljava/lang/String;", Self::Text),
        ("classModifiers", "()I", Self::Mask(CLASS_MODIFIERS)),
        ("interfaceModifiers", "()I", Self::Mask(INTERFACE_MODIFIERS)),
        ("constructorModifiers", "()I", Self::Mask(VISIBILITY)),
        ("methodModifiers", "()I", Self::Mask(METHOD_MODIFIERS)),
        ("fieldModifiers", "()I", Self::Mask(FIELD_MODIFIERS)),
        ("parameterModifiers", "()I", Self::Mask(FINAL)),
    ];

    pub(super) fn access(self, release: u16) -> u16 {
        match self {
            Self::Constructor if release >= PRIVATE_CONSTRUCTOR_SINCE => PRIVATE,
            Self::Constructor => PUBLIC,
            Self::InternalTest(_) => STATIC,
            _ => PUBLIC | STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        match self {
            Self::Constructor => {
                if linker.classes.target_release() >= PRIVATE_CONSTRUCTOR_SINCE {
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::AssertionError),
                    ));
                }
            }
            Self::Test(mask) | Self::InternalTest(mask) => code.extend([
                W::LocalGet(0),
                W::I32Const(i32::from(mask)),
                W::I32And,
                W::I32Eqz,
                W::I32Eqz,
            ]),
            Self::Mask(mask) => code.push(W::I32Const(i32::from(mask))),
            Self::Text => return text(linker, code),
        }
        Vec::new()
    }
}

fn text<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const RESULT: u32 = 1;
    const SEPARATOR: u32 = 2;
    let empty = concat::word("", linker);
    let space = concat::word(" ", linker);
    let append = linker.concatenate_strings(3);
    code.extend([W::Call(empty), W::LocalTee(RESULT), W::LocalSet(SEPARATOR)]);
    for (mask, name) in [
        (PUBLIC, "public"),
        (PROTECTED, "protected"),
        (PRIVATE, "private"),
        (ABSTRACT, "abstract"),
        (STATIC, "static"),
        (FINAL, "final"),
        (TRANSIENT, "transient"),
        (VOLATILE, "volatile"),
        (SYNCHRONIZED, "synchronized"),
        (NATIVE, "native"),
        (STRICT, "strictfp"),
        (INTERFACE, "interface"),
    ] {
        code.extend([
            W::LocalGet(0),
            W::I32Const(i32::from(mask)),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(RESULT),
            W::LocalGet(SEPARATOR),
            W::Call(concat::word(name, linker)),
            W::Call(append),
            W::LocalSet(RESULT),
            W::Call(space),
            W::LocalSet(SEPARATOR),
            W::End,
        ]);
    }
    code.push(W::LocalGet(RESULT));
    vec![PAYLOAD, PAYLOAD]
}
