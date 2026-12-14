//! Synchronous DOM LS backed by the same character buffers and XML codec as JAXP.
use super::super::super::read_stream;
use super::*;
fn fail<R: Read + Seek>(code: i32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        NULL,
        NULL,
        NULL,
        W::I32Const(0),
        NULL,
        W::I32Const(code),
        W::StructNew(l.exception(Builtin::Document(LSException))),
        W::Throw(TAG),
    ]);
}
pub(super) fn emit<R: Read + Seek>(
    action: Action,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    match action {
        Action::Parser => {
            c.extend([W::LocalGet(1), W::I32Const(1), W::I32Ne]);
            guard(9, l, c);
            c.push(W::StructNewDefault(instance(ParserLSImpl, l)));
        }
        Action::Sync => c.push(W::I32Const(0)),
        Action::Parse => {
            const INPUT: u32 = 2;
            const SCRATCH: u32 = 3;
            const BUFFER: u32 = 4;
            const DOC: u32 = 6;
            locals.extend([PAYLOAD, PAYLOAD, EXTERN, ValType::I32, EXTERN]);
            nonnull(1, l, c);
            c.push(W::Block(BlockType::Result(EXTERN)));
            for (name, d, chars) in [
                ("getCharacterStream", "()Ljava/io/Reader;", true),
                ("getByteStream", "()Ljava/io/InputStream;", false),
            ] {
                c.extend([
                    W::LocalGet(1),
                    call(LSInput, name, d, l)?,
                    W::LocalTee(INPUT),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                read_stream(INPUT, SCRATCH, chars, l, c)?;
                c.extend([W::Br(1), W::End]);
            }
            c.extend([
                W::LocalGet(1),
                call(LSInput, "getStringData", STRING, l)?,
                W::LocalTee(INPUT),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            fail(81, l, c);
            c.push(W::End);
            c.extend([
                W::I32Const(1),
                W::Call(l.import(Import::DocumentBuffer)),
                W::LocalTee(BUFFER),
                W::RefAsNonNull,
            ]);
            string_chars(INPUT, false, l, c)?;
            string_chars(INPUT, false, l, c)?;
            c.extend([
                W::ArrayLen,
                W::Call(l.import(Import::DocumentAppend)),
                W::LocalGet(BUFFER),
                W::End,
                W::RefAsNonNull,
                W::I32Const(doc::PARSE_NAMESPACES | doc::PARSE_COALESCE | doc::PARSE_LS),
            ]);
            for method in ["getEncoding", "getSystemId"] {
                c.extend([
                    W::LocalGet(1),
                    call(LSInput, method, STRING, l)?,
                    W::LocalSet(INPUT),
                ]);
                string_chars(INPUT, true, l, c)?;
            }
            c.extend([
                W::Call(l.import(Import::XmlParseInput)),
                W::LocalSet(DOC),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            fail(81, l, c);
            c.extend([W::End, W::LocalGet(DOC)]);
            new_document(l, c)?;
        }
        Action::Serialize | Action::Write => {
            let write = matches!(action, Action::Write);
            let options = if write { 3 } else { 2 };
            let text = options + 1;
            let output = options + 2;
            let target = options + 3;
            locals.extend([EXTERN, PAYLOAD, PAYLOAD, PAYLOAD]);
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                if write { W::I32Const(0) } else { NULL },
                W::Return,
                W::End,
                W::Call(l.import(Import::XmlOptionsNew)),
                W::LocalSet(options),
            ]);
            if write {
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(2),
                    call(LSOutput, "getEncoding", STRING, l)?,
                    W::LocalTee(text),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
            } else {
                c.extend([
                    W::Call(
                        l.string_literal(&"UTF-16".encode_utf16().collect::<Vec<_>>())
                            .1,
                    ),
                    W::LocalSet(text),
                ]);
            }
            c.extend([
                W::LocalGet(options),
                W::RefAsNonNull,
                W::Call(
                    l.string_literal(&"encoding".encode_utf16().collect::<Vec<_>>())
                        .1,
                ),
                W::LocalSet(output),
            ]);
            string_chars(output, false, l, c)?;
            string_chars(text, false, l, c)?;
            c.extend([W::Call(l.import(Import::XmlOptionsSet)), W::Drop]);
            if write {
                c.push(W::End);
            }
            for chars in [true, false] {
                if write {
                    let (name, d) = if chars {
                        ("getCharacterStream", "()Ljava/io/Writer;")
                    } else {
                        ("getByteStream", "()Ljava/io/OutputStream;")
                    };
                    c.extend([
                        W::LocalGet(2),
                        call(LSOutput, name, d, l)?,
                        W::LocalTee(target),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                }
                native(instance(NodeImpl, l), 1, c);
                let array = l.classes.load(if chars { "[C" } else { "[B" })?;
                let mode = doc::WRITE_LS
                    | i32::from(chars)
                    | if l.classes.target_release() == 8 {
                        doc::WRITE_LS_NEWLINE
                    } else {
                        0
                    };
                c.extend([
                    W::LocalGet(options),
                    W::RefAsNonNull,
                    W::I32Const(mode),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Call(l.import(Import::XmlWrite)),
                    W::LocalTee(output),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                fail(82, l, c);
                c.push(W::End);
                if write {
                    c.push(W::LocalGet(target));
                }
                c.extend([W::LocalGet(output), cast(array)]);
                if chars {
                    c.push(W::StructNew(l.runtime_string()));
                }
                if !write {
                    break;
                }
                let (stream, d) = if chars {
                    (
                        Builtin::Writer(crate::wasm::bytecode::writers::Class::Writer),
                        SET_STRING,
                    )
                } else {
                    (Builtin::OutputStream, "([B)V")
                };
                c.extend([
                    W::Call(virtual_call(stream, "write", d, l)?),
                    W::LocalGet(target),
                    W::Call(virtual_call(stream, "flush", "()V", l)?),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ]);
            }
            if write {
                fail(82, l, c);
            }
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
