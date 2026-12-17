//! Traverse in the guest so the host codec only sees strings. The stream
//! and the actual preference nodes stay under Java control.
use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::documents};

fn collect<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    spi::call(l, "collectXml", "(Ljava/util/ArrayList;Z)V")
}

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::ImportXml => load(class, l, c),
        Method::Export(all) => {
            field(class, REMOVED, 0, c);
            c.push(W::If(BlockType::Empty));
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalStateException),
                W::Call(word("Node has been removed", l)),
                c,
            );
            c.push(W::End);
            nonnull(1, l, c);
            let list = l.builtin_instance(LIST);
            let ctor = l
                .construct(class, &reference(LIST, "()V"), list, list)?
                .expect("ArrayList constructor");
            let objects = l.classes.load("[Ljava/lang/Object;")?;
            let bytes = l.classes.load("[B")?;
            c.extend([
                W::StructNewDefault(list),
                W::LocalTee(2),
                W::Call(ctor),
                W::LocalGet(0),
                W::LocalGet(2),
                W::I32Const(all as i32),
                W::Call(collect(l)?),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
                cast(objects),
            ]);
            field(class, USER, 0, c);
            c.extend([
                W::I32Const(0),
                W::ArrayNewDefault(bytes),
                W::Call(l.import(Import::PreferencesXmlStore)),
                W::LocalTee(3),
                W::I32Const(0),
                W::LocalGet(3),
                cast(bytes),
                W::ArrayLen,
                W::Call(virtual_call(Builtin::OutputStream, "write", "([BII)V", l)?),
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::OutputStream, "flush", "()V", l)?),
            ]);
            Ok(vec![PAYLOAD; 2])
        }
        Method::CollectXml => {
            let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
            let array = l.classes.load("[Ljava/lang/String;")?;
            c.extend([
                W::LocalGet(1),
                W::LocalGet(1),
                W::Call(virtual_call(LIST, "size", "()I", l)?),
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            field(class, NAME, 0, c);
            c.push(W::Else);
            field(class, PATH, 0, c);
            c.extend([W::End, W::Call(add), W::Drop]);
            for children in [false, true] {
                if children {
                    c.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
                }
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        PREFS,
                        if children { "childrenNames" } else { "keys" },
                        KEYS,
                        l,
                    )?),
                    W::LocalSet(3),
                ]);
                if !children {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(3),
                        cast(array),
                        W::ArrayLen,
                        W::Call(static_call(
                            class,
                            Builtin::String,
                            "valueOf",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                        W::Call(add),
                        W::Drop,
                    ]);
                }
                c.extend([
                    W::I32Const(0),
                    W::LocalSet(4),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    cast(array),
                    W::ArrayLen,
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(3),
                    cast(array),
                    W::LocalGet(4),
                    W::ArrayGet(array),
                    W::LocalSet(5),
                ]);
                if children {
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(5),
                        W::Call(virtual_call(PREFS, "node", NODE, l)?),
                        W::LocalGet(1),
                        W::I32Const(1),
                        W::Call(collect(l)?),
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(5),
                        W::Call(add),
                        W::Drop,
                        W::LocalGet(1),
                        W::LocalGet(0),
                        W::LocalGet(5),
                        W::RefNull(NULL_REF),
                        W::Call(virtual_call(PREFS, "get", GET, l)?),
                        W::Call(add),
                        W::Drop,
                    ]);
                }
                c.extend([
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                if children {
                    c.push(W::End);
                }
            }
            for _ in 0..2 {
                c.extend([W::LocalGet(1), W::Call(word("", l)), W::Call(add), W::Drop]);
            }
            Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
        }
        _ => unreachable!(),
    }
}

fn load<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DATA: u32 = 1;
    const FAILURE: u32 = 2;
    const MESSAGE: u32 = 3;
    const STATUS: u32 = 4;
    const INDEX: u32 = 5;
    const CURRENT: u32 = 6;
    const COUNT: u32 = 7;
    const KEY: u32 = 8;
    const VALUE: u32 = 9;
    const DEPTH: u32 = 10;
    let builtin = Builtin::Document(documents::Class::SaxContext);
    let context = l.builtin_instance(builtin);
    let read = l.call(
        context,
        &MethodRef {
            class: builtin.name().into(),
            name: "read".into(),
            descriptor:
                "(Ljavawc/internal/FastSaxContext;Ljava/lang/Object;I)Ljava/lang/Throwable;".into(),
        },
        false,
    )?;
    let bytes = l.classes.load("[B")?;
    let chars = l.classes.load("[C")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let string = l.runtime_string();
    nonnull(0, l, c);
    c.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(0),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(context),
        W::RefFunc(read),
        W::I32Const(4096),
        W::ArrayNewDefault(bytes),
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::I32Const(l.classes.target_release().into()),
        W::Call(l.import(Import::PreferencesXmlLoad)),
        W::LocalSet(STATUS),
        W::LocalSet(MESSAGE),
        W::LocalSet(FAILURE),
        W::LocalSet(DATA),
    ]);
    // Xerces closes the stream. Preserve a failure reported by the read callback.
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::InputStream, "close", "()V", l)?),
        W::RefNull(NULL_REF),
        W::Br(1),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::Drop,
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
        W::LocalGet(MESSAGE),
        W::StructNew(string),
        W::LocalSet(MESSAGE),
        W::LocalGet(STATUS),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Document(documents::Class::UnsupportedEncoding)),
        W::LocalGet(MESSAGE),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(STATUS),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let sax = l.exception(Builtin::Document(documents::Class::SaxParsingError));
    let cause = exceptions::new_throwable(sax, W::RefNull(NULL_REF), W::LocalGet(MESSAGE), true);
    c.extend(cause[..5].iter().cloned());
    c.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(sax),
        W::LocalSet(FAILURE),
        W::End,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::Prefs(InvalidPreferencesFormatException)),
        W::LocalGet(FAILURE),
        W::LocalGet(MESSAGE),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End]);

    // Each counted group is followed by zero or more children and an end marker.
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(DATA),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    for target in [KEY, VALUE] {
        c.extend([
            W::LocalGet(DATA),
            cast(objects),
            W::LocalGet(INDEX),
            W::ArrayGet(objects),
            W::LocalSet(target),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
        ]);
    }
    c.extend([
        W::LocalGet(COUNT),
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(virtual_call(PREFS, "put", PUT, l)?),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(COUNT),
        W::Else,
        W::LocalGet(VALUE),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::If(BlockType::Empty),
        // A name may denote a multi-level path, so parent() need not
        // return the enclosing XML node. Pop its saved receiver instead.
        W::LocalGet(DATA),
        cast(objects),
        W::LocalGet(DEPTH),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(DEPTH),
        W::ArrayGet(objects),
        W::LocalSet(CURRENT),
        W::Else,
        // The consumed prefix always has at least two slots per open node.
        W::LocalGet(DATA),
        cast(objects),
        W::LocalGet(DEPTH),
        W::LocalGet(CURRENT),
        W::ArraySet(objects),
        W::LocalGet(DEPTH),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(DEPTH),
        W::LocalGet(VALUE),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "parseInt",
            "(Ljava/lang/String;)I",
            l,
        )?),
        W::LocalSet(COUNT),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(KEY),
        W::Call(word("user", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(static_call(class, PREFS, "userRoot", ROOT, l)?),
        W::Else,
        W::Call(static_call(class, PREFS, "systemRoot", ROOT, l)?),
        W::End,
        W::Else,
        W::LocalGet(CURRENT),
        W::LocalGet(KEY),
        W::Call(virtual_call(PREFS, "node", NODE, l)?),
        W::End,
        W::LocalSet(CURRENT),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}
