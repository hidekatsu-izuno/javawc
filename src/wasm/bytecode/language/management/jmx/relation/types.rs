//! Relation type definitions and defensive copies of their role metadata.
use super::*;
pub(super) const INIT: &str = "(Ljava/lang/String;[Ljavax/management/relation/RoleInfo;)V";
const ADD: &str = "(Ljavax/management/relation/RoleInfo;)V";
pub(super) const GET: &str = "(Ljava/lang/String;)Ljavax/management/relation/RoleInfo;";
const ALL: &str = "()Ljava/util/List;";
pub(super) const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";

pub(in crate::wasm::bytecode::language::management::jmx) fn checked(
    owner: &str,
    name: &str,
    d: &str,
) -> Option<&'static [&'static str]> {
    match (owner.strip_prefix("javax/management/relation/")?, name, d) {
        ("RelationService" | "RelationServiceMBean", "addRelation", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/NoSuchMethodException",
            "javax/management/relation/InvalidRelationIdException",
            "javax/management/InstanceNotFoundException",
            "javax/management/relation/InvalidRelationServiceException",
            "javax/management/relation/RelationTypeNotFoundException",
            "javax/management/relation/RoleNotFoundException",
            "javax/management/relation/InvalidRoleValueException",
        ]),
        ("RelationService" | "RelationServiceMBean", "isRelation", _) => {
            Some(&["java/lang/IllegalArgumentException"])
        }
        ("Relation" | "RelationSupport", "setRole", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RoleNotFoundException",
            "javax/management/relation/RelationTypeNotFoundException",
            "javax/management/relation/InvalidRoleValueException",
            "javax/management/relation/RelationServiceNotRegisteredException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("Relation" | "RelationSupport", "setRoles", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationServiceNotRegisteredException",
            "javax/management/relation/RelationTypeNotFoundException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("Relation" | "RelationSupport", "handleMBeanUnregistration", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RoleNotFoundException",
            "javax/management/relation/InvalidRoleValueException",
            "javax/management/relation/RelationServiceNotRegisteredException",
            "javax/management/relation/RelationTypeNotFoundException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "setRole", _) => Some(&[
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
            "javax/management/relation/RoleNotFoundException",
            "javax/management/relation/InvalidRoleValueException",
        ]),
        ("RelationService" | "RelationServiceMBean", "setRoles", _) => Some(&[
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "createRelation", _) => Some(&[
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RoleNotFoundException",
            "javax/management/relation/InvalidRelationIdException",
            "javax/management/relation/RelationTypeNotFoundException",
            "javax/management/relation/InvalidRoleValueException",
        ]),
        (
            "RelationService" | "RelationServiceMBean",
            "hasRelation" | "findReferencingRelations" | "findAssociatedMBeans",
            _,
        ) => Some(&["java/lang/IllegalArgumentException"]),
        ("RelationService" | "RelationServiceMBean", "updateRoleMap", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationServiceNotRegisteredException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "findRelationsOfType", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationTypeNotFoundException",
        ]),
        (
            "RelationService" | "RelationServiceMBean",
            "isRelationMBean"
            | "getReferencedMBeans"
            | "getRelationTypeName"
            | "sendRelationCreationNotification"
            | "sendRoleUpdateNotification"
            | "sendRelationRemovalNotification",
            _,
        ) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "removeRelation" | "getRoles", _) => Some(&[
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "getRole", _) => Some(&[
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
            "javax/management/relation/RoleNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "getAllRoles", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
            "javax/management/relation/RelationServiceNotRegisteredException",
        ]),
        ("RelationService" | "RelationServiceMBean", "getRoleCardinality", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationNotFoundException",
            "javax/management/relation/RoleNotFoundException",
        ]),
        ("Relation" | "RelationSupport", "getRoles", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationServiceNotRegisteredException",
        ]),
        ("Relation" | "RelationSupport", "getAllRoles", _) => {
            Some(&["javax/management/relation/RelationServiceNotRegisteredException"])
        }
        ("RelationSupport", "<init>", _) => Some(&[
            "javax/management/relation/InvalidRoleValueException",
            "java/lang/IllegalArgumentException",
        ]),
        ("Relation" | "RelationSupport", "getRoleCardinality", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RoleNotFoundException",
        ]),
        ("Relation" | "RelationSupport", "getRole", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RoleNotFoundException",
            "javax/management/relation/RelationServiceNotRegisteredException",
        ]),
        ("RelationSupportMBean" | "RelationSupport", "setRelationServiceManagementFlag", _) => {
            Some(&["java/lang/IllegalArgumentException"])
        }
        ("RelationService", "preDeregister", _) => Some(&["java/lang/Exception"]),
        ("RelationSupport", "preRegister" | "preDeregister", _) => Some(&["java/lang/Exception"]),
        ("RelationNotification", "<init>", NOTICE | UPDATE) => {
            Some(&["java/lang/IllegalArgumentException"])
        }
        (
            "RelationService" | "RelationServiceMBean",
            "createRelationType" | "addRelationType",
            _,
        ) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/InvalidRelationTypeException",
        ]),
        ("RelationService" | "RelationServiceMBean", "isActive" | "purgeRelations", _) => {
            Some(&["javax/management/relation/RelationServiceNotRegisteredException"])
        }
        (
            "RelationService" | "RelationServiceMBean",
            "getRoleInfos" | "checkRoleReading" | "checkRoleWriting",
            _,
        ) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationTypeNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "getRoleInfo", _) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationTypeNotFoundException",
            "javax/management/relation/RoleInfoNotFoundException",
        ]),
        ("RelationService" | "RelationServiceMBean", "removeRelationType", _) => Some(&[
            "javax/management/relation/RelationServiceNotRegisteredException",
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RelationTypeNotFoundException",
        ]),
        ("RelationType" | "RelationTypeSupport", "getRoleInfo", GET) => Some(&[
            "java/lang/IllegalArgumentException",
            "javax/management/relation/RoleInfoNotFoundException",
        ]),
        ("RelationTypeSupport", "<init>", INIT) | ("RelationTypeSupport", "addRoleInfo", ADD) => {
            Some(&[
                "java/lang/IllegalArgumentException",
                "javax/management/relation/InvalidRelationTypeException",
            ])
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Init(bool),
    Name,
    Infos,
    Get,
    Add,
    Flag,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (RelationTypeSupport,"<init>",SET_NAME|INIT)=>Self::Init(descriptor==INIT),
        (RelationTypeSupport,"addRoleInfo",ADD)=>Self::Add,
        (RelationTypeSupport,"setRelationServiceFlag","(Z)V")=>Self::Flag,
        (RelationType|RelationTypeSupport,"getRelationTypeName",STR)=>if class==RelationType {Self::Abstract} else {Self::Name},
        (RelationType|RelationTypeSupport,"getRoleInfos",ALL)=>if class==RelationType {Self::Abstract} else {Self::Infos},
        (RelationType|RelationTypeSupport,"getRoleInfo",GET)=>if class==RelationType {Self::Abstract} else {Self::Get},
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init(false) | Self::Add => PROTECTED,
            Self::Flag => 0,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Name => field(class, 0, 0, c),
            Self::Flag => store(class, 2, 1, c),
            Self::Infos => {
                let (ty, init) =
                    collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                field(class, 1, 0, c);
                c.extend([
                    W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
                    W::Call(init),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Get => {
                required(1, INVALID, l, c);
                field(class, 1, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "get", LOOKUP, l)?),
                    W::LocalTee(2),
                    W::RefIsNull,
                ]);
                named_error(
                    RoleInfoNotFoundException,
                    "No role info for role ",
                    1,
                    2,
                    l,
                    c,
                );
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            Self::Init(full) => {
                required(1, INVALID, l, c);
                if full {
                    required(2, INVALID, l, c);
                }
                store(class, 0, 1, c);
                prepare_roles(class, full, true, l, c)?;
                store(class, 1, MAP_LOCAL, c);
                return Ok(if full {
                    vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT]
                } else {
                    vec![PAYLOAD, PAYLOAD]
                });
            }
            Self::Add => {
                required(1, INVALID, l, c);
                field(class, 2, 0, c);
                c.push(W::If(BlockType::Empty));
                exceptions::throw_new_with_message(
                    l.exception(Builtin::RuntimeException),
                    W::Call(word(
                        "Relation type cannot be updated as it is declared in the Relation Service.",
                        l,
                    )),
                    c,
                );
                c.push(W::End);
                field(class, 1, 0, c);
                c.extend([W::LocalSet(MAP_LOCAL), W::LocalGet(1), W::LocalSet(ROLE)]);
                insert(class, Pass::Add, l, c)?;
                return Ok(vec![PAYLOAD; 5]);
            }
        }
        Ok(vec![])
    }
}
const MAP_LOCAL: u32 = 3;
const ROLE: u32 = 4;
const KEY: u32 = 5;
const COPY: u32 = 6;
const I: u32 = 7;

#[derive(Clone, Copy)]
enum Pass {
    Validate,
    Copy,
    Add,
}

fn insert<R: Read + Seek>(
    class: u32,
    pass: Pass,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(ROLE),
        W::Call(virtual_call(builtin(RoleInfo), "getName", STR, l)?),
        W::LocalSet(KEY),
    ]);
    if !matches!(pass, Pass::Copy) {
        c.extend([
            W::LocalGet(MAP_LOCAL),
            W::LocalGet(KEY),
            W::Call(virtual_call(
                MAP,
                "containsKey",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
        ]);
        named_error(
            InvalidRelationTypeException,
            "Two role infos provided for role ",
            KEY,
            COPY,
            l,
            c,
        );
    }
    if matches!(pass, Pass::Validate) {
        c.extend([W::LocalGet(ROLE), W::LocalSet(COPY)]);
    } else {
        let (ty, copy) = collections::constructor(class, builtin(RoleInfo), ADD, l)?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(COPY),
            W::LocalGet(ROLE),
            W::Call(copy),
        ]);
    }
    c.extend([
        W::LocalGet(MAP_LOCAL),
        W::LocalGet(KEY),
        W::LocalGet(COPY),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    Ok(())
}
pub(super) fn invalid<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(builtin(InvalidRelationTypeException)),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
}
pub(super) fn named_error<R: Read + Seek>(
    kind: Class,
    msg: &str,
    key: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word(msg, l)),
        W::LocalGet(key),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(temp),
    ]);
    exceptions::throw_new_with_message(l.exception(builtin(kind)), W::LocalGet(temp), c);
    c.push(W::End);
}

// Slot 2 holds the RoleInfo array. The service validates existing relation
// types without taking ownership of their role data or calling copy getters.
pub(super) fn prepare_roles<R: Read + Seek>(
    class: u32,
    validate: bool,
    copy: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, MAP, "()V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(MAP_LOCAL),
        W::Call(init),
    ]);
    if validate {
        let array = l.classes.load("[Ljavax/management/relation/RoleInfo;")?;
        c.extend([W::LocalGet(2), cast(array), W::ArrayLen, W::I32Eqz]);
        invalid("No role info provided.", l, c);
        // Validate the entire array before invoking any copy getters.
        // Reuse the private map as a set during the first pass.
        for pass in [Pass::Validate, Pass::Copy] {
            if matches!(pass, Pass::Copy) {
                if !copy {
                    break;
                }
                c.extend([
                    W::LocalGet(MAP_LOCAL),
                    W::Call(virtual_call(MAP, "clear", "()V", l)?),
                    W::I32Const(0),
                    W::LocalSet(I),
                ]);
            }
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(I),
                W::LocalGet(2),
                cast(array),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(2),
                cast(array),
                W::LocalGet(I),
                W::ArrayGet(array),
                W::LocalTee(ROLE),
                W::RefIsNull,
            ]);
            invalid("Null role info provided.", l, c);
            insert(class, pass, l, c)?;
            c.extend([
                W::LocalGet(I),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(I),
                W::Br(0),
                W::End,
                W::End,
            ]);
        }
    }
    Ok(())
}
