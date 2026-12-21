//! Resolution variants retain caller order.
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, field, virtual_call_from},
    link::NULL_REF,
    streams,
};
const IMAGE: Builtin = Builtin::Desktop(Image);
pub(super) const DIM: &str = "(Ljava/awt/image/ImageObserver;)I";
pub(super) const PROPERTY: &str =
    "(Ljava/lang/String;Ljava/awt/image/ImageObserver;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Property,
    Names,
    Constructor,
    AbstractBase,
    Delegate(&'static str, &'static str, u32),
    Graphics,
    Init(bool),
    Base,
    Select,
    Variants,
}

fn reject<R: Read + Seek>(
    error: Builtin,
    msg: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(linker.exception(error), literal(msg, linker), code);
    code.push(W::End);
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::AbstractBase => PROTECTED | ABSTRACT,
            Self::Base | Self::Constructor => PROTECTED,
            Self::Init(_) => PUBLIC | crate::java::classfile::VARARGS,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Names => attached::names(class, linker, code)?,
            Self::Property => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::NullPointerException,
                    "null property name is not allowed",
                    linker,
                    code,
                );
                attached::property(class, linker, code)?;
                let image = linker.classes.load_builtin(IMAGE);
                code.extend([
                    W::Call(linker.initialize(image)),
                    W::GlobalGet(linker.object_constant(IMAGE, "UndefinedProperty").index),
                ]);
            }
            Self::Constructor => {}
            Self::AbstractBase => code.push(W::Unreachable),
            Self::Graphics => exceptions::throw_new_with_message(
                linker.exception(Builtin::UnsupportedOperationException),
                literal(
                    "getGraphics() not supported on Multi-Resolution Images",
                    linker,
                ),
                code,
            ),
            Self::Delegate(name, desc, count) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call_from(
                        class,
                        Builtin::Desktop(AbstractMultiResolutionImage),
                        "getBaseImage",
                        "()Ljava/awt/Image;",
                        linker,
                    )?),
                ]);
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_call(IMAGE, name, desc, linker)?));
            }
            Self::Variants => {
                field(class, 1, 0, code);
                code.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Streams(streams::Class::Arrays),
                        "asList",
                        "([Ljava/lang/Object;)Ljava/util/List;",
                        linker,
                    )?),
                    W::Call(static_call(
                        class,
                        Builtin::Collections(collections::Class::Collections),
                        "unmodifiableList",
                        "(Ljava/util/List;)Ljava/util/List;",
                        linker,
                    )?),
                ]);
            }
            Self::Base => {
                let images = linker.classes.load("[Ljava/awt/Image;")?;
                field(class, 1, 0, code);
                code.push(cast(images));
                field(class, 0, 0, code);
                code.push(W::ArrayGet(images));
            }
            Self::Init(indexed) => return construct(class, indexed, linker, code),
            Self::Select => return select(class, linker, code),
        }
        Ok(vec![])
    }
}

fn construct<R: Read + Seek>(
    class: u32,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/awt/Image;")?;
    let input = 1 + u32::from(indexed);
    let len = input + 1;
    let copy = input + 2;
    let cursor = input + 3;
    let invalid = "Null or zero-length array is passed";
    code.extend([W::LocalGet(input), W::RefIsNull]);
    reject(Builtin::IllegalArgumentException, invalid, linker, code);
    code.extend([
        W::LocalGet(input),
        cast(array),
        W::ArrayLen,
        W::LocalTee(len),
        W::I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, invalid, linker, code);
    if indexed {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(len),
            W::I32GeU,
            W::If(BlockType::Empty),
            literal("Invalid base image index: ", linker),
            W::LocalGet(1),
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                linker,
            )?),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(copy),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IndexOutOfBoundsException),
            W::LocalGet(copy),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(len),
        W::ArrayNewDefault(array),
        W::LocalTee(copy),
        cast(array),
        W::I32Const(0),
        W::LocalGet(input),
        cast(array),
        W::I32Const(0),
        W::LocalGet(len),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::Loop(BlockType::Empty),
        W::LocalGet(copy),
        cast(array),
        W::LocalGet(cursor),
        W::ArrayGet(array),
        W::RefIsNull,
    ]);
    reject(
        Builtin::NullPointerException,
        "Resolution variant can't be null",
        linker,
        code,
    );
    code.extend([
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(cursor),
        W::LocalGet(len),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(0),
        cast(class),
        if indexed {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::StructSet {
            struct_type_index: class,
            field_index: 0,
        },
        W::LocalGet(0),
        cast(class),
        W::LocalGet(copy),
        W::StructSet {
            struct_type_index: class,
            field_index: 1,
        },
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}

fn select<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/awt/Image;")?;
    const CURSOR: u32 = 3;
    const CURRENT: u32 = 4;
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(D)Ljava/lang/String;",
        linker,
    )?;
    for (finite, suffix) in [(false, ") cannot be <= 0"), (true, ") is not finite")] {
        for arg in 1..=2 {
            code.push(W::LocalGet(arg));
            if finite {
                code.extend([W::F64Abs, W::F64Const(f64::MAX.into()), W::F64Le, W::I32Eqz]);
            } else {
                code.extend([W::F64Const(0.0.into()), W::F64Le]);
            }
        }
        code.extend([
            W::I32Or,
            W::If(BlockType::Empty),
            literal("Width (", linker),
            W::LocalGet(1),
            W::Call(number),
            literal(") or height (", linker),
            W::LocalGet(2),
            W::Call(number),
            literal(suffix, linker),
            W::Call(linker.concatenate_strings(5)),
            W::LocalSet(CURRENT),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(CURRENT),
            code,
        );
        code.push(W::End);
    }
    code.push(W::Loop(BlockType::Empty));
    field(class, 1, 0, code);
    code.extend([
        cast(array),
        W::LocalGet(CURSOR),
        W::ArrayGet(array),
        W::LocalSet(CURRENT),
    ]);
    for (arg, name) in [(1, "getWidth"), (2, "getHeight")] {
        code.extend([
            W::LocalGet(arg),
            W::LocalGet(CURRENT),
            W::RefNull(NULL_REF),
            W::Call(virtual_call(IMAGE, name, DIM, linker)?),
            W::F64ConvertI32S,
            W::F64Le,
            W::If(BlockType::Empty),
        ]);
    }
    code.extend([
        W::LocalGet(CURRENT),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(CURSOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(CURSOR),
    ]);
    field(class, 1, 0, code);
    code.extend([
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(CURRENT),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}
