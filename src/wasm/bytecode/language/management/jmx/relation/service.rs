//! Relation type registry. Types can be declared before MBean registration.
use super::*;
mod basic;
mod check;
mod purge;
const RELATIONS: u32 = 7;
const SEQUENCE: u32 = 8;
const REFERENCES: u32 = 9;
const EXTERNAL: u32 = 12;
const OBJECT_NAME: u32 = 7;
const SEARCH: &str =
    "(Ljavax/management/ObjectName;Ljava/lang/String;Ljava/lang/String;)Ljava/util/Map;";
pub(super) const UPDATE_MAP: &str =
    "(Ljava/lang/String;Ljavax/management/relation/Role;Ljava/util/List;)V";
const INDEX: Builtin = Builtin::Collections(collections::Class::LinkedHashMap);
use types::{INIT, MAP};
const PURGE: u32 = 3;
const SERVER: u32 = 4;
const NAME: u32 = 5;
const TYPES: u32 = 6;
const TYPE: Builtin = builtin(RelationType);
const SUPPORT: Builtin = builtin(RelationTypeSupport);
const ALL: &str = "()Ljava/util/List;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Metadata,
    Handle,
    PurgePending,
    Unsubscribe,
    Basic(basic::Op),
    Init,
    Active,
    Check(bool),
    Pre,
    Empty,
    Purge,
    Set,
    Create,
    Add,
    Names,
    Info,
    Infos,
    Remove,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (RelationService|RelationServiceMBean,"findReferencingRelations"|"findAssociatedMBeans",SEARCH)=>Self::Basic(basic::Op::Search(name=="findAssociatedMBeans")),
        (RelationService|RelationServiceMBean,"sendRoleUpdateNotification",UPDATE_MAP)=>Self::Basic(basic::Op::NotifyUpdate),
        (RelationService|RelationServiceMBean,"updateRoleMap",UPDATE_MAP)=>Self::Basic(basic::Op::UpdateMap),
        (RelationService|RelationServiceMBean,"addRelation","(Ljavax/management/ObjectName;)V")=>Self::Basic(basic::Op::Add),
        (RelationService|RelationServiceMBean,"isRelation","(Ljavax/management/ObjectName;)Ljava/lang/String;")=>Self::Basic(basic::Op::Id),
        (RelationService|RelationServiceMBean,"createRelation","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/relation/RoleList;)V")=>Self::Basic(basic::Op::Create),
        (RelationService|RelationServiceMBean,"removeRelation",SET_NAME)=>Self::Basic(basic::Op::Remove),
        (RelationService|RelationServiceMBean,"getAllRelationIds",ALL)=>Self::Basic(basic::Op::Ids),
        (RelationService|RelationServiceMBean,"hasRelation","(Ljava/lang/String;)Ljava/lang/Boolean;")=>Self::Basic(basic::Op::Has),
        (RelationService|RelationServiceMBean,"findRelationsOfType","(Ljava/lang/String;)Ljava/util/List;")=>Self::Basic(basic::Op::Find),
        (RelationService|RelationServiceMBean,"isRelationMBean","(Ljava/lang/String;)Ljavax/management/ObjectName;")=>Self::Basic(basic::Op::External),
        (RelationService|RelationServiceMBean,"getRelationTypeName","(Ljava/lang/String;)Ljava/lang/String;")=>Self::Basic(basic::Op::Forward("getRelationTypeName",STR,false)),
        (RelationService|RelationServiceMBean,"getReferencedMBeans","(Ljava/lang/String;)Ljava/util/Map;")=>Self::Basic(basic::Op::Forward("getReferencedMBeans","()Ljava/util/Map;",false)),
        (RelationService|RelationServiceMBean,"getRoleCardinality","(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Integer;")=>Self::Basic(basic::Op::Forward("getRoleCardinality","(Ljava/lang/String;)Ljava/lang/Integer;",true)),
        (RelationService|RelationServiceMBean,"setRole","(Ljava/lang/String;Ljavax/management/relation/Role;)V")=>Self::Basic(basic::Op::Forward("setRole","(Ljavax/management/relation/Role;)V",true)),
        (RelationService|RelationServiceMBean,"setRoles","(Ljava/lang/String;Ljavax/management/relation/RoleList;)Ljavax/management/relation/RoleResult;")=>Self::Basic(basic::Op::Forward("setRoles","(Ljavax/management/relation/RoleList;)Ljavax/management/relation/RoleResult;",true)),
        (RelationService|RelationServiceMBean,"getRole","(Ljava/lang/String;Ljava/lang/String;)Ljava/util/List;")=>Self::Basic(basic::Op::Forward("getRole","(Ljava/lang/String;)Ljava/util/List;",true)),
        (RelationService|RelationServiceMBean,"getRoles","(Ljava/lang/String;[Ljava/lang/String;)Ljavax/management/relation/RoleResult;")=>Self::Basic(basic::Op::Forward("getRoles","([Ljava/lang/String;)Ljavax/management/relation/RoleResult;",true)),
        (RelationService|RelationServiceMBean,"getAllRoles","(Ljava/lang/String;)Ljavax/management/relation/RoleResult;")=>Self::Basic(basic::Op::Forward("getAllRoles","()Ljavax/management/relation/RoleResult;",false)),
        (RelationService|RelationServiceMBean,"sendRelationCreationNotification",SET_NAME)=>Self::Basic(basic::Op::Notify(true)),
        (RelationService|RelationServiceMBean,"sendRelationRemovalNotification",ROLE_INIT)=>Self::Basic(basic::Op::Notify(false)),
        (RelationService,"getNotificationInfo","()[Ljavax/management/MBeanNotificationInfo;")=>Self::Metadata,
        (RelationService,"<init>","(Z)V")=>Self::Init,
        (RelationService,"preRegister","(Ljavax/management/MBeanServer;Ljavax/management/ObjectName;)Ljavax/management/ObjectName;")=>Self::Pre,
        (RelationService,"postRegister","(Ljava/lang/Boolean;)V")=>Self::Empty,
        (RelationService,"postDeregister","()V")=>Self::Empty,
        (RelationService,"preDeregister","()V")=>Self::Unsubscribe,
        (RelationService,"handleNotification","(Ljavax/management/Notification;Ljava/lang/Object;)V")=>Self::Handle,
        (RelationService|RelationServiceMBean,"purgeRelations","()V")=>Self::PurgePending,
        (RelationService|RelationServiceMBean,"checkRoleReading","(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Integer;")=>Self::Check(false),
        (RelationService|RelationServiceMBean,"checkRoleWriting","(Ljavax/management/relation/Role;Ljava/lang/String;Ljava/lang/Boolean;)Ljava/lang/Integer;")=>Self::Check(true),
        (RelationService|RelationServiceMBean,"isActive","()V")=>Self::Active,
        (RelationService|RelationServiceMBean,"getPurgeFlag","()Z")=>Self::Purge,
        (RelationService|RelationServiceMBean,"setPurgeFlag","(Z)V")=>Self::Set,
        (RelationService|RelationServiceMBean,"createRelationType",INIT)=>Self::Create,
        (RelationService|RelationServiceMBean,"addRelationType","(Ljavax/management/relation/RelationType;)V")=>Self::Add,
        (RelationService|RelationServiceMBean,"getAllRelationTypeNames",ALL)=>Self::Names,
        (RelationService|RelationServiceMBean,"getRoleInfos","(Ljava/lang/String;)Ljava/util/List;")=>Self::Infos,
        (RelationService|RelationServiceMBean,"getRoleInfo","(Ljava/lang/String;Ljava/lang/String;)Ljavax/management/relation/RoleInfo;")=>Self::Info,
        (RelationService|RelationServiceMBean,"removeRelationType",SET_NAME)=>Self::Remove,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Basic(op) => return op.emit(class, l, c),
            Self::Abstract => c.push(W::Unreachable),
            Self::Metadata => {
                let (ty, init) = collections::constructor(
                    class,
                    jmx(Jmx::NotificationInfo),
                    "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                    l,
                )?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                for op in ["creation", "update", "removal"] {
                    for kind in ["basic", "mbean"] {
                        c.push(W::Call(word(&format!("jmx.relation.{op}.{kind}"), l)));
                    }
                }
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/lang/String;")?,
                        array_size: 6,
                    },
                    W::Call(word("javax.management.relation.RelationNotification", l)),
                    W::Call(word(
                        "Sent when a relation is created, updated or deleted.",
                        l,
                    )),
                    W::Call(init),
                    W::LocalGet(1),
                    W::ArrayNewFixed {
                        array_type_index: l
                            .classes
                            .load("[Ljavax/management/MBeanNotificationInfo;")?,
                        array_size: 1,
                    },
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Init => {
                let (ty, init) = collections::constructor(class, MAP, "()V", l)?;
                c.extend([
                    W::LocalGet(0),
                    W::Call(parent_init(class, "()V", l)?),
                    W::StructNewDefault(ty),
                    W::LocalTee(2),
                    W::Call(init),
                ]);
                store(class, TYPES, 2, c);
                let (index, new_index) = collections::constructor(class, INDEX, "()V", l)?;
                c.extend([
                    W::StructNewDefault(index),
                    W::LocalTee(2),
                    W::Call(new_index),
                ]);
                store(class, RELATIONS, 2, c);
                c.extend([W::StructNewDefault(ty), W::LocalTee(2), W::Call(init)]);
                store(class, REFERENCES, 2, c);
                c.extend([W::StructNewDefault(ty), W::LocalTee(2), W::Call(init)]);
                store(class, EXTERNAL, 2, c);
                store(class, PURGE, 1, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Handle => return purge::handle(class, l, c),
            Self::PurgePending => return purge::drain(class, l, c),
            Self::Unsubscribe => purge::subscribe(false, class, l, c)?,
            Self::Check(write) => return check::emit(write, class, l, c),
            Self::Active => {
                field(class, SERVER, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(builtin(RelationServiceNotRegisteredException)),
                    W::Call(word(
                        "Relation Service not registered in the MBean Server.",
                        l,
                    )),
                    c,
                );
                c.push(W::End);
            }
            Self::Pre => {
                store(class, SERVER, 1, c);
                store(class, NAME, 2, c);
                // Re-registration may retain relations from an earlier server.
                purge::subscribe(true, class, l, c)?;
                c.push(W::LocalGet(2));
            }
            Self::Empty => {}
            Self::Purge => field(class, PURGE, 0, c),
            Self::Set => store(class, PURGE, 1, c),
            Self::Names => {
                let (ty, init) =
                    collections::constructor(class, ARRAY_LIST, "(Ljava/util/Collection;)V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                field(class, TYPES, 0, c);
                c.extend([
                    W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
                    W::Call(init),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Create | Self::Add => {
                required(1, INVALID, l, c);
                let create = matches!(self, Self::Create);
                if create {
                    let (ty, init) = collections::constructor(class, SUPPORT, INIT, l)?;
                    c.extend([
                        W::StructNewDefault(ty),
                        W::LocalTee(3),
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(init),
                        W::LocalGet(3),
                        W::LocalSet(1),
                    ]);
                } else {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(TYPE, "getRoleInfos", ALL, l)?),
                        W::LocalTee(2),
                        W::RefIsNull,
                    ]);
                    types::invalid("No role info provided.", l, c);
                    let array = l.classes.load("[Ljavax/management/relation/RoleInfo;")?;
                    c.extend([
                        W::LocalGet(2),
                        W::ArrayNewFixed {
                            array_type_index: array,
                            array_size: 0,
                        },
                        W::Call(virtual_call(
                            LIST,
                            "toArray",
                            "([Ljava/lang/Object;)[Ljava/lang/Object;",
                            l,
                        )?),
                        W::LocalSet(2),
                    ]);
                    types::prepare_roles(class, true, false, l, c)?;
                }
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(TYPE, "getRelationTypeName", STR, l)?),
                    W::LocalSet(2),
                ]);
                required(2, INVALID, l, c);
                field(class, TYPES, 0, c);
                c.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        MAP,
                        "containsKey",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                ]);
                types::named_error(
                    InvalidRelationTypeException,
                    "There is already a relation type in the Relation Service with name ",
                    2,
                    3,
                    l,
                    c,
                );
                field(class, TYPES, 0, c);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        MAP,
                        "put",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Drop,
                    W::LocalGet(1),
                ]);
                let support = l.classes.load_builtin(SUPPORT);
                l.type_test(support, c);
                c.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::Call(
                        l.virtual_call(
                            class,
                            &crate::java::classfile::MethodRef {
                                class: SUPPORT.name().into(),
                                name: "setRelationServiceFlag".into(),
                                descriptor: "(Z)V".into(),
                            },
                            false,
                        )?
                        .0,
                    ),
                    W::End,
                ]);
                return Ok(if create {
                    vec![PAYLOAD]
                } else {
                    vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT]
                });
            }
            Self::Infos | Self::Info | Self::Remove => {
                let remove = matches!(self, Self::Remove);
                if remove {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            builtin(RelationService),
                            "isActive",
                            "()V",
                            l,
                        )?),
                    ]);
                }
                required(1, INVALID, l, c);
                let one = matches!(self, Self::Info);
                if one {
                    required(2, INVALID, l, c);
                }
                field(class, TYPES, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        MAP,
                        if remove { "remove" } else { "get" },
                        GET,
                        l,
                    )?),
                    W::LocalTee(3),
                    W::RefIsNull,
                ]);
                types::named_error(
                    RelationTypeNotFoundException,
                    "No relation type created in the Relation Service with the name ",
                    1,
                    3,
                    l,
                    c,
                );
                if remove {
                    basic::cascade(class, l, c)?;
                    return Ok(vec![PAYLOAD; 3]);
                }
                if one {
                    c.extend([
                        W::LocalGet(3),
                        W::LocalGet(2),
                        W::Call(virtual_call(TYPE, "getRoleInfo", types::GET, l)?),
                    ]);
                } else if !remove {
                    c.extend([
                        W::LocalGet(3),
                        W::Call(virtual_call(TYPE, "getRoleInfos", ALL, l)?),
                    ]);
                }
                return Ok(vec![PAYLOAD; if one { 1 } else { 2 }]);
            }
        }
        Ok(vec![])
    }
}
