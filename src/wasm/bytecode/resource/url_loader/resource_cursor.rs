//! A resource enumeration retains at most one prefetched match.

use super::*;

pub(super) const CURSOR: Builtin = Builtin::UrlLoaderResources;
const OWNER: u32 = 0;
const NAME: u32 = 1;
const NEXT: u32 = 2;
const PENDING: u32 = 3;
const CANDIDATES: u32 = 4;
const PREFIX: u32 = 5;
const SEEN: u32 = 6;
const EXHAUSTED: u32 = 7;
const PEEK: &str = "()Ljava/net/URL;";

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Peek,
    Has,
    Take,
}

impl Method {
    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Some(match (name, descriptor) {
            ("peek", PEEK) => Self::Peek,
            ("hasMoreElements", "()Z") => Self::Has,
            ("nextElement", "()Ljava/lang/Object;") => Self::Take,
            _ => return None,
        })
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Peek => peek(class, linker, code),
            Self::Has => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(peek_method(linker)?),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
                Ok(Vec::new())
            }
            Self::Take => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(peek_method(linker)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                store(class, PENDING, W::RefNull(NULL_REF), code);
                code.push(W::LocalGet(1));
                Ok(vec![PAYLOAD])
            }
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    loader: u32,
    many: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    if many {
        let list = linker.builtin_instance(LIST);
        let ctor = constructor(loader, LIST, "()V", list, linker)?;
        code.extend([
            W::StructNewDefault(list),
            W::LocalTee(2),
            W::Call(ctor),
            W::LocalGet(2),
        ]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    let cursor = linker.builtin_instance(CURSOR);
    code.extend([W::I32Const(0), W::StructNew(cursor)]);
    if !many {
        code.push(W::Call(peek_method(linker)?));
    }
    Ok(if many { vec![PAYLOAD] } else { Vec::new() })
}

fn peek_method<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(CURSOR, "peek", PEEK, linker)
}

fn peek<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LOADER_LOCAL: u32 = 1;
    const CANDIDATE: u32 = 2;
    const ENTRIES: u32 = 3;
    const URLS_LOCAL: u32 = 4;
    const INDEX: u32 = 5;
    const BASE_ADDRESS: u32 = 6;
    const NAME_LOCAL: u32 = 7;

    let array = linker.classes.load(URLS)?;
    let loader = linker.classes.load_builtin(LOADER);
    let address = virtual_call(Builtin::Url, "toExternalForm", STRING, linker)?;
    let starts_with = virtual_call(
        Builtin::String,
        "startsWith",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    field(class, PENDING, 0, code);
    code.extend([
        W::LocalTee(CANDIDATE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CANDIDATE),
        W::Return,
        W::End,
    ]);
    field(class, OWNER, 0, code);
    code.push(W::LocalSet(LOADER_LOCAL));
    field(loader, CLOSED, LOADER_LOCAL, code);
    field(class, EXHAUSTED, 0, code);
    code.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);

    field(class, CANDIDATES, 0, code);
    code.extend([
        W::LocalTee(ENTRIES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRIES),
        W::Call(virtual_call(ENUMERATION, "hasMoreElements", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ENTRIES),
        W::Call(virtual_call(
            ENUMERATION,
            "nextElement",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(CANDIDATE),
        W::Call(address),
    ]);
    field(class, PREFIX, 0, code);
    code.extend([W::Call(starts_with), W::If(BlockType::Empty)]);
    field(class, SEEN, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    publish(class, CANDIDATE, INDEX, linker, code)?;
    code.push(W::End);
    field(class, SEEN, 0, code);
    code.extend([
        W::LocalGet(CANDIDATE),
        W::Call(virtual_call(
            LIST,
            "contains",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, SEEN, 0, code);
    code.extend([
        W::LocalGet(CANDIDATE),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?),
        W::Drop,
    ]);
    publish(class, CANDIDATE, INDEX, linker, code)?;
    code.extend([W::End, W::End, W::Br(0), W::End, W::End, W::End]);

    field(loader, URL_PATH, LOADER_LOCAL, code);
    code.push(W::LocalSet(URLS_LOCAL));
    field(class, NEXT, 0, code);
    code.extend([
        W::LocalTee(INDEX),
        W::LocalGet(URLS_LOCAL),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: NEXT,
        },
        W::LocalGet(URLS_LOCAL),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(CANDIDATE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(CANDIDATE),
        W::Call(address),
        W::LocalSet(BASE_ADDRESS),
    ]);
    field(class, NAME, 0, code);
    code.push(W::LocalSet(NAME_LOCAL));
    nonnull(NAME_LOCAL, linker, code);

    // The resource index uses decoded entry names. Parse only the loader
    // URL, so a literal percent escape in the requested name stays intact.
    // Match the archive separately since equivalent URLs can escape the
    // directory differently from the canonical addresses in the index.
    let ends_with = virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(BASE_ADDRESS),
        W::Call(concat::word("jar:", linker)),
        W::Call(starts_with),
        W::LocalGet(BASE_ADDRESS),
        W::Call(concat::word("/", linker)),
        W::Call(ends_with),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(BASE_ADDRESS),
    ]);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::JarUrlParts)),
        W::LocalSet(CANDIDATE), // decoded directory, null at the archive root
        W::Drop,                // archive path
        W::Drop,                // protocol
        W::LocalTee(BASE_ADDRESS),
        W::RefIsNull,
        W::BrIf(1), // malformed URL, try the next class path entry
        W::LocalGet(CANDIDATE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CANDIDATE),
        cast(chars),
        W::StructNew(string),
        W::LocalGet(NAME_LOCAL),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(NAME_LOCAL),
        W::End,
        W::Call(concat::word("jar:", linker)),
        W::LocalGet(BASE_ADDRESS),
        cast(chars),
        W::StructNew(string),
        W::Call(concat::word("!/", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::Else,
    ]);
    archive_prefix(BASE_ADDRESS, linker, code);
    code.extend([
        W::End,
        W::StructSet {
            struct_type_index: class,
            field_index: PREFIX,
        },
    ]);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(NAME_LOCAL),
        W::RefNull(NULL_REF),
        W::I32Const(i32::from(APPLICATION)),
        W::I32Const(0),
        W::Call(linker.resources(Lookup::All)),
        W::StructSet {
            struct_type_index: class,
            field_index: CANDIDATES,
        },
        W::Br(0),
        W::End,
        W::End,
    ]);
    store(class, EXHAUSTED, W::I32Const(1), code);
    code.push(W::RefNull(NULL_REF));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn publish<R: Read + Seek>(
    class: u32,
    candidate: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    super::super::url::mark_zip_resource(candidate, scratch, linker, code)?;
    store(class, PENDING, W::LocalGet(candidate), code);
    code.extend([W::LocalGet(candidate), W::Return]);
    Ok(())
}
