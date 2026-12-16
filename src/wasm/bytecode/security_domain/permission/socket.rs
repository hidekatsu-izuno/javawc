//! Guest storage for declarative SocketPermission and URLPermission objects.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{collections, documents::nonnull, standard},
};
const RULE: u32 = 1;
const ACTIONS: u32 = 2;
const HASH: u32 = 3;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init { url: bool, default_actions: bool },
    Actions,
    Hash,
    Compare { url: bool, equal: bool },
    NewCollection,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (Class::UrlPermission,"<init>",STRING)=>Self::Init{url:true, default_actions:true},
        (Class::SocketPermission | Class::UrlPermission,"<init>",STRINGS)=>Self::Init{url:class==Class::UrlPermission, default_actions:false},
        (Class::SocketPermission | Class::UrlPermission,"getActions",TEXT)=>Self::Actions,
        (Class::SocketPermission | Class::UrlPermission,"hashCode","()I")=>Self::Hash,
        (Class::SocketPermission | Class::UrlPermission,"equals",EQUALS)=>Self::Compare{url:class==Class::UrlPermission, equal:true},
        (Class::SocketPermission | Class::UrlPermission,"implies",IMPLIES)=>Self::Compare{url:class==Class::UrlPermission, equal:false},
        (Class::SocketPermission,"newPermissionCollection",COLLECTION)=>Self::NewCollection,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init {
                url,
                default_actions,
            } => {
                nonnull(1, l, c);
                let mut locals = vec![];
                if default_actions {
                    locals.push(PAYLOAD);
                    c.extend([W::Call(concat::word("*:*", l)), W::LocalSet(2)]);
                } else {
                    nonnull(2, l, c);
                }
                let string = l.runtime_string();
                let chars = l.classes.load("[C")?;
                for index in [1, 2] {
                    c.extend(standard::text(index, string, chars))
                }
                c.extend([
                    W::Call(l.import(if url {
                        Import::UrlPermissionOpen
                    } else {
                        Import::SocketPermissionOpen
                    })),
                    W::LocalSet(4),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(2),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(1),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                error(
                    Builtin::IllegalArgumentException,
                    if url {
                        "invalid URL permission"
                    } else {
                        "invalid socket permission"
                    },
                    l,
                    c,
                );
                c.push(W::End);
                for (slot, index) in [(NAME, 1), (RULE, 3), (ACTIONS, 2), (HASH, 4)] {
                    store(class, slot, 0, W::LocalGet(index), c)
                }
                locals.extend([ValType::Ref(wasm_encoder::RefType::EXTERNREF), ValType::I32]);
                return Ok(locals);
            }
            Self::Actions => field(class, ACTIONS, 0, c),
            Self::Hash => field(class, HASH, 0, c),
            Self::Compare { url, equal } => {
                reject_different_class(l, c);
                for index in [0, 1] {
                    field(class, RULE, index, c);
                    c.push(W::RefAsNonNull)
                }
                c.extend([
                    W::I32Const(i32::from(equal)),
                    W::Call(l.import(if url {
                        Import::UrlPermissionImplies
                    } else {
                        Import::SocketPermissionImplies
                    })),
                ])
            }
            Self::NewCollection => {
                let owner = Class::PermissionsHash.builtin();
                let caller = l.classes.load_builtin(owner);
                let (t, init) = collections::constructor(caller, owner, "()V", l)?;
                c.extend([
                    W::StructNewDefault(t),
                    W::LocalTee(1),
                    W::Call(init),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
