//! In-memory JNDI directory values. Attribute values keep insertion order, even
//! when the API enforces uniqueness. Attributes retain the original ID spelling.
mod api;
mod attributes;
mod search;
use super::{
    Body, collections, concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC};
use Class::*;
use anyhow::Result;
pub(super) use api::{Class, method_exceptions, signature};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
pub(super) const BINDINGS: i32 = 2;
const INT: ValType = ValType::I32;
const VECTOR: Builtin = Builtin::Collections(collections::Class::Vector);
const ATTR: Builtin = Builtin::JndiDir(Attribute);
const BASIC: Builtin = Builtin::JndiDir(BasicAttribute);
const TEXT: &str = "()Ljava/lang/String;";
const OBJ: &str = "()Ljava/lang/Object;";
const GET: &str = "(I)Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)Z";
fn contract(n: &str) -> Builtin {
    Builtin::by_name(n).expect("JNDI type")
}
impl Class {
    pub(super) fn since(self) -> u16 {
        match self {
            LdapDnsProvider | LdapDnsProviderResult => 12,
            _ => 8,
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Attribute | Attributes | DirContext => PUBLIC | INTERFACE | ABSTRACT,
            LdapDnsProvider => PUBLIC | ABSTRACT,
            LdapDnsProviderResult => PUBLIC | FINAL,
            Cursor => 0,
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        if self == InitialDirContext {
            Builtin::Jndi(super::jndi::Class::Initial)
        } else if self == SearchResult {
            contract("javax/naming/Binding")
        } else {
            Builtin::Object
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Attribute | Attributes => vec![Builtin::Cloneable, Builtin::Serializable],
            BasicAttribute => vec![ATTR],
            BasicAttributes => vec![Builtin::JndiDir(Attributes)],
            InitialDirContext => vec![Builtin::JndiDir(DirContext)],
            DirContext => vec![contract("javax/naming/Context")],
            Cursor => vec![contract("javax/naming/NamingEnumeration")],
            SearchResult | LdapDnsProvider | LdapDnsProviderResult => vec![],
            _ => vec![Builtin::Serializable],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            BasicAttribute | BasicAttributes => &[PAYLOAD, PAYLOAD, INT],
            Cursor => &[PAYLOAD, INT, INT],
            SearchControls => &[INT, ValType::I64, INT, PAYLOAD, INT, INT],
            SearchResult => &[PAYLOAD],
            LdapDnsProviderResult => &[PAYLOAD; 2],
            ModificationItem => &[INT, PAYLOAD],
            _ => &[],
        }
    }
    pub(super) fn instance_fields(self) -> &'static [(u16, &'static str, &'static str)] {
        match self {
            BasicAttribute => &[
                (4, "attrID", "Ljava/lang/String;"),
                (132, "values", "Ljava/util/Vector;"),
                (4, "ordered", "Z"),
            ],
            _ => &[],
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
    flags: u16,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        api::entries(owner)
            .iter()
            .find(|&&(a, b, _)| (a, b) == (n, d))
            .map(|&(name, desc, flags)| Self {
                owner,
                name,
                desc,
                flags,
            })
    }
    pub(super) fn since(self) -> u16 {
        self.owner.since()
    }
    pub(super) fn access(self) -> u16 {
        self.flags
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = match self.owner {
            Attribute | Attributes | DirContext => {
                throw(Builtin::AbstractMethodError, l, c);
                vec![]
            }
            LdapDnsProvider | LdapDnsProviderResult => {
                match (self.owner, self.name) {
                    (LdapDnsProvider, "<init>") => {}
                    (LdapDnsProvider, _) => throw(Builtin::AbstractMethodError, l, c),
                    (_, "getDomainName") => field(class, 0, 0, c),
                    (_, "getEndpoints") => field(class, 1, 0, c),
                    (_, "<init>") => {
                        // Preserve order and duplicates while taking an immutable snapshot.
                        let copy = static_call(
                            class,
                            Builtin::Collections(collections::Class::List),
                            "copyOf",
                            "(Ljava/util/Collection;)Ljava/util/List;",
                            l,
                        )?;
                        c.extend([
                            W::LocalGet(1),
                            W::RefIsNull,
                            W::If(BlockType::Empty),
                            word("", l),
                            W::LocalSet(1),
                            W::End,
                        ]);
                        put(class, 0, W::LocalGet(1), c);
                        c.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(2),
                            W::Call(copy),
                            store(class, 1),
                        ]);
                    }
                    _ => unreachable!(),
                }
                vec![]
            }
            InitialDirContext => initial(self, class, l, c)?,
            BasicAttribute | BasicAttributes | Cursor => attributes::emit(self, class, l, c)?,
            _ => search::emit(self, class, l, c)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn put(class: u32, index: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class), value, store(class, index)])
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn init<R: Read + Seek>(
    class: u32,
    kind: Builtin,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    let owner = l.builtin_instance(kind);
    // A super constructor receives this subclass instance. In particular,
    // InitialContext(boolean) is protected across the package boundary.
    let receiver = if l.classes.is_subclass(class, owner) {
        class
    } else {
        owner
    };
    Ok(W::Call(
        l.construct(
            class,
            &MethodRef {
                class: kind.name().into(),
                name: "<init>".into(),
                descriptor: desc.into(),
            },
            owner,
            receiver,
        )?
        .expect("JNDI constructor"),
    ))
}
fn word<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn call<R: Read + Seek>(kind: Builtin, n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, n, d, l)?))
}
fn object<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    call(Builtin::Object, "toString", TEXT, l)
}
fn check<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}

// Directory operations dispatch on the provider selected by InitialContext.
// Check the selected context before passing through the original arguments.
fn initial<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let args = l.signature(m.desc)?.params.len() as u32;
    let parent = InitialDirContext.parent();
    c.push(W::LocalGet(0));
    if m.name == "<init>" {
        for i in 1..=args {
            c.push(W::LocalGet(i))
        }
        c.push(init(class, parent, m.desc, l)?);
        return Ok(vec![]);
    }
    if m.name == "getAttributes" && args == 1 {
        let desc = m.desc.replacen(')', "[Ljava/lang/String;)", 1);
        c.extend([
            W::LocalGet(1),
            W::RefNull(NULL_REF),
            call(Builtin::JndiDir(InitialDirContext), m.name, &desc, l)?,
        ]);
        return Ok(vec![]);
    }
    let desc = if m.desc.starts_with("(Ljavax/naming/Name;") {
        "(Ljavax/naming/Name;)Ljavax/naming/Context;"
    } else {
        "(Ljava/lang/String;)Ljavax/naming/Context;"
    };
    let api = Builtin::JndiDir(DirContext);
    let ty = l.classes.load_builtin(api);
    let context = args + 1;
    c.extend([
        W::LocalGet(1),
        W::Call(super::jndi::context_call(
            "getURLOrDefaultInitCtx",
            desc,
            l,
        )?),
        W::LocalTee(context),
        W::RefIsNull,
    ]);
    check(contract("javax/naming/NoInitialContextException"), l, c);
    c.push(W::LocalGet(context));
    l.type_test(ty, c);
    c.push(W::I32Eqz);
    check(contract("javax/naming/NotContextException"), l, c);
    c.push(W::LocalGet(context));
    for i in 1..=args {
        c.push(W::LocalGet(i))
    }
    c.push(call(api, m.name, m.desc, l)?);
    Ok(vec![PAYLOAD])
}
