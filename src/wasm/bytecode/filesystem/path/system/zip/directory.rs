//! The first directory lookup indexes child names. Ordinary file reads use
//! ZipFile.getEntry directly and never allocate this index.
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;

pub(super) const INDEX: u32 = 4;
pub(super) const STREAM: Builtin = Builtin::NioPath(ZipDirectory);
const CHILDREN: &str = "(Ljava/lang/String;)Ljava/util/Set;";
const SET_CLASS: Builtin = Builtin::Collections(collections::Class::LinkedHashSet);
const LIST_CLASS: Builtin = Builtin::Collections(collections::Class::ArrayList);
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const CURSOR: &str = "()Ljava/util/Iterator;";
pub(super) const OPEN_DIR: &str =
    "(Ljava/nio/file/Path;Ljava/nio/file/DirectoryStream$Filter;)Ljava/nio/file/DirectoryStream;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Index,
    Open,
    Close,
    Iterator,
}
impl Operation {
    runtime_methods! {
        [pub(super) fn] class,_name,_descriptor=>Self;
        (ZipSystem,"javawcZipChildren",CHILDREN)=>Self::Index,
        (ZipProvider,"newDirectoryStream",OPEN_DIR)=>Self::Open,
        (ZipDirectory,"iterator",CURSOR)=>Self::Iterator,
        (ZipDirectory,"close","()V")=>Self::Close,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Index => index(l, c),
            Self::Open => open(l, c),
            Self::Close => {
                let ty = l.builtin_instance(STREAM);
                c.extend([
                    W::LocalGet(0),
                    cast(ty),
                    W::RefNull(NULL_REF),
                    W::StructSet {
                        struct_type_index: ty,
                        field_index: 2,
                    },
                ]);
                Ok(vec![])
            }
            Self::Iterator => iterator(l, c),
        }
    }
}

pub(super) fn children<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    let caller = l.classes.load_builtin(FILE);
    virtual_call_from(caller, FILE, "javawcZipChildren", CHILDREN, l)
}

fn index<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    const TABLE: u32 = 2;
    const ENTRIES: u32 = 3;
    const NAME: u32 = 4;
    const DIR: u32 = 5;
    const SET_LOCAL: u32 = 6;
    const CHILD: u32 = 7;
    const START: u32 = 8;
    const END: u32 = 9;
    let fs = l.builtin_instance(FILE);
    let (map, init_map) = constructor(MAP, "()V", l)?;
    let (set, init_set) = constructor(SET_CLASS, "()V", l)?;
    let get = virtual_call(MAP, "get", GET, l)?;
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let enumeration = Builtin::Collections(collections::Class::Enumeration);
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    let empty = concat::word("", l);
    check(0, l, c);
    field(fs, INDEX, 0, c);
    c.extend([
        W::LocalTee(TABLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(map),
        W::LocalTee(TABLE),
        W::Call(init_map),
        W::StructNewDefault(set),
        W::LocalTee(SET_LOCAL),
        W::Call(init_set),
        W::LocalGet(TABLE),
        W::Call(empty),
        W::LocalGet(SET_LOCAL),
        W::Call(put),
        W::Drop,
    ]);
    field(fs, ARCHIVE, 0, c);
    c.extend([
        W::Call(virtual_call(
            ZIP,
            "entries",
            "()Ljava/util/Enumeration;",
            l,
        )?),
        W::LocalSet(ENTRIES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRIES),
        W::Call(virtual_call(enumeration, "hasMoreElements", BOOL, l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ENTRIES),
        W::Call(virtual_call(
            enumeration,
            "nextElement",
            "()Ljava/lang/Object;",
            l,
        )?),
        W::Call(virtual_call(ENTRY, "getName", STRING, l)?),
        W::LocalSet(NAME),
        W::I32Const(0),
        W::LocalSet(START),
        W::Call(empty),
        W::LocalSet(DIR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(NAME),
        W::I32Const(47),
        W::LocalGet(START),
        W::Call(virtual_call(Builtin::String, "indexOf", "(II)I", l)?),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(NAME),
        W::LocalGet(START),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Else,
        W::LocalGet(NAME),
        W::LocalGet(START),
        W::LocalGet(END),
        W::Call(slice),
        W::End,
        W::LocalTee(CHILD),
        W::Call(virtual_call(Builtin::String, "isEmpty", BOOL, l)?),
        W::BrIf(1),
    ]);
    // No entry may make a directory listing resolve outside its parent.
    for component in [".", ".."] {
        c.extend([
            W::LocalGet(CHILD),
            W::Call(concat::word(component, l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ZipReader(zip_reader::Class::Error), l, c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(TABLE),
        W::LocalGet(DIR),
        W::Call(get),
        W::LocalGet(CHILD),
        W::Call(virtual_call(SET_CLASS, "add", ADD, l)?),
        W::Drop,
        W::LocalGet(END),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(NAME),
        W::I32Const(0),
        W::LocalGet(END),
        W::Call(slice),
        W::LocalSet(DIR),
        W::LocalGet(TABLE),
        W::LocalGet(DIR),
        W::Call(get),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(set),
        W::LocalTee(SET_LOCAL),
        W::Call(init_set),
        W::LocalGet(TABLE),
        W::LocalGet(DIR),
        W::LocalGet(SET_LOCAL),
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(END),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(START),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(fs),
        W::LocalGet(TABLE),
        W::StructSet {
            struct_type_index: fs,
            field_index: INDEX,
        },
        W::End,
        W::LocalGet(TABLE),
        W::LocalGet(1),
        W::Call(get),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

fn open<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    nonnull(2, l, c);
    let path = l.builtin_instance(MEMBER);
    c.push(W::LocalGet(1));
    l.type_test(path, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::NioPath(ProviderMismatch), l, c);
    c.push(W::End);
    field(path, MOUNT, 1, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::I32Const(1),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(children(l)?),
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IoException(io::Class::NotDirectory), l, c);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::StructNew(l.builtin_instance(STREAM)),
    ]);
    Ok(vec![PAYLOAD])
}

fn iterator<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    let stream = l.builtin_instance(STREAM);
    let (list, init) = constructor(LIST_CLASS, "()V", l)?;
    field(stream, 2, 0, c);
    c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::IllegalStateException, l, c);
    c.extend([
        W::End,
        W::LocalGet(0),
        cast(stream),
        W::RefNull(NULL_REF),
        W::StructSet {
            struct_type_index: stream,
            field_index: 2,
        },
        W::LocalGet(1),
        W::Call(virtual_call(SET_CLASS, "iterator", CURSOR, l)?),
        W::LocalSet(1),
        W::StructNewDefault(list),
        W::LocalTee(2),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(ITER, "hasNext", BOOL, l)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    field(stream, 1, 0, c);
    field(stream, 0, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::Call(virtual_call(
            PATH,
            "resolve",
            "(Ljava/lang/String;)Ljava/nio/file/Path;",
            l,
        )?),
    ]);
    if l.classes.target_release() == 8 {
        // Java 8 passes absolute names to the filter with a slash on directories.
        let path = l.builtin_instance(MEMBER);
        c.extend([
            W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
            W::LocalSet(3),
            W::LocalGet(3),
            cast(path),
            W::LocalGet(3),
            W::Call(attributes::snapshot_call(l)?),
            W::Call(virtual_call(
                Builtin::NioPath(Class::BasicFile(
                    super::super::super::basic::Kind::Attributes,
                )),
                "isDirectory",
                BOOL,
                l,
            )?),
            W::StructSet {
                struct_type_index: path,
                field_index: DIRECTORY_SUFFIX,
            },
            W::LocalGet(3),
        ]);
    }
    c.extend([
        W::LocalTee(3),
        W::Call(virtual_call(
            Builtin::NioPath(DirectoryFilter),
            "accept",
            ADD,
            l,
        )?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(LIST_CLASS, "add", ADD, l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(LIST_CLASS, "iterator", CURSOR, l)?),
    ]);
    Ok(vec![PAYLOAD; 3])
}
