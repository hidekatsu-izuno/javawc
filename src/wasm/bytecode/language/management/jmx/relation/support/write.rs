//! Single and bulk writes share the same validation and publication order.
//! Internal relations dispatch directly. Standalone ones use the MBean server.
use super::*;
const INPUT: u32 = 3;
const KEY: u32 = 4;
const OLD: u32 = 5;
const OWNER_LOCAL: u32 = 6;
const TEMP: u32 = 7;
const FLAG_LOCAL: u32 = 8;
const ERROR: u32 = 9;
const STATUS: u32 = 10;
const GOOD: u32 = 11;
const BAD: u32 = 12;
const CURSOR: u32 = 13;
const CHECK: &str =
    "(Ljavax/management/relation/Role;Ljava/lang/String;Ljava/lang/Boolean;)Ljava/lang/Integer;";
const INVOKE: &str = "(Ljavax/management/ObjectName;Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;";
const SERVICE_API: Builtin = builtin(RelationService);

pub(super) fn emit<R: Read + Seek>(
    many: bool,
    unregister: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    required(1, INVALID, l, c);
    if unregister {
        required(2, INVALID, l, c);
        without_reference(class, l, c)?;
    } else if many {
        for (kind, slot) in [(RoleList, GOOD), (RoleUnresolvedList, BAD)] {
            let (ty, init) = collections::constructor(class, builtin(kind), "()V", l)?;
            c.extend([W::StructNewDefault(ty), W::LocalTee(slot), W::Call(init)]);
        }
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(builtin(RoleList), "asList", ALL, l)?),
        ]);
        loop_start(LIST, CURSOR, l, c)?;
        c.push(W::LocalSet(INPUT));
        required(INPUT, INVALID, l, c);
    } else {
        c.extend([W::LocalGet(1), W::LocalSet(INPUT)]);
    }
    c.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(ROLE, "getRoleName", STR, l)?),
        W::LocalSet(KEY),
    ]);
    field(class, ROLES, 0, c);
    c.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::Call(static_call(
            class,
            BOOL,
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?),
        W::LocalSet(FLAG_LOCAL),
        W::LocalGet(TEMP),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(TEMP),
        W::Call(virtual_call(ROLE, "getRoleValue", ALL, l)?),
        W::End,
        W::LocalSet(OLD),
    ]);
    field(class, OWNER, 0, c);
    c.push(W::LocalSet(OWNER_LOCAL));
    invoke("checkRoleWriting", class, l, c)?;
    c.extend([
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FLAG_LOCAL),
        W::Call(virtual_call(BOOL, "booleanValue", "()Z", l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Listeners querying the relation during the callback see the old value.
    invoke("sendRoleUpdateNotification", class, l, c)?;
    invoke("updateRoleMap", class, l, c)?;
    c.push(W::End);
    field(class, ROLES, 0, c);
    c.extend([
        W::LocalGet(KEY),
        W::LocalGet(INPUT),
        W::Call(virtual_call(ROLE, "clone", ITEM, l)?),
    ]);
    let role = l.classes.load_builtin(ROLE);
    l.checked_cast(role, TEMP, c);
    c.extend([W::Call(virtual_call(MAP, "put", PUT, l)?), W::Drop]);
    if many {
        let (bad, init) =
            collections::constructor(class, builtin(RoleUnresolved), UNRESOLVED_INIT, l)?;
        c.extend([
            W::LocalGet(GOOD),
            W::LocalGet(INPUT),
            W::Call(virtual_call(
                builtin(RoleList),
                "add",
                "(Ljavax/management/relation/Role;)V",
                l,
            )?),
            W::Else,
            W::StructNewDefault(bad),
            W::LocalTee(TEMP),
            W::LocalGet(KEY),
            W::LocalGet(INPUT),
            W::Call(virtual_call(ROLE, "getRoleValue", ALL, l)?),
            W::LocalGet(STATUS),
            W::Call(init),
            W::LocalGet(BAD),
            W::LocalGet(TEMP),
            W::Call(virtual_call(
                builtin(RoleUnresolvedList),
                "add",
                "(Ljavax/management/relation/RoleUnresolved;)V",
                l,
            )?),
            W::End,
            W::Br(0),
            W::End,
            W::End,
        ]);
        let (result, init) = collections::constructor(
            class,
            builtin(RoleResult),
            "(Ljavax/management/relation/RoleList;Ljavax/management/relation/RoleUnresolvedList;)V",
            l,
        )?;
        c.extend([
            W::StructNewDefault(result),
            W::LocalTee(TEMP),
            W::LocalGet(GOOD),
            W::LocalGet(BAD),
            W::Call(init),
            W::LocalGet(TEMP),
        ]);
    } else {
        c.push(W::Else);
        role_error(STATUS, KEY, TEMP, l, c);
        c.push(W::End);
    }
    let args = if unregister { 3 } else { 2 };
    let mut locals = vec![PAYLOAD; (STATUS - args) as usize];
    locals.push(INT);
    if many {
        locals.extend([PAYLOAD; 3]);
    }
    Ok(locals)
}

fn without_reference<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, ROLES, 0, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(TEMP),
        W::RefIsNull,
    ]);
    types::named_error(RoleNotFoundException, "No role with name ", 2, TEMP, l, c);
    let (list, copy) = collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
    let (role, init) = collections::constructor(class, ROLE, ROLE_INIT, l)?;
    c.extend([
        W::StructNewDefault(list),
        W::LocalTee(OLD),
        W::LocalGet(TEMP),
        W::Call(virtual_call(ROLE, "getRoleValue", ALL, l)?),
        W::Call(copy),
        W::LocalGet(OLD),
        W::LocalGet(1),
        W::Call(virtual_call(
            ARRAY_LIST,
            "remove",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::Drop,
        W::StructNewDefault(role),
        W::LocalTee(INPUT),
        W::LocalGet(2),
        W::LocalGet(OLD),
        W::Call(init),
    ]);
    Ok(())
}
fn args(check: bool, class: u32, c: &mut Vec<W<'static>>) {
    if check {
        c.push(W::LocalGet(INPUT));
        field(class, TYPE, 0, c);
        c.push(W::LocalGet(FLAG_LOCAL));
    } else {
        field(class, 0, 0, c);
        c.extend([W::LocalGet(INPUT), W::LocalGet(OLD)]);
    }
}
fn invoke<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let check = name == "checkRoleWriting";
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(OWNER_LOCAL),
        W::RefIsNull,
        W::If(if check {
            BlockType::Result(PAYLOAD)
        } else {
            BlockType::Empty
        }),
    ]);
    field(class, SERVER, 0, c);
    c.push(W::LocalSet(TEMP));
    nonnull(TEMP, l, c);
    c.push(W::LocalGet(TEMP));
    field(class, SERVICE, 0, c);
    c.push(W::Call(word(name, l)));
    args(check, class, c);
    c.push(W::ArrayNewFixed {
        array_type_index: l.classes.load("[Ljava/lang/Object;")?,
        array_size: 3,
    });
    let signature = if check {
        [
            "javax.management.relation.Role",
            "java.lang.String",
            "java.lang.Boolean",
        ]
    } else {
        [
            "java.lang.String",
            "javax.management.relation.Role",
            "java.util.List",
        ]
    };
    for ty in signature {
        c.push(W::Call(word(ty, l)));
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: 3,
        },
        W::Call(virtual_call(jmx(Jmx::Server), "invoke", INVOKE, l)?),
    ]);
    if !check {
        c.push(W::Drop);
    }
    c.extend([W::Else, W::LocalGet(OWNER_LOCAL)]);
    args(check, class, c);
    c.extend([
        W::Call(virtual_call(
            SERVICE_API,
            name,
            if check { CHECK } else { service::UPDATE_MAP },
            l,
        )?),
        W::End,
    ]);
    if check {
        c.extend([
            W::Call(virtual_call(INT_BOX, "intValue", "()I", l)?),
            W::LocalSet(STATUS),
        ]);
    }
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalSet(ERROR));
    for (kind, target) in [
        (
            jmx(Jmx::InstanceNotFound),
            builtin(RelationServiceNotRegisteredException),
        ),
        (jmx(Jmx::ReflectionException), Builtin::RuntimeException),
        (jmx(Jmx::MBeanException), Builtin::RuntimeException),
        (
            builtin(RelationTypeNotFoundException),
            Builtin::RuntimeException,
        ),
    ] {
        if !check && kind == builtin(RelationTypeNotFoundException) {
            continue;
        }
        c.push(W::LocalGet(ERROR));
        let id = l.classes.load_builtin(kind);
        l.type_test(id, c);
        c.push(W::If(BlockType::Empty));
        if kind == jmx(Jmx::MBeanException) {
            c.extend([
                W::LocalGet(ERROR),
                W::Call(virtual_call(
                    kind,
                    "getTargetException",
                    "()Ljava/lang/Exception;",
                    l,
                )?),
                W::LocalTee(ERROR),
            ]);
            let wrapped = l.classes.load_builtin(builtin(if check {
                RelationTypeNotFoundException
            } else {
                RelationNotFoundException
            }));
            l.type_test(wrapped, c);
            c.extend([
                W::If(BlockType::Empty),
                W::LocalGet(ERROR),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(ERROR),
            W::Call(virtual_call(Builtin::Throwable, "getMessage", STR, l)?),
            W::LocalSet(TEMP),
        ]);
        exceptions::throw_new_with_message(l.exception(target), W::LocalGet(TEMP), c);
        c.push(W::End);
    }
    c.extend([W::LocalGet(ERROR), W::Throw(exceptions::TAG), W::End]);
    Ok(())
}
