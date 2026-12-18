//! Build the package-to-module index only when /packages is actually used.
//! Take names from the same visible JRT entries as /modules, never from
//! installed JDKs or the list of all classes known to the compiler.
use super::*;
pub(super) const QUERY_PACKAGES: &str = "(Ljava/lang/String;)Ljava/util/Set;";
const SET_TYPE: Builtin = Builtin::Collections(collections::Class::LinkedHashSet);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)Z";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

fn call<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    let caller = l.classes.load_builtin(SYSTEM);
    crate::wasm::bytecode::documents::virtual_call_from(
        caller,
        SYSTEM,
        "javawcJrtPackages",
        QUERY_PACKAGES,
        l,
    )
}

pub(super) fn index<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP_LOCAL: u32 = 2;
    const ALL: u32 = 3;
    const MODULE: u32 = 4;
    const PACKAGE: u32 = 5;
    const MODULES: u32 = 6;
    const PREFIX: u32 = 7;
    const ADDRESS: u32 = 8;
    const LOW: u32 = 9;
    const START: u32 = 14;
    const END: u32 = 15;
    let fs = l.builtin_instance(SYSTEM);
    let (map, init_map) = constructor(MAP, "()V", l)?;
    let (set, init_set) = constructor(SET_TYPE, "()V", l)?;
    let get = virtual_call(MAP, "get", GET, l)?;
    let put = virtual_call(MAP, "put", PUT, l)?;
    let add = virtual_call(SET_TYPE, "add", ADD, l)?;
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    field(fs, 2, 0, c);
    c.extend([
        W::LocalTee(MAP_LOCAL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(map),
        W::LocalTee(MAP_LOCAL),
        W::Call(init_map),
        W::StructNewDefault(set),
        W::LocalTee(ALL),
        W::Call(init_set),
        W::LocalGet(MAP_LOCAL),
        W::Call(concat::word("", l)),
        W::LocalGet(ALL),
        W::Call(put),
        W::Drop,
        W::Call(concat::word("jrt:/", l)),
        W::LocalSet(PREFIX),
    ]);
    let table = l.resource_table()?;
    table.jrt_prefix(PREFIX, LOW, l, c)?;
    c.extend([
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    table.jrt_next(LOW, c);
    c.extend([
        W::LocalTee(ADDRESS),
        W::LocalGet(PREFIX),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ADDRESS),
        W::I32Const(47),
        W::I32Const(5),
        W::Call(virtual_call(Builtin::String, "indexOf", "(II)I", l)?),
        W::LocalSet(START),
        W::LocalGet(ADDRESS),
        W::I32Const(47),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::LocalTee(END),
        W::LocalGet(START),
        W::I32LeS,
        W::BrIf(0),
        W::LocalGet(ADDRESS),
        W::I32Const(5),
        W::LocalGet(START),
        W::Call(slice),
        W::LocalSet(MODULE),
        W::LocalGet(ADDRESS),
        W::LocalGet(START),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(END),
        W::Call(slice),
        W::I32Const(47),
        W::I32Const(46),
        W::Call(virtual_call(
            Builtin::String,
            "replace",
            "(CC)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(PACKAGE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(MAP_LOCAL),
        W::LocalGet(PACKAGE),
        W::Call(get),
        W::LocalTee(MODULES),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(set),
        W::LocalTee(MODULES),
        W::Call(init_set),
        W::LocalGet(MAP_LOCAL),
        W::LocalGet(PACKAGE),
        W::LocalGet(MODULES),
        W::Call(put),
        W::Drop,
        W::LocalGet(ALL),
        W::LocalGet(PACKAGE),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(MODULES),
        W::LocalGet(MODULE),
        W::Call(add),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PACKAGE),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(PACKAGE),
        W::I32Const(0),
        W::LocalGet(END),
        W::Call(slice),
        W::LocalSet(PACKAGE),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(fs),
        W::LocalGet(MAP_LOCAL),
        W::StructSet {
            struct_type_index: fs,
            field_index: 2,
        },
        W::End,
        W::LocalGet(MAP_LOCAL),
        W::LocalGet(1),
        W::Call(get),
    ]);
    let mut locals = vec![PAYLOAD; 7];
    locals.extend([I; 7]);
    Ok(locals)
}

// The surrounding lookup block ends at the dispatch for check/read/list.
// Exact package directories return their set of module names. A module link
// redirects only if that module contributed to this specific package.
pub(super) fn resolve<R: Read + Seek>(
    op: Operation,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const FIRST: u32 = 10;
    const SECOND: u32 = 11;
    const MODULES: u32 = 14;
    const MODULE: u32 = 15;
    let path = l.builtin_instance(PATH_TYPE);
    let substring = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    let slash = virtual_call(Builtin::String, "indexOf", "(II)I", l)?;
    c.extend([
        W::LocalGet(NAME),
        W::Call(concat::word("/packages/", l)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    field(path, MOUNT, 1, c);
    c.extend([
        W::LocalGet(NAME),
        W::I32Const(47),
        W::I32Const(10),
        W::Call(slash),
        W::LocalTee(FIRST),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(NAME),
        W::I32Const(10),
        W::Call(substring),
        W::Else,
        W::LocalGet(NAME),
        W::I32Const(10),
        W::LocalGet(FIRST),
        W::Call(slice),
        W::End,
        W::Call(call(l)?),
        W::LocalTee(MODULES),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    channel::path_error(false, NAME, TEMP, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(FIRST),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    if matches!(op, Operation::List) {
        ret(MODULES, l, c);
    }
    c.extend([
        W::Br(2),
        W::End,
        W::LocalGet(NAME),
        W::I32Const(47),
        W::LocalGet(FIRST),
        W::I32Const(1),
        W::I32Add,
        W::Call(slash),
        W::LocalTee(SECOND),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(NAME),
        W::LocalGet(FIRST),
        W::I32Const(1),
        W::I32Add,
        W::Call(substring),
        W::Else,
        W::LocalGet(NAME),
        W::LocalGet(FIRST),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(SECOND),
        W::Call(slice),
        W::End,
        W::LocalSet(MODULE),
        W::LocalGet(MODULES),
        W::LocalGet(MODULE),
        W::Call(virtual_call(SET_TYPE, "contains", ADD, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    channel::path_error(false, NAME, TEMP, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(SECOND),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    if matches!(op, Operation::Link) {
        field(path, MOUNT, 1, c);
        c.extend([
            W::Call(concat::word("/modules", l)),
            W::LocalGet(MODULE),
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[Ljava/lang/String;")?,
                array_size: 1,
            },
            W::Call(virtual_call(
                Builtin::NioPath(FileSystem),
                "getPath",
                PATH_FACTORY,
                l,
            )?),
            W::Return,
        ]);
    } else if matches!(op, Operation::Query) {
        c.extend([
            W::LocalGet(3),
            cast(l.classes.load(basic::LINK_OPTIONS)?),
            W::ArrayLen,
            W::If(BlockType::Empty),
            W::I32Const(2),
            W::LocalSet(DIR),
            W::Br(3),
            W::End,
        ]);
    }
    c.extend([
        W::End,
        W::Call(concat::word("/modules", l)),
        W::LocalGet(NAME),
        W::LocalGet(FIRST),
        W::Call(substring),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(NAME),
        W::End,
    ]);
    if matches!(op, Operation::List) {
        c.extend([
            W::LocalGet(NAME),
            W::Call(concat::word("/packages", l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        field(path, MOUNT, 1, c);
        c.extend([
            W::Call(concat::word("", l)),
            W::Call(call(l)?),
            W::LocalSet(MODULES),
        ]);
        ret(MODULES, l, c);
        c.push(W::End);
    }
    Ok(())
}

fn ret<R: Read + Seek>(names: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(names),
        W::StructNew(l.builtin_instance(directory::STREAM)),
        W::Return,
    ]);
}
