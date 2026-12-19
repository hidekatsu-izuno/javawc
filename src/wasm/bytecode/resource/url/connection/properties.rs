//! URLConnection request properties and read-only header snapshots.
use super::*;
use crate::wasm::bytecode::instant::static_call;
use collections::Class as C;

use crate::wasm::bytecode::Code;
const OBJECTS: &str = "[Ljava/lang/Object;";
const EQUALS: &str = "(Ljava/lang/String;)Z";

// One guest row per write, newest first. MessageHeader.set changes only
// the last matching entry, preserving the spelling of its original key.
fn read(row: u32, array: u32, index: i32, code: &mut Code) {
    code.extend([
        W::LocalGet(row),
        cast(array),
        W::I32Const(index),
        W::ArrayGet(array),
    ]);
}

pub(super) fn request<R: Read + Seek>(
    base: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let get = operation == op::GET_REQUEST_HEADER;
    let row = if get { 2 } else { 3 };
    let array = linker.classes.load(OBJECTS)?;
    if operation != op::ADD_REQUEST_HEADER {
        let equals = virtual_call(Builtin::String, "equalsIgnoreCase", EQUALS, linker)?;
        field(base, REQUEST_HEADERS, 0, code);
        code.extend([
            W::LocalSet(row),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(row),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        read(row, array, 0, code);
        code.extend([W::LocalGet(1), W::Call(equals), W::If(BlockType::Empty)]);
        if get {
            read(row, array, 1, code);
        } else {
            code.extend([
                W::LocalGet(row),
                cast(array),
                W::I32Const(1),
                W::LocalGet(2),
                W::ArraySet(array),
            ]);
        }
        code.extend([W::Return, W::End]);
        read(row, array, 2, code);
        code.extend([W::LocalSet(row), W::Br(0), W::End, W::End]);
    }
    if get {
        code.push(W::RefNull(NULL_REF));
    } else {
        code.extend([W::LocalGet(1), W::LocalGet(2)]);
        field(base, REQUEST_HEADERS, 0, code);
        code.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 3,
            },
            W::LocalSet(row),
        ]);
        store(base, REQUEST_HEADERS, W::LocalGet(row), code);
    }
    Ok(())
}

pub(super) fn record_http<R: Read + Seek>(
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equalsIgnoreCase", EQUALS, linker)?;
    for hidden in ["Authorization", "Proxy-Authorization"] {
        code.extend([
            W::LocalGet(1),
            W::Call(concat::word(hidden, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    let base = linker.classes.load_builtin(Builtin::UrlConnection);
    request(base, operation, linker, code)
}

pub(super) fn snapshot<R: Read + Seek>(
    base: u32,
    request: bool,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<Vec<ValType>> {
    const GROUPS: u32 = 1;
    const RESULT: u32 = 2;
    const NAME: u32 = 3;
    const VALUE: u32 = 4;
    const LIST: u32 = 5;
    const CURSOR: u32 = 6;
    if request {
        disconnected(true, linker, code);
        field(base, REQUEST_HEADERS, 0, code);
        code.push(W::LocalSet(CURSOR));
    }
    let (map, init) = http::new_collection(base, C::LinkedHashMap, linker)?;
    let (list, create) = http::new_collection(base, C::ArrayList, linker)?;
    let put = virtual_call(
        Builtin::Collections(C::Map),
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let get = virtual_call(
        Builtin::Collections(C::Map),
        "get",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let collections = Builtin::Collections(C::Collections);
    let freeze_list = static_call(
        base,
        collections,
        "unmodifiableList",
        "(Ljava/util/List;)Ljava/util/List;",
        linker,
    )?;
    let freeze_map = static_call(
        base,
        collections,
        "unmodifiableMap",
        "(Ljava/util/Map;)Ljava/util/Map;",
        linker,
    )?;
    // Keep the writable lists private while the result holds their views.
    for slot in [GROUPS, RESULT] {
        code.extend([W::StructNewDefault(map), W::LocalTee(slot), W::Call(init)]);
    }
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    if request {
        let array = linker.classes.load(OBJECTS)?;
        code.extend([W::LocalGet(CURSOR), W::RefIsNull, W::BrIf(1)]);
        for (index, slot) in [(0, NAME), (1, VALUE), (2, CURSOR)] {
            read(CURSOR, array, index, code);
            code.push(W::LocalSet(slot));
        }
    } else {
        for (method, slot) in [("getHeaderField", VALUE), ("getHeaderFieldKey", NAME)] {
            let call = virtual_call(
                Builtin::UrlConnection,
                method,
                "(I)Ljava/lang/String;",
                linker,
            )?;
            code.extend([
                W::LocalGet(0),
                W::LocalGet(CURSOR),
                W::Call(call),
                W::LocalSet(slot),
            ]);
            if slot == VALUE {
                code.extend([W::LocalGet(VALUE), W::RefIsNull, W::BrIf(1)]);
            }
        }
        code.extend([
            W::LocalGet(CURSOR),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(CURSOR),
        ]);
    }
    code.extend([
        W::LocalGet(GROUPS),
        W::LocalGet(NAME),
        W::Call(get),
        W::LocalTee(LIST),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(LIST),
        W::Call(create),
        W::LocalGet(GROUPS),
        W::LocalGet(NAME),
        W::LocalGet(LIST),
        W::Call(put),
        W::Drop,
        W::LocalGet(RESULT),
        W::LocalGet(NAME),
        W::LocalGet(LIST),
        W::Call(freeze_list),
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(LIST),
    ]);
    // The linked request rows run backwards. Response indices run forwards.
    if request == (linker.classes.target_release() >= 21) {
        let insert = virtual_call(
            Builtin::Collections(C::List),
            "add",
            "(ILjava/lang/Object;)V",
            linker,
        )?;
        code.extend([W::I32Const(0), W::LocalGet(VALUE), W::Call(insert)]);
    } else {
        let append = virtual_call(
            Builtin::Collections(C::List),
            "add",
            "(Ljava/lang/Object;)Z",
            linker,
        )?;
        code.extend([W::LocalGet(VALUE), W::Call(append), W::Drop]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
        W::Call(freeze_map),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        if request { PAYLOAD } else { ValType::I32 },
    ])
}
