//! Standalone relation objects, also exposed as standard MBeans.
use super::*;
mod read;
mod write;
use crate::wasm::bytecode::boxing::Primitive;
use types::MAP;
pub(super) const SHORT: &str = "(Ljava/lang/String;Ljavax/management/ObjectName;Ljava/lang/String;Ljavax/management/relation/RoleList;)V";
const FULL: &str = "(Ljava/lang/String;Ljavax/management/ObjectName;Ljavax/management/MBeanServer;Ljava/lang/String;Ljavax/management/relation/RoleList;)V";
const ALL: &str = "()Ljava/util/List;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const BOOL: Builtin = Builtin::Wrapper(Primitive::Boolean);
const INT_BOX: Builtin = Builtin::Wrapper(Primitive::Int);
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const ROLE: Builtin = builtin(Role);
pub(super) const ROLES: u32 = 4;
pub(super) const OWNER: u32 = 6;
const FLAG: u32 = 5;
const SERVER: u32 = 2;
const SERVICE: u32 = 1;
const TYPE: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Init(bool),
    Get(u32),
    Pre,
    Empty,
    Flag,
    Set,
    All,
    Refs,
    Many(bool),
    Read(bool),
    Write(bool),
    Unregister,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (RelationSupport,"<init>",SHORT|FULL)=>Self::Init(descriptor==FULL),
        (RelationSupport,"preRegister","(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;")=>Self::Pre,
        (RelationSupport,"postRegister","(Ljava/lang/Boolean;)V")=>Self::Empty,
        (RelationSupport,"preDeregister"|"postDeregister","()V")=>Self::Empty,
        (RelationSupport|RelationSupportMBean,"isInRelationService","()Ljava/lang/Boolean;")=>Self::Flag,
        (RelationSupport|RelationSupportMBean,"setRelationServiceManagementFlag","(Ljava/lang/Boolean;)V")=>Self::Set,
        (Relation|RelationSupport,"getRelationId",STR)=>Self::Get(0),
        (Relation|RelationSupport,"getRelationServiceName","()Ljavax/management/ObjectName;")=>Self::Get(SERVICE),
        (Relation|RelationSupport,"getRelationTypeName",STR)=>Self::Get(TYPE),
        (Relation|RelationSupport,"retrieveAllRoles","()Ljavax/management/relation/RoleList;")=>Self::All,
        (Relation|RelationSupport,"getReferencedMBeans","()Ljava/util/Map;")=>Self::Refs,
        (Relation|RelationSupport,"setRole","(Ljavax/management/relation/Role;)V")=>Self::Write(false),
        (Relation|RelationSupport,"setRoles","(Ljavax/management/relation/RoleList;)Ljavax/management/relation/RoleResult;")=>Self::Write(true),
        (Relation|RelationSupport,"handleMBeanUnregistration","(Ljavax/management/ObjectName;Ljava/lang/String;)V")=>Self::Unregister,
        (Relation|RelationSupport,"getRoles","([Ljava/lang/String;)Ljavax/management/relation/RoleResult;")=>Self::Many(false),
        (Relation|RelationSupport,"getAllRoles","()Ljavax/management/relation/RoleResult;")=>Self::Many(true),
        (Relation|RelationSupport,"getRoleCardinality","(Ljava/lang/String;)Ljava/lang/Integer;")=>Self::Read(false),
        (Relation|RelationSupport,"getRole","(Ljava/lang/String;)Ljava/util/List;")=>Self::Read(true),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Init(full) => return init(full, class, l, c),
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Pre => {
                store(class, SERVER, 1, c);
                c.push(W::LocalGet(2));
            }
            Self::Empty => {}
            Self::Flag => {
                field(class, FLAG, 0, c);
                c.push(W::Call(static_call(
                    class,
                    BOOL,
                    "valueOf",
                    "(Z)Ljava/lang/Boolean;",
                    l,
                )?));
            }
            Self::Set => {
                required(1, INVALID, l, c);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::Call(virtual_call(BOOL, "booleanValue", "()Z", l)?),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: FLAG,
                    },
                ]);
            }
            Self::Write(many) => return write::emit(many, false, class, l, c),
            Self::Unregister => return write::emit(false, true, class, l, c),
            Self::Read(value) => return read::one(value, class, l, c),
            Self::Many(all) => return read::many(all, class, l, c),
            Self::Refs => return references(class, l, c),
            Self::All => {
                // A fresh RoleList, with the stored Role instances as its elements.
                let (list, new_list) =
                    collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
                let (ty, init) = collections::constructor(class, builtin(RoleList), SET_LIST, l)?;
                c.extend([W::StructNewDefault(list), W::LocalTee(1)]);
                field(class, ROLES, 0, c);
                c.extend([
                    W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
                    W::Call(new_list),
                    W::StructNewDefault(ty),
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::Call(init),
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn loop_start<R: Read + Seek>(
    collection: Builtin,
    cursor: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(virtual_call(
            collection,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITER, "next", ITEM, l)?),
    ]);
    Ok(())
}
fn init<R: Read + Seek>(
    full: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP_LOCAL: u32 = 6;
    const ROLE_LOCAL: u32 = 8;
    const KEY: u32 = 9;
    const TEMP: u32 = 10;
    let list = if full { 5 } else { 4 };
    for arg in 1..list {
        required(arg, INVALID, l, c);
    }
    store(class, 0, 1, c);
    store(class, SERVICE, 2, c);
    if full {
        store(class, SERVER, 3, c);
    }
    store(class, TYPE, list - 1, c);
    let (map, init) = collections::constructor(class, MAP, "()V", l)?;
    c.extend([
        W::StructNewDefault(map),
        W::LocalTee(MAP_LOCAL),
        W::Call(init),
    ]);
    store(class, ROLES, MAP_LOCAL, c);
    c.extend([
        W::LocalGet(list),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(list),
        W::Call(virtual_call(builtin(RoleList), "asList", ALL, l)?),
    ]);
    loop_start(LIST, 7, l, c)?;
    c.push(W::LocalSet(ROLE_LOCAL));
    nonnull(ROLE_LOCAL, l, c);
    c.extend([
        W::LocalGet(MAP_LOCAL),
        W::LocalGet(ROLE_LOCAL),
        W::Call(virtual_call(ROLE, "getRoleName", STR, l)?),
        W::LocalTee(KEY),
        W::Call(virtual_call(
            MAP,
            "containsKey",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::Call(word("Role name ", l)),
        W::LocalGet(KEY),
        W::Call(word(" used for two roles.", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEMP),
    ]);
    exceptions::throw_new_with_message(
        l.exception(builtin(InvalidRoleValueException)),
        W::LocalGet(TEMP),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(MAP_LOCAL),
        W::LocalGet(KEY),
        W::LocalGet(ROLE_LOCAL),
        W::Call(virtual_call(ROLE, "clone", ITEM, l)?),
    ]);
    let role = l.classes.load_builtin(ROLE);
    l.checked_cast(role, TEMP, c);
    c.extend([
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD; (TEMP - list) as usize])
}
fn references<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const CURRENT: u32 = 3;
    const KEY: u32 = 4;
    const OBJECT: u32 = 6;
    const NAMES: u32 = 7;
    let (map, init) = collections::constructor(class, MAP, "()V", l)?;
    let (list, new_list) = collections::constructor(class, ARRAY_LIST, "()V", l)?;
    c.extend([W::StructNewDefault(map), W::LocalTee(OUT), W::Call(init)]);
    field(class, ROLES, 0, c);
    c.push(W::Call(virtual_call(
        MAP,
        "values",
        "()Ljava/util/Collection;",
        l,
    )?));
    loop_start(
        Builtin::Collections(collections::Class::Collection),
        2,
        l,
        c,
    )?;
    c.extend([
        W::LocalTee(CURRENT),
        W::Call(virtual_call(ROLE, "getRoleName", STR, l)?),
        W::LocalSet(KEY),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(ROLE, "getRoleValue", ALL, l)?),
    ]);
    loop_start(LIST, 5, l, c)?;
    let name = l.classes.load_builtin(super::super::super::NAME);
    l.checked_cast(name, OBJECT, c);
    c.extend([
        W::LocalSet(OBJECT),
        W::LocalGet(OUT),
        W::LocalGet(OBJECT),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(NAMES),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(NAMES),
        W::Call(new_list),
        W::LocalGet(OUT),
        W::LocalGet(OBJECT),
        W::LocalGet(NAMES),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::End,
        W::LocalGet(NAMES),
        W::LocalGet(KEY),
        W::Call(virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
    ]);
    Ok(vec![PAYLOAD; 7])
}
