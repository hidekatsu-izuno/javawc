//! A JSP body either owns a growable character buffer or delegates directly
//! to the Writer passed to pushBody. SIZE tracks the visible JSP capacity.
use super::*;
use crate::wasm::bytecode::documents;
const BUFFER: Builtin = Builtin::Writer(writers::Class::CharArrayWriter);
const TARGET: u32 = ENCLOSING + 1;
const CLOSED: u32 = TARGET + 1;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            writers::init_lock(class, 0, c);
            store(class, ENCLOSING, W::LocalGet(1), c);
            c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
            let buf = l.builtin_instance(BUFFER);
            let init = l
                .construct(
                    class,
                    &MethodRef {
                        class: "java/io/CharArrayWriter".into(),
                        name: "<init>".into(),
                        descriptor: "()V".into(),
                    },
                    buf,
                    buf,
                )?
                .expect("character buffer constructor");
            c.extend([W::StructNewDefault(buf), W::LocalTee(2), W::Call(init)]);
            store(class, SIZE, W::I32Const(512), c);
            c.push(W::End);
            store(class, TARGET, W::LocalGet(2), c);
        }
        "write" => {
            c.extend(get(class, CLOSED, 0));
            c.push(W::If(BlockType::Empty));
            fail("Stream closed", l, c);
            c.push(W::End);
            c.extend(get(class, TARGET, 0));
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(virtual_call(WRITER, "write", RANGE, l)?),
            ]);
            c.extend(get(class, SIZE, 0));
            c.extend([
                W::LocalTee(4),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
            ]);
            c.extend(get(class, TARGET, 0));
            c.extend([
                W::Call(virtual_call(BUFFER, "size", "()I", l)?),
                W::LocalGet(4),
                W::I32GtU,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                cast(class),
                W::LocalGet(4),
                W::LocalGet(3),
                W::LocalGet(4),
                W::LocalGet(3),
                W::LocalGet(4),
                W::I32GtU,
                W::Select,
                W::I32Add,
                set(class, SIZE),
                W::End,
            ]);
            return Ok(vec![ValType::I32]);
        }
        "close" => {
            store(class, CLOSED, W::I32Const(1), c);
            c.extend(get(class, TARGET, 0));
            c.push(W::Call(virtual_call(WRITER, "close", "()V", l)?));
        }
        _ => {
            c.extend(get(class, SIZE, 0));
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            match name {
                "clear" => fail("Cannot clear an unbuffered writer", l, c),
                "getString" | "getReader" => c.push(W::RefNull(NULL_REF)),
                "getRemaining" => c.push(W::I32Const(0)),
                _ => (),
            }
            c.extend([W::Return, W::End]);
            match name {
                "clear" | "clearBuffer" => {
                    c.extend(get(class, TARGET, 0));
                    c.push(W::Call(virtual_call(BUFFER, "reset", "()V", l)?));
                }
                "getRemaining" => {
                    c.extend(get(class, SIZE, 0));
                    c.extend(get(class, TARGET, 0));
                    c.extend([W::Call(virtual_call(BUFFER, "size", "()I", l)?), W::I32Sub]);
                }
                "writeOut" => {
                    c.extend(get(class, TARGET, 0));
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(BUFFER, "writeTo", "(Ljava/io/Writer;)V", l)?),
                    ]);
                }
                "getString" | "getReader" => {
                    let text = virtual_call(BUFFER, "toString", "()Ljava/lang/String;", l)?;
                    if name == "getReader" {
                        let reader =
                            l.builtin_instance(Builtin::Document(documents::Class::StringReader));
                        let init = l
                            .construct(
                                class,
                                &MethodRef {
                                    class: "java/io/StringReader".into(),
                                    name: "<init>".into(),
                                    descriptor: "(Ljava/lang/String;)V".into(),
                                },
                                reader,
                                reader,
                            )?
                            .expect("string reader constructor");
                        c.extend([W::StructNewDefault(reader), W::LocalTee(1)]);
                        c.extend(get(class, TARGET, 0));
                        c.extend([W::Call(text), W::Call(init), W::LocalGet(1)]);
                        return Ok(vec![PAYLOAD]);
                    }
                    c.extend(get(class, TARGET, 0));
                    c.push(W::Call(text));
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(vec![])
}
