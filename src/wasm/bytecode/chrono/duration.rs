//! Duration.between computes the difference without converting a large interval to nanos.
use super::{ACCESSOR, GET_LONG, TEMPORAL, UNTIL};
use crate::wasm::bytecode::{
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    http, instant,
    link::Linker,
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const SECONDS: u32 = 2;
const NANOS: u32 = 3;
const FAILURE: u32 = 4;

pub(in crate::wasm::bytecode) fn duration_between<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let duration = Builtin::Http(http::Class::Duration);
    let adjusted = instant::static_call(
        class,
        duration,
        "ofSeconds",
        "(JJ)Ljava/time/Duration;",
        linker,
    )?;
    let nanos = instant::static_call(
        class,
        duration,
        "ofNanos",
        "(J)Ljava/time/Duration;",
        linker,
    )?;
    let instant = linker.classes.load_builtin(Builtin::Instant);
    nonnull(0, linker, code);
    // Instant is final. Its full range fits in signed seconds but exceeds i64 nanos.
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(instant)),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instant)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    for index in [instant::SECONDS, instant::NANOS] {
        field(instant, index, 1, code);
        field(instant, index, 0, code);
        if index == instant::SECONDS {
            code.push(W::I64Sub);
        } else {
            code.extend([W::I32Sub, W::I64ExtendI32S]);
        }
    }
    code.extend([W::Call(adjusted), W::Return, W::End]);

    let until = virtual_call(TEMPORAL, "until", UNTIL, linker)?;
    let get = virtual_call(ACCESSOR, "getLong", GET_LONG, linker)?;
    let unit = linker.classes.load_builtin(Builtin::ChronoUnit);
    let field = linker.classes.load_builtin(Builtin::ChronoField);
    let call_until = |name, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(linker.initialize(unit)),
            W::GlobalGet(linker.object_constant(Builtin::ChronoUnit, name).index),
            W::Call(until),
        ]);
    };
    let release = linker.classes.target_release();
    if (9..25).contains(&release) {
        exceptions::open_catch(code);
        call_until("NANOS", linker, code);
        code.extend([W::Call(nanos), W::Return]);
        exceptions::close_catch(code);
        filter_failure(true, linker, code);
    }
    call_until("SECONDS", linker, code);
    code.push(W::LocalSet(SECONDS));
    if release >= 25 {
        code.extend([W::LocalGet(SECONDS), W::I64Eqz, W::If(BlockType::Empty)]);
        call_until("NANOS", linker, code);
        code.extend([W::Call(nanos), W::Return, W::End]);
    }
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.push(W::Call(linker.initialize(field)));
    let fraction = linker
        .object_constant(Builtin::ChronoField, "NANO_OF_SECOND")
        .index;
    for arg in [1, 0] {
        code.extend([W::LocalGet(arg), W::GlobalGet(fraction), W::Call(get)]);
    }
    code.extend([W::I64Sub, W::LocalSet(NANOS), W::Br(2)]);
    exceptions::close_catch(code);
    // Temporal implementations with only second precision may reject the field.
    filter_failure(false, linker, code);
    code.push(W::End);
    // until truncates towards zero. Undo that truncation before normalizing.
    for (seconds, nanos, adjustment) in [(W::I64GtS, W::I64LtS, 1), (W::I64LtS, W::I64GtS, -1)] {
        code.extend([
            W::LocalGet(SECONDS),
            W::I64Const(0),
            seconds,
            W::LocalGet(NANOS),
            W::I64Const(0),
            nanos,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(SECONDS),
            W::I64Const(adjustment),
            W::I64Add,
            W::LocalSet(SECONDS),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(SECONDS), W::LocalGet(NANOS), W::Call(adjusted)]);
    Ok(vec![ValType::I64, ValType::I64, PAYLOAD])
}

fn filter_failure<R: Read + Seek>(
    overflow: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::DateTimeException),
        )),
    ]);
    if overflow {
        code.extend([
            W::LocalGet(FAILURE),
            W::RefTestNonNull(HeapType::Concrete(
                linker.exception(Builtin::ArithmeticException),
            )),
            W::I32Or,
        ]);
    }
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
}
