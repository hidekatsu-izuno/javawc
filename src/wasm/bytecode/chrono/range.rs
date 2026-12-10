use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PUBLIC, STATIC};

use super::{Builtin, RANGE_CHECK, RANGE_CHECK_INT, word};
use crate::wasm::bytecode::{
    Body,
    documents::{field, virtual_call},
    exceptions::{PAYLOAD, throw_new_with_message},
    instant::static_call,
    link::Linker,
};

use Builtin::ValueRange;
type Class = Builtin;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Of(u32),
    Fixed,
    Slot(u32),
    FitsInt,
    Valid(bool),
    Check(bool),
    Equal,
    Hash,
    String,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ValueRange, "of", "(JJ)Ljava/time/temporal/ValueRange;") => Self::Of(2),
        (ValueRange, "of", "(JJJ)Ljava/time/temporal/ValueRange;") => Self::Of(3),
        (ValueRange, "of", "(JJJJ)Ljava/time/temporal/ValueRange;") => Self::Of(4),
        (ValueRange, "isFixed", "()Z") => Self::Fixed,
        (ValueRange, "getMinimum", "()J") => Self::Slot(0),
        (ValueRange, "getLargestMinimum", "()J") => Self::Slot(1),
        (ValueRange, "getSmallestMaximum", "()J") => Self::Slot(2),
        (ValueRange, "getMaximum", "()J") => Self::Slot(3),
        (ValueRange, "isIntValue", "()Z") => Self::FitsInt,
        (ValueRange, "isValidValue", "(J)Z") => Self::Valid(false),
        (ValueRange, "isValidIntValue", "(J)Z") => Self::Valid(true),
        (ValueRange, "checkValidValue", RANGE_CHECK) => Self::Check(false),
        (ValueRange, "checkValidIntValue", RANGE_CHECK_INT) => Self::Check(true),
        (ValueRange, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (ValueRange, "hashCode", "()I") => Self::Hash,
        (ValueRange, "toString", "()Ljava/lang/String;") => Self::String,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Of(_)) {
                STATIC
            } else {
                0
            }
    }
}

fn reject<R: Read + Seek>(
    lhs: u32,
    rhs: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(Builtin::IllegalArgumentException);
    let text = linker
        .string_literal(&message.encode_utf16().collect::<Vec<_>>())
        .1;
    code.extend([
        W::LocalGet(lhs),
        W::LocalGet(rhs),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    throw_new_with_message(exception, W::Call(text), code);
    code.push(W::End);
}

fn create<R: Read + Seek>(count: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let release = linker.classes.target_release();
    let args = match count {
        2 => {
            reject(
                0,
                1,
                "Minimum value must be less than maximum value",
                linker,
                code,
            );
            [0, 0, 1, 1]
        }
        3 => {
            if release >= 17 {
                reject(
                    0,
                    1,
                    "Minimum value must be less than smallest maximum value",
                    linker,
                    code,
                );
            }
            [0, 0, 1, 2]
        }
        _ => [0, 1, 2, 3],
    };
    if count > 2 {
        let [min, large_min, small_max, max] = args;
        reject(
            min,
            large_min,
            "Smallest minimum value must be less than largest minimum value",
            linker,
            code,
        );
        reject(
            small_max,
            max,
            "Smallest maximum value must be less than largest maximum value",
            linker,
            code,
        );
        reject(
            large_min,
            max,
            if release >= 17 {
                "Largest minimum value must be less than largest maximum value"
            } else {
                "Minimum value must be less than maximum value"
            },
            linker,
            code,
        );
        if release >= 17 {
            reject(
                min,
                small_max,
                "Smallest minimum value must be less than smallest maximum value",
                linker,
                code,
            );
        }
    }
    code.extend(args.map(W::LocalGet));
    code.push(W::StructNew(linker.builtin_instance(ValueRange)));
}

fn fits_int(class: u32, code: &mut Vec<W<'static>>) {
    field(class, 0, 0, code);
    code.extend([W::I64Const(i64::from(i32::MIN)), W::I64GeS]);
    field(class, 3, 0, code);
    code.extend([W::I64Const(i64::from(i32::MAX)), W::I64LeS, W::I32And]);
}

fn valid(class: u32, int: bool, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(1));
    field(class, 0, 0, code);
    code.extend([W::I64GeS, W::LocalGet(1)]);
    field(class, 3, 0, code);
    code.extend([W::I64LeS, W::I32And]);
    if int {
        fits_int(class, code);
        code.push(W::I32And);
    }
}

fn render<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(J)Ljava/lang/String;",
        linker,
    )?;
    for (start, end, separator) in [(0, 1, " - "), (2, 3, "")] {
        field(class, start, 0, code);
        code.push(W::Call(number));
        field(class, start, 0, code);
        field(class, end, 0, code);
        code.extend([W::I64Ne, W::If(BlockType::Result(PAYLOAD))]);
        word("/", linker, code);
        field(class, end, 0, code);
        code.extend([
            W::Call(number),
            W::Call(linker.concatenate_strings(2)),
            W::Else,
        ]);
        word("", linker, code);
        code.push(W::End);
        if start == 0 {
            word(separator, linker, code);
        }
    }
    code.push(W::Call(linker.concatenate_strings(5)));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(method: Method, linker: &mut Linker<R>) -> Result<Body> {
    let class = linker.classes.load_builtin(ValueRange);
    let mut c = Vec::new();
    let mut local_types = Vec::new();
    match method {
        Method::Of(count) => create(count, linker, &mut c),
        Method::Slot(slot) => field(class, slot, 0, &mut c),
        Method::Fixed => {
            for (left, right) in [(0, 1), (2, 3)] {
                field(class, left, 0, &mut c);
                field(class, right, 0, &mut c);
                c.push(W::I64Eq);
            }
            c.push(W::I32And);
        }
        Method::FitsInt => fits_int(class, &mut c),
        Method::Valid(int) => valid(class, int, &mut c),
        Method::Check(int) => {
            valid(class, int, &mut c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            word("Invalid value", linker, &mut c);
            c.push(W::Else);
            word("Invalid value for ", linker, &mut c);
            c.extend([
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Object,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?),
                W::Call(linker.concatenate_strings(2)),
                W::End,
            ]);
            word(" (valid values ", linker, &mut c);
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    ValueRange,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?),
            ]);
            word("): ", linker, &mut c);
            c.extend([
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(J)Ljava/lang/String;",
                    linker,
                )?),
                W::Call(linker.concatenate_strings(5)),
                W::LocalSet(3),
            ]);
            local_types.push(PAYLOAD);
            throw_new_with_message(
                linker.exception(Builtin::DateTimeException),
                W::LocalGet(3),
                &mut c,
            );
            c.extend([W::End, W::LocalGet(1)]);
            if int {
                c.push(W::I32WrapI64);
            }
        }
        Method::Equal => {
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Result(ValType::I32)),
            ]);
            for index in 0..4 {
                field(class, index, 0, &mut c);
                field(class, index, 1, &mut c);
                c.push(W::I64Eq);
                if index > 0 {
                    c.push(W::I32And);
                }
            }
            c.extend([W::Else, W::I32Const(0), W::End]);
        }
        Method::Hash => {
            local_types.push(ValType::I64);
            field(class, 0, 0, &mut c);
            for (index, shift, left) in [
                (1, 16, true),
                (1, 48, false),
                (2, 32, true),
                (2, 32, false),
                (3, 48, true),
                (3, 16, false),
            ] {
                field(class, index, 0, &mut c);
                c.extend([
                    W::I64Const(shift),
                    if left { W::I64Shl } else { W::I64ShrS },
                    W::I64Add,
                ]);
            }
            c.extend([
                W::LocalTee(1),
                W::LocalGet(1),
                W::I64Const(32),
                W::I64ShrU,
                W::I64Xor,
                W::I32WrapI64,
            ]);
        }
        Method::String => render(class, linker, &mut c)?,
    }
    c.push(W::End);
    Ok(Body::new(local_types, c))
}
