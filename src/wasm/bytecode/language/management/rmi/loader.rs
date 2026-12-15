//! RMI class resolution in a VM without a security manager. A codebase
//! describes classes and must parse, but it never grants a new search path.
use super::*;
use crate::wasm::bytecode::{
    collections::{Class as Collection, constructor},
    instant::static_call,
    resource::object_input::graph::proxy,
    services,
};
pub(super) const NAME: &str = "(Ljava/lang/String;)Ljava/lang/Class;";
pub(super) const URL_NAME: &str = "(Ljava/net/URL;Ljava/lang/String;)Ljava/lang/Class;";
pub(super) const PAIR: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Class;";
pub(super) const LOAD: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;";
pub(super) const PROXY: &str =
    "(Ljava/lang/String;[Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/Class;";
pub(super) const LOADER: &str = "(Ljava/lang/String;)Ljava/lang/ClassLoader;";
pub(super) const ANNOTATION: &str = "(Ljava/lang/Class;)Ljava/lang/String;";
pub(super) const SECURITY: &str = "(Ljava/lang/ClassLoader;)Ljava/lang/Object;";
const NULL: W<'static> = W::RefNull(super::super::NULL_REF);
const TOKENS: Builtin = Builtin::Collections(Collection::StringTokenizer);
const CTX: &str = "()Ljava/lang/ClassLoader;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Provider,
    Security,
    Delegate(&'static str),
    Load(bool),
    Context,
    Annotation,
}
impl Op {
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Provider | Self::Security | Self::Delegate(_) => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => (),
            Self::Security => {
                selected(class, l, c)?;
                c.extend([W::Drop, NULL]);
            }
            Self::Provider => return initialize(class, l, c),
            Self::Delegate(desc) => {
                selected(class, l, c)?;
                let (method, shape) = match desc {
                    NAME => {
                        c.extend([NULL, W::LocalGet(0), NULL]);
                        ("loadClass", LOAD)
                    }
                    PAIR | URL_NAME => {
                        if desc == URL_NAME {
                            c.extend([
                                W::LocalGet(0),
                                W::RefIsNull,
                                W::If(BlockType::Result(PAYLOAD)),
                                NULL,
                                W::Else,
                                W::LocalGet(0),
                                W::Call(virtual_call(Builtin::Url, "toString", STR, l)?),
                                W::End,
                            ]);
                        } else {
                            c.push(W::LocalGet(0));
                        }
                        c.extend([W::LocalGet(1), NULL]);
                        ("loadClass", LOAD)
                    }
                    PROXY | LOAD => {
                        c.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
                        (
                            if desc == LOAD {
                                "loadClass"
                            } else {
                                "loadProxyClass"
                            },
                            desc,
                        )
                    }
                    _ => {
                        c.push(W::LocalGet(0));
                        (
                            if desc == LOADER {
                                "getClassLoader"
                            } else {
                                "getClassAnnotation"
                            },
                            desc,
                        )
                    }
                };
                c.push(W::Call(virtual_call(builtin(LoaderSpi), method, shape, l)?));
            }
            Self::Annotation => return annotation(class, l, c),
            Self::Context => {
                validate(class, 2, l, c)?;
                context(class, l, c)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Load(proxy) => return load(class, proxy, l, c),
        }
        Ok(vec![])
    }
}

fn selected<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let slot = l.object_constant(builtin(RmiLoader), "provider").index;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(static_call(
            class,
            builtin(RmiLoader),
            "getDefaultProviderInstance",
            "()Ljava/rmi/server/RMIClassLoaderSpi;",
            l,
        )?),
        W::Drop,
        W::End,
        W::GlobalGet(slot),
    ]);
    Ok(())
}

// The default provider remains accessible even when the facade is delegated.
// Initialize it before constructing an SPI that might itself request it.
fn initialize<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let default = l
        .object_constant(builtin(RmiLoader), "defaultProvider")
        .index;
    let selected = l.object_constant(builtin(RmiLoader), "provider").index;
    let spi = builtin(LoaderSpi);
    let service = l.classes.load_builtin(spi);
    let (name, err) = (0, 1);
    c.extend([
        W::GlobalGet(default),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(l.builtin_instance(builtin(LocalLoader))),
        W::GlobalSet(default),
        W::GlobalGet(default),
        W::GlobalSet(selected),
        W::Call(word("java.rmi.server.RMIClassLoaderSpi", l)),
        W::Call(static_call(
            class,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(name),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if l.classes.declares_service(spi) {
        let iter = Builtin::Collections(Collection::Iterator);
        services::module_loader(service, err, l, c);
        c.extend([
            W::Call(virtual_call(
                Builtin::Services(services::Class::Loader),
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            W::LocalTee(err),
            W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
            W::If(BlockType::Empty),
            W::LocalGet(err),
            W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
            W::GlobalSet(selected),
            W::End,
        ]);
    }
    c.extend([
        W::Else,
        W::LocalGet(name),
        W::Call(word("default", l)),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    let instantiate = l
        .virtual_call(
            class,
            &MethodRef {
                class: Builtin::Class.name().into(),
                name: "newInstance".into(),
                descriptor: "()Ljava/lang/Object;".into(),
            },
            false,
        )?
        .0;
    c.extend([
        W::LocalGet(name),
        W::I32Const(0),
        W::Call(static_call(
            class,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            CTX,
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
        W::Call(l.class_mirror(service).1),
        W::Call(virtual_call(
            Builtin::Class,
            "asSubclass",
            "(Ljava/lang/Class;)Ljava/lang/Class;",
            l,
        )?),
        W::Call(instantiate),
        W::GlobalSet(selected),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(err));
    for (from, to) in [
        (
            Builtin::ClassNotFoundException,
            Builtin::NoClassDefFoundError,
        ),
        (Builtin::IllegalAccessException, Builtin::IllegalAccessError),
        (Builtin::InstantiationException, Builtin::InstantiationError),
        (Builtin::ClassCastException, Builtin::LinkageError),
    ] {
        c.extend([
            W::LocalGet(err),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(l.exception(from))),
            W::If(BlockType::Empty),
        ]);
        if to == Builtin::LinkageError {
            c.extend(exceptions::new_throwable(
                l.exception(to),
                W::LocalGet(err),
                W::Call(word(
                    "provider class not assignable to RMIClassLoaderSpi",
                    l,
                )),
                true,
            ));
            c.push(W::Throw(exceptions::TAG));
        } else {
            field(
                l.exception(Builtin::Throwable),
                exceptions::DETAIL_FIELD,
                err,
                c,
            );
            c.push(W::LocalSet(name));
            exceptions::throw_new_with_message(l.exception(to), W::LocalGet(name), c);
        }
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(err),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::End,
        W::End,
        W::GlobalGet(default),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn context<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Thread,
            "currentThread",
            "()Ljava/lang/Thread;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            CTX,
            l,
        )?),
    ]);
    Ok(())
}

// Capture the property once, including absence. A zero-length string marks
// absence so an application setting the property later cannot change it.
fn property<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let slot = l
        .object_constant(builtin(LocalLoader), "codebaseProperty")
        .index;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("java.rmi.server.codebase", l)),
        W::Call(word("", l)),
        W::Call(static_call(
            class,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::GlobalSet(slot),
        W::End,
        W::GlobalGet(slot),
        W::Call(virtual_call(Builtin::String, "trim", STR, l)?),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
        W::GlobalGet(slot),
        W::End,
    ]);
    Ok(())
}

fn validate<R: Read + Seek>(
    class: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (tokens, init) = constructor(class, TOKENS, MESSAGE, l)?;
    let (url, parse) = constructor(class, Builtin::Url, MESSAGE, l)?;
    property(class, l, c)?;
    c.extend([
        W::LocalSet(temp),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(temp),
        W::LocalSet(1),
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(tokens),
        W::LocalTee(temp),
        W::LocalGet(1),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(temp),
        W::Call(virtual_call(TOKENS, "hasMoreTokens", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::StructNewDefault(url),
        W::LocalGet(temp),
        W::Call(virtual_call(TOKENS, "nextToken", STR, l)?),
        W::Call(parse),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn annotation<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    property(class, l, c)?;
    c.extend([
        W::LocalSet(2),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(1),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", l)?),
        W::If(BlockType::Empty),
        NULL,
        W::Return,
        W::End,
        W::End,
    ]);
    // An application-defined URL loader contributes its search path. Bootstrap
    // and system classes use the cached property, even on JDK 8 where the
    // application class loader is itself a URLClassLoader.
    let (urls, parts, index, length) = (3, 4, 5, 6);
    let ty = l.classes.load_builtin(Builtin::UrlClassLoader);
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let array = l.classes.reference_array().expect("reference array");
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "getClassLoader", CTX, l)?),
        W::LocalTee(urls),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(ty)),
        W::If(BlockType::Empty),
        W::LocalGet(urls),
        W::Call(static_call(
            class,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            CTX,
            l,
        )?),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(urls),
        W::Call(virtual_call(
            Builtin::UrlClassLoader,
            "getURLs",
            "()[Ljava/net/URL;",
            l,
        )?),
        W::LocalTee(urls),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(urls),
        cast(array),
        W::ArrayLen,
        W::LocalTee(length),
        W::If(BlockType::Empty),
        W::LocalGet(length),
        l.new_array(strings),
        W::LocalSet(parts),
        W::Loop(BlockType::Empty),
        W::LocalGet(parts),
        cast(array),
        W::LocalGet(index),
        W::LocalGet(urls),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::Call(virtual_call(Builtin::Url, "toExternalForm", STR, l)?),
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(length),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::Call(word(" ", l)),
        W::LocalGet(parts),
        W::Call(static_call(
            class,
            Builtin::String,
            "join",
            "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;",
            l,
        )?),
        W::Return,
        W::End,
        W::End,
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, I32, I32])
}

fn load<R: Read + Seek>(
    class: u32,
    is_proxy: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![PAYLOAD, PAYLOAD];
    let (error, loader) = (4, 5);
    validate(class, error, l, c)?;
    let missing = l.exception(Builtin::ClassNotFoundException);
    for first in [true, false] {
        if first {
            c.extend([
                W::LocalGet(3),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(3),
            ]);
        } else {
            context(class, l, c)?;
        }
        c.push(W::LocalSet(loader));
        exceptions::open_catch(c);
        if is_proxy {
            locals.extend(proxy::resolve_interfaces(
                class,
                2,
                4 + locals.len() as u32,
                W::LocalGet(loader),
                l,
                c,
            )?);
        } else {
            c.extend([
                W::LocalGet(2),
                W::I32Const(0),
                W::LocalGet(loader),
                W::Call(static_call(
                    class,
                    Builtin::Class,
                    "forName",
                    "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                    l,
                )?),
                W::Return,
            ]);
        }
        exceptions::close_catch(c);
        c.extend([
            W::LocalTee(error),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(missing)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(error),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        if first {
            c.push(W::End);
        }
    }
    let throwable = l.exception(Builtin::Throwable);
    field(throwable, exceptions::DETAIL_FIELD, error, c);
    c.extend([
        W::LocalTee(loader),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(
            if is_proxy {
                "error creating dynamic proxy class"
            } else {
                "null"
            },
            l,
        )),
        W::Else,
        W::LocalGet(loader),
        W::End,
        W::Call(word(" (no security manager: RMI class loader disabled)", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(loader),
        W::LocalGet(error),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        W::LocalSet(error),
    ]);
    c.extend(exceptions::new_throwable(
        missing,
        W::LocalGet(error),
        W::LocalGet(loader),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
    Ok(locals)
}
