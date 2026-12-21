//! Range checks precede any virtual random draw. All arithmetic is emitted
//! at the Java operand width, including signed overflow in rejection tests.
use super::*;

const GENERATOR: Builtin = Builtin::Collections(Class::RandomGenerator);
pub(super) const RANGE_ERROR: &str = "bound must be greater than origin";

pub(super) fn require<R: Read + Seek>(
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word(message, linker)),
        code,
    );
    code.push(W::End);
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Integer {
    RandomInt,
    Int,
    Long,
}

pub(super) fn integer<R: Read + Seek>(
    kind: Integer,
    ranged: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let classic = kind == Integer::RandomInt;
    let wide = kind == Integer::Long;
    let ty = if wide { ValType::I64 } else { ValType::I32 };
    let literal = |n: i32| {
        if wide {
            W::I64Const(n.into())
        } else {
            W::I32Const(n)
        }
    };
    let add = || if wide { W::I64Add } else { W::I32Add };
    let sub = || if wide { W::I64Sub } else { W::I32Sub };
    let and = || if wide { W::I64And } else { W::I32And };
    let lt = || if wide { W::I64LtS } else { W::I32LtS };
    let bound = if ranged { 2 } else { 1 };
    let origin = || if ranged { W::LocalGet(1) } else { literal(0) };
    let (width, mask, bits, value) = (bound + 1, bound + 2, bound + 3, bound + 4);
    let legacy = linker.classes.target_release() < 17;
    let split = linker.classes.builtin(class) == Some(split::OWNER_SPLIT);
    let generator = if split {
        split::OWNER_SPLIT
    } else if legacy {
        OWNER
    } else {
        GENERATOR
    };
    let next = match kind {
        Integer::RandomInt => next_call(class, linker)?,
        Integer::Int => virtual_call(generator, "nextInt", "()I", linker)?,
        Integer::Long => virtual_call(generator, "nextLong", "()J", linker)?,
    };
    code.extend([origin(), W::LocalGet(bound), lt()]);
    require(
        if ranged {
            RANGE_ERROR
        } else {
            "bound must be positive"
        },
        linker,
        code,
    );
    code.extend([W::LocalGet(bound), origin(), sub(), W::LocalSet(width)]);
    if legacy && !split && ranged && !wide {
        let bounded = virtual_call(OWNER, "nextInt", "(I)I", linker)?;
        code.extend([
            W::LocalGet(width),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(width),
            W::Call(bounded),
            origin(),
            W::I32Add,
            W::Return,
            W::End,
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::Call(next),
            W::LocalTee(bits),
            origin(),
            lt(),
            W::BrIf(0),
            W::LocalGet(bits),
            W::LocalGet(bound),
            W::I32GeS,
            W::BrIf(0),
            W::End,
            W::LocalGet(bits),
        ]);
        return Ok(vec![ty; 3]);
    }
    code.extend([
        W::LocalGet(width),
        literal(1),
        sub(),
        W::LocalSet(mask),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
    ]);
    if classic {
        code.push(W::I32Const(31));
    }
    code.extend([
        W::Call(next),
        W::LocalSet(bits),
        W::LocalGet(width),
        W::LocalGet(mask),
        and(),
        if wide { W::I64Eqz } else { W::I32Eqz },
    ]);

    code.extend([W::If(BlockType::Empty)]);
    // This also handles a range spanning exactly half the integer domain.
    if classic {
        code.extend([
            W::LocalGet(width),
            W::I64ExtendI32U,
            W::LocalGet(bits),
            W::I64ExtendI32U,
            W::I64Mul,
            W::I64Const(31),
            W::I64ShrU,
            W::I32WrapI64,
        ]);
    } else {
        code.extend([W::LocalGet(bits), W::LocalGet(mask), and(), origin(), add()]);
    }
    code.extend([W::Return, W::End]);
    if ranged {
        // A wider interval has no positive signed width. Test the original
        // draw directly, without taking its remainder against a negative width.
        code.extend([
            W::LocalGet(width),
            literal(0),
            lt(),
            W::If(BlockType::Empty),
            W::LocalGet(bits),
            origin(),
            lt(),
            W::BrIf(1),
            W::LocalGet(bits),
            W::LocalGet(bound),
            lt(),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(bits),
            W::Return,
            W::End,
        ]);
    }
    if !classic {
        code.extend([
            W::LocalGet(bits),
            literal(1),
            if wide { W::I64ShrU } else { W::I32ShrU },
            W::LocalSet(bits),
        ]);
    }
    code.extend([
        W::LocalGet(bits),
        W::LocalGet(mask),
        add(),
        W::LocalGet(bits),
        W::LocalGet(width),
        if wide { W::I64RemS } else { W::I32RemS },
        W::LocalTee(value),
        sub(),
        literal(0),
        lt(),
        W::BrIf(0),
        W::End,
        W::LocalGet(value),
        origin(),
        add(),
    ]);
    Ok(vec![ty; 4])
}

pub(in crate::wasm::bytecode) fn floating<R: Read + Seek>(
    wide: bool,
    ranged: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = if wide { ValType::F64 } else { ValType::F32 };
    let literal = |n: f64| {
        if wide {
            W::F64Const(n.into())
        } else {
            W::F32Const((n as f32).into())
        }
    };
    let add = || if wide { W::F64Add } else { W::F32Add };
    let sub = || if wide { W::F64Sub } else { W::F32Sub };
    let mul = || if wide { W::F64Mul } else { W::F32Mul };
    let lt = || if wide { W::F64Lt } else { W::F32Lt };
    let bound = if ranged { 2 } else { 1 };
    let value = bound + 1;
    let (name, desc, step) = if wide {
        ("nextDouble", "()D", "(D)D")
    } else {
        ("nextFloat", "()F", "(F)F")
    };
    let legacy = linker.classes.target_release() < 17;
    let split = linker.classes.builtin(class) == Some(split::OWNER_SPLIT);
    let draw = virtual_call(
        if split {
            split::OWNER_SPLIT
        } else if legacy {
            OWNER
        } else {
            GENERATOR
        },
        name,
        desc,
        linker,
    )?;
    // Pre-17 Random streams validate ranges at creation. ThreadLocalRandom
    // and SplittableRandom also expose these bounded methods directly.
    if legacy && linker.classes.builtin(class) != Some(OWNER) {
        code.extend([
            if ranged { W::LocalGet(1) } else { literal(0.0) },
            W::LocalGet(bound),
            lt(),
        ]);
        require(
            if ranged {
                RANGE_ERROR
            } else {
                "bound must be positive"
            },
            linker,
            code,
        );
    }
    let math = Builtin::Language(crate::wasm::bytecode::language::Class::Math);
    let extended = linker.classes.target_release() >= 21;
    if !legacy {
        if ranged {
            code.extend([W::LocalGet(1), W::LocalGet(bound), lt()]);
            if extended {
                code.extend([
                    literal(f64::NEG_INFINITY),
                    W::LocalGet(1),
                    lt(),
                    W::I32And,
                    W::LocalGet(bound),
                ]);
            } else {
                code.extend([W::LocalGet(bound), W::LocalGet(1), sub()]);
            }
        } else {
            code.extend([literal(0.0), W::LocalGet(bound), lt(), W::LocalGet(bound)]);
        }
        code.extend([literal(f64::INFINITY), lt(), W::I32And]);
        require(
            if ranged {
                RANGE_ERROR
            } else {
                "bound must be finite and positive"
            },
            linker,
            code,
        );
    }
    code.extend([W::LocalGet(0), W::Call(draw), W::LocalSet(value)]);
    if ranged {
        if extended {
            // A finite pair can still overflow when subtracted. Scale both
            // endpoints first and double the interpolated value instead.
            code.extend([
                W::LocalGet(bound),
                W::LocalGet(1),
                sub(),
                literal(f64::INFINITY),
                lt(),
                W::If(BlockType::Result(ty)),
            ]);
        }
        code.extend([
            W::LocalGet(value),
            W::LocalGet(bound),
            W::LocalGet(1),
            sub(),
            mul(),
            W::LocalGet(1),
            add(),
        ]);
        if extended {
            code.extend([
                W::Else,
                W::LocalGet(value),
                W::LocalGet(bound),
                literal(0.5),
                mul(),
                W::LocalGet(1),
                literal(0.5),
                mul(),
                W::LocalTee(1),
                sub(),
                mul(),
                W::LocalGet(1),
                add(),
                literal(2.0),
                mul(),
                W::End,
            ]);
        }
    } else {
        code.extend([W::LocalGet(value), W::LocalGet(bound), mul()]);
    }
    code.extend([
        W::LocalTee(value),
        W::LocalGet(bound),
        if wide { W::F64Ge } else { W::F32Ge },
        W::If(BlockType::Result(ty)),
        W::LocalGet(bound),
    ]);
    if legacy {
        code.extend([
            W::I64ReinterpretF64,
            W::I64Const(1),
            W::I64Sub,
            W::F64ReinterpretI64,
        ]);
    } else if !wide && !extended {
        // JDK 17 decrements the float bit pattern even for negative upper
        // bounds. Later releases use nextDown for both widths.
        code.extend([
            W::I32ReinterpretF32,
            W::I32Const(1),
            W::I32Sub,
            W::F32ReinterpretI32,
        ]);
    } else {
        code.push(W::Call(static_call(class, math, "nextDown", step, linker)?));
    }
    code.extend([W::Else, W::LocalGet(value), W::End]);
    Ok(vec![ty])
}
