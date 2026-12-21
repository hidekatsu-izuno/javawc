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
    DataTruncation,
    BatchUpdate,
    ClientInfo,
    DriverProperty,
    Permission,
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
        DataTruncation,
        BatchUpdate,
        ClientInfo,
        DriverProperty,
        Permission,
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
            DataTruncation => "java/sql/DataTruncation",
            BatchUpdate => "java/sql/BatchUpdateException",
            ClientInfo => "java/sql/SQLClientInfoException",
            DriverProperty => "java/sql/DriverPropertyInfo",
            Permission => "java/sql/SQLPermission",
            StatementEvent => "javax/sql/StatementEvent",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Exception => Builtin::Exception,
            BatchUpdate | ClientInfo => Builtin::Sql(Exception),
            DataTruncation => Builtin::Sql(Warning),
            DriverProperty => Builtin::Object,
            Permission => Builtin::SecurityDomain(super::security_domain::Class::BasicPermission),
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
            Permission => PUBLIC | crate::java::classfile::FINAL,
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
            BatchUpdate => &[PAYLOAD; 2],
            ClientInfo => &[PAYLOAD],
            DataTruncation => &[ValType::I32; 5],
            DriverProperty => &[PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD],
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
            DriverProperty => &[
                (0, PUBLIC, "name", "Ljava/lang/String;"),
                (1, PUBLIC, "description", "Ljava/lang/String;"),
                (2, PUBLIC, "required", "Z"),
                (3, PUBLIC, "value", "Ljava/lang/String;"),
                (4, PUBLIC, "choices", "[Ljava/lang/String;"),
            ],
            BatchUpdate => &[
                (NEXT + 1, PRIVATE, "updateCounts", "[I"),
                (NEXT + 2, PRIVATE, "longUpdateCounts", "[J"),
            ],
            ClientInfo => &[(NEXT + 1, PRIVATE, "failedProperties", "Ljava/util/Map;")],
            DataTruncation => &[
                (NEXT + 1, PRIVATE, "index", "I"),
                (NEXT + 2, PRIVATE, "parameter", "Z"),
                (NEXT + 3, PRIVATE, "read", "Z"),
                (NEXT + 4, PRIVATE, "dataSize", "I"),
                (NEXT + 5, PRIVATE, "transferSize", "I"),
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
    Diagnostic(Class, Constructor, bool),
    Counts(bool),
    Truncation(bool),
    Property,
    Permission(bool),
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
        (ClientInfo, "<init>",
            "()V" |
            "(Ljava/util/Map;)V" |
            "(Ljava/util/Map;Ljava/lang/Throwable;)V" |
            "(Ljava/lang/String;Ljava/util/Map;)V" |
            "(Ljava/lang/String;Ljava/util/Map;Ljava/lang/Throwable;)V" |
            "(Ljava/lang/String;Ljava/lang/String;Ljava/util/Map;)V" |
            "(Ljava/lang/String;Ljava/lang/String;Ljava/util/Map;Ljava/lang/Throwable;)V" |
            "(Ljava/lang/String;Ljava/lang/String;ILjava/util/Map;)V" |
            "(Ljava/lang/String;Ljava/lang/String;ILjava/util/Map;Ljava/lang/Throwable;)V") => Self::diagnostic(class, descriptor),
        (BatchUpdate, "<init>",
            "()V" |
            "([I)V" |
            "([ILjava/lang/Throwable;)V" |
            "(Ljava/lang/String;[I)V" |
            "(Ljava/lang/String;[ILjava/lang/Throwable;)V" |
            "(Ljava/lang/String;Ljava/lang/String;[I)V" |
            "(Ljava/lang/String;Ljava/lang/String;[ILjava/lang/Throwable;)V" |
            "(Ljava/lang/String;Ljava/lang/String;I[I)V" |
            "(Ljava/lang/String;Ljava/lang/String;I[ILjava/lang/Throwable;)V" |
            "(Ljava/lang/Throwable;)V" |
            "(Ljava/lang/String;Ljava/lang/String;I[JLjava/lang/Throwable;)V") => Self::diagnostic(class, descriptor),
        (BatchUpdate, "getUpdateCounts", "()[I") => Self::Counts(false),
        (BatchUpdate, "getLargeUpdateCounts", "()[J") => Self::Counts(true),
        (ClientInfo, "getFailedProperties", "()Ljava/util/Map;") => Self::Field(NEXT + 1),
        (DataTruncation, "<init>", "(IZZII)V" | "(IZZIILjava/lang/Throwable;)V") => Self::Truncation(descriptor.contains("Throwable")),
        (DataTruncation, "getIndex", "()I") => Self::Field(NEXT + 1),
        (DataTruncation, "getParameter", "()Z") => Self::Field(NEXT + 2),
        (DataTruncation, "getRead", "()Z") => Self::Field(NEXT + 3),
        (DataTruncation, "getDataSize", "()I") => Self::Field(NEXT + 4),
        (DataTruncation, "getTransferSize", "()I") => Self::Field(NEXT + 5),
        (DriverProperty, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Property,
        (Permission, "<init>", "(Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Permission(descriptor.contains(";L")),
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

    fn diagnostic(owner: Class, descriptor: &str) -> Self {
        let args = Constructor::new(
            descriptor.starts_with("(Ljava/lang/String;"),
            descriptor.starts_with("(Ljava/lang/String;Ljava/lang/String;"),
            descriptor.contains(";I"),
            descriptor.ends_with("Ljava/lang/Throwable;)V"),
        );
        if matches!(descriptor, "()V" | "(Ljava/lang/Throwable;)V") {
            Self::Construct(args)
        } else {
            Self::Diagnostic(owner, args, descriptor.contains("[J"))
        }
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
            Self::Property => {
                store(class, 0, 0, W::LocalGet(1), &mut code);
                store(class, 3, 0, W::LocalGet(2), &mut code);
                vec![]
            }
            Self::Permission(actions) => {
                let desc = if actions {
                    "(Ljava/lang/String;Ljava/lang/String;)V"
                } else {
                    "(Ljava/lang/String;)V"
                };
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if actions {
                    code.push(W::LocalGet(2));
                }
                parent_init(class, Permission.parent(), desc, linker, &mut code)?;
                vec![]
            }
            Self::Truncation(cause) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(concat::word("Data truncation", linker)),
                    W::LocalGet(3),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("01004", linker)),
                    W::Else,
                    W::Call(concat::word("22001", linker)),
                    W::End,
                ]);
                let desc = if cause {
                    code.push(W::LocalGet(6));
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Throwable;)V"
                } else {
                    "(Ljava/lang/String;Ljava/lang/String;)V"
                };
                parent_init(class, DataTruncation.parent(), desc, linker, &mut code)?;
                for i in 1..=5 {
                    store(class, NEXT + i, 0, W::LocalGet(i), &mut code);
                }
                vec![]
            }
            Self::Diagnostic(owner, args, large) => {
                let extra = 1 + args.reason as u32 + args.state as u32 + args.vendor as u32;
                construct(args, class, 1, linker, &mut code)?;
                if owner == ClientInfo {
                    store(class, NEXT + 1, 0, W::LocalGet(extra), &mut code);
                    vec![]
                } else {
                    let temp = extra + 1 + args.cause as u32;
                    for wide in [false, true] {
                        copy_counts(extra, temp, large, wide, linker, &mut code)?;
                        store(
                            class,
                            NEXT + 1 + wide as u32,
                            0,
                            W::LocalGet(temp),
                            &mut code,
                        );
                    }
                    vec![PAYLOAD, ValType::I32]
                }
            }
            Self::Counts(large) => {
                field(class, NEXT + 1 + large as u32, 0, &mut code);
                code.push(W::LocalSet(1));
                copy_counts(1, 2, large, large, linker, &mut code)?;
                code.push(W::LocalGet(2));
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::Construct(constructor) => {
                construct(constructor, class, 0, linker, &mut code)?;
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
    extra: u32,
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
        let cause =
            1 + extra + u32::from(args.reason) + u32::from(args.state) + u32::from(args.vendor);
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

fn parent_init<R: Read + Seek>(
    class: u32,
    parent: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let id = linker.classes.load_builtin(parent);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: parent.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            id,
            class,
        )?
        .expect("JDBC superclass constructor");
    code.push(W::Call(init));
    Ok(())
}

// BatchUpdateException keeps both widths. JDBC narrows large counts using a
// Java cast, including overflow, and each getter must return a fresh array.
fn copy_counts<R: Read + Seek>(
    source: u32,
    dest: u32,
    from_long: bool,
    to_long: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let from = l.classes.load(if from_long { "[J" } else { "[I" })?;
    let to = l.classes.load(if to_long { "[J" } else { "[I" })?;
    let index = dest + 1;
    c.extend([
        W::LocalGet(source),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(source),
        cast(from),
        W::ArrayLen,
        W::LocalTee(index),
        W::ArrayNewDefault(to),
        W::LocalSet(dest),
    ]);
    if from_long == to_long {
        c.extend([
            W::LocalGet(dest),
            cast(to),
            W::I32Const(0),
            W::LocalGet(source),
            cast(from),
            W::I32Const(0),
            W::LocalGet(index),
            W::ArrayCopy {
                array_type_index_dst: to,
                array_type_index_src: from,
            },
        ]);
    } else {
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(dest),
            cast(to),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(index),
            W::LocalGet(source),
            cast(from),
            W::LocalGet(index),
            W::ArrayGet(from),
            if to_long {
                W::I64ExtendI32S
            } else {
                W::I32WrapI64
            },
            W::ArraySet(to),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.push(W::End);
    Ok(())
}
