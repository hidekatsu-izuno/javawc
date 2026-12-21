//! Guarded values, URI configuration parameters and unresolved permission values.
use super::{Class, Class::*, permission, source};
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::{object_string, word},
    documents::{field, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const TEXT: &str = "()Ljava/lang/String;";
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const E: BlockType = BlockType::Empty;
const CERTS: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    GuardInit,
    Access,
    UriInit,
    Get(u32),
    Init,
    Certificates,
    False,
    Empty,
    Text,
    Equal,
    Hash,
    Collection,
    CollectionInit,
    Add,
    Elements,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (GuardedObject,"<init>","(Ljava/lang/Object;Ljava/security/Guard;)V")=>Self::GuardInit,
        (GuardedObject,"getObject","()Ljava/lang/Object;")=>Self::Access,
        (UriParameter,"<init>","(Ljava/net/URI;)V")=>Self::UriInit,
        (UriParameter,"getURI","()Ljava/net/URI;")=>Self::Get(0),
        (UnresolvedPermission,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/security/cert/Certificate;)V")=>Self::Init,
        (UnresolvedPermission,"getUnresolvedType",TEXT)=>Self::Get(0),
        (UnresolvedPermission,"getUnresolvedName",TEXT)=>Self::Get(1),
        (UnresolvedPermission,"getUnresolvedActions",TEXT)=>Self::Get(2),
        (UnresolvedPermission,"getUnresolvedCerts","()[Ljava/security/cert/Certificate;")=>Self::Certificates,
        (UnresolvedPermission,"getActions",TEXT)=>Self::Empty,
        (UnresolvedPermission | UnresolvedPermissionCollection,"implies","(Ljava/security/Permission;)Z")=>Self::False,
        (UnresolvedPermission,"equals","(Ljava/lang/Object;)Z")=>Self::Equal,
        (UnresolvedPermission,"hashCode","()I")=>Self::Hash,
        (UnresolvedPermission,"toString",TEXT)=>Self::Text,
        (UnresolvedPermission,"newPermissionCollection","()Ljava/security/PermissionCollection;")=>Self::Collection,
        (UnresolvedPermissionCollection,"<init>","()V")=>Self::CollectionInit,
        (UnresolvedPermissionCollection,"add","(Ljava/security/Permission;)V")=>Self::Add,
        (UnresolvedPermissionCollection,"elements","()Ljava/util/Enumeration;")=>Self::Elements,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::GuardInit => {
                permission::store(class, 0, 0, LocalGet(1), c);
                permission::store(class, 1, 0, LocalGet(2), c);
            }
            Self::Access => {
                field(class, 1, 0, c);
                c.extend([LocalTee(1), RefIsNull, I32Eqz, If(E), LocalGet(1)]);
                field(class, 0, 0, c);
                c.extend([
                    Call(virtual_call(
                        Guard.builtin(),
                        "checkGuard",
                        "(Ljava/lang/Object;)V",
                        l,
                    )?),
                    End,
                ]);
                field(class, 0, 0, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::UriInit | Self::Init => {
                c.extend([LocalGet(1), RefIsNull, If(E)]);
                let msg = if matches!(self, Self::UriInit) {
                    "invalid null URI"
                } else {
                    "type can't be null"
                };
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NullPointerException),
                    Call(word(msg, l)),
                    c,
                );
                c.push(End);
                permission::store(class, 0, 0, LocalGet(1), c);
                if matches!(self, Self::Init) {
                    permission::store(class, 1, 0, LocalGet(2), c);
                    permission::store(class, 2, 0, LocalGet(3), c);
                    c.push(LocalGet(4));
                    source::clone_array(4, l, c);
                    c.push(LocalSet(4));
                    permission::store(class, CERTS, 0, LocalGet(4), c);
                }
            }
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Certificates => {
                field(class, CERTS, 0, c);
                source::clone_array(1, l, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::False => c.push(I32Const(0)),
            Self::Empty => c.push(Call(word("", l))),
            Self::Text => {
                for i in 0..3 {
                    c.push(Call(word(if i == 0 { "(unresolved " } else { " " }, l)));
                    field(class, i, 0, c);
                    c.push(LocalSet(1));
                    object_string(1, l, c)?;
                }
                c.extend([Call(word(")", l)), Call(l.concatenate_strings(7))]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Hash => {
                let hash = static_call(
                    class,
                    Builtin::Objects,
                    "hashCode",
                    "(Ljava/lang/Object;)I",
                    l,
                )?;
                let modern = l.classes.target_release() >= 25;
                c.push(I32Const(i32::from(modern)));
                for i in 0..3 {
                    if modern {
                        c.extend([I32Const(31), I32Mul]);
                    }
                    field(class, i, 0, c);
                    c.extend([Call(hash), if modern { I32Add } else { I32Xor }]);
                }
            }
            Self::Equal => {
                let eq = static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?;
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for i in 0..3 {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.extend([Call(eq), I32Eqz, If(E), I32Const(0), Return, End]);
                }
                field(class, CERTS, 0, c);
                c.push(LocalSet(2));
                field(class, CERTS, 1, c);
                c.push(LocalSet(3));
                c.extend([
                    LocalGet(2),
                    RefIsNull,
                    LocalGet(3),
                    RefIsNull,
                    I32Or,
                    If(E),
                    LocalGet(2),
                    LocalGet(3),
                    RefEq,
                    Return,
                    End,
                ]);
                let array = l.classes.load("[Ljava/security/cert/Certificate;")?;
                source::same_members(array, eq, true, c);
                c.extend([LocalGet(2), LocalGet(3), LocalSet(2), LocalSet(3)]);
                source::same_members(array, eq, true, c);
                c.push(I32Const(1));
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    ValType::I32,
                ]);
            }
            Self::Collection | Self::CollectionInit => {
                let init = matches!(self, Self::CollectionInit);
                let (ty, ctor) = collections::constructor(
                    class,
                    if init {
                        LIST
                    } else {
                        UnresolvedPermissionCollection.builtin()
                    },
                    "()V",
                    l,
                )?;
                c.extend([StructNewDefault(ty), LocalTee(1), Call(ctor)]);
                if init {
                    permission::store(class, 1, 0, LocalGet(1), c);
                } else {
                    c.push(LocalGet(1));
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Add => {
                let ty = l.classes.load_builtin(UnresolvedPermission.builtin());
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(ty)),
                    I32Eqz,
                    If(E),
                ]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(End);
                field(class, 1, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
                    Drop,
                ]);
            }
            Self::Elements => {
                field(class, 1, 0, c);
                c.push(Call(static_call(
                    class,
                    Builtin::Collections(Collection::Collections),
                    "enumeration",
                    "(Ljava/util/Collection;)Ljava/util/Enumeration;",
                    l,
                )?));
            }
        }
        Ok(vec![])
    }
}
