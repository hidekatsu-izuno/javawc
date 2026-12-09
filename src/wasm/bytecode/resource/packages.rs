//! Package definitions owned by an individual Java class loader.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PROTECTED, PUBLIC};
use crate::wasm::bytecode::{
    collections, concat,
    documents::{field, nonnull, virtual_call},
    language::{self, package},
};

use super::{
    Body, Builtin, LOADER_PACKAGES, LOADER_PARENT, Linker, NULL_REF, PAYLOAD, Signature, Value,
    class_map_call, class_map_constructor, ensure_class_map, exceptions, lookup,
};

type Class = Builtin;
const PACKAGE: Class = Builtin::Language(language::Class::Package);
const ARGUMENTS: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/net/URL;)Ljava/lang/Package;";
const BY_NAME: &str = "(Ljava/lang/String;)Ljava/lang/Package;";
const ALL: &str = "()[Ljava/lang/Package;";

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum CallerQuery {
    Find,
    List,
}

impl CallerQuery {
    fn descriptor(self) -> &'static str {
        match self {
            Self::Find => BY_NAME,
            Self::List => ALL,
        }
    }

    pub(in crate::wasm::bytecode) fn for_caller<R: Read + Seek>(
        self,
        scope: u8,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let signature = linker.signature(self.descriptor())?;
        let mut code = Vec::new();
        let target = if scope == 0 {
            code.push(W::RefNull(NULL_REF));
            linker.bootstrap_package_query(self)
        } else {
            code.push(W::Call(linker.loader(scope)));
            let name = match self {
                Self::Find => "getPackage",
                Self::List => "getPackages",
            };
            let class = linker.classes.load_builtin(Builtin::ClassLoader);
            super::loader_method(linker, class, name, self.descriptor())?
        };
        code.extend((0..signature.params.len() as u32).map(W::LocalGet));
        code.extend([W::Call(target), W::End]);
        Ok((signature, Body::new([], code)))
    }

    pub(in crate::wasm::bytecode) fn bootstrap<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let mut signature = linker.signature(self.descriptor())?;
        signature.params.insert(
            0,
            Value::Ref(linker.classes.load_builtin(Builtin::ClassLoader)),
        );
        let mut code = Vec::new();
        let locals = match self {
            Self::Find => find(false, linker, &mut code)?,
            Self::List => list(linker, &mut code)?,
        };
        code.push(W::End);
        Ok((signature, Body::new(locals, code)))
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Define,
    Find { parents: bool },
    List { parents: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::ClassLoader, "definePackage", ARGUMENTS) => Self::Define,
        (Class::ClassLoader, "getPackage", BY_NAME) => Self::Find { parents: true },
        (Class::ClassLoader, "getDefinedPackage", BY_NAME) => Self::Find { parents: false },
        (Class::ClassLoader, "getDefinedPackages", ALL) => Self::List { parents: false },
        (Class::ClassLoader, "getPackages", ALL) => Self::List { parents: true },
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Find { parents: false } | Self::List { parents: false } => 9,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Define | Self::Find { parents: true } | Self::List { parents: true } => PROTECTED,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Define => define(linker, code),
            Self::Find { parents } => find(parents, linker, code),
            Self::List { parents: false } => list(linker, code),
            Self::List { parents: true } => list_with_parents(linker, code),
        }
    }
}

pub(in crate::wasm::bytecode) fn map<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const LOADER: u32 = 0;
    const CREATE: u32 = 1;
    const MAP: u32 = 2;
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let (map, init) = class_map_constructor(linker)?;
    let bootstrap = linker.global(Value::Ref(map));
    let core = linker.bootstrap_package();
    let mut code = vec![
        W::LocalGet(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(CREATE),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(core),
        W::Drop,
        W::End,
        W::GlobalGet(bootstrap),
        W::LocalTee(MAP),
        W::RefIsNull,
        W::LocalGet(CREATE),
        W::I32And,
        W::If(BlockType::Empty),
        W::StructNewDefault(map),
        W::LocalTee(MAP),
        W::Call(init),
        W::LocalGet(MAP),
        W::GlobalSet(bootstrap),
        W::End,
        W::LocalGet(MAP),
        W::Return,
        W::End,
        W::LocalGet(CREATE),
        W::If(BlockType::Empty),
    ];
    ensure_class_map(LOADER_PACKAGES, MAP, linker, &mut code)?;
    code.extend([W::LocalGet(MAP), W::Return, W::End]);
    field(loader, LOADER_PACKAGES, LOADER, &mut code);
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(loader), Value::Int],
            result: Some(Value::Ref(map)),
        },
        Body::new([PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn register<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let package = linker.builtin_instance(PACKAGE);
    let map = linker.loader_package_map();
    let put = class_map_call(
        linker,
        "putIfAbsent",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    )?;
    let mut code = vec![W::LocalGet(0), W::I32Const(1), W::Call(map)];
    field(package, package::NAME, 1, &mut code);
    code.extend([
        W::LocalGet(1),
        W::Call(put),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Else,
        W::LocalGet(2),
        W::End,
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(loader), Value::Ref(package)],
            result: Some(Value::Ref(package)),
        },
        Body::new([PAYLOAD], code),
    ))
}

fn define<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 1;
    const PACKAGE_OBJECT: u32 = 9;
    nonnull(NAME, linker, code);
    let failure = linker.exception(Builtin::IllegalArgumentException);
    if linker.classes.target_release() < 9 {
        let loader = linker.classes.load_builtin(Builtin::ClassLoader);
        let lookup = super::loader_method(linker, loader, "getPackage", BY_NAME)?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(NAME),
            W::Call(lookup),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(failure, W::LocalGet(NAME), code);
        code.push(W::End);
    }
    code.push(W::LocalGet(0));
    code.extend(package::runtime_fields(
        W::LocalGet(NAME),
        (2..=8).map(W::LocalGet),
    ));
    code.extend([
        W::StructNew(linker.builtin_instance(PACKAGE)),
        W::LocalTee(PACKAGE_OBJECT),
        W::Call(linker.register_loader_package()),
        W::LocalGet(PACKAGE_OBJECT),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(failure, W::LocalGet(NAME), code);
    code.extend([W::End, W::LocalGet(PACKAGE_OBJECT)]);
    Ok(vec![PAYLOAD])
}

fn find<R: Read + Seek>(
    parents: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() >= 9 {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        let message = concat::word("name cannot be null", linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    } else {
        nonnull(1, linker, code);
    }
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let map = linker.loader_package_map();
    let get = class_map_call(linker, "get", "(Ljava/lang/Object;)Ljava/lang/Object;")?;
    code.push(W::Loop(BlockType::Empty));
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(map),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(get),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
        W::End,
    ]);
    if parents {
        code.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(loader, LOADER_PARENT, 0, code);
        code.push(W::LocalSet(0));
        if linker.classes.target_release() < 9 {
            let inherited = super::loader_method(linker, loader, "getPackage", BY_NAME)?;
            code.extend([
                W::LocalGet(0),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(inherited),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::Br(1), W::End]);
    }
    code.extend([W::End, W::RefNull(NULL_REF)]);
    Ok(vec![PAYLOAD])
}

fn list<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Package;")?;
    let map = linker.loader_package_map();
    let values = class_map_call(linker, "values", "()Ljava/util/Collection;")?;
    let to_array = virtual_call(
        Builtin::Collections(collections::Class::Collection),
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(map),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Else,
        W::LocalGet(1),
        W::Call(values),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(to_array),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn list_with_parents<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LIST: u32 = 1;
    const MAP: u32 = 2;
    let legacy = linker.classes.target_release() < 9;
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let array = linker.classes.load("[Ljava/lang/Package;")?;
    let map = linker.loader_package_map();
    let values = class_map_call(linker, "values", "()Ljava/util/Collection;")?;
    let list = Builtin::Collections(collections::Class::ArrayList);
    new_collection(list, LIST, linker, code)?;
    if legacy {
        new_collection(
            Builtin::Collections(collections::Class::HashSet),
            3,
            linker,
            code,
        )?;
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(map),
        W::LocalTee(MAP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if legacy {
        collect_distinct_packages(values, linker, code)?;
    } else {
        let add_all = virtual_call(list, "addAll", "(Ljava/util/Collection;)Z", linker)?;
        code.extend([
            W::LocalGet(LIST),
            W::LocalGet(MAP),
            W::Call(values),
            W::Call(add_all),
            W::Drop,
        ]);
    }
    code.extend([W::End, W::LocalGet(0), W::RefIsNull, W::BrIf(1)]);
    field(loader, LOADER_PARENT, 0, code);
    let to_array = virtual_call(
        list,
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalSet(0),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LIST),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(to_array),
    ]);
    Ok(vec![PAYLOAD; if legacy { 5 } else { 2 }])
}

fn collect_distinct_packages<R: Read + Seek>(
    values: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const LIST: u32 = 1;
    const MAP: u32 = 2;
    const SEEN: u32 = 3;
    const ITERATOR: u32 = 4;
    const ENTRY: u32 = 5;
    let package = linker.classes.load_builtin(PACKAGE);
    let iterator = Builtin::Collections(collections::Class::Iterator);
    let iter = virtual_call(
        Builtin::Collections(collections::Class::Collection),
        "iterator",
        "()Ljava/util/Iterator;",
        linker,
    )?;
    let has_next = virtual_call(iterator, "hasNext", "()Z", linker)?;
    let next = virtual_call(iterator, "next", "()Ljava/lang/Object;", linker)?;
    let accept = virtual_call(
        Builtin::Collections(collections::Class::HashSet),
        "add",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    let add = virtual_call(
        Builtin::Collections(collections::Class::ArrayList),
        "add",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(MAP),
        W::Call(values),
        W::Call(iter),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
        W::LocalSet(ENTRY),
        W::LocalGet(SEEN),
    ]);
    field(package, package::NAME, ENTRY, code);
    code.extend([
        W::Call(accept),
        W::If(BlockType::Empty),
        W::LocalGet(LIST),
        W::LocalGet(ENTRY),
        W::Call(add),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn new_collection<R: Read + Seek>(
    builtin: Builtin,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = linker.builtin_instance(builtin);
    let init = linker
        .construct(
            super::super::classes::OBJECT,
            &MethodRef {
                class: builtin.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            ty,
            ty,
        )?
        .expect("collection constructor");
    code.extend([W::StructNewDefault(ty), W::LocalTee(local), W::Call(init)]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn of_defined_class<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const NAME: u32 = 1;
    const EXISTING: u32 = 2;
    let mirror = linker.classes.load_builtin(Builtin::Class);
    let package = linker.builtin_instance(PACKAGE);
    let mut code = Vec::new();
    field(mirror, lookup::PACKAGE_NAME, 0, &mut code);
    code.push(W::LocalSet(NAME));
    let legacy = linker.classes.target_release() < 9;
    if legacy {
        code.extend([
            W::LocalGet(NAME),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
    }
    field(mirror, lookup::DEFINING_LOADER, 0, &mut code);
    code.push(W::LocalGet(NAME));
    if legacy {
        let owner = linker.classes.load_builtin(Builtin::ClassLoader);
        let lookup = super::loader_method(linker, owner, "getPackage", BY_NAME)?;
        code.push(W::Call(lookup));
    } else {
        let owner = linker.classes.load_builtin(Builtin::ClassLoader);
        let lookup = super::loader_method(linker, owner, "getDefinedPackage", BY_NAME)?;
        code.extend([
            W::Call(lookup),
            W::LocalTee(EXISTING),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(EXISTING),
            W::Return,
            W::End,
        ]);
        field(mirror, lookup::DEFINING_LOADER, 0, &mut code);
        code.extend(package::runtime_fields(
            W::LocalGet(NAME),
            std::iter::repeat_n(W::RefNull(NULL_REF), 7),
        ));
        code.extend([
            W::StructNew(package),
            W::Call(linker.register_loader_package()),
        ]);
    }
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(mirror)],
            result: Some(Value::Ref(package)),
        },
        Body::new([PAYLOAD, PAYLOAD], code),
    ))
}
