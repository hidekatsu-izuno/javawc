//! Prepare and validate a private relation before making it visible.
use super::*;
const REL: u32 = 4;
const ROLES: u32 = 5;
const INFOS: u32 = 6;
const CURSOR: u32 = 7;
const CURRENT: u32 = 8;
const KEY: u32 = 9;
const TEMP: u32 = 10;
const STATUS: u32 = 11;

pub(super) fn emit<R: Read + Seek>(
    external: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if external {
        external::inspect(class, l, c)?;
    }
    let (ty, init) = collections::constructor(class, BASIC, support::SHORT, l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(REL), W::LocalGet(1)]);
    field(class, NAME, 0, c);
    c.extend([W::LocalGet(2), W::LocalGet(3), W::Call(init)]);
    field(class, RELATIONS, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(INDEX, "containsKey", HAS, l)?),
    ]);
    types::named_error(
        InvalidRelationIdException,
        "There is already a relation with id ",
        1,
        TEMP,
        l,
        c,
    );
    c.extend([
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(virtual_call(
            SERVICE,
            "getRoleInfos",
            "(Ljava/lang/String;)Ljava/util/List;",
            l,
        )?),
        W::LocalSet(INFOS),
    ]);
    field(ty, support::ROLES, REL, c);
    c.push(W::LocalSet(ROLES));
    // Validate supplied roles in input order, before checking missing roles.
    c.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
    ]);
    support::loop_start(LIST, CURSOR, l, c)?;
    c.extend([
        W::LocalTee(CURRENT),
        W::Call(virtual_call(builtin(Role), "getRoleName", STR, l)?),
        W::LocalSet(KEY),
    ]);
    validate(class, l, c)?;
    c.extend([W::Br(0), W::End, W::End, W::End]);

    c.push(W::LocalGet(INFOS));
    support::loop_start(LIST, CURSOR, l, c)?;
    c.extend([
        W::Call(virtual_call(builtin(RoleInfo), "getName", STR, l)?),
        W::LocalSet(KEY),
        W::LocalGet(ROLES),
        W::LocalGet(KEY),
        W::Call(virtual_call(MAP, "containsKey", HAS, l)?),
        W::BrIf(0),
    ]);
    let (role, new_role) = collections::constructor(class, builtin(Role), ROLE_INIT, l)?;
    c.extend([
        W::StructNewDefault(role),
        W::LocalTee(CURRENT),
        W::LocalGet(KEY),
        W::Call(static_call(
            class,
            Builtin::Collections(collections::Class::Collections),
            "emptyList",
            ALL,
            l,
        )?),
        W::Call(new_role),
    ]);
    validate(class, l, c)?;
    if external {
        external::begin(c);
        external::attribute_set(class, 12, "Role", CURRENT, TEMP, l, c)?;
        external::end("initialize", TEMP, l, c)?;
    }
    c.extend([
        W::LocalGet(ROLES),
        W::LocalGet(KEY),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(REL),
        cast(ty),
        W::LocalGet(0),
        W::StructSet {
            struct_type_index: ty,
            field_index: support::OWNER,
        },
    ]);
    if external {
        // Retain only the identifying metadata. The MBean owns the live roles.
        c.extend([
            W::LocalGet(REL),
            cast(ty),
            W::LocalGet(12),
            W::StructSet {
                struct_type_index: ty,
                field_index: OBJECT_NAME,
            },
            W::LocalGet(REL),
            cast(ty),
            NULL,
            W::StructSet {
                struct_type_index: ty,
                field_index: support::ROLES,
            },
        ]);
    }
    field(class, RELATIONS, 0, c);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(REL),
        W::Call(virtual_call(INDEX, "put", PUT, l)?),
        W::Drop,
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
    ]);
    support::loop_start(LIST, CURSOR, l, c)?;
    c.extend([
        W::LocalSet(CURRENT),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(CURRENT),
        W::Call(static_call(
            class,
            Builtin::Collections(collections::Class::Collections),
            "emptyList",
            ALL,
            l,
        )?),
        W::Call(virtual_call(SERVICE, "updateRoleMap", UPDATE_MAP, l)?),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            SERVICE,
            "sendRelationCreationNotification",
            SET_NAME,
            l,
        )?),
    ]);
    let mut locals = vec![PAYLOAD; if external { 9 } else { 7 }];
    locals.push(INT);
    if external {
        external::finish(class, l, c)?;
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn validate<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::LocalGet(0),W::LocalGet(CURRENT),W::LocalGet(2),W::I32Const(1),
        W::Call(static_call(class,BOOLEAN,"valueOf","(Z)Ljava/lang/Boolean;",l)?),
        W::Call(virtual_call(SERVICE,"checkRoleWriting","(Ljavax/management/relation/Role;Ljava/lang/String;Ljava/lang/Boolean;)Ljava/lang/Integer;",l)?),
        W::Call(virtual_call(Builtin::Wrapper(Primitive::Int),"intValue","()I",l)?),W::LocalTee(STATUS),W::I32Const(1),W::I32Eq]);
    types::named_error(
        RoleNotFoundException,
        "No role info for role ",
        KEY,
        TEMP,
        l,
        c,
    );
    role_error(STATUS, KEY, TEMP, l, c);
    Ok(())
}
