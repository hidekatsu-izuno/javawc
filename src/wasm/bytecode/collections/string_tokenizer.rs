use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::archive_runtime::{Import, string_tokenizer as op};

use super::{Body, Builtin, Class, Linker};
use crate::wasm::bytecode::{
    concat,
    documents::{cast, field, virtual_call},
    exceptions::{self, PAYLOAD},
    standard,
};

const SOURCE: u32 = 0;
const CURSOR: u32 = 1;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::Ref(RefType::EXTERNREF)];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New { delimiters: bool, keep: bool },
    HasMore,
    Next,
    ChangeDelimiters,
    Count,
    Enumeration { next: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::StringTokenizer, "<init>", "(Ljava/lang/String;)V") => Self::New { delimiters: false, keep: false },
        (Class::StringTokenizer, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::New { delimiters: true, keep: false },
        (Class::StringTokenizer, "<init>", "(Ljava/lang/String;Ljava/lang/String;Z)V") => Self::New { delimiters: true, keep: true },
        (Class::StringTokenizer, "hasMoreTokens", "()Z") => Self::HasMore,
        (Class::StringTokenizer, "nextToken", "()Ljava/lang/String;") => Self::Next,
        (Class::StringTokenizer, "nextToken", "(Ljava/lang/String;)Ljava/lang/String;") => Self::ChangeDelimiters,
        (Class::StringTokenizer, "countTokens", "()I") => Self::Count,
        (Class::StringTokenizer, "hasMoreElements", "()Z") => Self::Enumeration { next: false },
        (Class::StringTokenizer, "nextElement", "()Ljava/lang/Object;") => Self::Enumeration { next: true },
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let tokenizer = Builtin::Collections(Class::StringTokenizer);
        let locals = match self {
            Self::New { delimiters, keep } => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                nonnull_source(linker, &mut code);
                code.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: SOURCE,
                });
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(standard::text(1, string, chars));
                if delimiters {
                    delimiter_chars(2, string, chars, &mut code);
                } else {
                    code.push(W::Call(concat::word(" \t\n\r\u{c}", linker)));
                    code.extend(standard::backing(string, chars));
                }
                code.extend([
                    if keep { W::LocalGet(3) } else { W::I32Const(0) },
                    W::Call(linker.import(Import::StringTokenizerNew)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: CURSOR,
                    },
                ]);
                Vec::new()
            }
            Self::ChangeDelimiters => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                field(class, CURSOR, 0, &mut code);
                code.push(W::RefAsNonNull);
                delimiter_chars(1, string, chars, &mut code);
                code.extend([
                    W::Call(linker.import(Import::StringTokenizerDelimiters)),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        tokenizer,
                        "nextToken",
                        "()Ljava/lang/String;",
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::Enumeration { next } => {
                let (method, descriptor) = if next {
                    ("nextToken", "()Ljava/lang/String;")
                } else {
                    ("hasMoreTokens", "()Z")
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(tokenizer, method, descriptor, linker)?),
                ]);
                Vec::new()
            }
            Self::HasMore | Self::Count | Self::Next => {
                let operation = match self {
                    Self::HasMore => op::HAS_NEXT,
                    Self::Count => op::COUNT,
                    _ => op::NEXT,
                };
                let range = 1;
                field(class, CURSOR, 0, &mut code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(operation),
                    W::Call(linker.import(Import::StringTokenizerScan)),
                    W::LocalTee(range),
                    W::I64Const(op::NULL_DELIMITERS),
                    W::I64Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NullPointerException),
                ));
                code.push(W::End);
                if matches!(self, Self::Next) {
                    code.extend([
                        W::LocalGet(range),
                        W::I64Const(op::EXHAUSTED),
                        W::I64Eq,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NoSuchElementException),
                    ));
                    code.push(W::End);
                    field(class, SOURCE, 0, &mut code);
                    code.extend([
                        W::LocalGet(range),
                        W::I64Const(32),
                        W::I64ShrU,
                        W::I32WrapI64,
                        W::LocalGet(range),
                        W::I32WrapI64,
                        W::Call(virtual_call(
                            Builtin::String,
                            "substring",
                            "(II)Ljava/lang/String;",
                            linker,
                        )?),
                    ]);
                } else {
                    code.extend([W::LocalGet(range), W::I32WrapI64]);
                }
                vec![ValType::I64]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn delimiter_chars(local: u32, string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    let heap_type = HeapType::Concrete(chars);
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type,
        }))),
        W::RefNull(heap_type),
        W::Else,
    ]);
    code.extend(standard::text(local, string, chars));
    code.push(W::End);
}

fn nonnull_source<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let exception = linker.exception(Builtin::NullPointerException);
    let name = match linker.classes.target_release() {
        8 | 11 => None,
        17 => Some(r#"Cannot invoke "String.length()" because "<parameter1>" is null"#),
        _ => Some(r#"Cannot invoke "String.length()" because "str" is null"#),
    };
    if let Some(message) = name {
        exceptions::throw_new_with_message(exception, W::Call(concat::word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(exception));
    }
    code.push(W::End);
}
