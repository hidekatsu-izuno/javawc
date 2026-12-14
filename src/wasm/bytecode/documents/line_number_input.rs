//! Legacy byte line numbering. A lone CR consumes one byte of lookahead.

use super::*;
use crate::wasm::bytecode::{
    concat,
    resource::{StreamMethod, filter::IN},
};

const NEXT: u32 = IN + 1;
const LINE: u32 = NEXT + 1;
const MARK_LINE: u32 = LINE + 1;
const MARK_NEXT: u32 = MARK_LINE + 1;
const INPUT: Builtin = Builtin::InputStream;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Read,
    Range,
    Skip,
    Set,
    Get,
    Available,
    Mark,
    Reset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LineNumberInputStream, "<init>", "(Ljava/io/InputStream;)V") => Self::Init,
        (LineNumberInputStream, "read", "()I") => Self::Read,
        (LineNumberInputStream, "read", "([BII)I") => Self::Range,
        (LineNumberInputStream, "skip", "(J)J") => Self::Skip,
        (LineNumberInputStream, "setLineNumber", "(I)V") => Self::Set,
        (LineNumberInputStream, "getLineNumber", "()I") => Self::Get,
        (LineNumberInputStream, "available", "()I") => Self::Available,
        (LineNumberInputStream, "mark", "(I)V") => Self::Mark,
        (LineNumberInputStream, "reset", "()V") => Self::Reset,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let receiver = [W::LocalGet(0), cast(class)];
        let set = |field_index| W::StructSet {
            struct_type_index: class,
            field_index,
        };
        let mut locals = Vec::new();
        match self {
            Self::Init => {
                code.extend(receiver.clone());
                code.extend([W::LocalGet(1), set(IN)]);
                for slot in [NEXT, MARK_NEXT] {
                    code.extend(receiver.clone());
                    code.extend([W::I32Const(-1), set(slot)]);
                }
            }
            Self::Get => field(class, LINE, 0, &mut code),
            Self::Set => {
                code.extend(receiver);
                code.extend([W::LocalGet(1), set(LINE)]);
            }
            Self::Available => {
                field(class, NEXT, 0, &mut code);
                code.extend([W::I32Const(-1), W::I32Ne]);
                source(class, "available()", linker, &mut code);
                code.extend([
                    W::Call(virtual_call(INPUT, "available", "()I", linker)?),
                    W::I32Const(2),
                    W::I32DivS,
                    W::I32Add,
                ]);
            }
            Self::Mark | Self::Reset => {
                let mark = matches!(self, Self::Mark);
                for (live, saved) in [(LINE, MARK_LINE), (NEXT, MARK_NEXT)] {
                    code.extend(receiver.clone());
                    field(class, if mark { live } else { saved }, 0, &mut code);
                    code.push(set(if mark { saved } else { live }));
                }
                if mark {
                    source(class, "mark(int)", linker, &mut code);
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(INPUT, "mark", "(I)V", linker)?),
                    ]);
                } else {
                    source(class, "reset()", linker, &mut code);
                    code.push(W::Call(virtual_call(INPUT, "reset", "()V", linker)?));
                }
            }
            Self::Skip => return crate::wasm::bytecode::resource::line_number_skip(linker, code),
            Self::Range => {
                if linker.classes.target_release() >= 21 {
                    nonnull(1, linker, &mut code);
                    let bounds = MethodRef {
                        class: Builtin::Objects.name().into(),
                        name: "checkFromIndexSize".into(),
                        descriptor: "(III)I".into(),
                    };
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::LocalGet(1),
                        cast(linker.classes.load("[B")?),
                        W::ArrayLen,
                        W::Call(linker.call(class, &bounds, false)?),
                        W::Drop,
                    ]);
                }
                // InputStream's loop calls the virtual single-byte read and keeps
                // partial results when a later read raises IOException.
                return StreamMethod::ReadRange.emit(INPUT, class, linker, code);
            }
            Self::Read => {
                const BYTE: u32 = 1;
                locals.push(ValType::I32);
                let read = virtual_call(INPUT, "read", "()I", linker)?;
                field(class, NEXT, 0, &mut code);
                code.extend([
                    W::LocalTee(BYTE),
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                source(class, "read()", linker, &mut code);
                code.extend([W::Call(read), W::LocalSet(BYTE), W::Else]);
                code.extend(receiver.clone());
                code.extend([W::I32Const(-1), set(NEXT), W::End]);

                code.extend([
                    W::LocalGet(BYTE),
                    W::I32Const(13),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                source(class, "read()", linker, &mut code);
                code.extend([
                    W::Call(read),
                    W::LocalTee(BYTE),
                    W::I32Const(10),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                code.extend(receiver.clone());
                code.extend([
                    W::LocalGet(BYTE),
                    set(NEXT),
                    W::End,
                    W::Else,
                    W::LocalGet(BYTE),
                    W::I32Const(10),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::LocalGet(BYTE),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                code.extend(receiver);
                field(class, LINE, 0, &mut code);
                code.extend([W::I32Const(1), W::I32Add, set(LINE), W::I32Const(10)]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn source<R: Read + Seek>(
    class: u32,
    method: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() >= 17 {
        field(class, IN, 0, code);
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        let text =
            format!(r#"Cannot invoke "java.io.InputStream.{method}" because "this.in" is null"#);
        let message = concat::word(&text, linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    }
    field(class, IN, 0, code);
}
