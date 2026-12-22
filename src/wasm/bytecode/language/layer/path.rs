//! ModuleFinder.of snapshots its arguments but only visits path elements
//! until a requested module is found. The first reference for each name wins.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections::Class as C,
        documents::{cast, virtual_call},
    },
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};

const LIST: Builtin = Builtin::Collections(C::List);
const MAP: Builtin = Builtin::Collections(C::Map);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const EMPTY: BlockType = BlockType::Empty;

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(method, Method::Finder) {
        let (map, init) =
            collections::constructor(class, Builtin::Collections(C::HashMap), "()V", l)?;
        c.extend([
            Get(0),
            Call(factory(
                LIST,
                "of",
                "([Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?),
            W::StructNewDefault(map),
            Tee(1),
            Call(init),
            Get(1),
            W::I32Const(0),
            W::StructNew(l.builtin_instance(Builtin::Language(Class::PathModuleFinder))),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let single = matches!(method, Method::FindPath);
    let base = if single {
        nonnull(1, l, c);
        2
    } else {
        1
    };
    let paths = base;
    let cache = base + 1;
    let pos = base + 2;
    let group = base + 3;
    let count = base + 4;
    let error = base + 5;
    let index = base + 6;
    let token = base + 7;
    let resources = base + 8;
    let flags = base + 9;
    let name = base + 10;
    let location = base + 11;
    let packages = base + 12;
    let text = base + 13;
    let string = l.runtime_string();
    let chars = l.classes.load("[C")?;
    let reference = l.builtin_instance(Builtin::Language(Class::ModuleReferenceImpl));
    field(class, 0, 0, c);
    c.push(Set(paths));
    field(class, 1, 0, c);
    c.push(Set(cache));
    field(class, 2, 0, c);
    c.extend([Set(pos), W::Block(EMPTY), W::Loop(EMPTY)]);
    if single {
        c.extend([
            Get(cache),
            Get(1),
            Call(virtual_call(
                MAP,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            Tee(text),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
            Get(text),
            Call(factory(
                OPTIONAL,
                "of",
                "(Ljava/lang/Object;)Ljava/util/Optional;",
                l,
            )?),
            W::Return,
            W::End,
        ]);
    }
    c.extend([
        Get(pos),
        Get(paths),
        Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        Get(paths),
        Get(pos),
        Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        Call(virtual_call(
            Builtin::Object,
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
        W::I32Const(i32::from(l.classes.target_release())),
        W::I32Const(i32::from(l.classes.preview_enabled())),
        Call(l.import(Import::ScanModulePath)),
        Set(error),
        Set(count),
        Tee(group),
        W::RefIsNull,
        W::If(EMPTY),
        Get(error),
        cast(chars),
        W::StructNew(string),
        Set(text),
    ]);
    exceptions::throw_new_with_message(l.exception(Builtin::ModuleFindException), Get(text), c);
    c.extend([
        W::End,
        W::I32Const(0),
        Set(index),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(index),
        Get(count),
        W::I32GeU,
        W::BrIf(1),
        Get(group),
        W::RefAsNonNull,
        Get(index),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        Call(l.import(Import::PathModuleEntry)),
        Set(location),
        cast(chars),
        W::StructNew(string),
        Set(name),
        Set(flags),
        Set(resources),
        Set(token),
        Get(cache),
        Get(name),
        Get(name),
        Set(text),
    ]);
    super::super::module_metadata::parsed::descriptor(token, flags, text, packages, l, c)?;
    c.extend([
        Get(location),
        cast(chars),
        W::StructNew(string),
        Call(factory(
            Builtin::Http(http::Class::Uri),
            "create",
            "(Ljava/lang/String;)Ljava/net/URI;",
            l,
        )?),
        W::I32Const(0),
        Get(resources),
        W::StructNew(reference),
        Call(virtual_call(
            MAP,
            "putIfAbsent",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        Get(index),
        W::I32Const(1),
        W::I32Add,
        Set(index),
    ]);
    finder::end(c);
    c.extend([
        Get(0),
        cast(class),
        Get(pos),
        W::I32Const(1),
        W::I32Add,
        Tee(pos),
        W::StructSet {
            struct_type_index: class,
            field_index: 2,
        },
    ]);
    finder::end(c);
    if single {
        c.push(Call(factory(
            OPTIONAL,
            "empty",
            "()Ljava/util/Optional;",
            l,
        )?));
    } else {
        c.extend([
            Get(cache),
            Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
            Call(factory(
                Builtin::Collections(C::Set),
                "copyOf",
                "(Ljava/util/Collection;)Ljava/util/Set;",
                l,
            )?),
        ]);
    }
    use ValType::I32;
    const EXTERNREF: ValType = ValType::EXTERNREF;
    Ok(vec![
        PAYLOAD, PAYLOAD, I32, EXTERNREF, I32, PAYLOAD, I32, EXTERNREF, EXTERNREF, I32, PAYLOAD,
        PAYLOAD, PAYLOAD, PAYLOAD,
    ])
}
