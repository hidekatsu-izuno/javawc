use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, PUBLIC, STATIC, SYNTHETIC},
    wasm::{
        archive_runtime::{Import, uuid as op},
        bytecode::{
            concat,
            documents::{cast, field},
            exceptions::{self, PAYLOAD},
            standard,
        },
    },
};

use super::{Body, Builtin, Class, Linker};

pub(in crate::wasm::bytecode) const MOST: u32 = 0;
pub(in crate::wasm::bytecode) const LEAST: u32 = 1;

const UUID: &str = "()Ljava/util/UUID;";
const LONG: &str = "()J";
const INT: &str = "()I";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Initialize,
    Generate(bool),
    Parse,
    Render,
    Part(u32),
    Version,
    Variant,
    Timestamp,
    ClockSequence,
    Node,
    Hash,
    Equals,
    Compare(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Uuid, "<init>", "(JJ)V") => Self::Initialize,
        (Class::Uuid, "randomUUID", UUID) => Self::Generate(false),
        (Class::Uuid, "nameUUIDFromBytes", "([B)Ljava/util/UUID;") => Self::Generate(true),
        (Class::Uuid, "fromString", "(Ljava/lang/String;)Ljava/util/UUID;") => Self::Parse,
        (Class::Uuid, "toString", "()Ljava/lang/String;") => Self::Render,
        (Class::Uuid, "getMostSignificantBits", LONG) => Self::Part(MOST),
        (Class::Uuid, "getLeastSignificantBits", LONG) => Self::Part(LEAST),
        (Class::Uuid, "version", INT) => Self::Version,
        (Class::Uuid, "variant", INT) => Self::Variant,
        (Class::Uuid, "timestamp", LONG) => Self::Timestamp,
        (Class::Uuid, "clockSequence", INT) => Self::ClockSequence,
        (Class::Uuid, "node", LONG) => Self::Node,
        (Class::Uuid, "hashCode", INT) => Self::Hash,
        (Class::Uuid, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::Uuid, "compareTo", "(Ljava/util/UUID;)I") => Self::Compare(false),
        (Class::Uuid, "compareTo", "(Ljava/lang/Object;)I") => Self::Compare(true),
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Generate(_) | Self::Parse => STATIC,
                Self::Compare(true) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Initialize => {
                for (member, local) in [(MOST, 1), (LEAST, 2)] {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(local),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: member,
                        },
                    ]);
                }
                Vec::new()
            }
            Self::Generate(with_name) => {
                linker.builtin_instance(Builtin::Collections(Class::Uuid));
                let bytes = linker.classes.load("[B")?;
                if with_name {
                    nonnull(0, NullArgument::Name, linker, &mut code);
                    code.extend([W::LocalGet(0), cast(bytes)]);
                } else {
                    code.push(W::RefNull(HeapType::Concrete(bytes)));
                }
                code.extend([
                    W::Call(linker.import(Import::UuidGenerate)),
                    W::StructNew(class),
                ]);
                Vec::new()
            }
            Self::Parse => parse(class, linker, &mut code)?,
            Self::Render => {
                let chars = linker.classes.load("[C")?;
                field(class, MOST, 0, &mut code);
                field(class, LEAST, 0, &mut code);
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::UuidRender)),
                    W::StructNew(linker.runtime_string()),
                ]);
                Vec::new()
            }
            Self::Part(index) => {
                field(class, index, 0, &mut code);
                Vec::new()
            }
            Self::Version => {
                version(class, &mut code);
                Vec::new()
            }
            Self::Variant => {
                field(class, LEAST, 0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::I64Const(0),
                    W::I64GeS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::I64Const(62),
                    W::I64ShrU,
                    W::I64Const(2),
                    W::I64Eq,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(2),
                    W::Else,
                    W::LocalGet(1),
                    W::I64Const(61),
                    W::I64ShrU,
                    W::I32WrapI64,
                    W::End,
                    W::End,
                ]);
                vec![ValType::I64]
            }
            Self::Timestamp | Self::ClockSequence | Self::Node => {
                time_based(class, linker, &mut code);
                if matches!(self, Self::Timestamp) {
                    field(class, MOST, 0, &mut code);
                    code.extend([
                        W::LocalTee(1),
                        W::I64Const(0xfff),
                        W::I64And,
                        W::I64Const(48),
                        W::I64Shl,
                    ]);
                    code.extend([
                        W::LocalGet(1),
                        W::I64Const(16),
                        W::I64ShrU,
                        W::I64Const(0xffff),
                        W::I64And,
                        W::I64Const(32),
                        W::I64Shl,
                        W::I64Or,
                    ]);
                    code.extend([W::LocalGet(1), W::I64Const(32), W::I64ShrU, W::I64Or]);
                    vec![ValType::I64]
                } else {
                    field(class, LEAST, 0, &mut code);
                    if matches!(self, Self::ClockSequence) {
                        code.extend([
                            W::I64Const(48),
                            W::I64ShrU,
                            W::I64Const(0x3fff),
                            W::I64And,
                            W::I32WrapI64,
                        ]);
                    } else {
                        code.extend([W::I64Const(0xffff_ffff_ffff), W::I64And]);
                    }
                    Vec::new()
                }
            }
            Self::Hash => {
                field(class, MOST, 0, &mut code);
                field(class, LEAST, 0, &mut code);
                code.extend([
                    W::I64Xor,
                    W::LocalTee(1),
                    W::I64Const(32),
                    W::I64ShrU,
                    W::LocalGet(1),
                    W::I64Xor,
                    W::I32WrapI64,
                ]);
                vec![ValType::I64]
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for member in [MOST, LEAST] {
                    field(class, member, 0, &mut code);
                    field(class, member, 1, &mut code);
                    code.push(W::I64Eq);
                }
                code.extend([W::I32And, W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
            Self::Compare(bridge) => {
                nonnull(1, NullArgument::Compare, linker, &mut code);
                if bridge {
                    code.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::ClassCastException),
                    ));
                    code.push(W::End);
                }
                field(class, MOST, 0, &mut code);
                field(class, MOST, 1, &mut code);
                code.push(W::I64Eq);
                code.push(W::If(BlockType::Result(ValType::I32)));
                compare_part(class, LEAST, &mut code);
                code.push(W::Else);
                compare_part(class, MOST, &mut code);
                code.push(W::End);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn version(class: u32, code: &mut Vec<W<'static>>) {
    field(class, MOST, 0, code);
    code.extend([
        W::I64Const(12),
        W::I64ShrU,
        W::I32WrapI64,
        W::I32Const(15),
        W::I32And,
    ]);
}

fn compare_part(class: u32, member: u32, code: &mut Vec<W<'static>>) {
    for comparison in [W::I64GtS, W::I64LtS] {
        field(class, member, 0, code);
        field(class, member, 1, code);
        code.push(comparison);
    }
    code.push(W::I32Sub);
}

fn time_based<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    version(class, code);
    code.extend([W::I32Const(1), W::I32Ne, W::If(BlockType::Empty)]);
    let exception = linker.exception(Builtin::UnsupportedOperationException);
    let message = concat::word("Not a time-based UUID", linker);
    exceptions::throw_new_with_message(exception, W::Call(message), code);
    code.push(W::End);
}

fn parse<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    linker.builtin_instance(Builtin::Collections(Class::Uuid));
    let (most, least, status, message) = (1, 2, 3, 4);
    let release = i32::from(linker.classes.target_release());
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    nonnull(0, NullArgument::Parse, linker, code);
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::I32Const(release),
        W::Call(linker.import(Import::UuidParse)),
        W::LocalSet(message),
        W::LocalSet(status),
        W::LocalSet(least),
        W::LocalSet(most),
        W::LocalGet(status),
        W::If(BlockType::Empty),
        W::LocalGet(message),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(message),
        W::LocalGet(status),
        W::I32Const(op::INVALID_NUMBER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NumberFormatException),
        W::LocalGet(message),
        code,
    );
    code.push(W::End);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(message),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(most),
        W::LocalGet(least),
        W::StructNew(class),
    ]);
    Ok(vec![ValType::I64, ValType::I64, ValType::I32, PAYLOAD])
}

enum NullArgument {
    Name,
    Parse,
    Compare,
}

fn nonnull<R: Read + Seek>(
    local: u32,
    argument: NullArgument,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let exception = linker.exception(Builtin::NullPointerException);
    let release = linker.classes.target_release();
    if release <= 11 {
        code.extend(exceptions::throw_new(exception));
    } else {
        let (action, parameter) = match argument {
            NullArgument::Name => ("Cannot read the array length", "input"),
            NullArgument::Parse => (r#"Cannot invoke "String.length()""#, "name"),
            NullArgument::Compare => (r#"Cannot read field "mostSigBits""#, "val"),
        };
        let parameter = if release <= 21 {
            "<parameter1>"
        } else {
            parameter
        };
        let message = concat::word(
            &format!(r#"{action} because "{parameter}" is null"#),
            linker,
        );
        exceptions::throw_new_with_message(exception, W::Call(message), code);
    }
    code.push(W::End);
}
