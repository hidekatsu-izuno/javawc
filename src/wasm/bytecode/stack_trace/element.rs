use std::io::{Read, Seek};

use crate::wasm::archive_runtime::stack_trace::{SHOW_LOADER, SHOW_VERSION};
use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{
    super::{
        Body, concat,
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
    },
    cast, get, set,
};

const CLASS: u32 = 0;
const METHOD: u32 = 1;
const FILE: u32 = 2;
const LINE: u32 = 3;
const LOADER: u32 = 4;
const MODULE: u32 = 5;
const VERSION: u32 = 6;
const DISPLAY: u32 = 7;
pub(in crate::wasm::bytecode) const ELEMENT_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];

pub(super) fn wire_slot(name: &str) -> Option<u32> {
    Some(match name {
        "declaringClass" => CLASS,
        "methodName" => METHOD,
        "fileName" => FILE,
        "lineNumber" => LINE,
        "classLoaderName" => LOADER,
        "moduleName" => MODULE,
        "moduleVersion" => VERSION,
        _ => return None,
    })
}

const TEXT: &str = "()Ljava/lang/String;";
const SHORT: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)V";
const FULL: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Element {
    Constructor { full: bool },
    Field(u32),
    IsNative,
    ToString,
    Equals,
    HashCode,
}

impl Element {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        ("<init>", SHORT, Self::Constructor { full: false }),
        ("<init>", FULL, Self::Constructor { full: true }),
        ("getClassName", TEXT, Self::Field(CLASS)),
        ("getMethodName", TEXT, Self::Field(METHOD)),
        ("getFileName", TEXT, Self::Field(FILE)),
        ("getLineNumber", "()I", Self::Field(LINE)),
        ("getClassLoaderName", TEXT, Self::Field(LOADER)),
        ("getModuleName", TEXT, Self::Field(MODULE)),
        ("getModuleVersion", TEXT, Self::Field(VERSION)),
        ("isNativeMethod", "()Z", Self::IsNative),
        ("toString", TEXT, Self::ToString),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        ("hashCode", "()I", Self::HashCode),
    ];

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find_map(|&(method, signature, operation)| {
                ((method, signature) == (name, descriptor)).then_some(operation)
            })
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Field(LOADER | MODULE | VERSION) | Self::Constructor { full: true } => 9,
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Constructor { full } => {
                let offset = if full { 4 } else { 1 };
                let null = linker.exception(Builtin::NullPointerException);
                for (local, message) in [
                    (offset, "Declaring class is null"),
                    (offset + 1, "Method name is null"),
                ] {
                    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
                    let message = concat::word(message, linker);
                    code.extend(exceptions::new_throwable(
                        null,
                        W::RefNull(NULL_REF),
                        W::Call(message),
                        false,
                    ));
                    code.extend([W::Throw(exceptions::TAG), W::End]);
                }
                for field in CLASS..=LINE {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(offset + field),
                        set(class, field),
                    ]);
                }
                if full {
                    for (local, field) in [(1, LOADER), (2, MODULE), (3, VERSION)] {
                        code.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(local),
                            set(class, field),
                        ]);
                    }
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::I32Const(SHOW_LOADER | SHOW_VERSION),
                        set(class, DISPLAY),
                    ]);
                }
            }
            Self::Field(field) => code.extend(get(class, field, 0)),
            Self::IsNative => {
                code.extend(get(class, LINE, 0));
                code.extend([W::I32Const(-2), W::I32Eq]);
            }
            Self::ToString => {
                format_element(class, linker, &mut code)?;
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Equals => {
                equals(class, linker, &mut code);
                locals.push(PAYLOAD);
            }
            Self::HashCode => {
                hash_code(class, linker, &mut code)?;
                locals.push(PAYLOAD);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn format_element<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const PREFIX: u32 = 1;
    const LOCATION: u32 = 2;
    const LINE_NUMBER: u32 = 3;
    let empty = concat::word("", linker);
    let slash = concat::word("/", linker);
    let colon = concat::word(":", linker);
    let concat2 = linker.concatenate_strings(2);
    let concat3 = linker.concatenate_strings(3);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([W::Call(empty), W::LocalSet(PREFIX)]);
    code.extend(get(class, DISPLAY, 0));
    code.extend([W::I32Const(SHOW_LOADER), W::I32And, W::If(BlockType::Empty)]);
    nonempty(class, LOADER, string, chars, code);
    code.push(W::If(BlockType::Empty));
    code.extend(get(class, LOADER, 0));
    code.extend([
        W::Call(slash),
        W::Call(concat2),
        W::LocalSet(PREFIX),
        W::End,
    ]);
    code.push(W::End);
    // Captured platform frames display the module but omit its version.
    // The full StackTraceElement constructor prints both when supplied.
    nonempty(class, MODULE, string, chars, code);
    code.push(W::If(BlockType::Empty));
    code.push(W::LocalGet(PREFIX));
    code.extend(get(class, MODULE, 0));
    code.extend([W::Call(concat2), W::LocalSet(PREFIX)]);
    code.extend(get(class, DISPLAY, 0));
    code.extend([W::I32Const(SHOW_VERSION), W::I32And]);
    nonempty(class, VERSION, string, chars, code);
    code.extend([W::I32Const(0), W::I32Ne, W::I32And]);
    code.push(W::If(BlockType::Empty));
    code.extend([W::LocalGet(PREFIX), W::Call(concat::word("@", linker))]);
    code.extend(get(class, VERSION, 0));
    code.extend([W::Call(concat3), W::LocalSet(PREFIX), W::End]);
    code.extend([
        W::LocalGet(PREFIX),
        W::Call(slash),
        W::Call(concat2),
        W::LocalSet(PREFIX),
    ]);
    code.push(W::Else);
    code.extend([
        W::LocalGet(PREFIX),
        W::Call(empty),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(PREFIX),
        W::Call(slash),
        W::Call(concat2),
        W::LocalSet(PREFIX),
    ]);
    code.extend([W::End, W::End]);

    code.extend(get(class, LINE, 0));
    code.extend([
        W::LocalTee(LINE_NUMBER),
        W::I32Const(-2),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.push(W::Call(concat::word("Native Method", linker)));
    code.push(W::Else);
    code.extend(get(class, FILE, 0));
    code.extend([
        W::LocalTee(LOCATION),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.push(W::Call(concat::word("Unknown Source", linker)));
    code.push(W::Else);
    code.extend([
        W::LocalGet(LINE_NUMBER),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend([W::LocalGet(LOCATION), W::Else]);
    code.extend([
        W::LocalGet(LOCATION),
        W::Call(colon),
        W::LocalGet(LINE_NUMBER),
        W::I64ExtendI32S,
        W::Call(linker.integral_chars()),
        cast(chars),
        W::StructNew(string),
        W::Call(concat3),
        W::End,
        W::End,
        W::End,
        W::LocalSet(LOCATION),
    ]);
    code.push(W::LocalGet(PREFIX));
    code.extend(get(class, CLASS, 0));
    code.push(W::Call(concat::word(".", linker)));
    code.extend(get(class, METHOD, 0));
    code.extend([
        W::Call(concat::word("(", linker)),
        W::LocalGet(LOCATION),
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(7)),
    ]);
    Ok(())
}

fn nonempty(class: u32, field: u32, string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, field, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    code.extend(get(class, field, 0));
    code.extend(super::super::standard::backing(string, chars));
    code.extend([W::ArrayLen, W::End]);
}

fn equals<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::I32Const(0), W::Return, W::End]);
    code.extend(get(class, LINE, 0));
    code.extend(get(class, LINE, 1));
    code.extend([
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let equals = linker.string_equals();
    for field in [CLASS, METHOD, FILE, LOADER, MODULE, VERSION] {
        code.extend(get(class, field, 0));
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
        ]);
        code.extend(get(class, field, 1));
        code.extend([W::RefIsNull, W::Else, W::LocalGet(2)]);
        code.extend(get(class, field, 1));
        code.extend([
            W::Call(equals),
            W::End,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::I32Const(1));
}

fn hash_code<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let hash = linker
        .virtual_call(
            string,
            &crate::java::classfile::MethodRef {
                class: Builtin::String.name().into(),
                name: "hashCode".into(),
                descriptor: "()I".into(),
            },
            false,
        )?
        .0;
    code.extend(get(class, CLASS, 0));
    code.push(W::Call(hash));
    let rest: &[u32] = if linker.classes.target_release() < 9 {
        &[METHOD, FILE]
    } else {
        &[METHOD, LOADER, MODULE, VERSION, FILE]
    };
    for &field in rest {
        code.extend([W::I32Const(31), W::I32Mul]);
        code.extend(get(class, field, 0));
        code.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(1),
            W::Call(hash),
            W::End,
            W::I32Add,
        ]);
    }
    code.extend([W::I32Const(31), W::I32Mul]);
    code.extend(get(class, LINE, 0));
    code.push(W::I32Add);
    Ok(())
}
