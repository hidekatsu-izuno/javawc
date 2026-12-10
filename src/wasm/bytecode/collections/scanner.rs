//! A String-backed Scanner with Java line, delimiter, and iterator behavior.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{BRIDGE, PUBLIC, SYNTHETIC},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body,
            concat::word,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{self, Builtin, PAYLOAD},
            instant::static_call,
            link::{Linker, NULL_REF},
            standard,
            text::{self, regular},
        },
    },
};

use super::Class;

const OWNER: Builtin = Builtin::Collections(Class::Scanner);
const PATTERN: Builtin = Builtin::Text(text::Class::RegexPattern);
const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
const SOURCE: u32 = 0;
const INPUT: u32 = 1;
const DELIMITER: u32 = 2;
const POSITION: u32 = 3;
const CLOSED: u32 = 4;
const STRING: &str = "()Ljava/lang/String;";
const COMPILE: &str = "(Ljava/lang/String;)Ljava/util/regex/Pattern;";
const PATTERN_REF: &str = "()Ljava/util/regex/Pattern;";
const USE_PATTERN: &str = "(Ljava/util/regex/Pattern;)Ljava/util/Scanner;";
const USE_STRING: &str = "(Ljava/lang/String;)Ljava/util/Scanner;";
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, EXTERN, PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Scan { line: bool, consume: bool },
    Bridge,
    Delimiter,
    SetDelimiter(bool),
    Reset,
    Close,
    IOException,
    Remove,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Scanner, "<init>", "(Ljava/lang/String;)V") => Self::Init,
        (Class::Scanner, "hasNext" | "hasNextLine", "()Z") =>
            Self::Scan { line: name == "hasNextLine", consume: false },
        (Class::Scanner, "next" | "nextLine", STRING) =>
            Self::Scan { line: name == "nextLine", consume: true },
        (Class::Scanner, "next", "()Ljava/lang/Object;") => Self::Bridge,
        (Class::Scanner, "delimiter", PATTERN_REF) => Self::Delimiter,
        (Class::Scanner, "useDelimiter", USE_PATTERN | USE_STRING) => Self::SetDelimiter(descriptor == USE_STRING),
        (Class::Scanner, "reset", "()Ljava/util/Scanner;") => Self::Reset,
        (Class::Scanner, "close", "()V") => Self::Close,
        (Class::Scanner, "ioException", "()Ljava/io/IOException;") => Self::IOException,
        (Class::Scanner, "remove", "()V") => Self::Remove,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Bridge) {
                BRIDGE | SYNTHETIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init => {
                source_nonnull(linker, &mut code);
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                set_field(class, SOURCE, &mut code, |code| code.push(W::LocalGet(1)));
                set_field(class, INPUT, &mut code, |code| {
                    code.extend(standard::text(1, string, chars));
                    code.push(W::Call(linker.import(Import::ScannerSource)));
                });
                let default = default_delimiter(class, linker)?;
                set_field(class, DELIMITER, &mut code, |code| code.extend(default));
                Vec::new()
            }
            Self::Scan { line, consume } => scan(class, line, consume, linker, &mut code)?,
            Self::Bridge => {
                let next = virtual_call(OWNER, "next", STRING, linker)?;
                code.extend([W::LocalGet(0), W::Call(next)]);
                Vec::new()
            }
            Self::Delimiter => {
                field(class, DELIMITER, 0, &mut code);
                Vec::new()
            }
            Self::SetDelimiter(compile) => {
                let compile = compile
                    .then(|| static_call(class, PATTERN, "compile", COMPILE, linker))
                    .transpose()?;
                set_field(class, DELIMITER, &mut code, |code| {
                    code.push(W::LocalGet(1));
                    code.extend(compile.map(W::Call));
                });
                code.push(W::LocalGet(0));
                Vec::new()
            }
            Self::Reset => {
                let default = default_delimiter(class, linker)?;
                set_field(class, DELIMITER, &mut code, |code| code.extend(default));
                code.push(W::LocalGet(0));
                Vec::new()
            }
            Self::Close => {
                set_field(class, CLOSED, &mut code, |code| code.push(W::I32Const(1)));
                set_field(class, SOURCE, &mut code, |code| {
                    code.push(W::RefNull(NULL_REF))
                });
                set_field(class, INPUT, &mut code, |code| {
                    code.push(W::RefNull(RefType::EXTERNREF.heap_type))
                });
                Vec::new()
            }
            Self::IOException => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::Remove => {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn scan<R: Read + Seek>(
    class: u32,
    line: bool,
    consume: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BEGIN: u32 = 1;
    const END: u32 = 2;
    const AFTER: u32 = 3;
    field(class, CLOSED, 0, code);
    reject(
        Builtin::IllegalStateException,
        "Scanner closed",
        linker,
        code,
    );
    if !line {
        field(class, DELIMITER, 0, code);
        code.push(W::RefIsNull);
        reject(
            Builtin::IllegalArgumentException,
            "Pattern cannot be null",
            linker,
            code,
        );
    }
    field(class, INPUT, 0, code);
    code.push(W::RefAsNonNull);
    if line {
        code.push(W::RefNull(RefType::EXTERNREF.heap_type));
    } else {
        let pattern = linker.classes.load_builtin(PATTERN);
        field(class, DELIMITER, 0, code);
        code.extend([
            cast(pattern),
            W::StructGet {
                struct_type_index: pattern,
                field_index: regular::PROGRAM,
            },
        ]);
    }
    field(class, POSITION, 0, code);
    let legacy = consume && !line && linker.classes.target_release() <= 11;
    code.extend([
        W::I32Const(i32::from(legacy)),
        W::Call(linker.import(Import::ScannerScan)),
        W::LocalSet(AFTER),
        W::LocalSet(END),
        W::LocalSet(BEGIN),
    ]);
    if consume {
        set_field(class, POSITION, code, |code| code.push(W::LocalGet(AFTER)));
        if legacy {
            // Java 8 and 11's token matcher rejects a region ending inside a surrogate pair.
            code.extend([
                W::LocalGet(END),
                W::I32Const(-2),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::InputMismatchException),
            ));
            code.push(W::End);
        }
        code.extend([W::LocalGet(END), W::I32Const(0), W::I32LtS]);
        if line {
            reject(
                Builtin::NoSuchElementException,
                "No line found",
                linker,
                code,
            );
        } else {
            code.push(W::If(BlockType::Empty));
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::NoSuchElementException),
            ));
            code.push(W::End);
        }
        let substring = virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?;
        field(class, SOURCE, 0, code);
        code.extend([W::LocalGet(BEGIN), W::LocalGet(END), W::Call(substring)]);
    } else {
        code.extend([W::LocalGet(END), W::I32Const(0), W::I32GeS]);
    }
    Ok(vec![ValType::I32; 3])
}

fn default_delimiter<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let cached = linker
        .object_constant(PATTERN, "scannerDefaultDelimiter")
        .index;
    let compile = static_call(class, PATTERN, "compile", COMPILE, linker)?;
    Ok(vec![
        W::GlobalGet(cached),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("\\p{javaWhitespace}+", linker)),
        W::Call(compile),
        W::GlobalSet(cached),
        W::End,
        W::GlobalGet(cached),
    ])
}

fn set_field(
    class: u32,
    slot: u32,
    code: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>),
) {
    code.extend([W::LocalGet(0), cast(class)]);
    value(code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}

fn source_nonnull<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let release = linker.classes.target_release();
    if !matches!(release, 17 | 21) {
        nonnull(1, linker, code);
        return;
    }
    let parameter = if release >= 21 { "s" } else { "<parameter1>" };
    code.extend([W::LocalGet(1), W::RefIsNull]);
    reject(
        Builtin::NullPointerException,
        &format!("Cannot invoke \"String.length()\" because \"{parameter}\" is null"),
        linker,
        code,
    );
}

fn reject<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(error),
        W::Call(word(message, linker)),
        code,
    );
    code.push(W::End);
}
