//! Keep random callbacks in Wasm so subclass dispatch and exceptions work.
use super::*;
use crate::wasm::bytecode::{collections, concat, documents::virtual_call, exceptions};
use wasm_encoder::HeapType;

fn reject<R: std::io::Read + Seek>(
    class: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(class),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn generate<R: std::io::Read + Seek>(
    class: u32,
    prime: bool,
    factory: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bits = u32::from(!factory);
    let random = bits + 1 + u32::from(prime && !factory);
    let state = random + 1;
    let request = state + 1;
    let buffer = request + 1;
    let word = buffer + 1;
    let bytes = linker.classes.load("[B")?;
    let owner = Builtin::Collections(collections::Class::Random);
    let fill = virtual_call(owner, "nextBytes", "([B)V", linker)?;
    code.push(W::LocalGet(bits));
    if prime {
        code.extend([W::I32Const(2), W::I32LtS]);
        reject(ARITHMETIC, "bitLength < 2", linker, code);
        code.extend([W::LocalGet(bits), W::I32Const(500_000_001), W::I32GtS]);
        reject(
            ARITHMETIC,
            "Prime search implementation restriction on bitLength",
            linker,
            code,
        );
    } else {
        code.extend([W::I32Const(0), W::I32LtS]);
        reject(
            Builtin::IllegalArgumentException,
            "numBits must be non-negative",
            linker,
            code,
        );
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(state),
        W::LocalGet(buffer),
        W::LocalGet(word),
        W::LocalGet(bits),
        if prime && !factory {
            W::LocalGet(2)
        } else {
            W::I32Const(100)
        },
        W::I32Const(i32::from(prime)),
        W::Call(linker.import(Import::BigIntegerRandom)),
        W::LocalSet(request),
        W::LocalSet(state),
        W::LocalGet(request),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    nonnull(random, linker, code);
    if prime {
        let draw = virtual_call(owner, "nextInt", "()I", linker)?;
        code.extend([
            W::LocalGet(request),
            W::I32Const(op::RANDOM_WORD),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::RefNull(HeapType::Concrete(bytes)),
            W::LocalSet(buffer),
            W::LocalGet(random),
            W::Call(draw),
            W::LocalSet(word),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(random),
        W::LocalGet(request),
        W::ArrayNewDefault(bytes),
        W::LocalTee(buffer),
        W::Call(fill),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if factory {
        code.extend([W::LocalGet(state), W::StructNew(class)]);
    } else {
        set_field(class, 0, [W::LocalGet(state)], code);
    }
    Ok(vec![
        EXTERN,
        ValType::I32,
        ValType::Ref(RefType {
            nullable: true,
            heap_type: HeapType::Concrete(bytes),
        }),
        ValType::I32,
    ])
}

pub(super) fn test<R: std::io::Read + Seek>(
    class: u32,
    next: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let status = if next { 1 } else { 2 };
    native(class, code);
    code.extend([
        if next {
            W::I32Const(100)
        } else {
            W::LocalGet(1)
        },
        W::I32Const(i32::from(next)),
        W::Call(linker.import(Import::BigIntegerPrime)),
        W::LocalSet(status),
    ]);
    if next {
        let render = virtual_call(
            Builtin::Crypto(BigInteger),
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::LocalGet(status),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let message = [
            W::Call(concat::word("start < 0: ", linker)),
            W::LocalGet(0),
            W::Call(render),
            W::Call(linker.concatenate_strings(2)),
        ];
        exceptions::throw_new_with_detail(linker.exception(ARITHMETIC), message, code);
        code.push(W::End);
    }
    code.extend([W::LocalGet(status), W::I32Const(-2), W::I32Eq]);
    reject(
        ARITHMETIC,
        if next {
            "Prime search implementation restriction on bitLength"
        } else {
            "Primality test implementation restriction on bitLength"
        },
        linker,
        code,
    );
    if next {
        code.push(W::StructNew(class));
    } else {
        code.extend([W::Drop, W::LocalGet(status)]);
    }
    Ok(vec![ValType::I32])
}
