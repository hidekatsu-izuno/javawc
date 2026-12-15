//! The MBean owns its role values. Resolve attributes and operations via its
//! server, including when the managed object is not a RelationSupport.
use super::*;
const SERVER_API: Builtin = jmx(Jmx::Server);
const OBJECT_NAME_CLASS: Builtin = super::super::super::super::super::NAME;
const OBJECT: u32 = 12;
const GET_ATTR: &str = "(Ljavax/management/ObjectName;Ljava/lang/String;)Ljava/lang/Object;";
const SET_ATTR: &str = "(Ljavax/management/ObjectName;Ljavax/management/Attribute;)V";
const INVOKE: &str = "(Ljavax/management/ObjectName;Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;";

pub(in crate::wasm::bytecode::language::management::jmx::relation::service) fn object<
    R: Read + Seek,
>(
    entry: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(l.classes.load_builtin(BASIC), OBJECT_NAME, entry, c);
}
fn reject<R: Read + Seek>(kind: Builtin, msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(kind), W::Call(word(msg, l)), c);
    c.push(W::End);
}
fn attribute<R: Read + Seek>(
    class: u32,
    obj: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, SERVER, 0, c);
    c.extend([
        W::LocalGet(obj),
        W::Call(word(name, l)),
        W::Call(virtual_call(SERVER_API, "getAttribute", GET_ATTR, l)?),
    ]);
    Ok(())
}
pub(super) fn attribute_set<R: Read + Seek>(
    class: u32,
    obj: u32,
    name: &str,
    value: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(
        class,
        jmx(Jmx::Attribute),
        "(Ljava/lang/String;Ljava/lang/Object;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(temp),
        W::Call(word(name, l)),
        W::LocalGet(value),
        W::Call(init),
    ]);
    field(class, SERVER, 0, c);
    c.extend([
        W::LocalGet(obj),
        W::LocalGet(temp),
        W::Call(virtual_call(SERVER_API, "setAttribute", SET_ATTR, l)?),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::language::management::jmx::relation::service) fn invoke<
    R: Read + Seek,
>(
    class: u32,
    obj: u32,
    name: &str,
    args: &[(u32, &str)],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, SERVER, 0, c);
    c.extend([W::LocalGet(obj), W::Call(word(name, l))]);
    let count = args.len() as u32;
    if count == 0 {
        c.extend([NULL, NULL]);
    } else {
        for &(slot, _) in args {
            c.push(W::LocalGet(slot));
        }
        c.push(W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: count,
        });
        for &(_, ty) in args {
            c.push(W::Call(word(ty, l)));
        }
        c.push(W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: count,
        });
    }
    c.push(W::Call(virtual_call(SERVER_API, "invoke", INVOKE, l)?));
    Ok(())
}

// Populate slots 1..3 with the same arguments used by createRelation.
pub(super) fn inspect<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, SERVER, 0, c);
    c.extend([
        W::LocalGet(1),
        W::LocalTee(OBJECT),
        W::Call(word("javax.management.relation.Relation", l)),
        W::Call(virtual_call(
            SERVER_API,
            "isInstanceOf",
            "(Ljavax/management/ObjectName;Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    reject(
        Builtin::NoSuchMethodException,
        "This MBean does not implement the Relation interface.",
        l,
        c,
    );
    begin(c);
    for (name, slot, ty) in [
        ("RelationId", 1, Builtin::String),
        ("RelationServiceName", 10, OBJECT_NAME_CLASS),
        ("RelationTypeName", 2, Builtin::String),
    ] {
        attribute(class, OBJECT, name, l, c)?;
        let id = l.classes.load_builtin(ty);
        l.checked_cast(id, slot, c);
        c.push(W::LocalSet(slot));
        match slot {
            1 => {
                c.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    builtin(InvalidRelationIdException),
                    "This MBean does not provide a relation id.",
                    l,
                    c,
                );
            }
            2 => {
                c.extend([W::LocalGet(2), W::RefIsNull]);
                reject(
                    builtin(RelationTypeNotFoundException),
                    "No relation type provided.",
                    l,
                    c,
                );
            }
            _ => {
                field(class, NAME, 0, c);
                c.extend([
                    W::LocalGet(slot),
                    W::Call(virtual_call(OBJECT_NAME_CLASS, "equals", HAS, l)?),
                    W::I32Eqz,
                ]);
                reject(
                    builtin(InvalidRelationServiceException),
                    "The Relation Service referenced in the MBean is not the current one.",
                    l,
                    c,
                );
            }
        }
    }
    invoke(class, OBJECT, "retrieveAllRoles", &[], l, c)?;
    let list = l.classes.load_builtin(builtin(RoleList));
    l.checked_cast(list, 3, c);
    c.push(W::LocalSet(3));
    end("inspect", 10, l, c)
}

pub(super) fn finish<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, EXTERNAL, 0, c);
    c.extend([
        W::LocalGet(OBJECT),
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
    ]);
    // The management flag is optional for third-party Relation MBeans.
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::I32Const(1),
        W::Call(static_call(
            class,
            BOOLEAN,
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?),
        W::LocalSet(9),
    ]);
    attribute_set(class, OBJECT, "RelationServiceManagementFlag", 9, 10, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalTee(10));
    let exception = l.classes.load_builtin(Builtin::Exception);
    l.type_test(exception, c);
    c.extend([
        W::BrIf(0),
        W::LocalGet(10),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    super::super::purge::subscribe(true, class, l, c)
}

// External branch of the public service methods. Local 4 holds the ObjectName.
pub(super) fn forward<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    begin(c);
    match name {
        "setRole" => attribute_set(class, 4, "Role", 2, 5, l, c)?,
        "getRelationTypeName" | "getAllRoles" | "getReferencedMBeans" => {
            attribute(class, 4, &name[3..], l, c)?
        }
        _ => {
            let param = match name {
                "getRoles" => "[Ljava.lang.String;",
                "setRoles" => "javax.management.relation.RoleList",
                _ => "java.lang.String",
            };
            invoke(class, 4, name, &[(2, param)], l, c)?;
        }
    }
    if name != "setRole" {
        c.push(W::LocalSet(5));
    }
    end(name, 6, l, c)?;
    if name != "setRole" {
        c.push(W::LocalGet(5));
    }
    Ok(())
}

pub(in crate::wasm::bytecode::language::management::jmx::relation::service) fn begin(
    c: &mut Vec<W<'static>>,
) {
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
}

// Only MBeanServer failures are translated. Preserve validation exceptions
// and, during registration, an absent external MBean.
pub(in crate::wasm::bytecode::language::management::jmx::relation::service) fn end<
    R: Read + Seek,
>(
    name: &str,
    error: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalTee(error));
    // OpenJDK wraps any Exception from these attribute reads, retaining
    // the outer message even when the exception is an MBeanException.
    if matches!(
        name,
        "getAllRoles" | "getRelationTypeName" | "getReferencedMBeans"
    ) {
        let exception = l.classes.load_builtin(Builtin::Exception);
        l.type_test(exception, c);
        c.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(error),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        return runtime_error(error, l, c);
    }
    let mbe = l.classes.load_builtin(jmx(Jmx::MBeanException));
    l.type_test(mbe, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Call(virtual_call(
            jmx(Jmx::MBeanException),
            "getTargetException",
            "()Ljava/lang/Exception;",
            l,
        )?),
        W::LocalSet(error),
    ]);
    for kind in [RoleNotFoundException, InvalidRoleValueException] {
        if name == "setRole"
            || (name == "initialize" && kind == InvalidRoleValueException)
            || (kind == RoleNotFoundException && matches!(name, "getRole" | "getRoleCardinality"))
        {
            let err = l.classes.load_builtin(builtin(kind));
            c.push(W::LocalGet(error));
            l.type_test(err, c);
            c.extend([
                W::If(BlockType::Empty),
                W::LocalGet(error),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
        }
    }
    c.push(W::Else);
    c.push(W::I32Const(0));
    for kind in [
        Jmx::ReflectionException,
        Jmx::InstanceNotFound,
        Jmx::AttributeNotFound,
        Jmx::InvalidAttribute,
    ] {
        if (kind == Jmx::InstanceNotFound && name == "inspect")
            || (kind == Jmx::InvalidAttribute && !matches!(name, "initialize" | "setRole"))
            || (kind == Jmx::AttributeNotFound
                && !matches!(name, "inspect" | "initialize" | "setRole"))
        {
            continue;
        }
        let ty = l.classes.load_builtin(jmx(kind));
        c.push(W::LocalGet(error));
        l.type_test(ty, c);
        c.push(W::I32Or);
    }
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
    ]);
    runtime_error(error, l, c)
}

fn runtime_error<R: Read + Seek>(
    error: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(error),
        W::Call(virtual_call(Builtin::Throwable, "getMessage", STR, l)?),
        W::LocalSet(error),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::RuntimeException),
        W::LocalGet(error),
        c,
    );
    c.push(W::End);
    Ok(())
}
