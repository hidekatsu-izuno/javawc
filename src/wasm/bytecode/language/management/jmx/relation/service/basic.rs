//! Basic relations are private RelationSupport objects. Publish only after
//! validation, and deliver removal notifications while the ID is still live.
use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::boxing::Primitive};
mod create;
pub(super) mod external;
mod references;
const SERVICE: Builtin = builtin(RelationService);
const BASIC: Builtin = builtin(RelationSupport);
const BOOLEAN: Builtin = Builtin::Wrapper(Primitive::Boolean);
const COLLECTION: Builtin = Builtin::Collections(collections::Class::Collection);
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const HAS: &str = "(Ljava/lang/Object;)Z";
const NULL: W<'static> = W::RefNull(NULL_REF);
const ENTRY: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Create,
    Add,
    Id,
    Search(bool),
    UpdateMap,
    Remove,
    Has,
    Ids,
    Find,
    External,
    Forward(&'static str, &'static str, bool),
    Notify(bool),
    NotifyUpdate,
}
fn active<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(SERVICE, "isActive", "()V", l)?),
    ]);
    Ok(())
}
impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Create | Self::Remove) {
            active(l, c)?;
        }
        if !matches!(self, Self::Ids) {
            required(
                1,
                if matches!(self, Self::Notify(false)) {
                    "Invalid parameter"
                } else {
                    INVALID
                },
                l,
                c,
            );
        }
        if matches!(self, Self::Create | Self::Forward(_, _, true)) {
            required(2, INVALID, l, c);
        }
        if matches!(
            self,
            Self::Forward("getRole" | "getRoles" | "setRole" | "setRoles", _, _)
        ) {
            active(l, c)?;
        }
        match self {
            Self::NotifyUpdate => prepare_update(class, l, c)?,
            Self::Search(assoc) => return references::search(assoc, class, l, c),
            Self::UpdateMap => return references::update(class, l, c),
            Self::Add => {
                active(l, c)?;
                return create::emit(true, class, l, c);
            }
            Self::Id => {
                field(class, EXTERNAL, 0, c);
                c.extend([W::LocalGet(1), W::Call(virtual_call(MAP, "get", GET, l)?)]);
                return Ok(vec![]);
            }
            Self::Create => return create::emit(false, class, l, c),
            Self::Has => {
                field(class, RELATIONS, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(INDEX, "containsKey", HAS, l)?),
                    W::Call(static_call(
                        class,
                        BOOLEAN,
                        "valueOf",
                        "(Z)Ljava/lang/Boolean;",
                        l,
                    )?),
                ]);
                return Ok(vec![]);
            }
            Self::Ids => {
                let (ty, init) =
                    collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                field(class, RELATIONS, 0, c);
                c.extend([
                    W::Call(virtual_call(INDEX, "keySet", "()Ljava/util/Set;", l)?),
                    W::Call(init),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Find => {
                field(class, TYPES, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "get", GET, l)?),
                    W::RefIsNull,
                ]);
                types::named_error(
                    RelationTypeNotFoundException,
                    "No relation type created in the Relation Service with the name ",
                    1,
                    2,
                    l,
                    c,
                );
                select(class, l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD; 3]);
            }
            _ => {}
        }
        field(class, RELATIONS, 0, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(INDEX, "get", GET, l)?),
            W::LocalTee(ENTRY),
            W::RefIsNull,
        ]);
        types::named_error(
            RelationNotFoundException,
            "No relation associated to relation id ",
            1,
            ENTRY,
            l,
            c,
        );
        let args = match self {
            Self::Forward(name, d, arg) => {
                external::object(ENTRY, l, c);
                c.extend([
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::If(if name == "setRole" {
                        BlockType::Empty
                    } else {
                        BlockType::Result(PAYLOAD)
                    }),
                ]);
                c.push(W::LocalGet(ENTRY));
                if arg {
                    c.push(W::LocalGet(2));
                }
                c.push(W::Call(virtual_call(BASIC, name, d, l)?));
                c.push(W::Else);
                external::forward(name, class, l, c)?;
                c.push(W::End);
                return Ok(vec![PAYLOAD; if arg { 4 } else { 5 }]);
            }
            Self::External => {
                external::object(ENTRY, l, c);
                2
            }
            Self::Remove => {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    NULL,
                    W::Call(virtual_call(
                        SERVICE,
                        "sendRelationRemovalNotification",
                        ROLE_INIT,
                        l,
                    )?),
                ]);
                field(class, EXTERNAL, 0, c);
                external::object(ENTRY, l, c);
                c.extend([W::Call(virtual_call(MAP, "remove", GET, l)?), W::Drop]);
                references::remove(class, l, c)?;
                field(class, RELATIONS, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(INDEX, "remove", GET, l)?),
                    W::Drop,
                ]);
                2
            }
            Self::Notify(_) | Self::NotifyUpdate => {
                notify(self, class, l, c)?;
                return Ok(vec![
                    PAYLOAD;
                    match self {
                        Self::Notify(true) => 3,
                        Self::Notify(false) => 2,
                        _ => 5,
                    }
                ]);
            }
            _ => unreachable!(),
        };
        Ok(vec![PAYLOAD; 4 - args])
    }
}
// Collect IDs before calling listeners, which can themselves mutate the registry.
fn select<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (ty, init) = collections::constructor(class, ARRAY_LIST, "()V", l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(2), W::Call(init)]);
    field(class, RELATIONS, 0, c);
    c.push(W::Call(virtual_call(
        INDEX,
        "values",
        "()Ljava/util/Collection;",
        l,
    )?));
    support::loop_start(COLLECTION, 3, l, c)?;
    c.extend([
        W::LocalTee(4),
        W::Call(virtual_call(BASIC, "getRelationTypeName", STR, l)?),
        W::LocalGet(1),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(4),
        W::Call(virtual_call(BASIC, "getRelationId", STR, l)?),
        W::Call(virtual_call(ARRAY_LIST, "add", HAS, l)?),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
pub(super) fn cascade<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    select(class, l, c)?;
    c.push(W::LocalGet(2));
    support::loop_start(LIST, 3, l, c)?;
    c.extend([
        W::LocalSet(4),
        W::LocalGet(0),
        W::LocalGet(4),
        W::Call(virtual_call(SERVICE, "removeRelation", SET_NAME, l)?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
// The common lookup reuses argument slot 3 for the relation. Preserve the
// old values and construct the message before consuming a sequence number.
const OLD: u32 = 5;
const ROLE_NAME: u32 = 6;
const NEW: u32 = 7;
const MESSAGE: u32 = 8;
fn prepare_update<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    required(2, INVALID, l, c);
    required(3, INVALID, l, c);
    let (list, copy) = collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
    let render = static_call(
        class,
        builtin(Role),
        "roleValueToString",
        "(Ljava/util/List;)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        W::StructNewDefault(list),
        W::LocalTee(OLD),
        W::LocalGet(3),
        W::Call(copy),
        W::LocalGet(2),
        W::Call(virtual_call(builtin(Role), "getRoleName", STR, l)?),
        W::LocalSet(ROLE_NAME),
        W::LocalGet(2),
        W::Call(virtual_call(builtin(Role), "getRoleValue", ALL, l)?),
        W::LocalTee(NEW),
        W::Call(render),
        W::LocalSet(MESSAGE),
        W::Call(word("Value of role ", l)),
        W::LocalGet(ROLE_NAME),
        W::Call(word(" has changed\nOld value:\n", l)),
        W::LocalGet(OLD),
        W::Call(render),
        W::Call(word("\nNew value:\n", l)),
        W::LocalGet(MESSAGE),
        W::Call(l.concatenate_strings(6)),
        W::LocalSet(MESSAGE),
    ]);
    Ok(())
}
fn notify<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (kind, prefix, desc) = match op {
        Op::Notify(true) => (
            "jmx.relation.creation.basic",
            Some("Creation of relation "),
            NOTICE,
        ),
        Op::Notify(false) => (
            "jmx.relation.removal.basic",
            Some("Removal of relation "),
            NOTICE,
        ),
        Op::NotifyUpdate => ("jmx.relation.update.basic", None, UPDATE),
        _ => unreachable!(),
    };
    let (ty, init) = collections::constructor(class, builtin(RelationNotification), desc, l)?;
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, SEQUENCE, 0, c);
    c.extend([
        W::I64Const(1),
        W::I64Add,
        W::StructSet {
            struct_type_index: class,
            field_index: SEQUENCE,
        },
        W::StructNewDefault(ty),
        W::LocalTee(4),
    ]);
    external::object(ENTRY, l, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(kind, l)),
        W::Else,
        W::Call(word(&kind.replace(".basic", ".mbean"), l)),
        W::End,
        W::LocalGet(0),
    ]);
    field(class, SEQUENCE, 0, c);
    c.extend([W::I32Const(0), W::Call(l.import(Import::SystemTime))]);
    if let Some(prefix) = prefix {
        c.extend([
            W::Call(word(prefix, l)),
            W::LocalGet(1),
            W::Call(l.concatenate_strings(2)),
        ]);
    } else {
        c.push(W::LocalGet(MESSAGE));
    }
    c.extend([
        W::LocalGet(1),
        W::LocalGet(ENTRY),
        W::Call(virtual_call(BASIC, "getRelationTypeName", STR, l)?),
    ]);
    external::object(ENTRY, l, c);
    match op {
        Op::Notify(create) => c.push(if create { NULL } else { W::LocalGet(2) }),
        Op::NotifyUpdate => c.extend([W::LocalGet(ROLE_NAME), W::LocalGet(NEW), W::LocalGet(OLD)]),
        _ => unreachable!(),
    }
    c.extend([
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(4),
        W::Call(virtual_call(
            jmx(Jmx::NotificationSupport),
            "sendNotification",
            "(Ljavax/management/Notification;)V",
            l,
        )?),
    ]);
    Ok(())
}
