//! Indexed atomic operations for Java int[] and long[] storage.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PUBLIC},
    wasm::bytecode::{
        classes::OBJECT,
        concat,
        exceptions::{self, PAYLOAD, TAG},
    },
};

use super::{ATOMIC_VALUE, Builtin, Class, Linker, NULL_REF, cast, get, set};

const DESCRIPTORS: &[(&str, &str)] = &[
    ("([I)V", "([J)V"),
    ("(I)I", "(I)J"),
    ("(II)V", "(IJ)V"),
    ("(II)I", "(IJ)J"),
    ("(III)Z", "(IJJ)Z"),
    ("(III)I", "(IJJ)J"),
    (
        "(ILjava/util/function/IntUnaryOperator;)I",
        "(ILjava/util/function/LongUnaryOperator;)J",
    ),
    (
        "(IILjava/util/function/IntBinaryOperator;)I",
        "(IJLjava/util/function/LongBinaryOperator;)J",
    ),
];

#[derive(Clone, Copy)]
enum Operation {
    New,
    Copy,
    Length,
    Text,
    Load,
    Store,
    Exchange,
    Compare { witness: bool },
    Add { step: Option<i64>, previous: bool },
    Update { binary: bool, previous: bool },
}

#[derive(Clone, Copy)]
pub(super) struct Method(Operation, u16);

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::AtomicLongArray, "<init>", "(I)V") => Self(Operation::New, 8),
        (Class::AtomicLongArray, "<init>", "([J)V") => Self(Operation::Copy, 8),
        (Class::AtomicLongArray, "length", "()I") => Self(Operation::Length, 8),
        (Class::AtomicLongArray, "toString", "()Ljava/lang/String;") => Self(Operation::Text, 8),
        (Class::AtomicLongArray, "get", "(I)J") => Self(Operation::Load, 8),
        (Class::AtomicLongArray, "getPlain" | "getOpaque" | "getAcquire", "(I)J") => Self(Operation::Load, 9),
        (Class::AtomicLongArray, "set" | "lazySet", "(IJ)V") => Self(Operation::Store, 8),
        (Class::AtomicLongArray, "setPlain" | "setOpaque" | "setRelease", "(IJ)V") => Self(Operation::Store, 9),
        (Class::AtomicLongArray, "getAndSet", "(IJ)J") => Self(Operation::Exchange, 8),
        (Class::AtomicLongArray, "compareAndSet" | "weakCompareAndSet", "(IJJ)Z") => Self(Operation::Compare { witness: false }, 8),
        (Class::AtomicLongArray, "weakCompareAndSetPlain" | "weakCompareAndSetVolatile" | "weakCompareAndSetAcquire" | "weakCompareAndSetRelease", "(IJJ)Z") => Self(Operation::Compare { witness: false }, 9),
        (Class::AtomicLongArray, "compareAndExchange" | "compareAndExchangeAcquire" | "compareAndExchangeRelease", "(IJJ)J") => Self(Operation::Compare { witness: true }, 9),
        (Class::AtomicLongArray, "getAndIncrement", "(I)J") => Self(Operation::Add { step: Some(1), previous: true }, 8),
        (Class::AtomicLongArray, "incrementAndGet", "(I)J") => Self(Operation::Add { step: Some(1), previous: false }, 8),
        (Class::AtomicLongArray, "getAndDecrement", "(I)J") => Self(Operation::Add { step: Some(-1), previous: true }, 8),
        (Class::AtomicLongArray, "decrementAndGet", "(I)J") => Self(Operation::Add { step: Some(-1), previous: false }, 8),
        (Class::AtomicLongArray, "getAndAdd", "(IJ)J") => Self(Operation::Add { step: None, previous: true }, 8),
        (Class::AtomicLongArray, "addAndGet", "(IJ)J") => Self(Operation::Add { step: None, previous: false }, 8),
        (Class::AtomicLongArray, "getAndUpdate", "(ILjava/util/function/LongUnaryOperator;)J") => Self(Operation::Update { binary: false, previous: true }, 8),
        (Class::AtomicLongArray, "updateAndGet", "(ILjava/util/function/LongUnaryOperator;)J") => Self(Operation::Update { binary: false, previous: false }, 8),
        (Class::AtomicLongArray, "getAndAccumulate", "(IJLjava/util/function/LongBinaryOperator;)J") => Self(Operation::Update { binary: true, previous: true }, 8),
        (Class::AtomicLongArray, "accumulateAndGet", "(IJLjava/util/function/LongBinaryOperator;)J") => Self(Operation::Update { binary: true, previous: false }, 8),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        match class {
            Class::AtomicIntegerArray
                if Self::signatures(class).any(|candidate| candidate == (name, descriptor)) =>
            {
                let descriptor = DESCRIPTORS
                    .iter()
                    .find_map(|&(integer, long)| (integer == descriptor).then_some(long))
                    .unwrap_or(descriptor);
                Self::operation(Class::AtomicLongArray, name, descriptor)
            }
            Class::AtomicLongArray => Self::operation(class, name, descriptor),
            _ => None,
        }
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let source = match class {
            Class::AtomicIntegerArray | Class::AtomicLongArray => Class::AtomicLongArray,
            _ => class,
        };
        Self::operation_signatures(source).map(move |(name, signature)| {
            let signature = if class == Class::AtomicIntegerArray {
                DESCRIPTORS
                    .iter()
                    .find_map(|&(integer, long)| (long == signature).then_some(integer))
                    .unwrap_or(signature)
            } else {
                signature
            };
            (name, signature)
        })
    }

    pub(super) fn flags(self) -> u16 {
        match self.0 {
            Operation::New | Operation::Copy | Operation::Text => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn since(self) -> u16 {
        self.1
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let long =
            linker.classes.builtin(class) == Some(Builtin::Concurrent(Class::AtomicLongArray));
        let array = if long { "[J" } else { "[I" };
        let value = if long { ValType::I64 } else { ValType::I32 };
        let layout = Layout {
            class,
            storage: linker.classes.load(array)?,
            long,
        };
        let operation = self.0;
        let locals = match operation {
            Operation::New => {
                check_length(class, linker, code)?;
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::ArrayNewDefault(layout.storage),
                    set(class, ATOMIC_VALUE),
                ]);
                Vec::new()
            }
            Operation::Copy => layout.copy(linker, code),
            Operation::Length => {
                layout.array(code);
                code.push(W::ArrayLen);
                Vec::new()
            }
            Operation::Text => {
                let render = linker.call(
                    class,
                    &MethodRef {
                        class: "java/util/Arrays".into(),
                        name: "toString".into(),
                        descriptor: format!("({array})Ljava/lang/String;"),
                    },
                    false,
                )?;
                layout.array(code);
                code.push(W::Call(render));
                Vec::new()
            }
            _ => {
                check_index(
                    class,
                    |code| {
                        layout.array(code);
                        code.push(W::ArrayLen);
                    },
                    linker,
                    code,
                )?;
                match operation {
                    Operation::Load => layout.read(code),
                    Operation::Store => layout.write(2, code),
                    Operation::Exchange => {
                        layout.read(code);
                        layout.write(2, code);
                    }
                    Operation::Compare { witness } => {
                        layout.read(code);
                        if witness {
                            code.push(W::LocalTee(4));
                        }
                        code.extend([W::LocalGet(2), if long { W::I64Eq } else { W::I32Eq }]);
                        if witness {
                            code.push(W::If(BlockType::Empty));
                            layout.write(3, code);
                            code.extend([W::End, W::LocalGet(4)]);
                            return Ok(vec![value]);
                        }
                        code.push(W::If(BlockType::Result(ValType::I32)));
                        layout.write(3, code);
                        code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
                    }
                    Operation::Add { step, previous } => {
                        let old = if step.is_some() { 2 } else { 3 };
                        let new = old + 1;
                        layout.read(code);
                        code.extend([
                            W::LocalTee(old),
                            step.map_or(W::LocalGet(2), |step| {
                                if long {
                                    W::I64Const(step)
                                } else {
                                    W::I32Const(step as i32)
                                }
                            }),
                            if long { W::I64Add } else { W::I32Add },
                            W::LocalSet(new),
                        ]);
                        layout.write(new, code);
                        code.push(W::LocalGet(if previous { old } else { new }));
                        return Ok(vec![value; 2]);
                    }
                    Operation::Update { binary, previous } => {
                        layout.update(binary, previous, linker, code)?;
                        return Ok(vec![value; 2]);
                    }
                    _ => unreachable!("indexed atomic operation"),
                }
                Vec::new()
            }
        };
        Ok(locals)
    }
}

struct Layout {
    class: u32,
    storage: u32,
    long: bool,
}

impl Layout {
    fn array(&self, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, ATOMIC_VALUE, 0));
        code.push(cast(self.storage));
    }

    fn read(&self, code: &mut Vec<W<'static>>) {
        self.array(code);
        code.extend([W::LocalGet(1), W::ArrayGet(self.storage)]);
    }

    fn write(&self, value: u32, code: &mut Vec<W<'static>>) {
        self.array(code);
        code.extend([
            W::LocalGet(1),
            W::LocalGet(value),
            W::ArraySet(self.storage),
        ]);
    }

    fn copy<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let release = linker.classes.target_release();
        let array = if self.long { "[J" } else { "[I" };
        let parameter = match release {
            8 | 11 => None,
            17 => Some("<parameter1>"),
            _ => Some("array"),
        };
        let message = parameter
            .map(|name| format!(r#"Cannot invoke "{array}.clone()" because "{name}" is null"#));
        check_nonnull(1, message.as_deref(), linker, code);
        code.extend([
            W::LocalGet(1),
            cast(self.storage),
            W::ArrayLen,
            W::LocalTee(2),
            W::ArrayNewDefault(self.storage),
            W::LocalTee(3),
            cast(self.storage),
            W::I32Const(0),
            W::LocalGet(1),
            cast(self.storage),
            W::I32Const(0),
            W::LocalGet(2),
            W::ArrayCopy {
                array_type_index_dst: self.storage,
                array_type_index_src: self.storage,
            },
            W::LocalGet(0),
            cast(self.class),
            W::LocalGet(3),
            set(self.class, ATOMIC_VALUE),
        ]);
        vec![ValType::I32, PAYLOAD]
    }

    fn update<R: Read + Seek>(
        &self,
        binary: bool,
        previous: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let (class, descriptor, operation, parameter) = match (self.long, binary) {
            (true, false) => ("LongUnaryOperator", "(J)J", "applyAsLong", "long"),
            (true, true) => ("LongBinaryOperator", "(JJ)J", "applyAsLong", "long, long"),
            (false, false) => ("IntUnaryOperator", "(I)I", "applyAsInt", "int"),
            (false, true) => ("IntBinaryOperator", "(II)I", "applyAsInt", "int, int"),
        };
        let argument = if binary { 3 } else { 2 };
        let invocation = format!("java.util.function.{class}.{operation}({parameter})");
        let target = MethodRef {
            class: format!("java/util/function/{class}"),
            name: operation.into(),
            descriptor: descriptor.into(),
        };
        let apply = linker.virtual_call(OBJECT, &target, true)?.0;
        let name = match linker.classes.target_release() {
            8 | 11 => None,
            17 if binary => Some("<parameter3>"),
            17 => Some("<parameter2>"),
            _ if binary => Some("accumulatorFunction"),
            _ => Some("updateFunction"),
        };
        let message =
            name.map(|name| format!(r#"Cannot invoke "{invocation}" because "{name}" is null"#));
        check_nonnull(argument, message.as_deref(), linker, code);

        let old = argument + 1;
        let new = old + 1;
        code.push(W::Loop(BlockType::Empty));
        self.read(code);
        code.extend([W::LocalSet(old), W::LocalGet(argument), W::LocalGet(old)]);
        if binary {
            code.push(W::LocalGet(2));
        }
        code.extend([W::Call(apply), W::LocalSet(new)]);
        self.read(code);
        code.extend([
            W::LocalGet(old),
            if self.long { W::I64Ne } else { W::I32Ne },
            W::BrIf(0),
        ]);
        self.write(new, code);
        code.extend([W::End, W::LocalGet(if previous { old } else { new })]);
        Ok(())
    }
}

pub(super) fn check_length<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() == 8 {
        super::super::arrays::check_negative(
            1,
            linker.exception(Builtin::NegativeArraySizeException),
            code,
        );
    } else {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        let string = integer_text(class, linker)?;
        throw_parts(
            Builtin::NegativeArraySizeException,
            [W::LocalGet(1), W::Call(string)],
            linker,
            code,
        );
        code.push(W::End);
    }
    Ok(())
}

pub(super) fn check_index<R: Read + Seek>(
    class: u32,
    length: impl Fn(&mut Vec<W<'static>>),
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let legacy = linker.classes.target_release() == 8;
    code.push(W::LocalGet(1));
    length(code);
    code.extend([W::I32GeU, W::If(BlockType::Empty)]);
    let string = integer_text(class, linker)?;
    let prefix = concat::word(if legacy { "index " } else { "Index " }, linker);
    let mut message = vec![W::Call(prefix), W::LocalGet(1), W::Call(string)];
    let exception = if legacy {
        message.push(W::Call(linker.concatenate_strings(2)));
        Builtin::IndexOutOfBoundsException
    } else {
        message.push(W::Call(concat::word(" out of bounds for length ", linker)));
        length(&mut message);
        message.extend([W::Call(string), W::Call(linker.concatenate_strings(4))]);
        Builtin::ArrayIndexOutOfBoundsException
    };
    throw_parts(exception, message, linker, code);
    code.push(W::End);
    Ok(())
}

fn integer_text<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: "java/lang/String".into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )
}

pub(super) fn check_nonnull<R: Read + Seek>(
    local: u32,
    message: Option<&str>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let class = linker.exception(Builtin::NullPointerException);
    if let Some(message) = message {
        exceptions::throw_new_with_message(class, W::Call(concat::word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(class));
    }
    code.push(W::End);
}

fn throw_parts<R: Read + Seek>(
    exception: Builtin,
    message: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let [cause, suppressed, _, flags, trace, object] = exceptions::new_throwable(
        linker.exception(exception),
        W::RefNull(NULL_REF),
        W::Nop,
        true,
    );
    code.extend([cause, suppressed]);
    code.extend(message);
    code.extend([flags, trace, object, W::Throw(TAG)]);
}
