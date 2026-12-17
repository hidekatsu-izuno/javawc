//! DOM context state and immutable JSR 105 value objects. Guest references
//! stay in GC fields. Only the signature engine's ID registry uses externref.
use super::*;
use crate::wasm::bytecode::{http, instant::static_call};

pub(super) const BASE_URI: u32 = 3;
pub(super) const DEREF: u32 = 4;
pub(super) const NAMESPACES: u32 = 5;
pub(super) const PROPERTIES: u32 = 6;
pub(super) const OBJECTS: u32 = 7;
pub(super) const ELEMENTS: u32 = 8;

const MAP: Builtin = Builtin::Collections(Collection::Map);
const LISTS: Builtin = Builtin::Collections(Collection::Collections);
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn uri_error<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (_, init) = collections::constructor(
        class,
        Builtin::Exception,
        "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(init),
    ]);
    nonnull(3, linker, code);
    set_field(
        class,
        exceptions::THROWABLE_FIELDS.len() as u32,
        [W::LocalGet(3)],
        code,
    );
    Ok(vec![])
}

pub(super) fn check_uri<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(static_call(
            class,
            Builtin::Http(http::Class::Uri),
            "create",
            "(Ljava/lang/String;)Ljava/net/URI;",
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

fn map<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(
        class,
        Builtin::Collections(Collection::HashMap),
        "()V",
        linker,
    )?;
    field(class, slot, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    set_field(class, slot, [W::StructNewDefault(ty)], code);
    field(class, slot, 0, code);
    code.extend([W::Call(init), W::End]);
    field(class, slot, 0, code);
    Ok(())
}

pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    slot: u32,
    put: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if slot != OBJECTS {
        nonnull(1, linker, code);
    }
    map(class, slot, linker, code)?;
    code.push(W::LocalGet(1));
    if put {
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(MAP, "put", PUT, linker)?),
        ]);
    } else {
        code.push(W::Call(virtual_call(MAP, "get", GET, linker)?));
        if slot == NAMESPACES {
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(2),
                W::Else,
                W::LocalGet(1),
                W::End,
            ]);
        }
    }
    Ok(vec![])
}

pub(super) fn id_iterator<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    map(class, ELEMENTS, linker, code)?;
    code.extend([
        W::Call(static_call(
            class,
            LISTS,
            "unmodifiableMap",
            "(Ljava/util/Map;)Ljava/util/Map;",
            linker,
        )?),
        W::Call(virtual_call(MAP, "entrySet", "()Ljava/util/Set;", linker)?),
        W::Call(virtual_call(
            Builtin::Collections(Collection::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
    ]);
    Ok(vec![])
}

pub(super) fn register_element<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    map(class, ELEMENTS, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Document(documents::Class::Element),
            "getAttributeNS",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "put", PUT, linker)?),
        W::Drop,
    ]);
    Ok(())
}

pub(super) fn signature_prefix<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        literal("http://www.w3.org/2000/09/xmldsig#", linker),
    ]);
    field(base, PREFIX, 1, code);
    code.push(W::Call(virtual_call(
        Builtin::Crypto(XmlDomContext),
        "getNamespacePrefix",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?));
    Ok(())
}

pub(super) fn structure<R: Read + Seek>(
    class: u32,
    kind: Class,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (element, local) = match kind {
        XmlManifestImpl => (XmlReference, if named { 3 } else { 2 }),
        XmlPropertiesImpl => (XmlProperty, 3),
        XmlPropertyImpl => {
            nonnull(2, linker, code);
            (XmlStructure, 4)
        }
        XmlObjectImpl => (XmlStructure, 5),
        _ => unreachable!(),
    };
    // Snapshot before validation so later mutations of the source list cannot
    // change the elements the caller sees through the read-only view.
    let (list, init) = collections::constructor(
        class,
        Builtin::Collections(Collection::ArrayList),
        "(Ljava/util/Collection;)V",
        linker,
    )?;
    if kind == XmlObjectImpl {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(static_call(class, LISTS, "emptyList", GET_LIST, linker)?),
            W::Else,
        ]);
    } else {
        nonnull(1, linker, code);
    }
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(local),
        W::LocalGet(1),
        W::Call(init),
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::Collections(Collection::List),
            "size",
            "()I",
            linker,
        )?),
        W::LocalSet(local + 1),
    ]);
    if kind != XmlObjectImpl {
        code.extend([W::LocalGet(local + 1), W::I32Eqz]);
        fail_if(ARGUMENT, linker, code);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local + 1),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(local),
        W::LocalGet(local + 1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(local + 1),
        W::Call(virtual_call(
            Builtin::Collections(Collection::List),
            "get",
            "(I)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    let element_type = linker.classes.load_builtin(Builtin::Crypto(element));
    linker.type_test(element_type, code);
    code.push(W::I32Eqz);
    fail_if(Builtin::ClassCastException, linker, code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(local),
        W::Call(static_call(
            class,
            LISTS,
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            linker,
        )?),
    ]);
    match kind {
        XmlPropertyImpl => code.extend([W::LocalGet(3), W::LocalGet(2)]),
        XmlObjectImpl => code.extend([W::End, W::LocalGet(2), W::LocalGet(3), W::LocalGet(4)]),
        _ => code.push(if named { W::LocalGet(2) } else { NONE }),
    }
    code.push(W::StructNew(instance(kind, linker)));
    Ok(vec![PAYLOAD, ValType::I32])
}
