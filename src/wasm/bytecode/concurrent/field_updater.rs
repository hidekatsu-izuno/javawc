//! Atomic integer, long and reference updates to existing volatile guest fields.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, PRIVATE, PROTECTED, PUBLIC, STATIC, VOLATILE};
use crate::wasm::bytecode::{
    Value,
    boxing::Primitive,
    concat,
    documents::{cast, field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    instant::static_call,
    link::{Linker, NULL_REF},
    reflection,
    sam::Sam,
};

use super::Class::{self, *};

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 3];
const INTEGER_FACTORY: &str =
    "(Ljava/lang/Class;Ljava/lang/String;)Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;";
const LONG_FACTORY: &str =
    "(Ljava/lang/Class;Ljava/lang/String;)Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;";
const REFERENCE_FACTORY: &str = "(Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/String;)Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;";
const GET_REF: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const SET_REF: &str = "(Ljava/lang/Object;Ljava/lang/Object;)V";
const CAS_REF: &str = "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z";
const GET_INT: &str = "(Ljava/lang/Object;)I";
const GET_LONG: &str = "(Ljava/lang/Object;)J";
const SET_INT: &str = "(Ljava/lang/Object;I)V";
const SET_LONG: &str = "(Ljava/lang/Object;J)V";
const CAS_INT: &str = "(Ljava/lang/Object;II)Z";
const CAS_LONG: &str = "(Ljava/lang/Object;JJ)Z";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Integer,
    Long,
    Reference,
}

impl Kind {
    pub fn factory(reference: &crate::java::classfile::MethodRef) -> Option<Self> {
        [Self::Integer, Self::Long, Self::Reference]
            .into_iter()
            .find(|kind| {
                reference.class == kind.base().name()
                    && reference.name == "newUpdater"
                    && reference.descriptor == kind.factory_descriptor()
            })
    }

    pub fn for_class(class: Class) -> Option<Self> {
        match class {
            AtomicIntegerFieldUpdater | IntegerFieldUpdaterImpl => Some(Self::Integer),
            AtomicLongFieldUpdater | LongFieldUpdaterImpl => Some(Self::Long),
            AtomicReferenceFieldUpdater | ReferenceFieldUpdaterImpl => Some(Self::Reference),
            _ => None,
        }
    }

    pub fn base(self) -> Builtin {
        Builtin::Concurrent(match self {
            Self::Integer => AtomicIntegerFieldUpdater,
            Self::Long => AtomicLongFieldUpdater,
            Self::Reference => AtomicReferenceFieldUpdater,
        })
    }

    fn implementation(self) -> Builtin {
        Builtin::Concurrent(match self {
            Self::Integer => IntegerFieldUpdaterImpl,
            Self::Long => LongFieldUpdaterImpl,
            Self::Reference => ReferenceFieldUpdaterImpl,
        })
    }

    pub fn factory_descriptor(self) -> &'static str {
        match self {
            Self::Integer => INTEGER_FACTORY,
            Self::Long => LONG_FACTORY,
            Self::Reference => REFERENCE_FACTORY,
        }
    }

    pub fn primitive(self) -> Option<Primitive> {
        match self {
            Self::Integer => Some(Primitive::Int),
            Self::Long => Some(Primitive::Long),
            Self::Reference => None,
        }
    }

    fn value(self) -> ValType {
        match self {
            Self::Integer => Value::Int.wasm(),
            Self::Long => Value::Long.wasm(),
            Self::Reference => PAYLOAD,
        }
    }

    fn names(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Integer => ("getInt", GET_INT, "setInt", SET_INT),
            Self::Long => ("getLong", GET_LONG, "setLong", SET_LONG),
            Self::Reference => ("get", GET_REF, "set", SET_REF),
        }
    }
}

const FIELD: u32 = 0;
const OWNER: u32 = 1;
const RECEIVER: u32 = 2;
const VALUE_TYPE: u32 = 3;

#[derive(Clone, Copy)]
enum Operation {
    Factory,
    Constructor,
    Abstract,
    Get,
    Set,
    Compare,
    Modify(Change, bool),
}

#[derive(Clone, Copy)]
enum Change {
    Exchange,
    Add(i32),
    Delta,
    Update(bool),
}

macro_rules! methods {
    ($api:ident, $implementation:ident, $factory:ident, $get:ident, $set:ident, $cas:ident, $change:literal, $unary:literal, $binary:literal) => {
        runtime_methods! {
            class, name, descriptor => Operation;
            ($api, "newUpdater", $factory) => Operation::Factory,
            ($api, "<init>", "()V") => Operation::Constructor,
            ($api, "get", $get) => Operation::Abstract,
            ($api, "set" | "lazySet", $set) => Operation::Abstract,
            ($api, "compareAndSet" | "weakCompareAndSet", $cas) => Operation::Abstract,
            ($implementation, "get", $get) => Operation::Get,
            ($implementation, "set" | "lazySet", $set) => Operation::Set,
            ($implementation, "compareAndSet" | "weakCompareAndSet", $cas) => Operation::Compare,
            ($api, "getAndSet", $change) => Operation::Modify(Change::Exchange, true),
            ($api, "getAndAdd" | "addAndGet", $change) =>
                Operation::Modify(Change::Delta, name == "getAndAdd"),
            ($api, "incrementAndGet" | "getAndIncrement", $get) =>
                Operation::Modify(Change::Add(1), name == "getAndIncrement"),
            ($api, "decrementAndGet" | "getAndDecrement", $get) =>
                Operation::Modify(Change::Add(-1), name == "getAndDecrement"),
            ($api, "getAndUpdate" | "updateAndGet", $unary) =>
                Operation::Modify(Change::Update(false), name == "getAndUpdate"),
            ($api, "getAndAccumulate" | "accumulateAndGet", $binary) =>
                Operation::Modify(Change::Update(true), name == "getAndAccumulate"),
        }
    };
}

struct IntegerMethods;
impl IntegerMethods {
    methods!(
        AtomicIntegerFieldUpdater,
        IntegerFieldUpdaterImpl,
        INTEGER_FACTORY,
        GET_INT,
        SET_INT,
        CAS_INT,
        "(Ljava/lang/Object;I)I",
        "(Ljava/lang/Object;Ljava/util/function/IntUnaryOperator;)I",
        "(Ljava/lang/Object;ILjava/util/function/IntBinaryOperator;)I"
    );
}

struct LongMethods;
impl LongMethods {
    methods!(
        AtomicLongFieldUpdater,
        LongFieldUpdaterImpl,
        LONG_FACTORY,
        GET_LONG,
        SET_LONG,
        CAS_LONG,
        "(Ljava/lang/Object;J)J",
        "(Ljava/lang/Object;Ljava/util/function/LongUnaryOperator;)J",
        "(Ljava/lang/Object;JLjava/util/function/LongBinaryOperator;)J"
    );
}

struct ReferenceMethods;
impl ReferenceMethods {
    runtime_methods! {
        class, name, descriptor => Operation;
        (AtomicReferenceFieldUpdater, "newUpdater", REFERENCE_FACTORY) => Operation::Factory,
        (AtomicReferenceFieldUpdater, "<init>", "()V") => Operation::Constructor,
        (AtomicReferenceFieldUpdater, "get", GET_REF) => Operation::Abstract,
        (AtomicReferenceFieldUpdater, "set" | "lazySet", SET_REF) => Operation::Abstract,
        (AtomicReferenceFieldUpdater, "compareAndSet" | "weakCompareAndSet", CAS_REF) => Operation::Abstract,
        (ReferenceFieldUpdaterImpl, "get", GET_REF) => Operation::Get,
        (ReferenceFieldUpdaterImpl, "set" | "lazySet", SET_REF) => Operation::Set,
        (ReferenceFieldUpdaterImpl, "compareAndSet" | "weakCompareAndSet", CAS_REF) => Operation::Compare,
        (AtomicReferenceFieldUpdater, "getAndSet", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => Operation::Modify(Change::Exchange, true),
        (AtomicReferenceFieldUpdater, "getAndUpdate" | "updateAndGet", "(Ljava/lang/Object;Ljava/util/function/UnaryOperator;)Ljava/lang/Object;") => Operation::Modify(Change::Update(false), name == "getAndUpdate"),
        (AtomicReferenceFieldUpdater, "getAndAccumulate" | "accumulateAndGet", "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BinaryOperator;)Ljava/lang/Object;") => Operation::Modify(Change::Update(true), name == "getAndAccumulate"),
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    kind: Kind,
    operation: Operation,
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let kind = Kind::for_class(class)?;
        let operation = match kind {
            Kind::Integer => IntegerMethods::operation(class, name, descriptor),
            Kind::Long => LongMethods::operation(class, name, descriptor),
            Kind::Reference => ReferenceMethods::operation(class, name, descriptor),
        }?;
        Some(Self { kind, operation })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        IntegerMethods::operation_signatures(class)
            .chain(LongMethods::operation_signatures(class))
            .chain(ReferenceMethods::operation_signatures(class))
    }

    pub(super) fn flags(self) -> u16 {
        match self.operation {
            Operation::Factory => PUBLIC | STATIC,
            Operation::Constructor => PROTECTED,
            Operation::Abstract => PUBLIC | ABSTRACT,
            Operation::Modify(Change::Update(_), _) => PUBLIC | crate::java::classfile::FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self.operation {
            Operation::Factory => {
                let factory = linker.field_updater_factory(self.kind, class, None, None)?;
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if self.kind == Kind::Reference {
                    code.push(W::LocalGet(2));
                }
                code.push(W::Call(factory));
            }
            Operation::Constructor => {}
            Operation::Abstract => code.push(W::Unreachable),
            Operation::Get | Operation::Set | Operation::Compare => {
                return access(self.kind, self.operation, class, linker, code);
            }
            Operation::Modify(change, previous) => {
                return modify(self.kind, change, previous, linker, code);
            }
        }
        Ok(vec![])
    }
}

pub(in crate::wasm::bytecode) fn factory<R: Read + Seek>(
    updater: Kind,
    caller: u32,
    lookup: u32,
    policy: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = if updater == Kind::Reference { 2 } else { 1 };
    let member = name + 1;
    let flags = member + 1;
    let policy_result = flags + 1;
    let error = policy_result + 1;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    let release = linker.classes.target_release();
    if release >= 17 {
        let parameter = if release >= 24 {
            "tclass"
        } else {
            "this.val$tclass"
        };
        let message = format!(
            "Cannot invoke \"java.lang.Class.getDeclaredField(String)\" because \"{parameter}\" is null"
        );
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(concat::word(&message, linker)),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(name),
        W::Call(lookup),
        W::LocalSet(member),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let exception = linker.classes.load_builtin(Builtin::Exception);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
    wrap_exception(error, linker, code)?;
    code.push(W::End);

    let modifiers = virtual_call(Builtin::Field, "getModifiers", "()I", linker)?;
    let owner = linker.class_mirror(caller).1;
    code.extend([
        W::LocalGet(member),
        W::Call(modifiers),
        W::LocalTee(flags),
        W::I32Const(i32::from(PRIVATE)),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
        W::LocalGet(0),
        W::Call(owner),
        W::RefEq,
        W::I32Eqz,
        W::I32And,
        W::LocalGet(member),
        W::Call(policy),
        W::LocalTee(policy_result),
        W::I32Const(-1),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    access_error(owner, flags, error, linker, code)?;
    code.push(W::End);

    let kind = virtual_call(Builtin::Field, "getType", "()Ljava/lang/Class;", linker)?;
    code.extend([W::LocalGet(member), W::Call(kind)]);
    if let Some(primitive) = updater.primitive() {
        let expected = linker.primitive_mirror(primitive).1;
        code.extend([W::Call(expected), W::RefEq, W::I32Eqz]);
        reject_flag(
            Some(if updater == Kind::Integer {
                "Must be integer type"
            } else {
                "Must be long type"
            }),
            linker,
            code,
        );
    } else {
        code.extend([W::LocalGet(1), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.push(W::End);
        let primitive = virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?;
        code.extend([W::LocalGet(1), W::Call(primitive)]);
        reject_flag(Some("Must be reference type"), linker, code);
    }
    code.extend([
        W::LocalGet(flags),
        W::I32Const(i32::from(VOLATILE)),
        W::I32And,
        W::I32Eqz,
    ]);
    reject_flag(Some("Must be volatile type"), linker, code);
    code.extend([
        W::LocalGet(flags),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
    ]);
    reject_flag(None, linker, code);

    let accessible = linker.classes.load_builtin(Builtin::AccessibleObject);
    code.extend([
        W::LocalGet(member),
        cast(accessible),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: accessible,
            field_index: reflection::ACCESSIBLE,
        },
        W::LocalGet(member),
        W::LocalGet(0),
        W::LocalGet(policy_result),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(owner),
        W::Else,
        W::LocalGet(0),
        W::End,
    ]);
    if updater == Kind::Reference {
        code.push(W::LocalGet(1));
    }
    code.push(W::StructNew(
        linker.builtin_instance(updater.implementation()),
    ));
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}

fn reject_flag<R: Read + Seek>(
    message: Option<&str>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    let error = linker.exception(Builtin::IllegalArgumentException);
    if let Some(message) = message {
        exceptions::throw_new_with_message(error, W::Call(concat::word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(error));
    }
    code.push(W::End);
}

fn access_error<R: Read + Seek>(
    caller_mirror: u32,
    flags: u32,
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let modifier = static_call(
        0,
        Builtin::Language(crate::wasm::bytecode::language::Class::ReflectModifier),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let (prefix, relation) = if linker.classes.target_release() == 8 {
        ("Class ", " can not access a member of class ")
    } else {
        ("class ", " cannot access a member of class ")
    };
    code.extend([
        W::Call(concat::word(prefix, linker)),
        W::Call(caller_mirror),
        W::Call(name),
        W::Call(concat::word(relation, linker)),
        W::LocalGet(0),
        W::Call(name),
        W::Call(concat::word(" with modifiers \"", linker)),
        W::LocalGet(flags),
        W::Call(modifier),
        W::Call(concat::word("\"", linker)),
        W::Call(linker.concatenate_strings(7)),
        W::LocalSet(error),
    ]);
    let denied = linker.exception(Builtin::IllegalAccessException);
    code.extend(exceptions::new_throwable(
        denied,
        W::RefNull(NULL_REF),
        W::LocalGet(error),
        false,
    ));
    code.push(W::LocalSet(error));
    wrap_exception(error, linker, code)
}

fn wrap_exception<R: Read + Seek>(
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let ctor = crate::java::classfile::MethodRef {
        class: Builtin::RuntimeException.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/lang/Throwable;)V".into(),
    };
    let wrapper = linker.exception(Builtin::RuntimeException);
    let init = linker
        .construct(0, &ctor, wrapper, wrapper)?
        .expect("RuntimeException constructor");
    code.extend([
        W::StructNewDefault(wrapper),
        W::LocalTee(error + 1),
        W::LocalGet(error),
        W::Call(init),
        W::LocalGet(error + 1),
        W::Throw(TAG),
    ]);
    Ok(())
}

fn access<R: Read + Seek>(
    kind: Kind,
    method: Operation,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let error = match method {
        Operation::Get => 2,
        Operation::Set => 3,
        Operation::Compare => 4,
        _ => unreachable!(),
    };
    let instance = virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    field(class, RECEIVER, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(instance),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, RECEIVER, 0, code);
    field(class, OWNER, 0, code);
    code.extend([W::RefEq, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ClassCastException),
    ));
    code.push(W::End);
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let object_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    code.push(W::Call(concat::word("Class ", linker)));
    field(class, RECEIVER, 0, code);
    code.extend([
        W::Call(name),
        W::Call(concat::word(
            " can not access a protected member of class ",
            linker,
        )),
    ]);
    field(class, OWNER, 0, code);
    code.extend([
        W::Call(name),
        W::Call(concat::word(" using an instance of ", linker)),
        W::LocalGet(1),
        W::Call(object_class),
        W::Call(name),
        W::Call(linker.concatenate_strings(6)),
        W::LocalSet(error),
    ]);
    let denied = linker.exception(Builtin::IllegalAccessException);
    code.extend(exceptions::new_throwable(
        denied,
        W::RefNull(NULL_REF),
        W::LocalGet(error),
        false,
    ));
    code.push(W::LocalSet(error));
    wrap_exception(error, linker, code)?;
    code.push(W::End);

    // Check the replacement even if the expected reference will not match.
    if kind == Kind::Reference && !matches!(method, Operation::Get) {
        code.extend([
            W::LocalGet(error - 1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(class, VALUE_TYPE, 0, code);
        code.extend([
            W::LocalGet(error - 1),
            W::Call(instance),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.extend([W::End, W::End]);
    }
    if matches!(method, Operation::Get | Operation::Compare) {
        let (name, descriptor, _, _) = kind.names();
        let get = virtual_call(Builtin::Field, name, descriptor, linker)?;
        field(class, FIELD, 0, code);
        code.extend([W::LocalGet(1), W::Call(get)]);
        if matches!(method, Operation::Compare) {
            code.push(W::LocalGet(2));
            match kind {
                Kind::Integer => code.push(W::I32Ne),
                Kind::Long => code.push(W::I64Ne),
                Kind::Reference => code.extend([W::RefEq, W::I32Eqz]),
            }
            code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
        }
    }
    if matches!(method, Operation::Set | Operation::Compare) {
        let (_, _, name, descriptor) = kind.names();
        let set = virtual_call(Builtin::Field, name, descriptor, linker)?;
        field(class, FIELD, 0, code);
        code.extend([W::LocalGet(1), W::LocalGet(error - 1), W::Call(set)]);
        if matches!(method, Operation::Compare) {
            code.push(W::I32Const(1));
        }
    }
    Ok(vec![PAYLOAD; 2])
}

fn modify<R: Read + Seek>(
    kind: Kind,
    change: Change,
    previous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let old = match change {
        Change::Add(_) => 2,
        Change::Update(true) => 4,
        _ => 3,
    };
    let updated = old + 1;
    let (_, get, _, _) = kind.names();
    let load = virtual_call(kind.base(), "get", get, linker)?;
    let cas = match kind {
        Kind::Integer => CAS_INT,
        Kind::Long => CAS_LONG,
        Kind::Reference => CAS_REF,
    };
    let compare = virtual_call(kind.base(), "compareAndSet", cas, linker)?;
    let add = || match kind {
        Kind::Integer => W::I32Add,
        Kind::Long => W::I64Add,
        Kind::Reference => unreachable!(),
    };
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(load),
        W::LocalSet(old),
    ]);
    match change {
        Change::Exchange => code.push(W::LocalGet(2)),
        Change::Add(amount) => code.extend([
            W::LocalGet(old),
            match kind {
                Kind::Integer => W::I32Const(amount),
                Kind::Long => W::I64Const(i64::from(amount)),
                Kind::Reference => unreachable!(),
            },
            add(),
        ]),
        Change::Delta => code.extend([W::LocalGet(old), W::LocalGet(2), add()]),
        Change::Update(binary) => {
            let (operator, name, signature) = match (kind, binary) {
                (Kind::Reference, false) => ("java/util/function/UnaryOperator", "apply", GET_REF),
                (Kind::Reference, true) => (
                    "java/util/function/BinaryOperator",
                    "apply",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                ),
                (Kind::Integer, false) => {
                    ("java/util/function/IntUnaryOperator", "applyAsInt", "(I)I")
                }
                (Kind::Integer, true) => (
                    "java/util/function/IntBinaryOperator",
                    "applyAsInt",
                    "(II)I",
                ),
                (Kind::Long, false) => (
                    "java/util/function/LongUnaryOperator",
                    "applyAsLong",
                    "(J)J",
                ),
                (Kind::Long, true) => (
                    "java/util/function/LongBinaryOperator",
                    "applyAsLong",
                    "(JJ)J",
                ),
            };
            let callback = if binary { 3 } else { 2 };
            super::nonnull(callback, linker, code);
            let operator = Builtin::Sam(Sam::by_name(operator).expect("updater operator"));
            let apply = virtual_call(operator, name, signature, linker)?;
            code.extend([W::LocalGet(callback), W::LocalGet(old)]);
            if binary {
                code.push(W::LocalGet(2));
            }
            code.push(W::Call(apply));
        }
    }
    code.extend([
        W::LocalSet(updated),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(old),
        W::LocalGet(updated),
        W::Call(compare),
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(if previous { old } else { updated }),
    ]);
    Ok(vec![kind.value(); 2])
}
