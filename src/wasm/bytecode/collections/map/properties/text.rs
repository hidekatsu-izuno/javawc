//! Properties text input and output over Java streams and readers.

use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{self, nonnull},
        monitor,
        writers::Class as WriterClass,
    },
};
use wasm_encoder::RefType;

const WRITER: Builtin = Builtin::Writer(WriterClass::Writer);
const BUFFERED: Builtin = Builtin::Writer(WriterClass::BufferedWriter);
const BYTE_WRITER: Builtin = Builtin::Writer(WriterClass::OutputStreamWriter);
const WRITE: &str = "(Ljava/lang/String;)V";
const STORE_STREAM: &str = "(Ljava/io/OutputStream;Ljava/lang/String;)V";

pub(super) fn load<R: Read + Seek>(
    class: u32,
    characters: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUFFER: u32 = 2;
    const STATE: u32 = 3;
    const PAIRS: u32 = 4;
    const COUNT: u32 = 5;
    const ERROR: u32 = 6;
    const INDEX: u32 = 7;
    const CAPACITY: i32 = 8192;
    let (stream, array_name, signature) = if characters {
        (
            Builtin::Document(documents::Class::CharacterReader),
            "[C",
            "([C)I",
        )
    } else {
        (Builtin::InputStream, "[B", "([B)I")
    };
    let read_input = virtual_call(stream, "read", signature, linker)?;
    let put = virtual_method(class, Hashtable, "put", PAIR, linker)?;
    let buffer = linker.classes.load(array_name)?;
    let chars = linker.classes.load("[C")?;
    let object_array = linker.classes.load("[Ljava/lang/Object;")?;
    let string = linker.runtime_string();
    let empty = concat::word("", linker);
    nonnull(1, linker, code);
    code.extend([
        W::I32Const(CAPACITY),
        W::ArrayNewDefault(buffer),
        W::LocalSet(BUFFER),
        W::Loop(BlockType::Empty),
        W::LocalGet(STATE),
        W::LocalGet(BUFFER),
        cast(buffer),
        W::LocalGet(1),
        W::LocalGet(BUFFER),
        W::Call(read_input),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(empty),
        cast(string),
        W::I32Const(0),
        W::ArrayNewDefault(object_array),
        W::I32Const(i32::from(characters)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::PropertyLoadChunk)),
        W::LocalSet(ERROR),
        W::LocalSet(PAIRS),
        W::LocalSet(STATE),
    ]);
    apply_pairs(object_array, PAIRS, INDEX, put, code);
    code.extend([W::LocalGet(ERROR), W::If(BlockType::Empty)]);
    let message = concat::word("Malformed \\uxxxx encoding.", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(message),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(0),
        W::I32GtS,
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn apply_pairs(object_array: u32, pairs: u32, index: u32, put: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
    ]);
    receiver(object_array, pairs, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1), W::LocalGet(0)]);
    receiver(object_array, pairs, code);
    code.extend([W::LocalGet(index), W::ArrayGet(object_array)]);
    receiver(object_array, pairs, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(object_array),
        W::Call(put),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

// Only emitted for an exact, newly constructed Properties receiver, before
// its first escape. No other thread can observe the receiver monitor.
pub(in crate::wasm::bytecode) fn prepared_load<R: Read + Seek>(
    data: Vec<u8>,
    linker: &mut Linker<R>,
) -> Result<(crate::wasm::bytecode::Signature, Body)> {
    let class = linker
        .classes
        .load_builtin(Builtin::Collections(Properties));
    let put = virtual_method(class, Hashtable, "put", PAIR, linker)?;
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let string = linker.runtime_string();
    let len = i32::try_from(data.len())?;
    let segment = linker.passive_data(data);
    let mut code = vec![
        W::I32Const(0),
        W::I32Const(len),
        W::ArrayNewData {
            array_type_index: bytes,
            array_data_index: segment,
        },
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(concat::word("", linker)),
        cast(string),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(linker.import(Import::PackedBundleEntries)),
        W::LocalSet(1),
    ];
    apply_pairs(array, 1, 2, put, &mut code);
    code.push(W::End);
    Ok((
        crate::wasm::bytecode::Signature {
            params: vec![crate::wasm::bytecode::Value::Ref(class)],
            result: None,
        },
        Body::new([PAYLOAD, ValType::I32], code),
    ))
}

pub(super) fn save<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let store = virtual_method(class, Properties, "store", STORE_STREAM, linker)?;
    let io = linker.exception(Builtin::IOException);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(store),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(3),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn store<R: Read + Seek>(
    class: u32,
    characters: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 3;
    const COMMENT: u32 = 4;
    const ENTRIES: u32 = 5;
    const CURSOR: u32 = 6;
    const LIST: u32 = 7;
    const PAIR_REF: u32 = 8;
    const SORT: u32 = 9;
    const ERROR: u32 = 10;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let write = virtual_call(WRITER, "write", WRITE, linker)?;
    let (wrapper, init) = constructor(class, BUFFERED, "(Ljava/io/Writer;)V", linker)?;
    nonnull(1, linker, code);
    if characters {
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(wrapper)),
            W::If(BlockType::Empty),
        ]);
        code.extend([W::LocalGet(1), W::LocalSet(TARGET), W::Else]);
    }
    code.extend([W::StructNewDefault(wrapper), W::LocalTee(TARGET)]);
    if characters {
        code.push(W::LocalGet(1));
    } else {
        let (bytes, init) = constructor(
            class,
            BYTE_WRITER,
            "(Ljava/io/OutputStream;Ljava/lang/String;)V",
            linker,
        )?;
        let encoding = concat::word("ISO-8859-1", linker);
        code.extend([
            W::StructNewDefault(bytes),
            W::LocalTee(COMMENT),
            W::LocalGet(1),
            W::Call(encoding),
            W::Call(init),
            W::LocalGet(COMMENT),
        ]);
    }
    code.push(W::Call(init));
    if characters {
        code.push(W::End);
    }

    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    comment_to(TARGET, 2, string, chars, write, linker, code);
    code.push(W::End);
    date_comment(class, TARGET, COMMENT, string, chars, write, linker, code)?;

    let enter = linker.monitor(monitor::Operation::Enter);
    let exit = linker.monitor(monitor::Operation::Exit);
    code.extend([W::LocalGet(0), W::Call(enter), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_method(
            class, Properties, "entrySet", SET_VIEW, linker,
        )?),
        W::LocalSet(ENTRIES),
    ]);
    if linker.classes.target_release() >= 21 {
        let wrapper = linker
            .classes
            .load_builtin(Builtin::Collections(SynchronizedSet));
        let native = linker
            .classes
            .load_builtin(Builtin::Collections(PropertiesEntries));
        code.extend([
            W::LocalGet(ENTRIES),
            W::RefTestNonNull(HeapType::Concrete(wrapper)),
            W::If(BlockType::Empty),
        ]);
        read(wrapper, 0, ENTRIES, code);
        code.extend([
            W::RefTestNonNull(HeapType::Concrete(native)),
            W::LocalSet(SORT),
            W::End,
        ]);
    }
    let (list, init) = constructor(class, Builtin::Collections(ArrayList), "()V", linker)?;
    let add = virtual_method(class, ArrayList, "add", HAS, linker)?;
    let iterator = virtual_method(class, Set, "iterator", ITERATOR, linker)?;
    let has_next = virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_method(class, Iterator, "next", NEXT, linker)?;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(LIST),
        W::Call(init),
        W::LocalGet(ENTRIES),
        W::Call(iterator),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(next),
        W::LocalSet(PAIR_REF),
    ]);
    for getter in ["getKey", "getValue"] {
        code.extend([
            W::LocalGet(PAIR_REF),
            W::Call(virtual_method(class, MapEntry, getter, NEXT, linker)?),
            W::LocalSet(COMMENT),
        ]);
        nonnull(COMMENT, linker, code);
        code.extend([
            W::LocalGet(COMMENT),
            W::RefTestNonNull(HeapType::Concrete(string)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.extend([
            W::End,
            W::LocalGet(LIST),
            W::LocalGet(COMMENT),
            W::Call(add),
            W::Drop,
        ]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TARGET),
        W::LocalGet(LIST),
        W::Call(virtual_method(
            class,
            ArrayList,
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?),
        cast(array),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalGet(SORT),
        W::I32Const(i32::from(!characters)),
        W::Call(linker.import(Import::PropertyStoreText)),
        cast(chars),
        W::StructNew(string),
        W::Call(write),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(ERROR),
        W::LocalGet(0),
        W::Call(exit),
        W::LocalGet(ERROR),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        W::Call(exit),
        W::LocalGet(TARGET),
        W::Call(virtual_call(WRITER, "flush", "()V", linker)?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn comment_to<R: Read + Seek>(
    writer: u32,
    value: u32,
    string: u32,
    chars: u32,
    write: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(writer));
    read(string, 0, value, code);
    code.extend([
        cast(chars),
        W::Call(linker.import(Import::PropertyStoreComment)),
        cast(chars),
        W::StructNew(string),
        W::Call(write),
    ]);
}

fn date_comment<R: Read + Seek>(
    class: u32,
    writer: u32,
    local: u32,
    string: u32,
    chars: u32,
    write: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Empty));
    if linker.classes.target_release() >= 21 {
        let prop = linker.call(
            class,
            &MethodRef {
                class: Builtin::System.name().into(),
                name: "getProperty".into(),
                descriptor: "(Ljava/lang/String;)Ljava/lang/String;".into(),
            },
            false,
        )?;
        code.extend([
            W::Call(concat::word("java.properties.date", linker)),
            W::Call(prop),
            W::LocalTee(local),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(local),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        comment_to(writer, local, string, chars, write, linker, code);
        code.extend([W::Br(2), W::End, W::End]);
    }
    let (date, init) = constructor(class, Builtin::Date, "()V", linker)?;
    code.extend([
        W::StructNewDefault(date),
        W::LocalTee(local),
        W::Call(init),
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::Date,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(local),
    ]);
    comment_to(writer, local, string, chars, write, linker, code);
    code.push(W::End);
    Ok(())
}
