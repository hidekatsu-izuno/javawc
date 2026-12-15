//! Role lists start as unchecked ArrayLists. asList() validates accumulated
//! entries and switches subsequent erased writes to checked mode.
use super::*;
const CHECKED: u32 = 3;
const TAINTED: u32 = 4;
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const COLLECTION: Builtin = Builtin::Collections(collections::Class::Collection);
const ADD: &str = "(Ljava/lang/Object;)Z";
const INSERT: &str = "(ILjava/lang/Object;)V";
const SET: &str = "(ILjava/lang/Object;)Ljava/lang/Object;";
const ALL: &str = "(Ljava/util/Collection;)Z";
const INSERT_ALL: &str = "(ILjava/util/Collection;)Z";
const ADD_ROLE: &str = "(Ljavax/management/relation/Role;)V";
const ADD_MISSING: &str = "(Ljavax/management/relation/RoleUnresolved;)V";
const COPY: &str = "(Ljava/util/Collection;)V";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(Class, &'static str),
    View(Class),
    Write(Class, &'static str, bool),
    Result,
    Copy(u32),
    Get(u32),
}
impl Op {
    runtime_methods! {
     [pub(super) fn] class,name,descriptor=>Self;
     (RoleList|RoleUnresolvedList,"<init>","()V"|"(I)V"|SET_LIST)=>Self::Init(class,match descriptor {SET_LIST=>COPY,"(I)V"=>"(I)V",_=>"()V"}),
     (RoleList|RoleUnresolvedList,"asList","()Ljava/util/List;")=>Self::View(class),
     (RoleList,"add",ADD_ROLE)=>Self::Write(class,ADD,true),
     (RoleUnresolvedList,"add",ADD_MISSING)=>Self::Write(class,ADD,true),
     (RoleList,"add"|"set","(ILjavax/management/relation/Role;)V")=>Self::Write(class,if name=="add"{INSERT}else{SET},true),
     (RoleUnresolvedList,"add"|"set","(ILjavax/management/relation/RoleUnresolved;)V")=>Self::Write(class,if name=="add"{INSERT}else{SET},true),
     (RoleList,"addAll","(Ljavax/management/relation/RoleList;)Z")=>Self::Write(class,ALL,true),
     (RoleUnresolvedList,"addAll","(Ljavax/management/relation/RoleUnresolvedList;)Z")=>Self::Write(class,ALL,true),
     (RoleList,"addAll","(ILjavax/management/relation/RoleList;)Z")=>Self::Write(class,INSERT_ALL,true),
     (RoleUnresolvedList,"addAll","(ILjavax/management/relation/RoleUnresolvedList;)Z")=>Self::Write(class,INSERT_ALL,true),
     (RoleList|RoleUnresolvedList,"add",ADD|INSERT)=>Self::Write(class,if descriptor==ADD{ADD}else{INSERT},false),
     (RoleList|RoleUnresolvedList,"set",SET)=>Self::Write(class,SET,false),
     (RoleList|RoleUnresolvedList,"addAll",ALL|INSERT_ALL)=>Self::Write(class,if descriptor==ALL{ALL}else{INSERT_ALL},false),
     (RoleResult,"<init>","(Ljavax/management/relation/RoleList;Ljavax/management/relation/RoleUnresolvedList;)V")=>Self::Result,
     (RoleResult,"getRoles","()Ljavax/management/relation/RoleList;")=>Self::Get(0),
     (RoleResult,"getRolesUnresolved","()Ljavax/management/relation/RoleUnresolvedList;")=>Self::Get(1),
     (RoleResult,"setRoles","(Ljavax/management/relation/RoleList;)V")=>Self::Copy(0),
     (RoleResult,"setRolesUnresolved","(Ljavax/management/relation/RoleUnresolvedList;)V")=>Self::Copy(1),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Result | Self::Copy(_) => {
                let temp = if matches!(self, Self::Result) { 3 } else { 2 };
                if let Self::Copy(slot) = self {
                    copy_roles(class, slot, 1, temp, l, c)?;
                } else {
                    copy_roles(class, 0, 1, temp, l, c)?;
                    copy_roles(class, 1, 2, temp, l, c)?;
                }
                return Ok(vec![PAYLOAD; 3]);
            }
            Self::Init(kind, desc) => {
                let parent = l.classes.load_builtin(ARRAY_LIST);
                let reference = MethodRef {
                    class: ARRAY_LIST.name().into(),
                    name: "<init>".into(),
                    descriptor: desc.into(),
                };
                if desc == COPY {
                    required(1, "Null parameter", l, c);
                    validate(kind, class, 1, 2, true, true, l, c)?;
                }
                c.push(W::LocalGet(0));
                if desc != "()V" {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(
                    l.construct(class, &reference, parent, class)?
                        .context("role list constructor")?,
                ));
                if desc == COPY {
                    return Ok(vec![PAYLOAD; 2]);
                }
            }
            Self::View(kind) => {
                field(class, CHECKED, 0, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, TAINTED, 0, c);
                c.push(W::If(BlockType::Empty));
                validate(kind, class, 0, 1, true, true, l, c)?;
                c.push(W::End);
                mark(class, CHECKED, c);
                c.extend([W::End, W::LocalGet(0)]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Write(kind, desc, typed) => {
                let arg = if matches!(desc, INSERT | SET | INSERT_ALL) {
                    2
                } else {
                    1
                };
                let many = matches!(desc, ALL | INSERT_ALL);
                if typed {
                    if desc == ALL {
                        c.extend([
                            W::LocalGet(1),
                            W::RefIsNull,
                            W::If(BlockType::Empty),
                            W::I32Const(1),
                            W::Return,
                            W::End,
                        ]);
                    } else {
                        let msg = if kind == RoleList && matches!(desc, SET | INSERT_ALL) {
                            INVALID
                        } else {
                            "Invalid parameter"
                        };
                        required(arg, msg, l, c);
                    }
                } else {
                    validate(kind, class, arg, arg + 1, many, false, l, c)?;
                }
                let name = match desc {
                    SET => "set",
                    ALL | INSERT_ALL => "addAll",
                    _ => "add",
                };
                let reference = MethodRef {
                    class: ARRAY_LIST.name().into(),
                    name: name.into(),
                    descriptor: desc.into(),
                };
                c.extend((0..=arg).map(W::LocalGet));
                c.push(W::Call(l.special_call(class, &reference, false)?.0));
                if typed && matches!(desc, ADD | SET) {
                    c.push(W::Drop);
                }
                if !typed && many {
                    return Ok(vec![PAYLOAD; 2]);
                }
            }
        }
        Ok(vec![])
    }
}
fn mark(class: u32, slot: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}
fn start<R: Read + Seek>(
    source: u32,
    cursor: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(source, l, c);
    c.extend([
        W::LocalGet(source),
        W::Call(virtual_call(
            COLLECTION,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(cursor),
        W::Call(virtual_call(ITERATOR, "next", ITEM, l)?),
        W::LocalSet(cursor + 1),
    ]);
    Ok(())
}
fn validate<R: Read + Seek>(
    kind: Class,
    class: u32,
    source: u32,
    cursor: u32,
    many: bool,
    strict: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let element = if kind == RoleList {
        Role
    } else {
        RoleUnresolved
    };
    let id = l.classes.load_builtin(builtin(element));
    let item = if many {
        start(source, cursor, l, c)?;
        cursor + 1
    } else {
        source
    };
    // Erased overloads perform a reference cast, which permits null.
    c.extend([
        W::LocalGet(item),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(item),
    ]);
    l.type_test(id, c);
    c.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    if !strict {
        mark(class, TAINTED, c);
        field(class, CHECKED, 0, c);
        c.push(W::If(BlockType::Empty));
    }
    let cause = l.exception(Builtin::ClassCastException);
    let invalid = l.exception(Builtin::IllegalArgumentException);
    c.extend(exceptions::new_throwable(
        invalid,
        W::StructNewDefault(cause),
        W::RefNull(NULL_REF),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
    if !strict {
        c.push(W::End);
    }
    c.push(W::End);
    if many {
        c.extend([W::Br(0), W::End, W::End]);
    }
    Ok(())
}
fn copy_roles<R: Read + Seek>(
    class: u32,
    slot: u32,
    arg: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (kind, element, add) = if slot == 0 {
        (RoleList, Role, ADD_ROLE)
    } else {
        (RoleUnresolvedList, RoleUnresolved, ADD_MISSING)
    };
    let (ty, init) = collections::constructor(class, builtin(kind), "()V", l)?;
    c.extend([
        W::LocalGet(arg),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalSet(temp),
        W::Else,
        W::StructNewDefault(ty),
        W::LocalTee(temp),
        W::Call(init),
    ]);
    start(arg, temp + 1, l, c)?;
    nonnull(temp + 2, l, c);
    c.extend([
        W::LocalGet(temp),
        W::LocalGet(temp + 2),
        W::Call(virtual_call(builtin(element), "clone", ITEM, l)?),
        W::Call(virtual_call(builtin(kind), "add", add, l)?),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    store(class, slot, temp, c);
    Ok(())
}
