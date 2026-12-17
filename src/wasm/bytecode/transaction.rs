//! Jakarta Transactions contracts and per-thread local coordinator.
use super::{
    Body, Value,
    boxing::Primitive,
    collections, concat,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    language::management::rmi,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC};
use Builtin::Transaction as B;
use Class::*;
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
pub(super) const ERROR_CODE: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    HeuristicCommitException,
    RollbackException,
    UserTransaction,
    NotSupportedException,
    SystemException,
    HeuristicMixedException,
    HeuristicRollbackException,
    TransactionRolledbackException,
    InvalidTransactionException,
    Transaction,
    Synchronization,
    TransactionSynchronizationRegistry,
    TransactionalException,
    TransactionRequiredException,
    Status,
    TransactionManager,
    Manager,
    Local,
    Branch,
    XAException,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        HeuristicCommitException,
        RollbackException,
        UserTransaction,
        NotSupportedException,
        SystemException,
        HeuristicMixedException,
        HeuristicRollbackException,
        TransactionRolledbackException,
        InvalidTransactionException,
        Transaction,
        Synchronization,
        TransactionSynchronizationRegistry,
        TransactionalException,
        TransactionRequiredException,
        Status,
        TransactionManager,
        Manager,
        Local,
        Branch,
        XAException,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            HeuristicCommitException => "jakarta/transaction/HeuristicCommitException",
            RollbackException => "jakarta/transaction/RollbackException",
            UserTransaction => "jakarta/transaction/UserTransaction",
            NotSupportedException => "jakarta/transaction/NotSupportedException",
            SystemException => "jakarta/transaction/SystemException",
            HeuristicMixedException => "jakarta/transaction/HeuristicMixedException",
            HeuristicRollbackException => "jakarta/transaction/HeuristicRollbackException",
            TransactionRolledbackException => "jakarta/transaction/TransactionRolledbackException",
            InvalidTransactionException => "jakarta/transaction/InvalidTransactionException",
            Transaction => "jakarta/transaction/Transaction",
            Synchronization => "jakarta/transaction/Synchronization",
            TransactionSynchronizationRegistry => {
                "jakarta/transaction/TransactionSynchronizationRegistry"
            }
            TransactionalException => "jakarta/transaction/TransactionalException",
            TransactionRequiredException => "jakarta/transaction/TransactionRequiredException",
            Status => "jakarta/transaction/Status",
            TransactionManager => "jakarta/transaction/TransactionManager",
            Manager => "javawc/internal/TransactionManager",
            Local => "javawc/internal/LocalTransaction",
            Branch => "javawc/internal/TransactionBranch",
            XAException => "javax/transaction/xa/XAException",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self {
            UserTransaction
            | Transaction
            | Synchronization
            | TransactionSynchronizationRegistry
            | Status
            | TransactionManager => PUBLIC | ABSTRACT | INTERFACE,
            Manager | Local | Branch => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            HeuristicCommitException
            | RollbackException
            | NotSupportedException
            | SystemException
            | HeuristicMixedException
            | HeuristicRollbackException => Builtin::Exception,
            TransactionRolledbackException
            | InvalidTransactionException
            | TransactionRequiredException => rmi::builtin(rmi::Class::RemoteException),
            XAException => Builtin::Exception,
            TransactionalException => Builtin::RuntimeException,
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Manager => vec![
                B(UserTransaction),
                B(TransactionManager),
                B(TransactionSynchronizationRegistry),
            ],
            Local => vec![B(Transaction)],
            Branch => vec![Builtin::by_name("javax/transaction/xa/Xid").expect("JDBC Xid")],
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            SystemException | XAException => &[ValType::I32],
            Branch => &[ValType::I64, ValType::I64],
            // Status, resources, regular and interposed callbacks, deadline, association state.
            Local => &[
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I64,
                ValType::I32,
                PAYLOAD,      // XAResource
                PAYLOAD,      // Xid
                ValType::I32, // Branch association
            ],
            _ => &[],
        }
    }
}
pub(super) fn checked_exceptions(owner: &str, name: &str) -> Option<&'static [&'static str]> {
    Some(match (owner.strip_prefix("jakarta/transaction/")?, name) {
        ("UserTransaction", "begin") => &[
            "jakarta/transaction/NotSupportedException",
            "jakarta/transaction/SystemException",
        ],
        ("UserTransaction", "commit") => &[
            "jakarta/transaction/RollbackException",
            "jakarta/transaction/HeuristicMixedException",
            "jakarta/transaction/HeuristicRollbackException",
            "java/lang/SecurityException",
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("UserTransaction", "rollback") => &[
            "java/lang/IllegalStateException",
            "java/lang/SecurityException",
            "jakarta/transaction/SystemException",
        ],
        ("UserTransaction", "setRollbackOnly") => &[
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("UserTransaction", "getStatus") => &["jakarta/transaction/SystemException"],
        ("UserTransaction", "setTransactionTimeout") => &["jakarta/transaction/SystemException"],
        ("Transaction", "commit") => &[
            "jakarta/transaction/RollbackException",
            "jakarta/transaction/HeuristicMixedException",
            "jakarta/transaction/HeuristicRollbackException",
            "java/lang/SecurityException",
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("Transaction", "delistResource") => &[
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("Transaction", "enlistResource") => &[
            "jakarta/transaction/RollbackException",
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("Transaction", "getStatus") => &["jakarta/transaction/SystemException"],
        ("Transaction", "registerSynchronization") => &[
            "jakarta/transaction/RollbackException",
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("Transaction", "rollback") => &[
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("Transaction", "setRollbackOnly") => &[
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("TransactionManager", "begin") => &[
            "jakarta/transaction/NotSupportedException",
            "jakarta/transaction/SystemException",
        ],
        ("TransactionManager", "commit") => &[
            "jakarta/transaction/RollbackException",
            "jakarta/transaction/HeuristicMixedException",
            "jakarta/transaction/HeuristicRollbackException",
            "java/lang/SecurityException",
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("TransactionManager", "getStatus") => &["jakarta/transaction/SystemException"],
        ("TransactionManager", "getTransaction") => &["jakarta/transaction/SystemException"],
        ("TransactionManager", "resume") => &[
            "jakarta/transaction/InvalidTransactionException",
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("TransactionManager", "rollback") => &[
            "java/lang/IllegalStateException",
            "java/lang/SecurityException",
            "jakarta/transaction/SystemException",
        ],
        ("TransactionManager", "setRollbackOnly") => &[
            "java/lang/IllegalStateException",
            "jakarta/transaction/SystemException",
        ],
        ("TransactionManager", "setTransactionTimeout") => &["jakarta/transaction/SystemException"],
        ("TransactionManager", "suspend") => &["jakarta/transaction/SystemException"],
        _ => return None,
    })
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let entries: &[(&str, &str)] = match owner {
            HeuristicCommitException => &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")],
            RollbackException => &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")],
            UserTransaction => &[
                ("begin", "()V"),
                ("commit", "()V"),
                ("rollback", "()V"),
                ("setRollbackOnly", "()V"),
                ("getStatus", "()I"),
                ("setTransactionTimeout", "(I)V"),
            ],
            NotSupportedException => &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")],
            Branch => &[
                ("getFormatId", "()I"),
                ("getGlobalTransactionId", "()[B"),
                ("getBranchQualifier", "()[B"),
            ],
            SystemException | XAException => &[
                ("<init>", "()V"),
                ("<init>", "(Ljava/lang/String;)V"),
                ("<init>", "(I)V"),
            ],
            HeuristicMixedException => &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")],
            HeuristicRollbackException => &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")],
            TransactionRolledbackException => {
                &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")]
            }
            InvalidTransactionException => {
                &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")]
            }
            Transaction | Local => &[
                ("commit", "()V"),
                ("delistResource", "(Ljavax/transaction/xa/XAResource;I)Z"),
                ("enlistResource", "(Ljavax/transaction/xa/XAResource;)Z"),
                ("getStatus", "()I"),
                (
                    "registerSynchronization",
                    "(Ljakarta/transaction/Synchronization;)V",
                ),
                ("rollback", "()V"),
                ("setRollbackOnly", "()V"),
            ],
            Synchronization => &[("beforeCompletion", "()V"), ("afterCompletion", "(I)V")],
            TransactionSynchronizationRegistry => &[
                ("getTransactionKey", "()Ljava/lang/Object;"),
                ("putResource", "(Ljava/lang/Object;Ljava/lang/Object;)V"),
                ("getResource", "(Ljava/lang/Object;)Ljava/lang/Object;"),
                (
                    "registerInterposedSynchronization",
                    "(Ljakarta/transaction/Synchronization;)V",
                ),
                ("getTransactionStatus", "()I"),
                ("setRollbackOnly", "()V"),
                ("getRollbackOnly", "()Z"),
            ],
            TransactionalException => &[("<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V")],
            TransactionRequiredException => {
                &[("<init>", "()V"), ("<init>", "(Ljava/lang/String;)V")]
            }
            Status => &[],
            TransactionManager => &[
                ("begin", "()V"),
                ("commit", "()V"),
                ("getStatus", "()I"),
                ("getTransaction", "()Ljakarta/transaction/Transaction;"),
                ("resume", "(Ljakarta/transaction/Transaction;)V"),
                ("rollback", "()V"),
                ("setRollbackOnly", "()V"),
                ("setTransactionTimeout", "(I)V"),
                ("suspend", "()Ljakarta/transaction/Transaction;"),
            ],
            Manager => &[
                ("begin", "()V"),
                ("commit", "()V"),
                ("getStatus", "()I"),
                ("getTransaction", "()Ljakarta/transaction/Transaction;"),
                ("resume", "(Ljakarta/transaction/Transaction;)V"),
                ("rollback", "()V"),
                ("setRollbackOnly", "()V"),
                ("setTransactionTimeout", "(I)V"),
                ("suspend", "()Ljakarta/transaction/Transaction;"),
                ("getTransactionKey", "()Ljava/lang/Object;"),
                ("putResource", "(Ljava/lang/Object;Ljava/lang/Object;)V"),
                ("getResource", "(Ljava/lang/Object;)Ljava/lang/Object;"),
                (
                    "registerInterposedSynchronization",
                    "(Ljakarta/transaction/Synchronization;)V",
                ),
                ("getTransactionStatus", "()I"),
                ("getRollbackOnly", "()Z"),
            ],
        };
        entries.iter().copied()
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(x, y)| (x, y) == (n, d))
            .map(|(x, y)| Self(owner, x, y))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC | (self.0.access() & ABSTRACT)
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut c: Vec<W<'static>>,
    ) -> Result<Body> {
        let Self(owner, name, d) = self;
        let locals = if self.access() & ABSTRACT != 0 {
            c.push(Unreachable);
            vec![]
        } else if owner == Branch {
            xid(class, name, l, &mut c)?;
            vec![]
        } else if name == "<init>" {
            let parent = owner.parent();
            let ancestor = l.classes.load_builtin(parent);
            let descriptor = if d == "(I)V" { "()V" } else { d };
            let init = l
                .construct(
                    class,
                    &MethodRef {
                        class: parent.name().into(),
                        name: name.into(),
                        descriptor: descriptor.into(),
                    },
                    ancestor,
                    class,
                )?
                .expect("transaction exception parent");
            c.extend((0..=descriptor.matches(';').count() as u32).map(LocalGet));
            c.push(Call(init));
            if d == "(I)V" {
                c.extend([
                    LocalGet(0),
                    cast(class),
                    LocalGet(1),
                    StructSet {
                        struct_type_index: class,
                        field_index: ERROR_CODE,
                    },
                ]);
            }
            vec![]
        } else {
            runtime(owner, name, class, l, &mut c)?
        };
        c.push(End);
        Ok(Body::new(locals, c))
    }
}
const E: BlockType = BlockType::Empty;
const TL: Builtin = Builtin::ThreadLocal(super::threads::local::Class::ThreadLocal);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const GET: &str = "()Ljava/lang/Object;";
const SET: &str = "(Ljava/lang/Object;)V";
const MARKED: i32 = 1;
const COMMITTED: i32 = 3;
const ROLLED_BACK: i32 = 4;
const NONE: i32 = 6;
const COMMITTING: i32 = 8;
const ROLLING_BACK: i32 = 9;
const XA_HEURMIX: i32 = 5;
const XA_HEURRB: i32 = 6;
const XA_HEURCOM: i32 = 7;
const XA_HEURHAZ: i32 = 8;
const XA_RBBASE: i32 = 100;
const XA_RBEND: i32 = 107;

fn globals<R: Read + Seek>(l: &mut Linker<R>) -> [u32; 3] {
    if let Some(slots) = l.transaction_globals {
        return slots;
    }
    let manager = l.builtin_instance(B(Manager));
    let tl = l.builtin_instance(TL);
    let slots = [
        l.builtin_global("jakarta/transaction/manager", Value::Ref(manager)),
        l.builtin_global("jakarta/transaction/current", Value::Ref(tl)),
        l.builtin_global("jakarta/transaction/timeout", Value::Ref(tl)),
    ];
    l.transaction_globals = Some(slots);
    slots
}

pub(super) fn manager_reference<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let [slot, ..] = globals(l);
    let manager = l.builtin_instance(B(Manager));
    c.extend([
        GlobalGet(slot),
        RefIsNull,
        If(E),
        StructNewDefault(manager),
        GlobalSet(slot),
        End,
        GlobalGet(slot),
    ]);
}

pub(super) fn lookup<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    for key in [
        "java:comp/UserTransaction",
        "java:comp/TransactionSynchronizationRegistry",
        "java:comp/TransactionManager",
    ] {
        c.extend([Call(concat::word(key, l)), LocalGet(1), Call(equals), If(E)]);
        manager_reference(l, c);
        c.extend([Return, End]);
    }
    Ok(())
}

fn fail_if<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    c.extend(exceptions::throw_new(l.exception(error)));
    c.push(End);
}

fn write(id: u32, n: u32) -> W<'static> {
    StructSet {
        struct_type_index: id,
        field_index: n,
    }
}

fn callbacks<R: Read + Seek>(
    id: u32,
    tx: u32,
    index: u32,
    before: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, desc) = if before {
        ("beforeCompletion", "()V")
    } else {
        ("afterCompletion", "(I)V")
    };
    let invoke = virtual_call(B(Synchronization), name, desc, l)?;
    let size = virtual_call(LIST, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    for n in if before { [2, 3] } else { [3, 2] } {
        c.extend([
            I32Const(0),
            LocalSet(index),
            Block(E),
            Loop(E),
            LocalGet(index),
        ]);
        field(id, n, tx, c);
        c.extend([Call(size), I32GeU, BrIf(1), Block(E)]);
        exceptions::open_catch(c);
        field(id, n, tx, c);
        c.extend([LocalGet(index), Call(get)]);
        if !before {
            field(id, 0, tx, c);
        }
        c.extend([Call(invoke), Br(2)]);
        exceptions::close_catch(c);
        c.push(Drop);
        if before {
            c.extend([LocalGet(tx), cast(id), I32Const(MARKED), write(id, 0)]);
        }
        c.extend([
            End,
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
            Br(0),
            End,
            End,
        ]);
    }
    Ok(())
}

fn runtime<R: Read + Seek>(
    owner: Class,
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let tx = match name {
        "delistResource" | "putResource" => 3,
        "resume"
        | "getResource"
        | "registerInterposedSynchronization"
        | "registerSynchronization"
        | "enlistResource"
        | "setTransactionTimeout" => 2,
        _ => 1,
    };
    let scratch = tx + 1;
    let index = tx + 2;
    let mut locals = vec![PAYLOAD, PAYLOAD, ValType::I32];
    let [_, current, timeout] = globals(l);
    let id = l.builtin_instance(B(Local));
    let (tl, ctor) = collections::constructor(class, TL, "()V", l)?;
    for slot in [current, timeout] {
        c.extend([
            GlobalGet(slot),
            RefIsNull,
            If(E),
            StructNewDefault(tl),
            LocalTee(scratch),
            Call(ctor),
            LocalGet(scratch),
            GlobalSet(slot),
            End,
        ]);
    }
    let get = virtual_call(TL, "get", GET, l)?;
    let set = virtual_call(TL, "set", SET, l)?;
    let clear = [GlobalGet(current), RefNull(NULL_REF), Call(set)];
    if owner == Local {
        c.push(LocalGet(0));
    } else {
        c.extend([GlobalGet(current), Call(get)]);
    }
    c.push(LocalSet(tx));
    let illegal = Builtin::IllegalStateException;
    let assign = |n, v| [LocalGet(tx), cast(id), I32Const(v), write(id, n)];
    match name {
        "setTransactionTimeout" => {
            c.extend([LocalGet(1), I32Const(0), I32LtS]);
            fail_if(B(SystemException), l, c);
            let integer = Builtin::Wrapper(Primitive::Int);
            c.extend([
                GlobalGet(timeout),
                LocalGet(1),
                Call(static_call(
                    class,
                    integer,
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    l,
                )?),
                Call(set),
            ]);
            return Ok(locals);
        }
        "begin" => {
            c.extend([LocalGet(tx), RefIsNull, I32Eqz]);
            fail_if(B(NotSupportedException), l, c);
            c.extend([StructNewDefault(id), LocalSet(tx)]);
            for (n, kind) in [(1, MAP), (2, LIST), (3, LIST)] {
                let (ty, ctor) = collections::constructor(class, kind, "()V", l)?;
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(scratch),
                    Call(ctor),
                    LocalGet(tx),
                    cast(id),
                    LocalGet(scratch),
                    write(id, n),
                ]);
            }
            let integer = Builtin::Wrapper(Primitive::Int);
            let now = static_call(class, Builtin::System, "currentTimeMillis", "()J", l)?;
            c.extend([
                GlobalGet(timeout),
                Call(get),
                LocalTee(scratch),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(scratch),
                Call(virtual_call(integer, "intValue", "()I", l)?),
                LocalTee(index),
                If(E),
                LocalGet(tx),
                cast(id),
                Call(now),
                LocalGet(index),
                I64ExtendI32U,
                I64Const(1000),
                I64Mul,
                I64Add,
                write(id, 4),
                End,
                End,
            ]);
            c.extend(assign(5, 1));
            c.extend([GlobalGet(current), LocalGet(tx), Call(set)]);
            return Ok(locals);
        }
        "resume" => {
            c.extend([LocalGet(tx), RefIsNull, I32Eqz]);
            fail_if(illegal, l, c);
            c.extend([LocalGet(1), RefTestNonNull(HeapType::Concrete(id)), I32Eqz]);
            fail_if(B(InvalidTransactionException), l, c);
            field(id, 5, 1, c);
            field(id, 0, 1, c);
            c.extend([I32Const(MARKED), I32GtU, I32Or]);
            fail_if(B(InvalidTransactionException), l, c);
            c.extend([
                LocalGet(1),
                cast(id),
                I32Const(1),
                write(id, 5),
                GlobalGet(current),
                LocalGet(1),
                Call(set),
            ]);
            return Ok(locals);
        }
        "getTransaction" | "getTransactionKey" => {
            c.push(LocalGet(tx));
            return Ok(locals);
        }
        "suspend" => {
            c.extend([LocalGet(tx), RefIsNull, I32Eqz, If(E)]);
            c.extend(assign(5, 0));
            c.extend(clear);
            c.extend([End, LocalGet(tx)]);
            return Ok(locals);
        }
        "getStatus" | "getTransactionStatus" => {
            c.extend([LocalGet(tx), RefIsNull, If(E), I32Const(NONE), Return, End])
        }
        _ => {
            c.extend([LocalGet(tx), RefIsNull]);
            fail_if(illegal, l, c);
        }
    }
    // Expiry is observed lazily on access, including after a suspension.
    field(id, 0, tx, c);
    c.extend([I32Eqz, If(E)]);
    field(id, 4, tx, c);
    c.extend([I64Eqz, I32Eqz, If(E)]);
    field(id, 4, tx, c);
    c.extend([
        Call(static_call(
            class,
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?),
        I64LeS,
        If(E),
    ]);
    c.extend(assign(0, MARKED));
    c.extend([End, End, End]);
    if matches!(name, "getStatus" | "getTransactionStatus") {
        field(id, 0, tx, c);
        return Ok(locals);
    }
    field(id, 0, tx, c);
    c.extend([I32Const(MARKED), I32GtU]);
    fail_if(illegal, l, c);
    match name {
        "setRollbackOnly" => c.extend(assign(0, MARKED)),
        "getRollbackOnly" => field(id, 0, tx, c),
        "putResource" | "getResource" => {
            nonnull(1, l, c);
            field(id, 1, tx, c);
            c.push(LocalGet(1));
            if name == "getResource" {
                c.push(Call(virtual_call(
                    MAP,
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?));
            } else {
                c.extend([
                    LocalGet(2),
                    Call(virtual_call(
                        MAP,
                        "put",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    Drop,
                ]);
            }
        }
        "registerSynchronization" | "registerInterposedSynchronization" => {
            nonnull(1, l, c);
            if name == "registerSynchronization" {
                field(id, 0, tx, c);
                fail_if(B(RollbackException), l, c);
            }
            field(
                id,
                if name == "registerSynchronization" {
                    2
                } else {
                    3
                },
                tx,
                c,
            );
            c.extend([
                LocalGet(1),
                Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
                Drop,
            ]);
        }
        "commit" | "rollback" => {
            // A callback may mark the transaction rollback-only, but must not reenter completion.
            field(id, 5, tx, c);
            c.extend([I32Const(2), I32Eq]);
            fail_if(illegal, l, c);
            c.extend(assign(5, 2));
            if name == "commit" {
                field(id, 0, tx, c);
                c.extend([I32Eqz, If(E)]);
                callbacks(id, tx, index, true, l, c)?;
                c.push(End);
                field(id, 0, tx, c);
                c.push(If(E));
                c.extend(assign(0, ROLLING_BACK));
                c.push(Else);
                c.extend(assign(0, COMMITTING));
                c.push(End);
            } else {
                c.extend(assign(0, ROLLING_BACK));
            }
            let xa_error = index + 1;
            locals.push(ValType::I32);
            complete_branch(id, tx, scratch, xa_error, l, c)?;
            callbacks(id, tx, index, false, l, c)?;
            c.extend(assign(5, 0));
            c.extend([GlobalGet(current), Call(get), LocalGet(tx), RefEq, If(E)]);
            c.extend(clear);
            c.push(End);
            if name == "commit" {
                c.extend([LocalGet(xa_error), I32Const(XA_HEURMIX), I32Eq]);
                fail_if(B(HeuristicMixedException), l, c);
                c.extend([LocalGet(xa_error), I32Const(XA_HEURRB), I32Eq]);
                fail_if(B(HeuristicRollbackException), l, c);
            }
            field(id, 0, tx, c);
            c.extend([I32Const(UNKNOWN), I32Eq]);
            fail_if(B(SystemException), l, c);
            if name == "commit" {
                field(id, 0, tx, c);
                c.extend([I32Const(ROLLED_BACK), I32Eq]);
                fail_if(B(RollbackException), l, c);
            }
        }
        "enlistResource" | "delistResource" => {
            nonnull(1, l, c);
            if name == "enlistResource" {
                field(id, 0, tx, c);
                fail_if(B(RollbackException), l, c);
            }
            associate(id, tx, class, name == "enlistResource", l, c)?;
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

// One XA resource per transaction. A second resource is rejected before start,
// since there is no durable prepare/recovery log in the local coordinator.
const RESOURCE: u32 = 6;
const XID: u32 = 7;
const ASSOCIATION: u32 = 8;
const STARTED: i32 = 1;
const ENDED: i32 = 2;
const SUSPENDED: i32 = 3;
const UNKNOWN: i32 = 5;
const TMJOIN: i32 = 0x00200000;
const TMRESUME: i32 = 0x08000000;
const TMSUSPEND: i32 = 0x02000000;
const TMSUCCESS: i32 = 0x04000000;
const TMFAIL: i32 = 0x20000000;

fn xid<R: Read + Seek>(
    id: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    match name {
        "getFormatId" => c.push(I32Const(i32::from_be_bytes(*b"JAWC"))),
        "getBranchQualifier" => c.extend([
            I32Const(1),
            ArrayNewFixed {
                array_type_index: l.classes.load("[B")?,
                array_size: 1,
            },
        ]),
        "getGlobalTransactionId" => {
            for n in 0..2 {
                for byte in (0..8).rev() {
                    field(id, n, 0, c);
                    c.extend([I64Const(byte * 8), I64ShrU, I32WrapI64]);
                }
            }
            c.push(ArrayNewFixed {
                array_type_index: l.classes.load("[B")?,
                array_size: 16,
            });
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn xa_call<R: Read + Seek>(name: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    let d = match name {
        "start" | "end" => "(Ljavax/transaction/xa/Xid;I)V",
        "commit" => "(Ljavax/transaction/xa/Xid;Z)V",
        "rollback" | "forget" => "(Ljavax/transaction/xa/Xid;)V",
        _ => unreachable!(),
    };
    let owner = Builtin::by_name("javax/transaction/xa/XAResource").expect("JDBC XAResource");
    Ok(Call(virtual_call(owner, name, d, l)?))
}

fn associate<R: Read + Seek>(
    id: u32,
    tx: u32,
    class: u32,
    enlist: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let store = |n, v| [LocalGet(tx), cast(id), I32Const(v), write(id, n)];
    let args = |c: &mut Vec<W<'static>>| {
        c.push(LocalGet(1));
        field(id, XID, tx, c);
    };
    field(id, RESOURCE, tx, c);
    c.extend([RefIsNull, If(E)]);
    if enlist {
        let branch = l.builtin_instance(B(Branch));
        let sequence = l.builtin_global("jakarta/transaction/branchSequence", Value::Long);
        c.extend([
            GlobalGet(sequence),
            I64Const(1),
            I64Add,
            GlobalSet(sequence),
            LocalGet(tx),
            cast(id),
            Call(static_call(
                class,
                Builtin::System,
                "currentTimeMillis",
                "()J",
                l,
            )?),
            GlobalGet(sequence),
            StructNew(branch),
            write(id, XID),
        ]);
    } else {
        c.extend([I32Const(0), Return]);
    }
    c.push(Else);
    field(id, RESOURCE, tx, c);
    c.extend([LocalGet(1), RefEq, I32Eqz, If(E), I32Const(0), Return, End]);
    field(id, ASSOCIATION, tx, c);
    c.extend([
        I32Const(STARTED),
        if enlist { I32Eq } else { I32Ne },
        If(E),
        I32Const(0),
        Return,
        End,
        End,
    ]);
    if !enlist {
        c.extend([
            LocalGet(2),
            I32Const(TMSUCCESS),
            I32Ne,
            LocalGet(2),
            I32Const(TMSUSPEND),
            I32Ne,
            I32And,
            LocalGet(2),
            I32Const(TMFAIL),
            I32Ne,
            I32And,
        ]);
        fail_if(Builtin::IllegalArgumentException, l, c);
    }
    exceptions::open_catch(c);
    args(c);
    if enlist {
        field(id, ASSOCIATION, tx, c);
        c.extend([
            I32Const(SUSPENDED),
            I32Eq,
            If(BlockType::Result(ValType::I32)),
            I32Const(TMRESUME),
            Else,
            I32Const(TMJOIN),
            I32Const(0),
        ]);
        field(id, ASSOCIATION, tx, c);
        c.extend([
            Select,
            End,
            xa_call("start", l)?,
            LocalGet(tx),
            cast(id),
            LocalGet(1),
            write(id, RESOURCE),
        ]);
        c.extend(store(ASSOCIATION, STARTED));
    } else {
        c.extend([
            LocalGet(2),
            xa_call("end", l)?,
            LocalGet(tx),
            cast(id),
            I32Const(SUSPENDED),
            I32Const(ENDED),
            LocalGet(2),
            I32Const(TMSUSPEND),
            I32Eq,
            Select,
            write(id, ASSOCIATION),
            LocalGet(2),
            I32Const(TMFAIL),
            I32Eq,
            If(E),
        ]);
        c.extend(store(0, MARKED));
        c.push(End);
    }
    c.extend([I32Const(1), Return]);
    exceptions::close_catch(c);
    c.push(Drop);
    c.extend(store(0, MARKED));
    c.push(I32Const(0));
    Ok(())
}

fn complete_branch<R: Read + Seek>(
    id: u32,
    tx: u32,
    cause: u32,
    error: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let args = |c: &mut Vec<W<'static>>| {
        field(id, RESOURCE, tx, c);
        field(id, XID, tx, c);
    };
    let status = |v| [LocalGet(tx), cast(id), I32Const(v), write(id, 0)];
    let committing = |c: &mut Vec<W<'static>>| {
        field(id, 0, tx, c);
        c.extend([I32Const(COMMITTING), I32Eq]);
    };
    field(id, RESOURCE, tx, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    // If ending the association fails, do not send a commit. The resource
    // may still have an active branch, so explicitly request a rollback.
    c.push(Block(E));
    exceptions::open_catch(c);
    field(id, ASSOCIATION, tx, c);
    c.extend([I32Const(ENDED), I32Ne, If(E)]);
    field(id, ASSOCIATION, tx, c);
    c.extend([I32Const(SUSPENDED), I32Eq, If(E)]);
    args(c);
    c.extend([I32Const(TMRESUME), xa_call("start", l)?, End]);
    args(c);
    c.extend([I32Const(TMSUCCESS), I32Const(TMFAIL)]);
    committing(c);
    c.extend([Select, xa_call("end", l)?, End, Br(2)]);
    exceptions::close_catch(c);
    c.push(Drop);
    c.extend(status(ROLLING_BACK));
    c.push(End);

    c.push(Block(E));
    exceptions::open_catch(c);
    committing(c);
    c.push(If(E));
    args(c);
    c.extend([I32Const(1), xa_call("commit", l)?, Else]);
    args(c);
    c.extend([xa_call("rollback", l)?, End, Br(2)]);
    exceptions::close_catch(c);
    let xa = l.exception(B(XAException));
    c.extend([
        LocalTee(cause),
        RefTestNonNull(HeapType::Concrete(xa)),
        If(E),
    ]);
    field(xa, ERROR_CODE, cause, c);
    c.push(LocalSet(error));
    // Forget a reported heuristic decision only after recording its code.
    // Forget failure cannot change the outcome already reported by the RM.
    c.extend([
        LocalGet(error),
        I32Const(XA_HEURMIX),
        I32Sub,
        I32Const(XA_HEURHAZ - XA_HEURMIX),
        I32LeU,
        If(E),
        Block(E),
    ]);
    exceptions::open_catch(c);
    args(c);
    c.extend([xa_call("forget", l)?, Br(2)]);
    exceptions::close_catch(c);
    c.extend([Drop, End, End, End]);

    // XA_RB* guarantees rollback during a one-phase commit. A failed
    // rollback itself is uncertain unless explicitly reported as HEURRB.
    committing(c);
    c.extend([
        LocalGet(error),
        I32Const(XA_RBBASE),
        I32Sub,
        I32Const(XA_RBEND - XA_RBBASE),
        I32LeU,
        I32And,
        LocalGet(error),
        I32Const(XA_HEURRB),
        I32Eq,
        I32Or,
        If(E),
    ]);
    c.extend(status(ROLLED_BACK));
    c.push(Else);
    committing(c);
    c.extend([LocalGet(error), I32Const(XA_HEURCOM), I32Eq, I32And, If(E)]);
    c.extend(status(COMMITTED));
    c.push(Else);
    c.extend(status(UNKNOWN));
    c.extend([End, End, End, End]);

    // Publish a terminal status before notifying synchronizations, including
    // transactions which never acquired a resource.
    committing(c);
    c.push(If(E));
    c.extend(status(COMMITTED));
    c.push(Else);
    field(id, 0, tx, c);
    c.extend([I32Const(ROLLING_BACK), I32Eq, If(E)]);
    c.extend(status(ROLLED_BACK));
    c.extend([End, End]);
    Ok(())
}
