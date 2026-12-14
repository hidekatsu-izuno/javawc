mod permission;
use super::{
    Body, concat,
    crypto::Class as Crypto,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Subject,
    Combiner,
    Permission,
    PrivatePermission,
    Refreshable,
    RefreshFailed,
    Credential,
    SecureSet,
    Cursor,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Subject,
        Combiner,
        Permission,
        PrivatePermission,
        Refreshable,
        RefreshFailed,
        Credential,
        SecureSet,
        Cursor,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Subject => "javax/security/auth/Subject",
            Combiner => "javax/security/auth/SubjectDomainCombiner",
            Permission => "javax/security/auth/AuthPermission",
            PrivatePermission => "javax/security/auth/PrivateCredentialPermission",
            Refreshable => "javax/security/auth/Refreshable",
            RefreshFailed => "javax/security/auth/RefreshFailedException",
            Credential => "javax/security/auth/x500/X500PrivateCredential",
            SecureSet => "javawc/internal/SubjectSet",
            Cursor => "javawc/internal/SubjectIterator",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let entries: &'static [(&str, &str)] = match owner {
            Subject => &[
                ("<init>", "()V"),
                (
                    "<init>",
                    "(ZLjava/util/Set;Ljava/util/Set;Ljava/util/Set;)V",
                ),
                ("setReadOnly", "()V"),
                ("isReadOnly", "()Z"),
                (
                    "getSubject",
                    "(Ljava/security/AccessControlContext;)Ljavax/security/auth/Subject;",
                ),
                ("current", "()Ljavax/security/auth/Subject;"),
                (
                    "callAs",
                    "(Ljavax/security/auth/Subject;Ljava/util/concurrent/Callable;)Ljava/lang/Object;",
                ),
                (
                    "doAs",
                    "(Ljavax/security/auth/Subject;Ljava/security/PrivilegedAction;)Ljava/lang/Object;",
                ),
                (
                    "doAs",
                    "(Ljavax/security/auth/Subject;Ljava/security/PrivilegedExceptionAction;)Ljava/lang/Object;",
                ),
                (
                    "doAsPrivileged",
                    "(Ljavax/security/auth/Subject;Ljava/security/PrivilegedAction;Ljava/security/AccessControlContext;)Ljava/lang/Object;",
                ),
                (
                    "doAsPrivileged",
                    "(Ljavax/security/auth/Subject;Ljava/security/PrivilegedExceptionAction;Ljava/security/AccessControlContext;)Ljava/lang/Object;",
                ),
                ("getPrincipals", "()Ljava/util/Set;"),
                ("getPrincipals", "(Ljava/lang/Class;)Ljava/util/Set;"),
                ("getPublicCredentials", "()Ljava/util/Set;"),
                ("getPrivateCredentials", "()Ljava/util/Set;"),
                ("getPublicCredentials", "(Ljava/lang/Class;)Ljava/util/Set;"),
                (
                    "getPrivateCredentials",
                    "(Ljava/lang/Class;)Ljava/util/Set;",
                ),
                ("equals", "(Ljava/lang/Object;)Z"),
                ("toString", "()Ljava/lang/String;"),
                ("hashCode", "()I"),
            ],
            Combiner => &[
                ("<init>", "(Ljavax/security/auth/Subject;)V"),
                ("getSubject", "()Ljavax/security/auth/Subject;"),
                (
                    "combine",
                    "([Ljava/security/ProtectionDomain;[Ljava/security/ProtectionDomain;)[Ljava/security/ProtectionDomain;",
                ),
            ],
            Permission => &[
                ("<init>", "(Ljava/lang/String;)V"),
                ("<init>", "(Ljava/lang/String;Ljava/lang/String;)V"),
            ],
            PrivatePermission => &[
                ("<init>", "(Ljava/lang/String;Ljava/lang/String;)V"),
                ("getCredentialClass", "()Ljava/lang/String;"),
                ("getPrincipals", "()[[Ljava/lang/String;"),
                ("implies", "(Ljava/security/Permission;)Z"),
                ("equals", "(Ljava/lang/Object;)Z"),
                ("hashCode", "()I"),
                ("getActions", "()Ljava/lang/String;"),
                (
                    "newPermissionCollection",
                    "()Ljava/security/PermissionCollection;",
                ),
            ],
            Refreshable => &[("isCurrent", "()Z"), ("refresh", "()V")],
            Credential => &[
                (
                    "<init>",
                    "(Ljava/security/cert/X509Certificate;Ljava/security/PrivateKey;)V",
                ),
                (
                    "<init>",
                    "(Ljava/security/cert/X509Certificate;Ljava/security/PrivateKey;Ljava/lang/String;)V",
                ),
                ("getCertificate", "()Ljava/security/cert/X509Certificate;"),
                ("getPrivateKey", "()Ljava/security/PrivateKey;"),
                ("getAlias", "()Ljava/lang/String;"),
                ("destroy", "()V"),
                ("isDestroyed", "()Z"),
            ],
            SecureSet => &[
                ("size", "()I"),
                ("iterator", "()Ljava/util/Iterator;"),
                ("add", "(Ljava/lang/Object;)Z"),
                ("remove", "(Ljava/lang/Object;)Z"),
                ("contains", "(Ljava/lang/Object;)Z"),
                ("clear", "()V"),
                ("isEmpty", "()Z"),
                ("hashCode", "()I"),
                ("equals", "(Ljava/lang/Object;)Z"),
                ("toString", "()Ljava/lang/String;"),
                ("toArray", "()[Ljava/lang/Object;"),
                ("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;"),
            ],
            Cursor => &[
                ("hasNext", "()Z"),
                ("next", "()Ljava/lang/Object;"),
                ("remove", "()V"),
            ],
            _ => &[],
        };
        entries.iter().copied()
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(a, b)| (name, desc) == (a, b))
            .map(|(a, b)| Self(owner, a, b))
    }
}
fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn init<R: Read + Seek>(owner: Builtin, desc: &str, l: &mut Linker<R>) -> Result<u32> {
    let class = l.classes.load_builtin(owner);
    Ok(l.construct(
        class,
        &MethodRef {
            class: owner.name().into(),
            name: "<init>".into(),
            descriptor: desc.into(),
        },
        class,
        class,
    )?
    .expect("built-in constructor"))
}

use super::{
    collections::Class as Coll,
    sam::Sam,
    security_domain::{self, Class as Security},
    threads,
};
const INT: ValType = ValType::I32;
const SUBJECT: Builtin = Builtin::Auth(Subject);
const SET: Builtin = Builtin::Collections(Coll::Set);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const BACK: Builtin = Builtin::Collections(Coll::LinkedHashSet);
impl Class {
    pub(super) fn access(self) -> u16 {
        match self {
            Refreshable => PUBLIC | INTERFACE | ABSTRACT,
            Combiner | RefreshFailed => PUBLIC,
            Cursor | SecureSet => FINAL,
            _ => PUBLIC | FINAL,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            RefreshFailed => Builtin::Exception,
            Permission => Builtin::SecurityDomain(Security::BasicPermission),
            PrivatePermission => Builtin::SecurityDomain(Security::Permission),
            SecureSet => Builtin::Collections(Coll::AbstractSet),
            _ => Builtin::Object,
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            PrivatePermission => &[ValType::Ref(wasm_encoder::RefType::EXTERNREF), INT],
            Subject | SecureSet => &[PAYLOAD, PAYLOAD, PAYLOAD, INT],
            Credential => &[PAYLOAD; 3],
            Combiner => &[PAYLOAD],
            Cursor => &[PAYLOAD; 2],
            _ => &[],
        }
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            Subject => &[Builtin::Serializable],
            Combiner => &[Builtin::SecurityDomain(Security::DomainCombiner)],
            Credential => &[Builtin::Crypto(Crypto::Destroyable)],
            Cursor => &[ITER],
            SecureSet => &[SET],
            _ => &[],
        }
    }
}
impl Method {
    pub(super) fn since(self) -> u16 {
        if matches!(self.1, "current" | "callAs") {
            18
        } else {
            8
        }
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match (self.0, self.1) {
                (Subject, "current" | "callAs" | "getSubject" | "doAs" | "doAsPrivileged") => {
                    STATIC
                }
                (Refreshable, _) => ABSTRACT,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(owner, name, desc) = self;
        let mut locals = vec![];
        match owner {
            Refreshable => c.push(W::Unreachable),
            Credential => match name {
                "<init>" => {
                    for i in 0..if desc.contains("String") { 3 } else { 2 } {
                        c.extend([W::LocalGet(i + 1), W::RefIsNull, W::If(BlockType::Empty)]);
                        throw(Builtin::IllegalArgumentException, l, c);
                        c.push(W::End);
                        threads::store(class, 0, i, W::LocalGet(i + 1), c);
                    }
                }
                "destroy" => {
                    for i in 0..3 {
                        threads::store(class, 0, i, NIL, c)
                    }
                }
                "isDestroyed" => {
                    field(class, 0, 0, c);
                    c.push(W::RefIsNull)
                }
                _ => field(
                    class,
                    match name {
                        "getCertificate" => 0,
                        "getPrivateKey" => 1,
                        _ => 2,
                    },
                    0,
                    c,
                ),
            },
            Permission => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(concat::word("createLoginContext", l)),
                    W::Call(l.string_equals()),
                    W::If(BlockType::Empty),
                    W::Call(concat::word("createLoginContext.*", l)),
                    W::LocalSet(1),
                    W::End,
                ]);
                locals = security_domain::permission::initialize_basic(
                    class,
                    desc.matches(';').count() == 2,
                    l,
                    c,
                )?;
            }
            PrivatePermission => locals = permission::emit(name, class, l, c)?,
            Combiner => match name {
                "<init>" => {
                    nonnull(1, l, c);
                    threads::store(class, 0, 0, W::LocalGet(1), c)
                }
                "getSubject" => field(class, 0, 0, c),
                _ => locals = combine(class, l, c)?,
            },
            SecureSet | Cursor => secure_set(self, class, l, c)?,
            Subject => match name {
                "current" | "getSubject" => {
                    if name == "getSubject" && l.classes.target_release() >= 24 {
                        throw(Builtin::UnsupportedOperationException, l, c)
                    } else if name == "getSubject" {
                        nonnull(0, l, c);
                        field(
                            l.classes
                                .load_builtin(Builtin::SecurityDomain(Security::AccessContext)),
                            1,
                            0,
                            c,
                        );
                        let comb = l.classes.load_builtin(Builtin::Auth(Combiner));
                        c.extend([
                            W::LocalTee(0),
                            W::RefTestNonNull(HeapType::Concrete(comb)),
                            W::If(BlockType::Result(PAYLOAD)),
                        ]);
                        field(comb, 0, 0, c);
                        c.extend([W::Else, NIL, W::End]);
                    } else {
                        c.push(W::Call(l.current_thread()));
                        c.push(W::LocalSet(0));
                        if name == "current" {
                            locals.push(PAYLOAD)
                        }
                        field(
                            l.classes.load_builtin(Builtin::Thread),
                            threads::SUBJECT,
                            0,
                            c,
                        )
                    }
                }
                "callAs" | "doAs" | "doAsPrivileged" => locals = invoke(name, desc, l, c)?,
                "<init>" => {
                    let args = desc != "()V";
                    let tmp = if args { 5 } else { 1 };
                    locals.push(PAYLOAD);
                    for i in 0..3 {
                        if args {
                            nonnull(i + 2, l, c)
                        }
                        c.extend([
                            W::StructNewDefault(l.builtin_instance(BACK)),
                            W::LocalTee(tmp),
                            W::Call(init(BACK, "()V", l)?),
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(0),
                            W::LocalGet(tmp),
                            NIL,
                            W::I32Const(i as i32),
                            W::StructNew(l.builtin_instance(Builtin::Auth(SecureSet))),
                            set(class, i),
                        ]);
                        if args {
                            field(class, i, 0, c);
                            c.extend([
                                W::LocalGet(i + 2),
                                W::Call(virtual_call(
                                    SET,
                                    "addAll",
                                    "(Ljava/util/Collection;)Z",
                                    l,
                                )?),
                                W::Drop,
                            ]);
                        }
                    }
                    if args {
                        threads::store(class, 0, 3, W::LocalGet(1), c)
                    }
                }
                "setReadOnly" => threads::store(class, 0, 3, W::I32Const(1), c),
                "isReadOnly" => field(class, 3, 0, c),
                "equals" => {
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                    for i in 0..3 {
                        field(class, i, 0, c);
                        field(class, i, 1, c);
                        c.push(W::Call(virtual_call(
                            SET,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?));
                        if i > 0 {
                            c.push(W::I32And)
                        }
                    }
                }
                "hashCode" => {
                    for i in 0..2 {
                        field(class, i, 0, c);
                        c.push(W::Call(virtual_call(SET, "hashCode", "()I", l)?))
                    }
                    c.push(W::I32Xor)
                }
                "toString" => locals = display(class, l, c)?,
                _ => {
                    let i = match name {
                        "getPrincipals" => 0,
                        "getPublicCredentials" => 1,
                        _ => 2,
                    };
                    if desc.starts_with("()") {
                        field(class, i, 0, c)
                    } else {
                        locals = filtered(class, i, l, c)?
                    }
                }
            },
            RefreshFailed => unreachable!(),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn invoke<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let call = name == "callAs";
    let checked = desc.contains("ExceptionAction");
    let action = if call {
        "java/util/concurrent/Callable"
    } else if checked {
        "java/security/PrivilegedExceptionAction"
    } else {
        "java/security/PrivilegedAction"
    };
    let sam = Sam::by_name(action).expect("subject callback");
    let target = virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, l)?;
    let thread = if name == "doAsPrivileged" { 3 } else { 2 };
    let (prev, result, err) = (thread + 1, thread + 2, thread + 3);
    let ty = l.classes.load_builtin(Builtin::Thread);
    nonnull(1, l, c);
    c.extend([W::Call(l.current_thread()), W::LocalSet(thread)]);
    field(ty, threads::SUBJECT, thread, c);
    c.push(W::LocalSet(prev));
    threads::store(ty, thread, threads::SUBJECT, W::LocalGet(0), c);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::Call(target),
        W::LocalSet(result),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([W::LocalSet(err), W::End]);
    threads::store(ty, thread, threads::SUBJECT, W::LocalGet(prev), c);
    c.extend([
        W::LocalGet(err),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::Return,
        W::End,
    ]);
    if checked || call {
        c.extend([
            W::LocalGet(err),
            W::RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Exception),
            )),
        ]);
        if checked {
            c.extend([
                W::LocalGet(err),
                W::RefTestNonNull(HeapType::Concrete(
                    l.classes.load_builtin(Builtin::RuntimeException),
                )),
                W::I32Eqz,
                W::I32And,
            ])
        }
        c.push(W::If(BlockType::Empty));
        let wrapper = if call {
            Builtin::CompletionException
        } else {
            Builtin::SecurityDomain(Security::PrivilegedException)
        };
        c.extend(exceptions::new_throwable(
            l.exception(wrapper),
            W::LocalGet(err),
            NIL,
            true,
        ));
        c.extend([W::Throw(exceptions::TAG), W::End]);
    }
    c.extend([W::LocalGet(err), W::Throw(exceptions::TAG)]);
    Ok(vec![PAYLOAD; 4])
}
fn secure_set<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let Method(owner, name, desc) = method;
    let cursor = owner == Cursor;
    if matches!(name, "remove" | "add" | "clear") {
        field(class, 0, 0, c);
        let ty = l.classes.load_builtin(SUBJECT);
        c.extend([
            cast(ty),
            W::StructGet {
                struct_type_index: ty,
                field_index: 3,
            },
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalStateException, l, c);
        c.push(W::End)
    }
    if name == "add" {
        nonnull(1, l, c);
        field(class, 3, 0, c);
        let principal = l.classes.load_builtin(Builtin::Crypto(Crypto::Principal));
        c.extend([
            W::I32Eqz,
            W::Call(l.class_mirror(principal).1),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::SecurityException, l, c);
        c.push(W::End)
    }
    if name == "iterator" {
        field(class, 0, 0, c)
    }
    field(class, 1, 0, c);
    if !desc.starts_with("()") {
        c.push(W::LocalGet(1))
    }
    let target = if cursor {
        ITER
    } else if matches!(name, "toString" | "hashCode" | "equals") {
        Builtin::Object
    } else {
        SET
    };
    c.push(W::Call(virtual_call(target, name, desc, l)?));
    if name == "iterator" {
        c.push(W::StructNew(l.builtin_instance(Builtin::Auth(Cursor))))
    }
    Ok(())
}

fn loop_set<R: Read + Seek>(
    class: u32,
    index: u32,
    iter: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, index, 0, c);
    c.extend([
        W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(iter),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iter),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iter),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::LocalSet(iter + 1),
    ]);
    Ok(())
}
fn filtered<R: Read + Seek>(
    class: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.extend([
        W::StructNewDefault(l.builtin_instance(BACK)),
        W::LocalTee(2),
        W::Call(init(BACK, "()V", l)?),
    ]);
    loop_set(class, index, 3, l, c)?;
    c.extend([
        W::LocalGet(1),
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(4),
        W::Call(virtual_call(SET, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD; 3])
}
fn display<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([W::Call(concat::word("Subject:\n", l)), W::LocalSet(1)]);
    for (i, label) in [
        "\tPrincipal: ",
        "\tPublic Credential: ",
        "\tPrivate Credential: ",
    ]
    .into_iter()
    .enumerate()
    {
        loop_set(class, i as u32, 2, l, c)?;
        c.extend([
            W::LocalGet(1),
            W::Call(concat::word(label, l)),
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Object,
                "toString",
                "()Ljava/lang/String;",
                l,
            )?),
            W::Call(concat::word("\n", l)),
            W::Call(l.concatenate_strings(4)),
            W::LocalSet(1),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.push(W::LocalGet(1));
    Ok(vec![PAYLOAD; 3])
}
fn combine<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let domains = l.classes.load("[Ljava/security/ProtectionDomain;")?;
    let principals = l.classes.load("[Ljava/security/Principal;")?;
    let pd = l
        .classes
        .load_builtin(Builtin::SecurityDomain(Security::ProtectionDomain));
    let list = Builtin::Collections(Coll::LinkedHashSet);
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
        W::StructNewDefault(l.builtin_instance(list)),
        W::LocalTee(3),
        W::Call(init(list, "()V", l)?),
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::Call(virtual_call(
            SUBJECT,
            "getPrincipals",
            "()Ljava/util/Set;",
            l,
        )?),
        W::I32Const(0),
        W::ArrayNewDefault(principals),
        W::Call(virtual_call(
            SET,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(4),
    ]);
    for arg in [1, 2] {
        c.extend([
            W::I32Const(0),
            W::LocalSet(5),
            W::Block(BlockType::Empty),
            W::LocalGet(arg),
            W::RefIsNull,
            W::BrIf(0),
            W::Loop(BlockType::Empty),
            W::LocalGet(5),
            W::LocalGet(arg),
            cast(domains),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(arg),
            cast(domains),
            W::LocalGet(5),
            W::ArrayGet(domains),
            W::LocalSet(6),
            W::LocalGet(5),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(5),
            W::LocalGet(6),
            W::RefIsNull,
            W::BrIf(0),
        ]);
        if arg == 1 {
            field(pd, 4, 6, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            for i in 0..3 {
                field(pd, i, 6, c)
            }
            c.extend([
                W::LocalGet(4),
                W::I32Const(0),
                W::StructNew(pd),
                W::LocalSet(6),
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(3),
            W::LocalGet(6),
            W::Call(virtual_call(SET, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(3),
        W::Call(virtual_call(SET, "isEmpty", "()Z", l)?),
        W::If(BlockType::Empty),
        NIL,
        W::Return,
        W::End,
        W::LocalGet(3),
        W::I32Const(0),
        W::ArrayNewDefault(domains),
        W::Call(virtual_call(
            SET,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, INT, PAYLOAD])
}
