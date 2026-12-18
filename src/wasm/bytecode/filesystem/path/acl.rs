//! ACL entries are provider-independent values. Neither a builder nor an entry
//! retains the caller's mutable collections. Bit positions follow enum order.
use super::{Class, cast, input};
use crate::{
    java::classfile::{PUBLIC, STATIC, VARARGS},
    wasm::bytecode::{
        Body,
        builder::TextBuilder,
        collections,
        concat::word,
        documents::{field, nonnull, virtual_call},
        enums,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

pub(in crate::wasm::bytecode) const FLAGS: &[&str] = &[
    "FILE_INHERIT",
    "DIRECTORY_INHERIT",
    "NO_PROPAGATE_INHERIT",
    "INHERIT_ONLY",
];
pub(in crate::wasm::bytecode) const PERMISSION_FIELDS: &[&str] = &[
    "READ_DATA",
    "WRITE_DATA",
    "APPEND_DATA",
    "READ_NAMED_ATTRS",
    "WRITE_NAMED_ATTRS",
    "EXECUTE",
    "DELETE_CHILD",
    "READ_ATTRIBUTES",
    "WRITE_ATTRIBUTES",
    "DELETE",
    "READ_ACL",
    "WRITE_ACL",
    "WRITE_OWNER",
    "SYNCHRONIZE",
    "LIST_DIRECTORY",
    "ADD_FILE",
    "ADD_SUBDIRECTORY",
];
pub(in crate::wasm::bytecode) fn permissions() -> &'static [&'static str] {
    &PERMISSION_FIELDS[..14]
}
pub(in crate::wasm::bytecode) fn canonical(name: &str) -> &str {
    match name {
        "LIST_DIRECTORY" => "READ_DATA",
        "ADD_FILE" => "WRITE_DATA",
        "ADD_SUBDIRECTORY" => "APPEND_DATA",
        _ => name,
    }
}

const ENTRY: Builtin = Builtin::NioPath(Class::AclEntry);
const BUILDER: Builtin = Builtin::NioPath(Class::AclBuilder);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const HASH_SET: Builtin = Builtin::Collections(collections::Class::HashSet);
const EMPTY: BlockType = BlockType::Empty;
const TEXT: &str = "()Ljava/lang/String;";
const PERMS: u32 = 2;
const OPTIONS: u32 = 3;
const HASH: u32 = 4;

fn members(index: u32) -> (Builtin, &'static [&'static str]) {
    if index == PERMS {
        (Builtin::NioPath(Class::AclPermission), permissions())
    } else {
        (Builtin::NioPath(Class::AclFlag), FLAGS)
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Values(Class),
    ValueOf(Class),
    New(bool),
    Build,
    Get(u32),
    Set(u32, bool),
    Equal,
    Hash,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::AclType,"values","()[Ljava/nio/file/attribute/AclEntryType;") => Self::Values(Class::AclType),
        (Class::AclType,"valueOf","(Ljava/lang/String;)Ljava/nio/file/attribute/AclEntryType;") => Self::ValueOf(Class::AclType),
        (Class::AclFlag,"values","()[Ljava/nio/file/attribute/AclEntryFlag;") => Self::Values(Class::AclFlag),
        (Class::AclFlag,"valueOf","(Ljava/lang/String;)Ljava/nio/file/attribute/AclEntryFlag;") => Self::ValueOf(Class::AclFlag),
        (Class::AclPermission,"values","()[Ljava/nio/file/attribute/AclEntryPermission;") => Self::Values(Class::AclPermission),
        (Class::AclPermission,"valueOf","(Ljava/lang/String;)Ljava/nio/file/attribute/AclEntryPermission;") => Self::ValueOf(Class::AclPermission),
        (Class::AclEntry,"newBuilder","()Ljava/nio/file/attribute/AclEntry$Builder;") => Self::New(false),
        (Class::AclEntry,"newBuilder","(Ljava/nio/file/attribute/AclEntry;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::New(true),
        (Class::AclEntry,"type","()Ljava/nio/file/attribute/AclEntryType;") => Self::Get(0),
        (Class::AclEntry,"principal","()Ljava/nio/file/attribute/UserPrincipal;") => Self::Get(1),
        (Class::AclEntry,"permissions","()Ljava/util/Set;") => Self::Get(PERMS),
        (Class::AclEntry,"flags","()Ljava/util/Set;") => Self::Get(OPTIONS),
        (Class::AclEntry,"equals","(Ljava/lang/Object;)Z") => Self::Equal,
        (Class::AclEntry,"hashCode","()I") => Self::Hash,
        (Class::AclEntry,"toString",TEXT) => Self::Text,
        (Class::AclBuilder,"build","()Ljava/nio/file/attribute/AclEntry;") => Self::Build,
        (Class::AclBuilder,"setType","(Ljava/nio/file/attribute/AclEntryType;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::Set(0,false),
        (Class::AclBuilder,"setPrincipal","(Ljava/nio/file/attribute/UserPrincipal;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::Set(1,false),
        (Class::AclBuilder,"setPermissions","(Ljava/util/Set;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::Set(PERMS,false),
        (Class::AclBuilder,"setPermissions","([Ljava/nio/file/attribute/AclEntryPermission;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::Set(PERMS,true),
        (Class::AclBuilder,"setFlags","(Ljava/util/Set;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::Set(OPTIONS,false),
        (Class::AclBuilder,"setFlags","([Ljava/nio/file/attribute/AclEntryFlag;)Ljava/nio/file/attribute/AclEntry$Builder;") => Self::Set(OPTIONS,true),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::New(_) | Self::Values(_) | Self::ValueOf(_) => STATIC,
                Self::Set(_, true) => VARARGS,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let mut locals = vec![];
        match self {
            Self::Values(k) => enums::values(Builtin::NioPath(k), l, c)?,
            Self::ValueOf(k) => enums::value_of(Builtin::NioPath(k), l, c),
            Self::New(false) => c.push(W::StructNewDefault(l.builtin_instance(BUILDER))),
            Self::New(true) | Self::Build => {
                let build = matches!(self, Self::Build);
                let (from, to) = if build {
                    (BUILDER, ENTRY)
                } else {
                    (ENTRY, BUILDER)
                };
                let src = l.classes.load_builtin(from);
                if build {
                    for (i, msg) in [(0, "Missing type component"), (1, "Missing who component")] {
                        field(src, i, 0, c);
                        c.extend([W::RefIsNull, W::If(EMPTY)]);
                        exceptions::throw_new_with_message(
                            l.exception(Builtin::IllegalStateException),
                            W::Call(word(msg, l)),
                            c,
                        );
                        c.push(W::End);
                    }
                } else {
                    nonnull(0, l, c);
                }
                for i in 0..4 {
                    field(src, i, 0, c);
                }
                if build {
                    c.push(W::I32Const(0));
                }
                c.push(W::StructNew(l.builtin_instance(to)));
            }
            Self::Set(i, array) => {
                nonnull(1, l, c);
                let builder = l.classes.load_builtin(BUILDER);
                if i >= PERMS {
                    locals = mask(i, array, l, c)?;
                }
                c.extend([
                    W::LocalGet(0),
                    cast(builder),
                    W::LocalGet(if i >= PERMS { 2 } else { 1 }),
                    W::StructSet {
                        struct_type_index: builder,
                        field_index: i,
                    },
                    W::LocalGet(0),
                ]);
            }
            Self::Get(i) if i < PERMS => field(l.classes.load_builtin(ENTRY), i, 0, c),
            Self::Get(i) => {
                let (set, init) = input::construct(HASH_SET, "()V", l)?;
                let add = virtual_call(HASH_SET, "add", "(Ljava/lang/Object;)Z", l)?;
                c.extend([W::StructNewDefault(set), W::LocalTee(1), W::Call(init)]);
                visit(i, l, c, |constant, c| {
                    c.extend([
                        W::LocalGet(1),
                        W::GlobalGet(constant),
                        W::Call(add),
                        W::Drop,
                    ])
                });
                c.push(W::LocalGet(1));
                locals.push(PAYLOAD);
            }
            Self::Equal => {
                let entry = l.classes.load_builtin(ENTRY);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(EMPTY),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::Block(EMPTY),
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(entry)),
                    W::I32Eqz,
                    W::BrIf(0),
                ]);
                for i in 0..4 {
                    field(entry, i, 0, c);
                    field(entry, i, 1, c);
                    c.push(match i {
                        0 => W::RefEq,
                        1 => W::Call(virtual_call(
                            Builtin::Object,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?),
                        _ => W::I32Eq,
                    });
                    c.extend([W::I32Eqz, W::BrIf(0)]);
                }
                c.extend([W::I32Const(1), W::Return, W::End, W::I32Const(0)]);
            }
            Self::Hash => {
                // The Java 25 profile uses Objects.hash. Older profiles fold
                // with 127 starting at type.hashCode(). Sum both sets in place.
                let entry = l.classes.load_builtin(ENTRY);
                field(entry, HASH, 0, c);
                c.extend([
                    W::LocalTee(1),
                    W::I32Eqz,
                    W::If(EMPTY),
                    W::LocalGet(0),
                    cast(entry),
                ]);
                let hash = virtual_call(Builtin::Object, "hashCode", "()I", l)?;
                let modern = l.classes.target_release() >= 25;
                c.push(W::I32Const(i32::from(modern)));
                for i in 0..4 {
                    c.extend([W::I32Const(if modern { 31 } else { 127 }), W::I32Mul]);
                    if i < PERMS {
                        field(l.classes.load_builtin(ENTRY), i, 0, c);
                        c.push(W::Call(hash));
                    } else {
                        c.extend([W::I32Const(0), W::LocalSet(1)]);
                        visit(i, l, c, |constant, c| {
                            c.extend([
                                W::LocalGet(1),
                                W::GlobalGet(constant),
                                W::Call(hash),
                                W::I32Add,
                                W::LocalSet(1),
                            ])
                        });
                        c.push(W::LocalGet(1));
                    }
                    c.push(W::I32Add);
                }
                c.extend([
                    W::LocalTee(1),
                    W::StructSet {
                        struct_type_index: entry,
                        field_index: HASH,
                    },
                    W::End,
                    W::LocalGet(1),
                ]);
                locals.push(ValType::I32);
            }
            Self::Text => {
                let b = TextBuilder::start(1, l, c)?;
                let get = virtual_call(Builtin::NioPath(Class::UserPrincipal), "getName", TEXT, l)?;
                let name = virtual_call(Builtin::Enum, "name", TEXT, l)?;
                let entry = l.classes.load_builtin(ENTRY);
                for i in [1, PERMS, OPTIONS, 0] {
                    if i < PERMS {
                        let mut value = vec![];
                        if i == 0 {
                            b.append([W::Call(word(":", l))], c);
                        }
                        field(entry, i, 0, &mut value);
                        value.push(W::Call(if i == 1 { get } else { name }));
                        b.append(value, c);
                    } else {
                        c.extend([W::I32Const(0), W::LocalSet(2)]);
                        let colon = word(":", l);
                        let slash = word("/", l);
                        visit(i, l, c, |constant, c| {
                            c.extend([W::LocalGet(2), W::If(EMPTY)]);
                            b.append([W::Call(slash)], c);
                            c.push(W::Else);
                            b.append([W::Call(colon)], c);
                            c.extend([W::I32Const(1), W::LocalSet(2), W::End]);
                            b.append([W::GlobalGet(constant), W::Call(name)], c);
                        });
                    }
                }
                b.finish(c);
                locals.extend([PAYLOAD, ValType::I32]);
            }
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// Delay the store until the entire array or iterator has passed validation.
fn mask<R: Read + Seek>(
    i: u32,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (kind, _) = members(i);
    let ty = l.classes.load_builtin(kind);
    const MASK: u32 = 2;
    const ITEM: u32 = 3;
    const CURSOR: u32 = 4;
    if !array {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(CURSOR),
        ]);
    }
    c.extend([W::Block(EMPTY), W::Loop(EMPTY)]);
    if array {
        let a = l.classes.load(&format!("[L{};", kind.name()))?;
        c.extend([
            W::LocalGet(CURSOR),
            W::LocalGet(1),
            cast(a),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
            cast(a),
            W::LocalGet(CURSOR),
            W::ArrayGet(a),
            W::LocalGet(CURSOR),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(CURSOR),
        ]);
    } else {
        c.extend([
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        ]);
    }
    c.push(W::LocalSet(ITEM));
    nonnull(ITEM, l, c);
    c.extend([W::LocalGet(MASK), W::I32Const(1), W::LocalGet(ITEM)]);
    if !array {
        l.checked_cast(ty, ITEM, c);
    }
    c.extend([
        W::Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
        W::I32Shl,
        W::I32Or,
        W::LocalSet(MASK),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        if array { ValType::I32 } else { PAYLOAD },
    ])
}

fn visit<R: Read + Seek>(
    i: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    mut body: impl FnMut(u32, &mut Vec<W<'static>>),
) {
    let (kind, names) = members(i);
    let entry = l.classes.load_builtin(ENTRY);
    let ty = l.classes.load_builtin(kind);
    c.push(W::Call(l.initialize(ty)));
    for (bit, name) in names.iter().enumerate() {
        field(entry, i, 0, c);
        c.extend([W::I32Const(1 << bit), W::I32And, W::If(EMPTY)]);
        body(l.object_constant(kind, name).index, c);
        c.push(W::End);
    }
}

pub(super) fn signature(owner: &str, name: &str, desc: &str) -> Option<&'static str> {
    match (owner, name, desc) {
        ("java/nio/file/attribute/AclEntry", "permissions", "()Ljava/util/Set;") => {
            Some("()Ljava/util/Set<Ljava/nio/file/attribute/AclEntryPermission;>;")
        }
        ("java/nio/file/attribute/AclEntry", "flags", "()Ljava/util/Set;") => {
            Some("()Ljava/util/Set<Ljava/nio/file/attribute/AclEntryFlag;>;")
        }
        (
            "java/nio/file/attribute/AclEntry$Builder",
            "setPermissions",
            "(Ljava/util/Set;)Ljava/nio/file/attribute/AclEntry$Builder;",
        ) => Some(
            "(Ljava/util/Set<Ljava/nio/file/attribute/AclEntryPermission;>;)Ljava/nio/file/attribute/AclEntry$Builder;",
        ),
        (
            "java/nio/file/attribute/AclEntry$Builder",
            "setFlags",
            "(Ljava/util/Set;)Ljava/nio/file/attribute/AclEntry$Builder;",
        ) => Some(
            "(Ljava/util/Set<Ljava/nio/file/attribute/AclEntryFlag;>;)Ljava/nio/file/attribute/AclEntry$Builder;",
        ),
        ("java/nio/file/attribute/AclFileAttributeView", "getAcl", "()Ljava/util/List;") => {
            Some("()Ljava/util/List<Ljava/nio/file/attribute/AclEntry;>;")
        }
        ("java/nio/file/attribute/AclFileAttributeView", "setAcl", "(Ljava/util/List;)V") => {
            Some("(Ljava/util/List<Ljava/nio/file/attribute/AclEntry;>;)V")
        }
        _ => None,
    }
}
