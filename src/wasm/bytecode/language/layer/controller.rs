//! A child layer owns a configuration and snapshots its ordered parents.
use super::*;
use crate::wasm::bytecode::{
    documents::{cast, virtual_call},
    language::module::Update,
};
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const LAYER: Builtin = Builtin::Language(Class::ModuleLayer);
const CONFIG: Builtin = Builtin::Language(Class::Configuration);
const MODULE: Builtin = Builtin::Language(Class::Module);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const FIND: &str = "(Ljava/lang/String;)Ljava/util/Optional;";
const PARENT_LIST: &str = "()Ljava/util/List;";
const GET: &str = "(I)Ljava/lang/Object;";
const IAE: Builtin = Builtin::IllegalArgumentException;

pub(super) fn fail_if<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(l.exception(error)));
    c.push(W::End);
}

pub(super) fn parents<R: Read + Seek>(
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
    many: bool,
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
    install::emit(cfg, mapping, many, l, c)?;
    if associated {
        c.push(W::StructNew(
            l.builtin_instance(Builtin::Language(Class::LayerController)),
        ));
    }
    let mut locals = vec![PAYLOAD; 22];
    locals[2] = ValType::I32;
    Ok(locals)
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
    {
        // Search the local graph before traversing parents.
        field(class, MODULES, 0, c);
        c.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
        ]);
        finder::begin(2, l, c)?;
        c.extend([
            W::LocalTee(4),
            W::Call(virtual_call(
                if view == View::Configuration {
                    Builtin::Language(Class::ResolvedModule)
                } else {
                    MODULE
                },
                if view == View::Configuration {
                    "name"
                } else {
                    "getName"
                },
                "()Ljava/lang/String;",
                l,
            )?),
            W::LocalGet(1),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::LocalGet(4),
        ]);
        if loader {
            c.push(W::Call(virtual_call(
                MODULE,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?));
        } else {
            c.push(W::Call(factory(
                OPTIONAL,
                "of",
                "(Ljava/lang/Object;)Ljava/util/Optional;",
                l,
            )?));
        }
        c.extend([W::Return, W::End]);
        finder::end(c);
        c.push(W::End);
    }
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
        install::grant(module, op, l, c)?;
        c.push(W::LocalGet(0));
    } else {
        c.extend(exceptions::throw_new(
            l.exception(Builtin::UnsupportedOperationException),
        ));
    }
    Ok(())
}
