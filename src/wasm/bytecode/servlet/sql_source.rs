//! A JSTL URL data source holds configuration only. Connections are acquired
//! by each statement or by the enclosing transaction.
use super::{Class, emit::get};
use crate::java::classfile::{ABSTRACT, INTERFACE, MethodRef, PUBLIC};
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    sql,
};
use anyhow::{Context, Result};
use std::{
    io::{Read, Seek},
    sync::LazyLock,
};
use wasm_encoder::{BlockType, Instruction as W, ValType};

pub(super) static INTERFACES: LazyLock<[Builtin; 1]> =
    LazyLock::new(|| [Builtin::by_name("javax/sql/DataSource").expect("JDBC DataSource")]);
const PROPS: Builtin = Builtin::Collections(C::Properties);
const MANAGER: Builtin = Builtin::Sql(sql::Class::DriverManager);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Create,
    Resolve,
    Isolation,
    Connect,
    Unsupported,
    Logger,
    Wrapper,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Resolve => return resolve(class, l, c),
            Self::Isolation => {
                for (name, level) in crate::java::compiler::emit::jsp::ISOLATION_LEVELS {
                    c.extend([
                        W::Call(word(name, l)),
                        W::LocalGet(0),
                        W::Call(l.string_equals()),
                        W::If(BlockType::Empty),
                        W::I32Const(i32::from(level)),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::Servlet(Class::JspTagException)),
                ));
            }
            Self::Wrapper => c.push(W::I32Const(0)),
            Self::Unsupported | Self::Logger => {
                let error = if matches!(self, Self::Logger) {
                    sql::Class::FeatureNotSupported
                } else {
                    sql::Class::Exception
                };
                c.extend(exceptions::throw_new(l.exception(Builtin::Sql(error))));
            }
            Self::Create => {
                load_driver(class, l, c)?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::StructNew(l.builtin_instance(Builtin::Servlet(Class::SqlSource))),
                ]);
            }
            Self::Connect => {
                let driver = Builtin::by_name("java/sql/Driver").expect("JDBC Driver");
                let (ty, init) = collections::constructor(class, PROPS, "()V", l)?;
                c.extend(get(class, 1, 0));
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(ty),
                    W::LocalTee(1),
                    W::Call(init),
                ]);
                let set = virtual_call(
                    PROPS,
                    "setProperty",
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
                    l,
                )?;
                for (index, key) in [(2, "user"), (3, "password")] {
                    c.extend(get(class, index, 0));
                    c.extend([
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Call(word(key, l)),
                    ]);
                    c.extend(get(class, index, 0));
                    c.extend([W::Call(set), W::Drop, W::End]);
                }
                c.extend(get(class, 1, 0));
                c.extend(get(class, 0, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        driver,
                        "connect",
                        "(Ljava/lang/String;Ljava/util/Properties;)Ljava/sql/Connection;",
                        l,
                    )?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                // Driver.connect returns null when the URL belongs to a different driver.
                c.extend(get(class, 2, 0));
                c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::Call(static_call(
                        class,
                        MANAGER,
                        "getConnection",
                        "(Ljava/lang/String;)Ljava/sql/Connection;",
                        l,
                    )?),
                    W::Else,
                ]);
                for index in [0, 2, 3] {
                    c.extend(get(class, index, 0));
                }
                c.extend([W::Call(static_call(class,MANAGER,"getConnection","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/sql/Connection;",l)?),W::End]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

// An existing DataSource bypasses naming and connection-string parsing.
fn resolve<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use wasm_encoder::HeapType;
    let source = l.classes.load_builtin(INTERFACES[0]);
    let instance = virtual_call(Builtin::Class, "isInstance", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(Builtin::String))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(l.class_mirror(source).1),
        W::LocalGet(0),
        W::Call(instance),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::Servlet(Class::JspException)),
    ));
    c.push(W::End);

    let initial = Builtin::by_name("javax/naming/InitialContext").unwrap();
    let context = Builtin::by_name("javax/naming/Context").unwrap();
    let naming = Builtin::by_name("javax/naming/NamingException").unwrap();
    const LOOKUP: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
    exceptions::open_catch(c);
    c.extend([
        W::Call(word("java:comp/env", l)),
        W::Call(static_call(class, initial, "doLookup", LOOKUP, l)?),
        W::LocalGet(0),
        W::Call(virtual_call(context, "lookup", LOOKUP, l)?),
        W::LocalSet(1),
        W::Call(l.class_mirror(source).1),
        W::LocalGet(1),
        W::Call(instance),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ClassCastException),
    ));
    c.extend([W::End, W::LocalGet(1), W::Return]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(naming))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(1),
    ]);

    // Split URL, driver, user and password. An escaped comma stays in
    // the token. Missing trailing fields remain null, unlike empty fields.
    const BEGIN: u32 = 5;
    const SEARCH: u32 = 6;
    const END: u32 = 7;
    let index = virtual_call(Builtin::String, "indexOf", "(II)I", l)?;
    let char_at = virtual_call(Builtin::String, "charAt", "(I)C", l)?;
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    let tail = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    let trim = virtual_call(Builtin::String, "trim", "()Ljava/lang/String;", l)?;
    c.push(W::Block(BlockType::Empty));
    for slot in 1..=4 {
        c.extend([
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::I32Const(44),
            W::LocalGet(SEARCH),
            W::Call(index),
            W::LocalTee(END),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(BEGIN),
            W::Call(tail),
            W::Call(trim),
            W::LocalSet(slot),
            W::Br(2),
            W::End,
            W::LocalGet(END),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(SEARCH),
            W::LocalGet(END),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(END),
            W::I32Const(1),
            W::I32Sub,
            W::Call(char_at),
            W::I32Const(92),
            W::I32Eq,
            W::BrIf(1),
            W::End,
            W::End,
        ]);
        if slot == 4 {
            c.extend(exceptions::throw_new(
                l.exception(Builtin::Servlet(Class::JspTagException)),
            ));
        } else {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(BEGIN),
                W::LocalGet(END),
                W::Call(slice),
                W::Call(trim),
                W::LocalSet(slot),
                W::LocalGet(SEARCH),
                W::LocalSet(BEGIN),
            ]);
        }
    }
    c.extend([W::End,W::LocalGet(1),W::LocalGet(2),W::LocalGet(3),W::LocalGet(4),
        W::Call(static_call(class,Builtin::Servlet(Class::SqlSource),"create","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljavax/sql/DataSource;",l)?)]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

// As in SAX driver discovery, unrestricted Class.newInstance would link
// every public constructor in the WAR, including unrelated tag libraries.
// Local 1 starts as a binary name and becomes a Driver (or remains null).
fn load_driver<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use std::collections::BTreeSet;
    let graph = l.classes.bean_subtypes(|_| {});
    let mut pending = vec!["java/sql/Driver".to_owned()];
    let mut candidates = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if candidates.insert(name.clone()) {
            pending.extend(graph.get(&name).into_iter().flatten().cloned());
        }
    }
    candidates.remove("java/sql/Driver");
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    exceptions::open_catch(c);
    for name in candidates {
        if !l.classes.bean_file(&name).is_some_and(|file| {
            file.access & (PUBLIC | ABSTRACT | INTERFACE) == PUBLIC
                && file
                    .methods
                    .iter()
                    .any(|m| m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0)
        }) {
            continue;
        }
        let ty = l.allocate(class, &name)?;
        let init = l
            .construct(
                ty,
                &MethodRef {
                    class: name.clone(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                ty,
                ty,
            )?
            .context("JDBC driver constructor")?;
        c.extend([
            W::Call(word(&name.replace('/', "."), l)),
            W::LocalGet(1),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(l.initialize(ty)),
            l.new_object(ty),
            W::LocalTee(1),
            W::Call(init),
            W::Br(3),
            W::End,
        ]);
    }
    exceptions::throw_new_with_message(
        l.exception(Builtin::ClassNotFoundException),
        W::LocalGet(1),
        c,
    );
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(1),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            l.builtin_instance(Builtin::Exception),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::Servlet(Class::JspTagException)),
        W::LocalGet(1),
        W::Call(word("Cannot create JDBC driver", l)),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End]);
    Ok(())
}
