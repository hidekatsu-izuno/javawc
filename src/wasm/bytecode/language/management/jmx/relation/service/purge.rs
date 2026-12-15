//! Track delegate events per service. A pending batch owns the reference
//! maps it detaches, so notification callbacks can update the live index.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;
const PENDING: u32 = 10;
const LISTENING: u32 = 11;
const EVENT: Builtin = jmx(Jmx::ServerNotification);
const SERVICE: Builtin = builtin(RelationService);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const NULL: W<'static> = W::RefNull(NULL_REF);
const NAME_CLASS: Builtin = super::super::super::super::NAME;

pub(super) fn subscribe<R: Read + Seek>(
    add: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, LISTENING, 0, c);
    if add {
        c.push(W::I32Eqz);
        field(class, REFERENCES, 0, c);
        let empty = virtual_call(MAP, "isEmpty", "()Z", l)?;
        c.push(W::Call(empty));
        field(class, EXTERNAL, 0, c);
        c.extend([W::Call(empty), W::I32And, W::I32Eqz, W::I32And]);
    }
    c.push(W::If(BlockType::Empty));
    field(class, SERVER, 0, c);
    c.extend([
        W::Call(word("JMImplementation:type=MBeanServerDelegate", l)),
        W::Call(static_call(
            class,
            NAME_CLASS,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/management/ObjectName;",
            l,
        )?),
        W::LocalGet(0),
    ]);
    let (name, desc) = if add {
        field(class, REFERENCES, 0, c);
        field(class, EXTERNAL, 0, c);
        c.extend([
            W::StructNew(l.builtin_instance(jmx(Jmx::ReferenceFilter))),
            NULL,
        ]);
        (
            "addNotificationListener",
            "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V",
        )
    } else {
        (
            "removeNotificationListener",
            "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;)V",
        )
    };
    c.extend([
        W::Call(virtual_call(jmx(Jmx::Server), name, desc, l)?),
        W::LocalGet(0),
        cast(class),
        W::I32Const(i32::from(add)),
        W::StructSet {
            struct_type_index: class,
            field_index: LISTENING,
        },
        W::End,
    ]);
    Ok(())
}

pub(super) fn handle<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    required(1, INVALID, l, c);
    let event = l.classes.load_builtin(EVENT);
    c.push(W::LocalGet(1));
    l.type_test(event, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::Call(word("JMX.mbean.unregistered", l)),
        W::LocalGet(1),
        W::Call(virtual_call(jmx(Jmx::Notification), "getType", STR, l)?),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(
            EVENT,
            "getMBeanName",
            "()Ljavax/management/ObjectName;",
            l,
        )?),
        W::LocalSet(3),
    ]);
    field(class, REFERENCES, 0, c);
    c.extend([
        W::LocalGet(3),
        W::Call(virtual_call(
            MAP,
            "containsKey",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    field(class, PENDING, 0, c);
    let (ty, init) = collections::constructor(class, INDEX, "()V", l)?;
    c.extend([
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(4),
        W::Call(init),
    ]);
    store(class, PENDING, 4, c);
    c.extend([
        W::End,
        W::LocalGet(4),
        W::LocalGet(3),
        NULL,
        W::Call(virtual_call(INDEX, "put", PUT, l)?),
        W::Drop,
    ]);
    field(class, PURGE, 0, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(SERVICE, "purgeRelations", "()V", l)?),
        W::End,
        W::End,
    ]);
    // PurgeFlag delays updates to roles, never removal of the relation MBean itself.
    field(class, EXTERNAL, 0, c);
    c.extend([
        W::LocalGet(3),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(4),
        W::Call(virtual_call(SERVICE, "removeRelation", SET_NAME, l)?),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}
const BATCH: u32 = 1;
const OUTER: u32 = 2;
const OBJECT: u32 = 3;
const IDS: u32 = 4;
const INNER: u32 = 5;
const ID: u32 = 6;
const REL: u32 = 7;
const ROLES: u32 = 8;
const CURSOR: u32 = 9;
const KEY: u32 = 10;
fn keys<R: Read + Seek>(
    map: Builtin,
    local: u32,
    cursor: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::Call(virtual_call(map, "keySet", "()Ljava/util/Set;", l)?),
    ]);
    support::loop_start(SET, cursor, l, c)
}
fn end(c: &mut Vec<W<'static>>) {
    c.extend([W::Br(0), W::End, W::End]);
}

pub(super) fn drain<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(SERVICE, "isActive", "()V", l)?),
    ]);
    field(class, PENDING, 0, c);
    c.extend([
        W::LocalTee(BATCH),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
        NULL,
        W::StructSet {
            struct_type_index: class,
            field_index: PENDING,
        },
    ]);
    keys(INDEX, BATCH, OUTER, l, c)?;
    c.extend([W::LocalSet(OBJECT), W::LocalGet(BATCH), W::LocalGet(OBJECT)]);
    field(class, REFERENCES, 0, c);
    c.extend([
        W::LocalGet(OBJECT),
        W::Call(virtual_call(MAP, "remove", GET, l)?),
        W::Call(virtual_call(INDEX, "put", PUT, l)?),
        W::Drop,
    ]);
    end(c);
    keys(INDEX, BATCH, OUTER, l, c)?;
    let get = virtual_call(INDEX, "get", GET, l)?;
    c.extend([
        W::LocalSet(OBJECT),
        W::LocalGet(BATCH),
        W::LocalGet(OBJECT),
        W::Call(get),
        W::LocalTee(IDS),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    keys(MAP, IDS, INNER, l, c)?;
    c.push(W::LocalSet(ID));
    field(class, RELATIONS, 0, c);
    c.extend([
        W::LocalGet(ID),
        W::Call(get),
        W::LocalTee(REL),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(IDS),
        W::LocalGet(ID),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(ROLES),
    ]);
    // Check every affected role before mutating the first one.
    support::loop_start(LIST, CURSOR, l, c)?;
    let basic = builtin(RelationSupport);
    c.extend([
        W::LocalSet(KEY),
        W::LocalGet(0),
        W::LocalGet(REL),
        W::Call(virtual_call(basic, "getRelationTypeName", STR, l)?),
        W::LocalGet(KEY),
        W::Call(virtual_call(
            SERVICE,
            "getRoleInfo",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/management/relation/RoleInfo;",
            l,
        )?),
        W::LocalGet(0),
        W::LocalGet(ID),
        W::LocalGet(KEY),
        W::Call(virtual_call(
            SERVICE,
            "getRoleCardinality",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Integer;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Wrapper(Primitive::Int),
            "intValue",
            "()I",
            l,
        )?),
        W::I32Const(1),
        W::I32Sub,
        W::Call(virtual_call(
            builtin(RoleInfo),
            "checkMinDegree",
            "(I)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(ID),
        W::Call(virtual_call(SERVICE, "removeRelation", SET_NAME, l)?),
        W::Br(3),
        W::End,
    ]);
    end(c);
    c.push(W::LocalGet(ROLES));
    support::loop_start(LIST, CURSOR, l, c)?;
    c.push(W::LocalSet(KEY));
    basic::external::object(REL, l, c);
    c.extend([
        W::LocalTee(11),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(REL),
        W::LocalGet(OBJECT),
        W::LocalGet(KEY),
        W::Call(virtual_call(
            basic,
            "handleMBeanUnregistration",
            "(Ljavax/management/ObjectName;Ljava/lang/String;)V",
            l,
        )?),
        W::Else,
    ]);
    basic::external::begin(c);
    basic::external::invoke(
        class,
        11,
        "handleMBeanUnregistration",
        &[
            (OBJECT, "javax.management.ObjectName"),
            (KEY, "java.lang.String"),
        ],
        l,
        c,
    )?;
    c.push(W::Drop);
    basic::external::end("handleMBeanUnregistration", 11, l, c)?;
    c.push(W::End);
    end(c);
    end(c);
    end(c);
    Ok(vec![PAYLOAD; 11])
}
