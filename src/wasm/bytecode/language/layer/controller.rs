//! A child layer owns a configuration and snapshots its ordered parents.
//! The deployment graph currently supplies the named modules. Child
//! configurations can inherit those modules without defining new ones.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{cast, virtual_call},
        language::module::Update,
    },
};
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const LAYER: Builtin = Builtin::Language(Class::ModuleLayer);
const CONFIG: Builtin = Builtin::Language(Class::Configuration);
const MODULE: Builtin = Builtin::Language(Class::Module);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const FINDER: Builtin = Builtin::Language(Class::ModuleFinder);
const FIND: &str = "(Ljava/lang/String;)Ljava/util/Optional;";
const PARENT_LIST: &str = "()Ljava/util/List;";
const GET: &str = "(I)Ljava/lang/Object;";
const IAE: Builtin = Builtin::IllegalArgumentException;

fn fail_if<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(l.exception(error)));
    c.push(W::End);
}

fn parents<R: Read + Seek>(
    associated: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if associated {
        nonnull(1, l, c);
        c.extend([
            W::LocalGet(1),
            W::Call(factory(
                LIST,
                "copyOf",
                "(Ljava/util/Collection;)Ljava/util/List;",
                l,
            )?),
        ]);
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(factory(
                LIST,
                "of",
                "(Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?),
        ]);
    }
    Ok(())
}

pub(super) fn define<R: Read + Seek>(
    associated: bool,
    mapping: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Both signatures take three arguments including the instance receiver.
    let cfg = u32::from(!associated);
    let size = virtual_call(LIST, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", GET, l)?;
    parents(associated, l, c)?;
    c.push(W::LocalSet(3));
    nonnull(cfg, l, c);
    c.extend([
        W::LocalGet(cfg),
        W::Call(virtual_call(CONFIG, "parents", PARENT_LIST, l)?),
        W::LocalTee(4),
        W::Call(size),
        W::LocalGet(3),
        W::Call(size),
        W::I32Ne,
    ]);
    fail_if(IAE, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(5),
        W::LocalGet(3),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        W::LocalGet(5),
        W::Call(get),
        W::Call(virtual_call(
            LAYER,
            "configuration",
            "()Ljava/lang/module/Configuration;",
            l,
        )?),
        W::LocalGet(4),
        W::LocalGet(5),
        W::Call(get),
        W::RefEq,
        W::I32Eqz,
    ]);
    fail_if(IAE, l, c);
    c.extend([
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if mapping {
        nonnull(2, l, c);
    }
    // The boot configuration defines java.base, which cannot be
    // redefined in a child class loader.
    field(l.classes.load_builtin(CONFIG), BOOT, cfg, c);
    fail_if(Builtin::LayerInstantiationException, l, c);
    c.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::LocalGet(3),
        W::LocalGet(cfg),
        W::StructNew(l.builtin_instance(LAYER)),
    ]);
    if associated {
        c.push(W::StructNew(
            l.builtin_instance(Builtin::Language(Class::LayerController)),
        ));
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn inherited<R: Read + Seek>(
    view: View,
    loader: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, l, c);
    field(class, BOOT, 0, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, PARENTS, 0, c);
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(LIST, "get", GET, l)?),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Language(view.class()),
            "findModule",
            FIND,
            l,
        )?),
        W::LocalTee(4),
        W::Call(virtual_call(OPTIONAL, "isPresent", "()Z", l)?),
        W::If(BlockType::Empty),
        W::LocalGet(4),
    ]);
    if loader {
        c.extend([
            W::Call(virtual_call(OPTIONAL, "get", "()Ljava/lang/Object;", l)?),
            W::Call(virtual_call(
                MODULE,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
        ]);
    }
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn finder<R: Read + Seek>(
    method: Method,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    match method {
        Method::Finder => {
            c.extend([
                W::LocalGet(0),
                cast(l.classes.load("[Ljava/nio/file/Path;")?),
                W::ArrayLen,
            ]);
            fail_if(Builtin::UnsupportedOperationException, l, c);
            c.push(W::StructNewDefault(
                l.builtin_instance(Builtin::Language(Class::EmptyModuleFinder)),
            ));
        }
        Method::FindEmpty => {
            nonnull(1, l, c);
            c.push(W::Call(factory(
                OPTIONAL,
                "empty",
                "()Ljava/util/Optional;",
                l,
            )?));
        }
        Method::AllEmpty => set_of(std::iter::empty(), l, c)?,
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn resolve<R: Read + Seek>(
    associated: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let before = u32::from(!associated);
    for arg in 0..4 {
        nonnull(arg, l, c);
    }
    parents(associated, l, c)?;
    c.extend([
        W::LocalTee(4),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32Eqz,
    ]);
    fail_if(IAE, l, c);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let find = virtual_call(FINDER, "find", FIND, l)?;
    let present = virtual_call(OPTIONAL, "isPresent", "()Z", l)?;
    c.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::LocalGet(4),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(CONFIG)),
        W::LocalSet(5),
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Collections(collections::Class::Collection),
            "toArray",
            "()[Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(6),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(7),
        W::LocalGet(6),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(6),
        cast(array),
        W::LocalGet(7),
        W::ArrayGet(array),
        W::LocalSet(8),
    ]);
    nonnull(8, l, c);
    c.extend([
        W::LocalGet(before),
        W::LocalGet(8),
        W::Call(find),
        W::Call(present),
    ]);
    fail_if(Builtin::UnsupportedOperationException, l, c);
    c.extend([
        W::LocalGet(5),
        W::LocalGet(8),
        W::Call(virtual_call(CONFIG, "findModule", FIND, l)?),
        W::Call(present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(8),
        W::Call(find),
        W::Call(present),
    ]);
    fail_if(Builtin::UnsupportedOperationException, l, c);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ModuleFindException),
    ));
    c.extend([
        W::End,
        W::LocalGet(7),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(7),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(5),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn change<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, l, c);
    field(class, 0, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            MODULE,
            "getLayer",
            "()Ljava/lang/ModuleLayer;",
            l,
        )?),
        W::RefEq,
        W::I32Eqz,
    ]);
    fail_if(IAE, l, c);
    if let Method::Change(op) = method {
        let module = l.classes.load_builtin(MODULE);
        nonnull(2, l, c);
        if op != Update::Read {
            nonnull(3, l, c);
        }
        // After checking ownership, issue the change with the source as actor.
        c.extend([
            W::LocalGet(1),
            cast(module),
            W::LocalGet(1),
            cast(module),
            W::LocalGet(2),
        ]);
        if op == Update::Read {
            c.extend([cast(module), W::RefNull(HeapType::Concrete(module))]);
        } else {
            c.extend([cast(l.runtime_string()), W::LocalGet(3), cast(module)]);
        }
        c.extend([
            W::I32Const(op as i32),
            W::Call(l.import(Import::UpdateModule)),
        ]);
        fail_if(IAE, l, c);
        c.push(W::LocalGet(0));
    } else {
        c.extend(exceptions::throw_new(
            l.exception(Builtin::UnsupportedOperationException),
        ));
    }
    Ok(())
}
