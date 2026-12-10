//! Unbiased sampling for the complete signed int and long ranges.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::{
    concat::word,
    documents::virtual_call,
    exceptions::{Builtin, throw_new_with_message},
    link::Linker,
};

use super::OWNER;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Width {
    Int,
    Long,
}

impl Width {
    fn choose<T>(self, int: T, long: T) -> T {
        match self {
            Self::Int => int,
            Self::Long => long,
        }
    }

    fn small(self, value: i32) -> W<'static> {
        self.choose(W::I32Const(value), W::I64Const(i64::from(value)))
    }
}

pub(super) fn bounded<R: Read + Seek>(
    word_size: Width,
    interval: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bound = if interval { 2 } else { 1 };
    let width = bound + 1;
    let mask = width + 1;
    let sample = mask + 1;
    let remainder = sample + 1;
    let origin = || {
        if interval {
            W::LocalGet(1)
        } else {
            word_size.small(0)
        }
    };
    let add = word_size.choose(W::I32Add, W::I64Add);
    let sub = word_size.choose(W::I32Sub, W::I64Sub);
    let lt = word_size.choose(W::I32LtS, W::I64LtS);
    let ge = word_size.choose(W::I32GeS, W::I64GeS);
    let and = word_size.choose(W::I32And, W::I64And);
    let zero = word_size.choose(W::I32Eqz, W::I64Eqz);
    let draw = virtual_call(
        OWNER,
        word_size.choose("nextInt", "nextLong"),
        word_size.choose("()I", "()J"),
        linker,
    )?;

    code.extend([
        origin(),
        W::LocalGet(bound),
        ge.clone(),
        W::If(BlockType::Empty),
    ]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word(
            if interval {
                "bound must be greater than origin"
            } else {
                "bound must be positive"
            },
            linker,
        )),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(bound),
        origin(),
        sub.clone(),
        W::LocalSet(width),
    ]);
    if interval {
        // The distance can overflow when the requested interval spans most of the domain.
        code.extend([
            W::LocalGet(width),
            word_size.small(0),
            lt.clone(),
            W::If(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::Call(draw),
            W::LocalTee(sample),
            origin(),
            lt,
            W::LocalGet(sample),
            W::LocalGet(bound),
            ge.clone(),
            W::I32Or,
            W::BrIf(0),
            W::LocalGet(sample),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(width),
        word_size.small(1),
        sub.clone(),
        W::LocalSet(mask),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(draw),
        W::LocalSet(sample),
        W::LocalGet(width),
        W::LocalGet(mask),
        and.clone(),
        zero,
        W::If(BlockType::Empty),
        W::LocalGet(sample),
        W::LocalGet(mask),
        and,
        origin(),
        add.clone(),
        W::Return,
        W::End,
        W::LocalGet(sample),
        word_size.small(1),
        word_size.choose(W::I32ShrU, W::I64ShrU),
        W::LocalTee(sample),
        W::LocalGet(width),
        word_size.choose(W::I32RemU, W::I64RemU),
        W::LocalSet(remainder),
        W::LocalGet(sample),
        W::LocalGet(mask),
        add.clone(),
        W::LocalGet(remainder),
        sub,
        word_size.small(0),
        ge,
        W::If(BlockType::Empty),
        W::LocalGet(remainder),
        origin(),
        add,
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![word_size.choose(ValType::I32, ValType::I64); 4])
}
