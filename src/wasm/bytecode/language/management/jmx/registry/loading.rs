//! Class resolution through the local MBean servers, without class initialization.
use super::*;
use crate::java::classfile::STATIC;
use wasm_encoder::HeapType;

const GET: &str = "()Ljavax/management/loading/ClassLoaderRepository;";
const NAME_ONLY: &str = "(Ljava/lang/String;)Ljava/lang/Class;";
const BOUND: &str = "(Ljava/lang/ClassLoader;Ljava/lang/String;)Ljava/lang/Class;";
const NULL: W<'static> = W::RefNull(NULL_REF);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Get,
    FactoryGet,
    Named(bool),
    Default(bool),
    Search(&'static str),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::language::management::jmx) fn] class, name, descriptor => Self;
        (DefaultRepo | LegacyRepo, "<init>", "()V") => Self::Init,
        (ServerFactory, "getClassLoaderRepository", "(Ljavax/management/MBeanServer;)Ljavax/management/loading/ClassLoaderRepository;") => Self::FactoryGet,
        (Server | ServerImpl, "getClassLoaderRepository", GET) => Self::Get,
        (Server | ServerImpl, "getClassLoader" | "getClassLoaderFor", "(Ljavax/management/ObjectName;)Ljava/lang/ClassLoader;") => Self::Named(name == "getClassLoaderFor"),
        (DefaultRepo | LegacyRepo, "loadClass", NAME_ONLY) => Self::Default(false),
        (DefaultRepo | LegacyRepo, "loadClassWithout", BOUND) => Self::Default(true),
        (LoaderRepo | RepoImpl, "loadClass", NAME_ONLY) => Self::Search("loadClass"),
        (LoaderRepo | RepoImpl, "loadClassWithout" | "loadClassBefore", BOUND) => Self::Search(if name == "loadClassWithout" { "loadClassWithout" } else { "loadClassBefore" }),
    }
    pub(in crate::wasm::bytecode::language::management::jmx) fn access(self) -> u16 {
        if matches!(self, Self::Default(_) | Self::FactoryGet) {
            STATIC
        } else {
            0
        }
    }

    pub(in crate::wasm::bytecode::language::management::jmx) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => (),
            Self::Named(for_bean) => {
                if !for_bean {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        NULL,
                        W::Return,
                        W::End,
                    ]);
                }
                require_record(class, 2, l, c)?;
                field(l.classes.load_builtin(builtin(Record)), RECEIVER, 2, c);
                if for_bean {
                    c.extend([
                        W::LocalTee(2),
                        W::RefTestNonNull(HeapType::Concrete(
                            l.classes.load_builtin(builtin(PlatformAdapter)),
                        )),
                        W::If(BlockType::Empty),
                        NULL,
                        W::Return,
                        W::End,
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::Object,
                            "getClass",
                            "()Ljava/lang/Class;",
                            l,
                        )?),
                        W::Call(virtual_call(
                            Builtin::Class,
                            "getClassLoader",
                            "()Ljava/lang/ClassLoader;",
                            l,
                        )?),
                    ]);
                } else {
                    c.extend([
                        W::LocalTee(2),
                        W::RefTestNonNull(HeapType::Concrete(
                            l.classes.load_builtin(Builtin::ClassLoader),
                        )),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Call(virtual_call(NAME, "toString", STR, l)?),
                        W::Call(word(" is not a classloader", l)),
                        W::Call(l.concatenate_strings(2)),
                        W::LocalSet(1),
                    ]);
                    exceptions::throw_new_with_message(
                        l.exception(builtin(InstanceNotFound)),
                        W::LocalGet(1),
                        c,
                    );
                    c.extend([W::End, W::LocalGet(2)]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Get => field(class, 3, 0, c),
            Self::FactoryGet => c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    builtin(Server),
                    "getClassLoaderRepository",
                    GET,
                    l,
                )?),
            ]),
            Self::Default(without) => {
                let name = u32::from(without);
                let cursor = name + 1;
                c.extend([
                    NULL,
                    W::Call(static_method(
                        class,
                        builtin(ServerFactory),
                        "findMBeanServer",
                        "(Ljava/lang/String;)Ljava/util/ArrayList;",
                        l,
                    )?),
                ]);
                start(cursor, l, c)?;
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(cursor),
                    W::Call(virtual_call(ITERATOR, "next", ITEM, l)?),
                    W::Call(virtual_call(
                        builtin(Server),
                        "getClassLoaderRepository",
                        GET,
                        l,
                    )?),
                    if without { W::LocalGet(0) } else { NULL },
                    W::LocalGet(name),
                    W::Call(virtual_call(
                        builtin(LoaderRepo),
                        "loadClassWithout",
                        BOUND,
                        l,
                    )?),
                    W::Return,
                ]);
                recover(cursor + 1, l, c);
                finish(name, l, c);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Search(mode) => {
                let name = if mode == "loadClass" { 1 } else { 2 };
                let cursor = name + 1;
                let loader = cursor + 1;
                let err = cursor + 2;
                let resolve = static_method(
                    class,
                    Builtin::Class,
                    "forName",
                    "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                    l,
                )?;
                // Bootstrap precedes the system loader. A null
                // exclusion or bound means no restriction.
                c.extend([NULL, W::LocalSet(loader)]);
                attempt(name, loader, err, resolve, l, c);
                c.push(W::Call(static_method(
                    class,
                    Builtin::ClassLoader,
                    "getSystemClassLoader",
                    "()Ljava/lang/ClassLoader;",
                    l,
                )?));
                c.extend([
                    W::LocalTee(loader),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                if mode == "loadClassBefore" {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(loader),
                        W::RefEq,
                        W::If(BlockType::Empty),
                    ]);
                    missing(name, l, c);
                    c.push(W::End);
                }
                if mode == "loadClassWithout" {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(loader),
                        W::RefEq,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                }
                attempt(name, loader, err, resolve, l, c);
                if mode == "loadClassWithout" {
                    c.push(W::End);
                }
                c.push(W::End);
                // Registration order is the map's insertion order. Snapshot
                // the records before invoking application loader callbacks.
                field(class, 0, 0, c);
                c.extend([
                    W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
                    W::LocalSet(cursor),
                ]);
                allocate(
                    class,
                    ARRAY_LIST,
                    "(Ljava/util/Collection;)V",
                    &[cursor],
                    err,
                    l,
                    c,
                )?;
                start(cursor, l, c)?;
                c.extend([
                    W::LocalGet(cursor),
                    W::Call(virtual_call(ITERATOR, "next", ITEM, l)?),
                    W::LocalSet(loader),
                ]);
                field(l.classes.load_builtin(builtin(Record)), RECEIVER, loader, c);
                c.extend([
                    W::LocalTee(loader),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::ClassLoader),
                    )),
                    W::I32Eqz,
                    W::BrIf(0),
                    W::LocalGet(loader),
                ]);
                let private = l.classes.load_builtin(builtin(PrivateLoader));
                l.type_test(private, c);
                c.push(W::BrIf(0));
                if name == 2 {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(loader),
                        W::RefEq,
                        W::BrIf(u32::from(mode == "loadClassBefore")),
                    ]);
                }
                attempt(name, loader, err, resolve, l, c);
                finish(name, l, c);
                return Ok(vec![PAYLOAD; 3]);
            }
        }
        Ok(vec![])
    }
}

fn start<R: Read + Seek>(cursor: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::Call(virtual_call(
            ARRAY_LIST,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    Ok(())
}
fn attempt<R: Read + Seek>(
    name: u32,
    loader: u32,
    err: u32,
    resolve: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(name),
        W::I32Const(0),
        W::LocalGet(loader),
        W::Call(resolve),
        W::Return,
    ]);
    recover(err, l, c);
}
fn recover<R: Read + Seek>(err: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(err),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::ClassNotFoundException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(err),
        W::Throw(TAG),
        W::End,
    ]);
}
fn finish<R: Read + Seek>(name: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::Br(0), W::End, W::End]);
    missing(name, l, c);
}
fn missing<R: Read + Seek>(name: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::ClassNotFoundException),
        W::LocalGet(name),
        c,
    );
}
