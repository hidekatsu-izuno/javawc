//! SQLException state and cause-chain traversal for compiled JDBC callers.

mod datetime;
pub(super) mod jdbc;
pub(super) mod manager;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PRIVATE, PUBLIC, VOLATILE};

use super::{
    Body, collections, concat,
    documents::{cast, field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, THROWABLE_FIELDS},
    link::{Linker, NULL_REF},
};

const STATE: u32 = THROWABLE_FIELDS.len() as u32;
const VENDOR: u32 = STATE + 1;
const NEXT: u32 = VENDOR + 1;

const FIRST: u32 = 0;
const NEXT_EXCEPTION: u32 = 1;
const CAUSE: u32 = 2;

const GET_EXCEPTION: &str = "()Ljava/sql/SQLException;";
const SET_EXCEPTION: &str = "(Ljava/sql/SQLException;)V";
const GET_CAUSE: &str = "()Ljava/lang/Throwable;";
const EVENT_SOURCE: Builtin = Builtin::Beans(super::beans::Class::EventObject);
const EVENT_EXCEPTION: u32 = 1;
const EVENT_STATEMENT: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Class {
    Exception,
    Warning,
    Transient,
    NonTransient,
    Recoverable,
    Data,
    FeatureNotSupported,
    IntegrityConstraintViolation,
    InvalidAuthorizationSpec,
    NonTransientConnection,
    SyntaxError,
    Timeout,
    TransactionRollback,
    TransientConnection,
    Iterator,
    Contract(jdbc::Contract),
    DriverManager,
    Date,
    Time,
    Timestamp,
    ConnectionEvent,
    StatementEvent,
}

use Class::*;

impl Class {
    pub const ALL: &[Self] = &[
        Exception,
        Warning,
        Transient,
        NonTransient,
        Recoverable,
        Data,
        FeatureNotSupported,
        IntegrityConstraintViolation,
        InvalidAuthorizationSpec,
        NonTransientConnection,
        SyntaxError,
        Timeout,
        TransactionRollback,
        TransientConnection,
        Iterator,
        DriverManager,
        Date,
        Time,
        Timestamp,
        ConnectionEvent,
        StatementEvent,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Exception => "java/sql/SQLException",
            Warning => "java/sql/SQLWarning",
            Transient => "java/sql/SQLTransientException",
            NonTransient => "java/sql/SQLNonTransientException",
            Recoverable => "java/sql/SQLRecoverableException",
            Data => "java/sql/SQLDataException",
            FeatureNotSupported => "java/sql/SQLFeatureNotSupportedException",
            IntegrityConstraintViolation => "java/sql/SQLIntegrityConstraintViolationException",
            InvalidAuthorizationSpec => "java/sql/SQLInvalidAuthorizationSpecException",
            NonTransientConnection => "java/sql/SQLNonTransientConnectionException",
            SyntaxError => "java/sql/SQLSyntaxErrorException",
            Timeout => "java/sql/SQLTimeoutException",
            TransactionRollback => "java/sql/SQLTransactionRollbackException",
            TransientConnection => "java/sql/SQLTransientConnectionException",
            Iterator => "java/sql/SQLException$1",
            Contract(contract) => contract.name(),
            DriverManager => "java/sql/DriverManager",
            Date => "java/sql/Date",
            Time => "java/sql/Time",
            Timestamp => "java/sql/Timestamp",
            ConnectionEvent => "javax/sql/ConnectionEvent",
            StatementEvent => "javax/sql/StatementEvent",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Exception => Builtin::Exception,
            Warning | Transient | NonTransient | Recoverable => Builtin::Sql(Exception),
            Data
            | FeatureNotSupported
            | IntegrityConstraintViolation
            | InvalidAuthorizationSpec
            | NonTransientConnection
            | SyntaxError => Builtin::Sql(NonTransient),
            Timeout | TransactionRollback | TransientConnection => Builtin::Sql(Transient),
            ConnectionEvent | StatementEvent => EVENT_SOURCE,
            Date | Time | Timestamp => Builtin::Date,
            Iterator | Contract(_) | DriverManager => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Iterator => 0,
            Contract(_) => jdbc::ACCESS,
            _ => PUBLIC,
        }
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        match self {
            Exception => vec![Builtin::Collections(collections::Class::Iterable)],
            Iterator => vec![Builtin::Collections(collections::Class::Iterator)],
            Contract(contract) => contract.interfaces(),
            _ => Vec::new(),
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Exception => &[PAYLOAD, ValType::I32, PAYLOAD],
            Iterator => &[PAYLOAD; 3],
            ConnectionEvent => &[PAYLOAD],
            StatementEvent => &[PAYLOAD; 2],
            Timestamp => &[ValType::I32],
            _ => &[],
        }
    }

    pub fn instance_fields(self) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            Exception => &[
                (STATE, PRIVATE, "SQLState", "Ljava/lang/String;"),
                (VENDOR, PRIVATE, "vendorCode", "I"),
                (NEXT, PRIVATE | VOLATILE, "next", "Ljava/sql/SQLException;"),
            ],
            ConnectionEvent => &[(EVENT_EXCEPTION, PRIVATE, "ex", "Ljava/sql/SQLException;")],
            Timestamp => &[(datetime::NANOS, PRIVATE, "nanos", "I")],
            StatementEvent => &[
                (
                    EVENT_EXCEPTION,
                    PRIVATE,
                    "exception",
                    "Ljava/sql/SQLException;",
                ),
                (
                    EVENT_STATEMENT,
                    PRIVATE,
                    "statement",
                    "Ljava/sql/PreparedStatement;",
                ),
            ],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Constructor {
    reason: bool,
    state: bool,
    vendor: bool,
    cause: bool,
}

impl Constructor {
    const fn new(reason: bool, state: bool, vendor: bool, cause: bool) -> Self {
        Self {
            reason,
            state,
            vendor,
            cause,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Construct(Constructor),
    Field(u32),
    SetNext,
    GetWarning,
    SetWarning,
    Iterate,
    IterationHasNext,
    IterationNext(bool),
    IterationRemove,
    Contract(jdbc::Method),
    Manager(manager::Method),
    DateTime(datetime::Method),
    Event { statement: bool, exception: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Exception | Warning | Transient | NonTransient | Recoverable | Data | FeatureNotSupported | IntegrityConstraintViolation | InvalidAuthorizationSpec | NonTransientConnection | SyntaxError | Timeout | TransactionRollback | TransientConnection, "<init>",
            "()V" | "(Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/lang/String;I)V" | "(Ljava/lang/Throwable;)V" | "(Ljava/lang/String;Ljava/lang/Throwable;)V" | "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)V" | "(Ljava/lang/String;Ljava/lang/String;ILjava/lang/Throwable;)V") => {
                let reason = descriptor.starts_with("(Ljava/lang/String;");
                let state = descriptor.starts_with("(Ljava/lang/String;Ljava/lang/String;");
                let vendor = descriptor.contains(";I");
                let cause = descriptor.ends_with("Ljava/lang/Throwable;)V");
                Self::Construct(Constructor::new(reason, state, vendor, cause))
            },
        (Exception, "getSQLState", "()Ljava/lang/String;") => Self::Field(STATE),
        (Exception, "getErrorCode", "()I") => Self::Field(VENDOR),
        (Exception, "getNextException", GET_EXCEPTION) => Self::Field(NEXT),
        (Exception, "setNextException", SET_EXCEPTION) => Self::SetNext,
        (Exception, "iterator", "()Ljava/util/Iterator;") => Self::Iterate,
        (Warning, "getNextWarning", "()Ljava/sql/SQLWarning;") => Self::GetWarning,
        (Warning, "setNextWarning", "(Ljava/sql/SQLWarning;)V") => Self::SetWarning,
        (Iterator, "hasNext", "()Z") => Self::IterationHasNext,
        (Iterator, "next", "()Ljava/lang/Throwable;" | "()Ljava/lang/Object;") => Self::IterationNext(descriptor == "()Ljava/lang/Object;"),
        (Iterator, "remove", "()V") => Self::IterationRemove,
        (ConnectionEvent, "<init>", "(Ljavax/sql/PooledConnection;)V" | "(Ljavax/sql/PooledConnection;Ljava/sql/SQLException;)V") => Self::Event {
            statement: false,
            exception: descriptor.ends_with("Ljava/sql/SQLException;)V"),
        },
        (StatementEvent, "<init>", "(Ljavax/sql/PooledConnection;Ljava/sql/PreparedStatement;)V" | "(Ljavax/sql/PooledConnection;Ljava/sql/PreparedStatement;Ljava/sql/SQLException;)V") => Self::Event {
            statement: true,
            exception: descriptor.ends_with("Ljava/sql/SQLException;)V"),
        },
        (ConnectionEvent | StatementEvent, "getSQLException", GET_EXCEPTION) => Self::Field(EVENT_EXCEPTION),
        (StatementEvent, "getStatement", "()Ljava/sql/PreparedStatement;") => Self::Field(EVENT_STATEMENT),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        match class {
            Contract(contract) => contract.method(name, descriptor).map(Self::Contract),
            DriverManager => manager::Method::operation(class, name, descriptor).map(Self::Manager),
            Date | Time | Timestamp => {
                datetime::Method::operation(class, name, descriptor).map(Self::DateTime)
            }
            _ => Self::operation(class, name, descriptor),
        }
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(datetime::Method::operation_signatures(class))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Contract(method) => method.since(),
            Self::Manager(method) => method.since(),
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        if let Self::Contract(method) = self {
            return method.access();
        }
        if let Self::Manager(method) = self {
            return method.access();
        }
        if let Self::DateTime(method) = self {
            return method.access();
        }
        PUBLIC
            | if matches!(self, Self::IterationNext(true)) {
                crate::java::classfile::SYNTHETIC | crate::java::classfile::BRIDGE
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let sql = Builtin::Sql(Exception);
        let locals = match self {
            Self::Contract(method) => method.emit(linker, &mut code)?,
            Self::Manager(method) => method.emit(class, linker, &mut code)?,
            Self::DateTime(method) => method.emit(class, linker, &mut code)?,
            Self::Event {
                statement,
                exception,
            } => {
                let parent = linker.classes.load_builtin(EVENT_SOURCE);
                let construct = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: EVENT_SOURCE.name().into(),
                            name: "<init>".into(),
                            descriptor: "(Ljava/lang/Object;)V".into(),
                        },
                        parent,
                        class,
                    )?
                    .expect("EventObject constructor");
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(construct)]);
                for (present, index, local) in [
                    (statement, EVENT_STATEMENT, 2),
                    (exception, EVENT_EXCEPTION, if statement { 3 } else { 2 }),
                ] {
                    if present {
                        code.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(local),
                            W::StructSet {
                                struct_type_index: class,
                                field_index: index,
                            },
                        ]);
                    }
                }
                Vec::new()
            }
            Self::Construct(constructor) => {
                construct(constructor, class, linker, &mut code)?;
                Vec::new()
            }
            Self::Field(member) => {
                field(class, member, 0, &mut code);
                Vec::new()
            }
            Self::SetNext => {
                append_next(class, &mut code);
                vec![PAYLOAD; 2]
            }
            Self::GetWarning => {
                let warning = linker.classes.load_builtin(Builtin::Sql(Warning));
                let get = virtual_call(sql, "getNextException", GET_EXCEPTION, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(get),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(warning)),
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                let error = linker.exception(Builtin::Error);
                let message = concat::word(
                    "SQLWarning chain holds value that is not a SQLWarning",
                    linker,
                );
                exceptions::throw_new_with_message(error, W::Call(message), &mut code);
                code.extend([W::End, W::LocalGet(1)]);
                vec![PAYLOAD]
            }
            Self::SetWarning => {
                let set = virtual_call(sql, "setNextException", SET_EXCEPTION, linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(set)]);
                Vec::new()
            }
            Self::Iterate => {
                let iterator = linker.builtin_instance(Builtin::Sql(Iterator));
                let next = virtual_call(sql, "getNextException", GET_EXCEPTION, linker)?;
                let cause = virtual_call(Builtin::Throwable, "getCause", GET_CAUSE, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::Call(next),
                    W::LocalGet(0),
                    W::Call(cause),
                    W::StructNew(iterator),
                ]);
                Vec::new()
            }
            Self::IterationHasNext => {
                for member in [FIRST, NEXT_EXCEPTION, CAUSE] {
                    field(class, member, 0, &mut code);
                    code.push(W::RefIsNull);
                }
                code.extend([W::I32And, W::I32And, W::I32Eqz]);
                Vec::new()
            }
            Self::IterationNext(_) => {
                next_iteration(class, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::IterationRemove => {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn construct<R: Read + Seek>(
    args: Constructor,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let sql = linker.classes.load_builtin(Builtin::Sql(Exception));
    let parent = linker.classes.load_builtin(Builtin::Exception);
    let signature = match (args.reason, args.cause) {
        (false, false) => "()V",
        (true, false) => "(Ljava/lang/String;)V",
        (false, true) => "(Ljava/lang/Throwable;)V",
        (true, true) => "(Ljava/lang/String;Ljava/lang/Throwable;)V",
    };
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: Builtin::Exception.name().into(),
                name: "<init>".into(),
                descriptor: signature.into(),
            },
            parent,
            class,
        )?
        .expect("SQLException ancestor constructor");
    code.push(W::LocalGet(0));
    if args.reason {
        code.push(W::LocalGet(1));
    }
    if args.cause {
        let cause = 1 + u32::from(args.reason) + u32::from(args.state) + u32::from(args.vendor);
        code.push(W::LocalGet(cause));
    }
    code.push(W::Call(constructor));
    if args.state {
        store(sql, STATE, 0, W::LocalGet(2), code);
    }
    if args.vendor {
        store(sql, VENDOR, 0, W::LocalGet(3), code);
    }
    Ok(())
}

fn append_next(class: u32, code: &mut Vec<W<'static>>) {
    let (cursor, following) = (2, 3);
    code.extend([
        W::LocalGet(0),
        W::LocalSet(cursor),
        W::Loop(BlockType::Empty),
    ]);
    field(class, NEXT, cursor, code);
    code.extend([
        W::LocalTee(following),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    store(class, NEXT, cursor, W::LocalGet(1), code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(following),
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
    ]);
}

fn next_iteration<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let cause = virtual_call(Builtin::Throwable, "getCause", GET_CAUSE, linker)?;
    let next = virtual_call(
        Builtin::Sql(Exception),
        "getNextException",
        GET_EXCEPTION,
        linker,
    )?;
    for member in [FIRST, CAUSE, NEXT_EXCEPTION] {
        field(class, member, 0, code);
        code.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if member == FIRST {
            store(class, FIRST, 0, W::RefNull(NULL_REF), code);
        } else {
            store_call(class, CAUSE, cause, code);
            if member == NEXT_EXCEPTION {
                store_call(class, NEXT_EXCEPTION, next, code);
            }
        }
        code.extend([W::LocalGet(1), W::Return, W::End]);
    }
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    Ok(())
}

fn store(class: u32, member: u32, receiver: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: member,
        },
    ]);
}

fn store_call(class: u32, member: u32, call: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::Call(call),
        W::StructSet {
            struct_type_index: class,
            field_index: member,
        },
    ]);
}
