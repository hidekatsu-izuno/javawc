use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{BRIDGE, PUBLIC, STATIC, SYNTHETIC};
use crate::wasm::archive_runtime::Import;

use super::{
    Body,
    concat::word,
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    instant,
    link::{Linker, NULL_REF},
};

pub(super) const TIME: u32 = 0;
pub(super) const PENDING: u32 = 1;
pub(super) const EMPTY_PENDING: W<'static> = W::RefNull(wasm_encoder::RefType::EXTERNREF.heap_type);
pub(super) const FIELDS: &[ValType] =
    &[ValType::I64, ValType::Ref(wasm_encoder::RefType::EXTERNREF)];

pub(super) fn commit(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        EMPTY_PENDING,
        W::StructSet {
            struct_type_index: class,
            field_index: PENDING,
        },
    ]);
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Components(u32),
    Utc,
    Component(i32),
    Update(i32),
    Gmt,
    Locale,
    FromText,
    Parse,
    Get,
    Set,
    Compare(bool),
    Before,
    After,
    Equals,
    Hash,
    Clone,
    Display,
    FromInstant,
    ToInstant,
}

impl Method {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        ("<init>", "()V", Self::Init(false)),
        ("<init>", "(J)V", Self::Init(true)),
        ("<init>", "(Ljava/lang/String;)V", Self::FromText),
        ("parse", "(Ljava/lang/String;)J", Self::Parse),
        ("<init>", "(III)V", Self::Components(3)),
        ("<init>", "(IIIII)V", Self::Components(5)),
        ("<init>", "(IIIIII)V", Self::Components(6)),
        ("UTC", "(IIIIII)J", Self::Utc),
        ("toGMTString", "()Ljava/lang/String;", Self::Gmt),
        ("toLocaleString", "()Ljava/lang/String;", Self::Locale),
        ("getYear", "()I", Self::Component(0)),
        ("setYear", "(I)V", Self::Update(0)),
        ("getMonth", "()I", Self::Component(1)),
        ("setMonth", "(I)V", Self::Update(1)),
        ("getDate", "()I", Self::Component(2)),
        ("setDate", "(I)V", Self::Update(2)),
        ("getHours", "()I", Self::Component(3)),
        ("setHours", "(I)V", Self::Update(3)),
        ("getMinutes", "()I", Self::Component(4)),
        ("setMinutes", "(I)V", Self::Update(4)),
        ("getSeconds", "()I", Self::Component(5)),
        ("setSeconds", "(I)V", Self::Update(5)),
        ("getDay", "()I", Self::Component(6)),
        ("getTimezoneOffset", "()I", Self::Component(7)),
        ("getTime", "()J", Self::Get),
        ("setTime", "(J)V", Self::Set),
        ("before", "(Ljava/util/Date;)Z", Self::Before),
        ("after", "(Ljava/util/Date;)Z", Self::After),
        ("compareTo", "(Ljava/util/Date;)I", Self::Compare(false)),
        ("compareTo", "(Ljava/lang/Object;)I", Self::Compare(true)),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        ("hashCode", "()I", Self::Hash),
        ("clone", "()Ljava/lang/Object;", Self::Clone),
        ("toString", "()Ljava/lang/String;", Self::Display),
        (
            "from",
            "(Ljava/time/Instant;)Ljava/util/Date;",
            Self::FromInstant,
        ),
        ("toInstant", "()Ljava/time/Instant;", Self::ToInstant),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find_map(|&(n, d, op)| ((name, descriptor) == (n, d)).then_some(op))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Compare(true) => BRIDGE | SYNTHETIC,
                Self::FromInstant | Self::Parse | Self::Utc => STATIC,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        if matches!(
            self,
            Self::Set | Self::Get | Self::Component(_) | Self::Display | Self::Gmt
        ) {
            commit(class, &mut code);
        }
        match self {
            Self::Components(count) => {
                code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
                code.extend((1..=count).map(W::LocalGet));
                code.extend((count..=6).map(|_| W::I32Const(0)));
                code.extend([
                    W::Call(linker.import(Import::DateCompose)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: TIME,
                    },
                ]);
            }
            Self::Utc => {
                code.extend((0..6).map(W::LocalGet));
                code.extend([W::I32Const(1), W::Call(linker.import(Import::DateCompose))]);
            }
            Self::Component(index) => {
                field(class, TIME, 0, &mut code);
                code.extend([
                    W::I32Const(index),
                    W::Call(linker.import(Import::DateComponent)),
                ]);
            }
            Self::Update(index) => {
                code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
                field(class, TIME, 0, &mut code);
                field(class, PENDING, 0, &mut code);
                code.extend([
                    W::I32Const(index),
                    W::LocalGet(1),
                    W::Call(linker.import(Import::DateUpdate)),
                    W::LocalSet(2),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: TIME,
                    },
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::LocalGet(2),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PENDING,
                    },
                ]);
                locals.push(FIELDS[PENDING as usize]);
            }
            Self::Locale => {
                let format = Builtin::Text(super::text::Class::DateFormat);
                code.extend([
                    W::Call(instant::static_call(
                        class,
                        format,
                        "getDateTimeInstance",
                        "()Ljava/text/DateFormat;",
                        linker,
                    )?),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        format,
                        "format",
                        "(Ljava/util/Date;)Ljava/lang/String;",
                        linker,
                    )?),
                ]);
            }
            Self::FromText => {
                let parse = instant::static_call(
                    class,
                    Builtin::Date,
                    "parse",
                    "(Ljava/lang/String;)J",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::LocalGet(1),
                    W::Call(parse),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: TIME,
                    },
                ]);
            }
            Self::Parse => {
                let invalid = linker.exception(Builtin::IllegalArgumentException);
                code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(invalid));
                code.push(W::End);
                let chars = linker.classes.load("[C")?;
                code.extend(super::standard::text(0, linker.runtime_string(), chars));
                code.extend([
                    W::Call(linker.import(Import::DateParse)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(invalid));
                code.push(W::End);
            }
            Self::Init(_) | Self::Set => {
                code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
                if matches!(self, Self::Init(false)) {
                    code.extend([W::I32Const(0), W::Call(linker.import(Import::SystemTime))]);
                } else {
                    code.push(W::LocalGet(1));
                }
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: TIME,
                });
            }
            Self::Get => field(class, TIME, 0, &mut code),
            Self::Equals | Self::Before | Self::After | Self::Compare(_) => {
                if matches!(self, Self::Equals) {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                } else {
                    if matches!(self, Self::Compare(true)) {
                        code.push(W::LocalGet(1));
                        linker.checked_cast(class, 1, &mut code);
                        code.push(W::Drop);
                    }
                    nonnull(1, linker, &mut code);
                }
                let get = virtual_call(Builtin::Date, "getTime", "()J", linker)?;
                code.extend([W::LocalGet(0), W::Call(get), W::LocalGet(1), W::Call(get)]);
                match self {
                    Self::Equals => code.push(W::I64Eq),
                    Self::Before => code.push(W::I64LtS),
                    Self::After => code.push(W::I64GtS),
                    Self::Compare(_) => {
                        code.extend([
                            W::LocalSet(3),
                            W::LocalSet(2),
                            W::LocalGet(2),
                            W::LocalGet(3),
                            W::I64GtS,
                            W::LocalGet(2),
                            W::LocalGet(3),
                            W::I64LtS,
                            W::I32Sub,
                        ]);
                        locals.extend([ValType::I64; 2]);
                    }
                    _ => unreachable!("date comparison"),
                }
            }
            Self::Hash => {
                let get = virtual_call(Builtin::Date, "getTime", "()J", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(get),
                    W::LocalTee(1),
                    W::LocalGet(1),
                    W::I64Const(32),
                    W::I64ShrU,
                    W::I64Xor,
                    W::I32WrapI64,
                ]);
                locals.push(ValType::I64);
            }
            Self::Clone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
            Self::FromInstant => {
                nonnull(0, linker, &mut code);
                let instant = linker.classes.load_builtin(Builtin::Instant);
                instant::epoch_milli_status(instant, 0, linker, &mut code);
                code.extend([W::LocalSet(1), W::If(BlockType::Empty)]);
                let cause = linker.exception(Builtin::ArithmeticException);
                code.extend(exceptions::new_throwable(
                    cause,
                    W::RefNull(NULL_REF),
                    W::Call(word("long overflow", linker)),
                    false,
                ));
                code.push(W::LocalSet(2));
                let exception = linker.exception(Builtin::IllegalArgumentException);
                let message = word("java.lang.ArithmeticException: long overflow", linker);
                code.extend(exceptions::new_throwable(
                    exception,
                    W::LocalGet(2),
                    W::Call(message),
                    true,
                ));
                code.extend([
                    W::Throw(TAG),
                    W::End,
                    W::LocalGet(1),
                    crate::wasm::bytecode::date::EMPTY_PENDING,
                    W::StructNew(linker.builtin_instance(Builtin::Date)),
                ]);
                locals.extend([ValType::I64, PAYLOAD]);
            }
            Self::ToInstant => {
                let get = virtual_call(Builtin::Date, "getTime", "()J", linker)?;
                let create = instant::static_call(
                    class,
                    Builtin::Instant,
                    "ofEpochMilli",
                    "(J)Ljava/time/Instant;",
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(get), W::Call(create)]);
            }
            Self::Display | Self::Gmt => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
                field(class, TIME, 0, &mut code);
                if matches!(self, Self::Gmt) {
                    code.push(W::Call(linker.import(Import::DateGmt)));
                } else {
                    code.extend([
                        W::I32Const(i32::from(linker.classes.target_release())),
                        W::Call(linker.import(Import::DateDescribe)),
                    ]);
                }
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::StructNew(string),
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
