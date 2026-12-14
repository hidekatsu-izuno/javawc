use super::*;

const ADD: &str = "(Ljava/lang/Object;)Z";
const FILES: &str = "[Ljava/lang/String;";
const URIS: &str = "[Ljava/net/URI;";
const HANDLE: ValType = ValType::Ref(RefType::EXTERNREF);

pub(super) fn open<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(static_call(
            class,
            URI,
            "create",
            "(Ljava/lang/String;)Ljava/net/URI;",
            l,
        )?),
        W::Call(virtual_call(URI, "toURL", "()Ljava/net/URL;", l)?),
        W::Call(virtual_call(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
    ]);
    Ok(())
}

pub(super) fn helper<R: Read + Seek>(name: &str, desc: &str, l: &mut Linker<R>) -> Result<u32> {
    let caller = instance(CatalogImpl, l);
    Ok(l.virtual_call(
        caller,
        &crate::java::classfile::MethodRef {
            class: CatalogImpl.name().into(),
            name: name.into(),
            descriptor: desc.into(),
        },
        false,
    )?
    .0)
}

fn query<R: Read + Seek>(
    handle: W<'static>,
    op: W<'static>,
    input: Option<u32>,
    aux: Option<u32>,
    result: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = l.runtime_string();
    let chars = l.classes.load("[C")?;
    c.extend([handle, W::RefAsNonNull, op]);
    for local in [input, aux] {
        if let Some(i) = local {
            c.extend([
                W::LocalGet(i),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("", l)),
                W::Else,
                W::LocalGet(i),
                W::End,
            ]);
        } else {
            c.push(W::Call(word("", l)));
        }
        c.extend(standard::backing(string, chars));
    }
    c.extend([
        W::Call(l.import(Import::CatalogQuery)),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(result),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = instance(CatalogImpl, l);
    let features = instance(Features, l);
    let mut locals = vec![];
    match op {
        Method::FromFeatures => {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::Catalog(Manager),
                    "catalog",
                    CATALOG,
                    l,
                )?),
                W::Call(static_call(
                    class,
                    Builtin::Catalog(Manager),
                    "catalogResolver",
                    RESOLVER,
                    l,
                )?),
            ]);
        }
        Method::FromCatalog(explicit) => {
            nonnull(0, l, c);
            c.push(W::LocalGet(0));
            if explicit {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Catalog(Action), "toString", GET, l)?),
                ]);
            } else {
                field(ty, 1, 0, c);
            }
            c.push(W::StructNew(instance(ResolverImpl, l)));
        }
        Method::ValidateFiles => {
            let strings = l.classes.load(FILES)?;
            locals.push(ValType::I32);
            c.extend([
                W::LocalGet(0),
                cast(strings),
                W::ArrayLen,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(INVALID, l, c);
            c.extend([
                W::End,
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(1),
                W::LocalGet(0),
                cast(strings),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(0),
                cast(strings),
                W::LocalGet(1),
                W::ArrayGet(strings),
                W::Call(static_call(
                    class,
                    URI,
                    "create",
                    "(Ljava/lang/String;)Ljava/net/URI;",
                    l,
                )?),
                W::Call(virtual_call(URI, "isAbsolute", "()Z", l)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(INVALID, l, c);
            c.push(W::End);
            increment(1, c);
        }
        Method::Catalog => {
            let uris = l.classes.load(URIS)?;
            let strings = l.classes.load(FILES)?;
            let load = static_call(ty, Builtin::Catalog(CatalogImpl), "load", LOAD, l)?;
            // Convert the explicit URIs, or use the semicolon-separated FILES
            // feature only when the caller provided no explicit catalog list.
            const FILE_LIST: u32 = 2;
            const INDEX: u32 = 3;
            const ITEM: u32 = 4;
            const ROOT: u32 = 5;
            locals.extend([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
            nonnull(0, l, c);
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                cast(uris),
                W::ArrayLen,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            field(features, 0, 0, c);
            c.extend([
                W::LocalTee(ITEM),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word("", l)),
                W::LocalGet(0),
                W::Call(load),
                W::Return,
                W::End,
                W::LocalGet(ITEM),
                W::Call(word(";", l)),
                W::Call(virtual_call(
                    Builtin::String,
                    "split",
                    "(Ljava/lang/String;)[Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(FILE_LIST),
                W::Else,
                W::LocalGet(1),
                cast(uris),
                W::ArrayLen,
                W::ArrayNewDefault(strings),
                W::LocalSet(FILE_LIST),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(INDEX),
                W::LocalGet(1),
                cast(uris),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(1),
                cast(uris),
                W::LocalGet(INDEX),
                W::ArrayGet(uris),
                W::LocalSet(ITEM),
            ]);
            nonnull(ITEM, l, c);
            c.extend([
                W::LocalGet(FILE_LIST),
                cast(strings),
                W::LocalGet(INDEX),
                W::LocalGet(ITEM),
                W::Call(virtual_call(URI, "toString", GET, l)?),
                W::ArraySet(strings),
            ]);
            increment(INDEX, c);
            c.extend([
                W::End,
                W::LocalGet(FILE_LIST),
                W::Call(static_call(
                    class,
                    Builtin::Catalog(Manager),
                    "validateFiles",
                    "([Ljava/lang/String;)V",
                    l,
                )?),
                W::LocalGet(FILE_LIST),
                cast(strings),
                W::I32Const(0),
                W::ArrayGet(strings),
                W::LocalGet(0),
                W::Call(load),
                W::LocalSet(ROOT),
                W::I32Const(1),
                W::LocalSet(INDEX),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(INDEX),
                W::LocalGet(FILE_LIST),
                cast(strings),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
            ]);
            field(ty, 2, ROOT, c);
            c.extend([
                W::LocalGet(FILE_LIST),
                cast(strings),
                W::LocalGet(INDEX),
                W::ArrayGet(strings),
                W::LocalGet(0),
                W::Call(load),
                W::Call(virtual_call(LIST, "add", ADD, l)?),
                W::Drop,
            ]);
            increment(INDEX, c);
            field(features, 2, 0, c);
            c.extend([
                W::Call(word("false", l)),
                W::Call(l.string_equals()),
                W::If(BlockType::Empty),
                W::LocalGet(ROOT),
                W::Call(helper("expand", EXPAND, l)?),
                W::Drop,
                W::End,
                W::LocalGet(ROOT),
            ]);
        }
        Method::Load => {
            const INPUT: u32 = 2;
            const BYTES: u32 = 3;
            const HOST: u32 = 4;
            const RESULT: u32 = 5;
            const LIST_LOCAL: u32 = 6;
            locals.extend([PAYLOAD, PAYLOAD, HANDLE, PAYLOAD, PAYLOAD]);
            let bytes = l.classes.load("[B")?;
            let chars = l.classes.load("[C")?;
            let string = l.runtime_string();
            c.extend([
                W::LocalGet(0),
                W::Call(word("", l)),
                W::Call(l.string_equals()),
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::ArrayNewDefault(bytes),
                W::LocalSet(BYTES),
                W::Else,
            ]);
            c.push(W::Block(BlockType::Empty));
            exceptions::open_catch(c);
            c.push(W::LocalGet(0));
            open(class, l, c)?;
            c.extend([
                W::LocalTee(INPUT),
                W::Call(virtual_call(
                    Builtin::InputStream,
                    "readAllBytes",
                    "()[B",
                    l,
                )?),
                W::LocalSet(BYTES),
                W::LocalGet(INPUT),
                W::Call(virtual_call(Builtin::InputStream, "close", "()V", l)?),
                W::Br(2),
            ]);
            exceptions::close_catch(c);
            // The catalog specification ignores absent files. A present
            // catalog whose XML cannot be parsed is still a CatalogException.
            c.extend([
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                    l.exception(Builtin::FileNotFoundException),
                )),
                W::If(BlockType::Empty),
                W::Call(word("", l)),
                W::LocalSet(0),
                W::I32Const(0),
                W::ArrayNewDefault(bytes),
                W::LocalSet(BYTES),
                W::Else,
            ]);
            fail(l, c);
            c.push(W::End);
            c.extend([W::End, W::End, W::LocalGet(BYTES), cast(bytes)]);
            c.extend(standard::text(0, string, chars));
            field(features, 1, 1, c);
            c.extend([
                W::Call(word("public", l)),
                W::Call(l.string_equals()),
                W::Call(l.import(Import::CatalogOpen)),
                W::LocalTee(HOST),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            fail(l, c);
            c.push(W::End);
            let (list, init) = collections::constructor(
                class,
                Builtin::Collections(collections::Class::ArrayList),
                "()V",
                l,
            )?;
            c.extend([
                W::StructNewDefault(list),
                W::LocalTee(LIST_LOCAL),
                W::Call(init),
                W::LocalGet(HOST),
            ]);
            query(W::LocalGet(HOST), W::I32Const(6), None, None, RESULT, l, c)?;
            c.extend([
                W::LocalTee(RESULT),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            field(features, 3, 1, c);
            c.extend([
                W::Else,
                W::LocalGet(RESULT),
                W::End,
                W::LocalGet(LIST_LOCAL),
                W::LocalGet(1),
                W::LocalGet(0),
                W::I32Const(0),
                W::StructNew(ty),
            ]);
        }
        Method::Match(mode) => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
            c.extend([
                W::LocalGet(0),
                W::I32Const(mode),
                W::LocalGet(1),
                W::RefNull(NULL_REF),
                W::I32Const(0),
                W::Call(helper("lookup", LOOKUP, l)?),
            ]);
        }
        Method::Catalogs => {
            c.extend([
                W::LocalGet(0),
                W::Call(helper("expand", EXPAND, l)?),
                W::Call(virtual_call(
                    LIST,
                    "stream",
                    "()Ljava/util/stream/Stream;",
                    l,
                )?),
            ]);
        }
        Method::Expand => {
            locals.extend([ValType::I32, PAYLOAD, PAYLOAD]);
            field(ty, 5, 0, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(2),
                W::LocalGet(0),
                cast(ty),
            ]);
            query(
                W::StructGet {
                    struct_type_index: ty,
                    field_index: 0,
                },
                W::I32Const(7),
                Some(2),
                None,
                3,
                l,
                c,
            )?;
            c.extend([W::LocalTee(2), W::RefIsNull, W::BrIf(1)]);
            field(ty, 2, 0, c);
            c.push(W::LocalGet(2));
            field(ty, 3, 0, c);
            c.extend([
                W::Call(static_call(
                    ty,
                    Builtin::Catalog(CatalogImpl),
                    "load",
                    LOAD,
                    l,
                )?),
                W::Call(virtual_call(LIST, "add", ADD, l)?),
                W::Drop,
            ]);
            increment(1, c);
            store(ty, 0, 5, W::I32Const(1), c);
            c.push(W::End);
            field(ty, 2, 0, c);
        }
        Method::Lookup => {
            locals.extend([PAYLOAD, PAYLOAD, ValType::I32]);
            // Bound traversal of cyclic nextCatalog chains.
            c.extend([
                W::LocalGet(4),
                W::I32Const(64),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            fail(l, c);
            c.extend([W::End, W::LocalGet(0), cast(ty)]);
            query(
                W::StructGet {
                    struct_type_index: ty,
                    field_index: 0,
                },
                W::LocalGet(1),
                Some(2),
                Some(3),
                5,
                l,
                c,
            )?;
            c.extend([
                W::LocalTee(5),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(5),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::I32Const(10),
                W::I32Add,
                W::LocalSet(7),
                W::LocalGet(0),
                cast(ty),
            ]);
            // Delegates are not members of catalogs(). Follow the longest
            // matching delegate only when no local rule resolved the ID.
            query(
                W::StructGet {
                    struct_type_index: ty,
                    field_index: 0,
                },
                W::LocalGet(7),
                Some(2),
                Some(3),
                5,
                l,
                c,
            )?;
            c.extend([
                W::LocalTee(5),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(5),
            ]);
            field(ty, 3, 0, c);
            c.extend([
                W::Call(static_call(
                    ty,
                    Builtin::Catalog(CatalogImpl),
                    "load",
                    LOAD,
                    l,
                )?),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::LocalGet(4),
                W::I32Const(1),
                W::I32Add,
                W::Call(helper("lookup", LOOKUP, l)?),
                W::LocalTee(5),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(5),
                W::Return,
                W::End,
                W::End,
                // Only resolver lookups search nextCatalog entries.
                W::LocalGet(1),
                W::I32Const(3),
                W::I32GeU,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(7),
                W::LocalGet(0),
                W::Call(helper("expand", EXPAND, l)?),
                W::LocalSet(6),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(7),
                W::LocalGet(6),
                W::Call(virtual_call(LIST, "size", "()I", l)?),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(6),
                W::LocalGet(7),
                W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::LocalGet(4),
                W::I32Const(1),
                W::I32Add,
                W::Call(helper("lookup", LOOKUP, l)?),
                W::LocalTee(5),
                W::RefIsNull,
                W::I32Eqz,
                W::BrIf(1),
            ]);
            increment(7, c);
            c.extend([W::End, W::LocalGet(5)]);
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

fn increment(index: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
