//! Shared lookup and read authorization for single and bulk role queries.
use super::*;
const KEY: u32 = 1;
const CURRENT: u32 = 2;
const TEMP: u32 = 3;
const RESULT: u32 = 4;
const STATUS: u32 = 5;
const NAMES: u32 = 6;
const GOOD: u32 = 7;
const BAD: u32 = 8;
const I: u32 = 9;
const INVOKE: &str = "(Ljavax/management/ObjectName;Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;";

fn lookup<R: Read + Seek>(
    authorize: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    required(KEY, INVALID, l, c);
    field(class, ROLES, 0, c);
    c.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::LocalSet(STATUS),
    ]);
    if !authorize {
        return Ok(());
    }
    c.extend([
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    // Internal relations belong directly to the service. Only standalone
    // relation MBeans need to cross the management invocation boundary.
    field(class, OWNER, 0, c);
    c.extend([
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, SERVER, 0, c);
    c.push(W::LocalSet(TEMP));
    nonnull(TEMP, l, c);
    c.push(W::LocalGet(TEMP));
    field(class, SERVICE, 0, c);
    c.extend([W::Call(word("checkRoleReading", l)), W::LocalGet(KEY)]);
    field(class, TYPE, 0, c);
    let string = word("java.lang.String", l);
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 2,
        },
        W::Call(string),
        W::Call(string),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: 2,
        },
        W::Call(virtual_call(jmx(Jmx::Server), "invoke", INVOKE, l)?),
        W::Else,
        W::LocalGet(TEMP),
        W::LocalGet(KEY),
    ]);
    field(class, TYPE, 0, c);
    c.extend([
        W::Call(virtual_call(
            builtin(RelationService),
            "checkRoleReading",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Integer;",
            l,
        )?),
        W::End,
        W::Call(virtual_call(INT_BOX, "intValue", "()I", l)?),
        W::LocalSet(STATUS),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(TEMP));
    for (err, target) in [
        (
            Jmx::InstanceNotFound,
            builtin(RelationServiceNotRegisteredException),
        ),
        (Jmx::MBeanException, Builtin::RuntimeException),
        (Jmx::ReflectionException, Builtin::RuntimeException),
    ] {
        c.push(W::LocalGet(TEMP));
        let id = l.classes.load_builtin(jmx(err));
        l.type_test(id, c);
        c.push(W::If(BlockType::Empty));
        if err == Jmx::MBeanException {
            c.push(W::Call(word("incorrect relation type", l)));
        } else {
            c.extend([
                W::LocalGet(TEMP),
                W::Call(virtual_call(Builtin::Throwable, "getMessage", STR, l)?),
            ]);
        }
        c.push(W::LocalSet(RESULT));
        exceptions::throw_new_with_message(l.exception(target), W::LocalGet(RESULT), c);
        c.push(W::End);
    }
    c.extend([W::LocalGet(TEMP), W::Throw(exceptions::TAG), W::End, W::End]);
    Ok(())
}

pub(super) fn one<R: Read + Seek>(
    value: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    lookup(value, class, l, c)?;
    c.extend([
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
        W::LocalGet(KEY),
        W::LocalGet(STATUS),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(" does not exist in relation.", l)),
        W::Else,
        W::Call(word(" is not readable.", l)),
        W::End,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEMP),
    ]);
    exceptions::throw_new_with_message(
        l.exception(builtin(RoleNotFoundException)),
        W::LocalGet(TEMP),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(CURRENT),
        W::Call(virtual_call(ROLE, "getRoleValue", ALL, l)?),
    ]);
    if value {
        let (ty, init) =
            collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
        c.extend([
            W::LocalSet(TEMP),
            W::StructNewDefault(ty),
            W::LocalTee(RESULT),
            W::LocalGet(TEMP),
            W::Call(init),
            W::LocalGet(RESULT),
        ]);
    } else {
        c.extend([
            W::Call(virtual_call(LIST, "size", "()I", l)?),
            W::Call(static_call(
                class,
                INT_BOX,
                "valueOf",
                "(I)Ljava/lang/Integer;",
                l,
            )?),
        ]);
    }
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

pub(super) fn many<R: Read + Seek>(
    all: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let names = l.classes.load("[Ljava/lang/String;")?;
    if all {
        field(class, ROLES, 0, c);
        c.extend([
            W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
            W::ArrayNewFixed {
                array_type_index: names,
                array_size: 0,
            },
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Set),
                "toArray",
                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                l,
            )?),
        ]);
    } else {
        required(1, INVALID, l, c);
        c.push(W::LocalGet(1));
    }
    c.push(W::LocalSet(NAMES));
    for (kind, slot) in [(RoleList, GOOD), (RoleUnresolvedList, BAD)] {
        let (ty, init) = collections::constructor(class, builtin(kind), "()V", l)?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(slot), W::Call(init)]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(NAMES),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NAMES),
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::LocalSet(KEY),
    ]);
    lookup(true, class, l, c)?;
    let (bad, init) = collections::constructor(class, builtin(RoleUnresolved), UNRESOLVED_INIT, l)?;
    c.extend([
        W::LocalGet(STATUS),
        W::If(BlockType::Empty),
        W::StructNewDefault(bad),
        W::LocalTee(TEMP),
        W::LocalGet(KEY),
        W::RefNull(NULL_REF),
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
        W::Else,
        W::LocalGet(GOOD),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(ROLE, "clone", ITEM, l)?),
        W::Call(virtual_call(
            builtin(RoleList),
            "add",
            "(Ljavax/management/relation/Role;)V",
            l,
        )?),
        W::End,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let (ty, init) = collections::constructor(
        class,
        builtin(RoleResult),
        "(Ljavax/management/relation/RoleList;Ljavax/management/relation/RoleUnresolvedList;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(RESULT),
        W::LocalGet(GOOD),
        W::LocalGet(BAD),
        W::Call(init),
        W::LocalGet(RESULT),
    ]);
    let mut locals = vec![PAYLOAD; if all { 4 } else { 3 }];
    locals.extend([INT, PAYLOAD, PAYLOAD, PAYLOAD, INT]);
    Ok(locals)
}
