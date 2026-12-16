//! The guest keeps the resolved paragraph alive through one immutable externref.
use super::super::{arrays::ARRAY_HEAP, documents::nonnull_with};
use super::*;
use crate::wasm::archive_runtime::bidi as op;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Text,
    Array,
    Iterator,
    Line,
    Query(i32),
    Direction(i32),
    BaseLtr,
    Requires,
    Reorder,
    Display,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Bidi, "<init>", "(Ljava/lang/String;I)V") => Self::Text,
        (Bidi, "<init>", "([CI[BIII)V") => Self::Array,
        (Bidi, "<init>", "(Ljava/text/AttributedCharacterIterator;)V") => Self::Iterator,
        (Bidi, "createLineBidi", "(II)Ljava/text/Bidi;") => Self::Line,
        (Bidi, "getLength", "()I") => Self::Query(op::LENGTH),
        (Bidi, "getBaseLevel", "()I") => Self::Query(op::BASE),
        (Bidi, "baseIsLeftToRight", "()Z") => Self::BaseLtr,
        (Bidi, "isMixed", "()Z") => Self::Direction(2),
        (Bidi, "isLeftToRight", "()Z") => Self::Direction(0),
        (Bidi, "isRightToLeft", "()Z") => Self::Direction(1),
        (Bidi, "getRunCount", "()I") => Self::Query(op::RUNS),
        (Bidi, "getLevelAt", "(I)I") => Self::Query(op::LEVEL),
        (Bidi, "getRunStart", "(I)I") => Self::Query(op::RUN_START),
        (Bidi, "getRunLimit", "(I)I") => Self::Query(op::RUN_LIMIT),
        (Bidi, "getRunLevel", "(I)I") => Self::Query(op::RUN_LEVEL),
        (Bidi, "requiresBidi", "([CII)Z") => Self::Requires,
        (Bidi, "reorderVisually", "([BI[Ljava/lang/Object;II)V") => Self::Reorder,
        (Bidi, "toString", STRING) => Self::Display,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let bad = Builtin::IllegalArgumentException;
        let bounds = Builtin::ArrayIndexOutOfBoundsException;
        let chars = linker.classes.load("[C")?;
        let string = linker.runtime_string();
        let mut locals = vec![];
        match self {
            Self::Text | Self::Array | Self::Iterator => {
                nonnull_with(1, bad, linker, code);
                let tmp = match self {
                    Self::Text => {
                        code.extend(standard::text(1, string, chars));
                        code.extend([W::I32Const(0), W::RefNull(ARRAY_HEAP), W::I32Const(0)]);
                        code.extend(standard::text(1, string, chars));
                        code.extend([W::ArrayLen, W::LocalGet(2)]);
                        3
                    }
                    Self::Array => {
                        code.extend([
                            W::LocalGet(1),
                            cast(chars),
                            W::LocalGet(2),
                            W::LocalGet(3),
                            W::RefCastNullable(ARRAY_HEAP),
                            W::LocalGet(4),
                            W::LocalGet(5),
                            W::LocalGet(6),
                        ]);
                        7
                    }
                    _ => {
                        let ci = CharacterIterator.builtin();
                        let begin = virtual_call(ci, "getBeginIndex", "()I", linker)?;
                        let end = virtual_call(ci, "getEndIndex", "()I", linker)?;
                        let set = virtual_call(ci, "setIndex", "(I)C", linker)?;
                        use crate::wasm::bytecode::boxing::Primitive;
                        let attr = virtual_call(
                            AttributedIterator.builtin(),
                            "getAttribute",
                            "(Ljava/text/AttributedCharacterIterator$Attribute;)Ljava/lang/Object;",
                            linker,
                        )?;
                        let direction =
                            linker.object_constant(TextAttribute.builtin(), "RUN_DIRECTION");
                        let embedding =
                            linker.object_constant(TextAttribute.builtin(), "BIDI_EMBEDDING");
                        let bytes = linker.classes.load("[B")?;
                        let boolean = linker
                            .classes
                            .load_builtin(Builtin::Wrapper(Primitive::Boolean));
                        let integer = linker
                            .classes
                            .load_builtin(Builtin::Wrapper(Primitive::Int));
                        // Read by index so U+FFFF remains an ordinary character.
                        locals.extend([
                            ValType::I32,
                            ValType::I32,
                            ValType::I32,
                            PAYLOAD,
                            PAYLOAD,
                            PAYLOAD,
                            ValType::I32,
                        ]);
                        code.extend([
                            W::LocalGet(1),
                            W::Call(begin),
                            W::LocalSet(2),
                            W::LocalGet(1),
                            W::Call(end),
                            W::LocalGet(2),
                            W::I32Sub,
                            W::LocalTee(3),
                            W::ArrayNewDefault(chars),
                            W::LocalSet(5),
                            W::LocalGet(3),
                            W::ArrayNewDefault(bytes),
                            W::LocalSet(6),
                            W::Call(linker.initialize(direction.owner)),
                            W::LocalGet(1),
                            W::LocalGet(2),
                            W::Call(set),
                            W::Drop,
                            W::LocalGet(1),
                            W::GlobalGet(direction.index),
                            W::Call(attr),
                            W::LocalTee(7),
                            W::RefIsNull,
                            W::If(BlockType::Result(ValType::I32)),
                            W::I32Const(-2),
                            W::Else,
                        ]);
                        attribute_value(boolean, linker, code);
                        code.extend([
                            W::End,
                            W::LocalSet(8),
                            W::Block(BlockType::Empty),
                            W::Loop(BlockType::Empty),
                            W::LocalGet(4),
                            W::LocalGet(3),
                            W::I32GeU,
                            W::BrIf(1),
                            W::LocalGet(5),
                            cast(chars),
                            W::LocalGet(4),
                            W::LocalGet(1),
                            W::LocalGet(2),
                            W::LocalGet(4),
                            W::I32Add,
                            W::Call(set),
                            W::ArraySet(chars),
                            W::LocalGet(1),
                            W::GlobalGet(embedding.index),
                            W::Call(attr),
                            W::LocalTee(7),
                            W::RefIsNull,
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::LocalGet(6),
                            cast(bytes),
                            W::LocalGet(4),
                        ]);
                        attribute_value(integer, linker, code);
                        code.extend([
                            W::ArraySet(bytes),
                            W::End,
                            W::LocalGet(4),
                            W::I32Const(1),
                            W::I32Add,
                            W::LocalSet(4),
                            W::Br(0),
                            W::End,
                            W::End,
                            W::LocalGet(1),
                            W::LocalGet(2),
                            W::LocalGet(3),
                            W::I32Add,
                            W::Call(set),
                            W::Drop,
                            W::LocalGet(5),
                            cast(chars),
                            W::I32Const(0),
                            W::LocalGet(6),
                            cast(bytes),
                            W::I32Const(0),
                            W::LocalGet(3),
                            W::LocalGet(8),
                        ]);
                        9
                    }
                };
                locals.push(EXTERN);
                code.extend([
                    W::Call(linker.import(Import::BidiCreate)),
                    W::LocalTee(tmp),
                    W::RefIsNull,
                ]);
                fail_if(bad, linker, code);
                put(class, 0, 0, W::LocalGet(tmp), code);
            }
            Self::Requires | Self::Reorder => {
                nonnull(0, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(ARRAY_HEAP),
                    W::LocalGet(1),
                ]);
                locals.push(ValType::I32);
                if matches!(self, Self::Requires) {
                    code.extend([
                        W::LocalGet(2),
                        W::Call(linker.import(Import::BidiRequires)),
                        W::LocalTee(3),
                        W::I32Const(0),
                        W::I32LtS,
                    ]);
                    fail_if(bad, linker, code);
                    code.push(W::LocalGet(3));
                } else {
                    nonnull(2, linker, code);
                    code.extend([
                        W::LocalGet(2),
                        W::RefCastNonNull(ARRAY_HEAP),
                        W::LocalGet(3),
                        W::LocalGet(4),
                        W::Call(linker.import(Import::BidiReorder)),
                        W::LocalTee(5),
                        W::I32Const(2),
                        W::I32Eq,
                    ]);
                    fail_if(bounds, linker, code);
                    code.push(W::LocalGet(5));
                    fail_if(bad, linker, code);
                }
            }
            _ => {
                read(class, 0, 0, code);
                code.push(W::RefAsNonNull);
                match self {
                    Self::Line => {
                        locals.push(EXTERN);
                        code.extend([
                            W::LocalGet(1),
                            W::LocalGet(2),
                            W::Call(linker.import(Import::BidiLine)),
                            W::LocalTee(3),
                            W::RefIsNull,
                        ]);
                        fail_if(bad, linker, code);
                        code.extend([
                            W::LocalGet(3),
                            W::StructNew(linker.builtin_instance(Bidi.builtin())),
                        ]);
                    }
                    Self::Display => code.extend([
                        W::I32Const(0),
                        W::ArrayNewDefault(chars),
                        W::Call(linker.import(Import::BidiText)),
                        cast(chars),
                        W::StructNew(string),
                    ]),
                    _ => {
                        let op = match self {
                            Self::Query(k) => k,
                            Self::BaseLtr => op::BASE,
                            _ => op::DIRECTION,
                        };
                        let indexed = matches!(
                            op,
                            op::LEVEL | op::RUN_START | op::RUN_LIMIT | op::RUN_LEVEL
                        );
                        code.extend([
                            W::I32Const(op),
                            if indexed {
                                W::LocalGet(1)
                            } else {
                                W::I32Const(0)
                            },
                            W::Call(linker.import(Import::BidiQuery)),
                        ]);
                        if matches!(op, op::RUN_START | op::RUN_LIMIT) {
                            locals.push(ValType::I32);
                            code.extend([W::LocalTee(2), W::I32Const(0), W::I32LtS]);
                            fail_if(bounds, linker, code);
                            code.push(W::LocalGet(2));
                        }
                        match self {
                            Self::Direction(dir) => code.extend([W::I32Const(dir), W::I32Eq]),
                            Self::BaseLtr => code.extend([W::I32Const(1), W::I32And, W::I32Eqz]),
                            _ => {}
                        }
                    }
                }
            }
        }
        Ok(locals)
    }
}
fn fail_if<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(linker.exception(error)));
    code.push(W::End);
}

fn attribute_value<R: Read + Seek>(ty: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(7),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::I32Eqz,
    ]);
    fail_if(Builtin::ClassCastException, l, c);
    read(ty, 7, 0, c);
}
