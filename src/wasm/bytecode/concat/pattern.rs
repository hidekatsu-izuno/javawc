//! Recipes supplied by CONSTANT_Dynamic are known only at first invocation.
use super::*;

// Both passes visit UTF-16 units, including unpaired surrogates.
fn scan(pattern: u32, index: u32, unit: u32, chars: u32, code: &mut Vec<W<'static>>) {
    let heap = HeapType::Concrete(chars);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(pattern),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(pattern),
        W::RefCastNonNull(heap),
        W::LocalGet(index),
        W::ArrayGetU(chars),
        W::LocalSet(unit),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
}

pub(in super::super) fn validate<R: Read + Seek>(
    recipe: u32,
    first: u32,
    params: usize,
    constants: usize,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 5]> {
    let chars = linker.classes.load("[C")?;
    let (pattern, index, unit, args, values) = (first, first + 1, first + 2, first + 3, first + 4);
    code.push(W::LocalGet(recipe));
    code.extend(standard::backing(linker.runtime_string(), chars));
    code.push(W::LocalSet(pattern));
    scan(pattern, index, unit, chars, code);
    for (marker, count) in [(1, args), (2, values)] {
        code.extend([
            W::LocalGet(count),
            W::LocalGet(unit),
            W::I32Const(marker),
            W::I32Eq,
            W::I32Add,
            W::LocalSet(count),
        ]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(args),
        W::I32Const(params as i32),
        W::I32Ne,
        W::LocalGet(values),
        W::I32Const(constants as i32),
        W::I32Ne,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::StringConcatException),
    ));
    code.push(W::End);
    Ok([
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn compile<R: Read + Seek>(
    arguments: Vec<Argument>,
    constants: usize,
    resolve: u32,
    string: u32,
    linker: &mut Linker<R>,
) -> Result<Body> {
    let chars = linker.classes.load("[C")?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let arrays = linker.classes.load("[[C")?;
    let heap = HeapType::Concrete(chars);
    let params = arguments.len() as u32;
    let count = params + constants as u32;
    let cached = params;
    let pattern = cached + 1;
    let pieces = pattern + 1;
    let length = pieces + 1;
    let result = length + 1;
    let index = result + 1;
    let unit = index + 1;
    let arg = unit + 1;
    let value = arg + 1;
    let offset = value + 1;
    let piece = offset + 1;
    let locals = [
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    let mut code = vec![
        W::Call(resolve),
        W::LocalTee(cached),
        W::RefCastNonNull(HeapType::Concrete(strings)),
        W::I32Const(0),
        W::ArrayGet(strings),
    ];
    code.extend(standard::backing(string, chars));
    // Each placeholder consumes one unit and contributes its rendered length.
    code.extend([
        W::LocalTee(pattern),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::I32Const(count as i32),
        W::I32Sub,
        W::I64ExtendI32U,
        W::LocalSet(length),
    ]);
    for (i, kind) in arguments.into_iter().enumerate() {
        argument_chars(kind, i as u32, string, chars, linker, &mut code)?;
    }
    for i in 1..=constants {
        code.extend([
            W::LocalGet(cached),
            W::RefCastNonNull(HeapType::Concrete(strings)),
            W::I32Const(i as i32),
            W::ArrayGet(strings),
            W::LocalSet(piece),
        ]);
        argument_chars(Argument::String, piece, string, chars, linker, &mut code)?;
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: arrays,
            array_size: count,
        },
        W::LocalSet(pieces),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::I32Const(count as i32),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(pieces),
        W::RefCastNonNull(HeapType::Concrete(arrays)),
        W::LocalGet(index),
        W::ArrayGet(arrays),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::I64ExtendI32U,
        W::LocalGet(length),
        W::I64Add,
        W::LocalSet(length),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(1),
        W::End,
        W::End,
        W::LocalGet(length),
        W::I64Const(i64::from(i32::MAX)),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::OutOfMemoryError),
    ));
    code.extend([
        W::End,
        W::LocalGet(length),
        W::I32WrapI64,
        W::ArrayNewDefault(chars),
        W::LocalSet(result),
        W::I32Const(0),
        W::LocalSet(index),
        W::I32Const(params as i32),
        W::LocalSet(value),
    ]);
    scan(pattern, index, unit, chars, &mut code);
    for (marker, cursor) in [(1, arg), (2, value)] {
        code.extend([
            W::LocalGet(unit),
            W::I32Const(marker),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::RefCastNonNull(heap),
            W::LocalGet(offset),
            W::LocalGet(pieces),
            W::RefCastNonNull(HeapType::Concrete(arrays)),
            W::LocalGet(cursor),
            W::ArrayGet(arrays),
            W::LocalTee(piece),
            W::RefCastNonNull(heap),
            W::I32Const(0),
            W::LocalGet(piece),
            W::RefCastNonNull(heap),
            W::ArrayLen,
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
            W::LocalGet(offset),
            W::LocalGet(piece),
            W::RefCastNonNull(heap),
            W::ArrayLen,
            W::I32Add,
            W::LocalSet(offset),
            W::LocalGet(cursor),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(cursor),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(result),
        W::RefCastNonNull(heap),
        W::LocalGet(offset),
        W::LocalGet(unit),
        W::ArraySet(chars),
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(offset),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(result),
        W::StructNew(string),
        W::End,
    ]);
    Ok(Body::new(locals, code))
}
