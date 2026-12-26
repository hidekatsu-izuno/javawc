//! Collections.rotate uses displacement cycles or three reversals.

use super::{
    BlockType, Body, Class, LIST_SET, Linker, MethodRef, PAYLOAD, REVERSE, Read, Result, Seek,
    ValType, W, interface_call,
};

const DISTANCE: u32 = 1;
const SIZE: u32 = 2;
const SEQUENTIAL: u32 = 3;
const START: u32 = 4;
const POSITION: u32 = 5;
const MOVED: u32 = 6;
const BOUND: u32 = 7;
const DISPLACED: u32 = 8;
const ROTATE_THRESHOLD: i32 = 100;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let list = Class::List.name();
    let size = interface_call(class, list, "size", "()I", linker)?;
    let get = interface_call(class, list, "get", "(I)Ljava/lang/Object;", linker)?;
    let set = interface_call(class, list, "set", LIST_SET, linker)?;
    let sub_list = interface_call(class, list, "subList", "(II)Ljava/util/List;", linker)?;
    let reverse = linker.call(
        class,
        &MethodRef {
            class: Class::Collections.name().into(),
            name: "reverse".into(),
            descriptor: REVERSE.into(),
        },
        false,
    )?;
    let random_access = linker.classes.load(Class::RandomAccess.name())?;
    code.push(W::LocalGet(0));
    linker.type_test(random_access, &mut code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(0),
        W::Call(size),
        W::I32Const(ROTATE_THRESHOLD),
        W::I32GeS,
        W::End,
        W::LocalSet(SEQUENTIAL),
        W::LocalGet(0),
        W::Call(size),
        W::LocalTee(SIZE),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(DISTANCE),
        W::LocalGet(SIZE),
        W::I32RemS,
        W::LocalTee(DISTANCE),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(DISTANCE),
        W::LocalGet(SIZE),
        W::I32Add,
        W::LocalSet(DISTANCE),
        W::End,
        W::LocalGet(DISTANCE),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(SEQUENTIAL),
        W::If(BlockType::Empty),
        // Convert a right rotation to a split point only after reduction.
        // Negating Integer.MIN_VALUE before taking the remainder overflows.
        W::LocalGet(SIZE),
        W::LocalGet(DISTANCE),
        W::I32Sub,
        W::LocalSet(DISTANCE),
        W::LocalGet(0),
        W::I32Const(0),
        W::LocalGet(DISTANCE),
        W::Call(sub_list),
        W::Call(reverse),
        W::LocalGet(0),
        W::LocalGet(DISTANCE),
        W::LocalGet(SIZE),
        W::Call(sub_list),
        W::Call(reverse),
        W::LocalGet(0),
        W::Call(reverse),
        W::Return,
        W::End,
    ]);

    // Updated Java 17 and later wrap the index before adding the distance to avoid overflow.
    let wraps_before_add = linker.classes.target_release() >= 17;
    cycles(wraps_before_add, get, set, &mut code);
    code.push(W::End);
    Ok(Body::new(
        [ValType::I32; 6].into_iter().chain([PAYLOAD]),
        code,
    ))
}

fn cycles(modern: bool, get: u32, set: u32, code: &mut Vec<W<'static>>) {
    if modern {
        code.extend([
            W::LocalGet(SIZE),
            W::LocalGet(DISTANCE),
            W::I32Sub,
            W::LocalSet(BOUND),
        ]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(MOVED),
        W::LocalGet(SIZE),
        if modern { W::I32GeS } else { W::I32Eq },
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(START),
        W::Call(get),
        W::LocalSet(DISPLACED),
        W::LocalGet(START),
        W::LocalSet(POSITION),
        W::Loop(BlockType::Empty),
    ]);
    if !modern {
        code.extend([
            W::LocalGet(POSITION),
            W::LocalGet(DISTANCE),
            W::I32Add,
            W::LocalSet(POSITION),
        ]);
    }
    code.extend([
        W::LocalGet(POSITION),
        W::LocalGet(if modern { BOUND } else { SIZE }),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(POSITION),
        W::LocalGet(SIZE),
        W::I32Sub,
        W::LocalSet(POSITION),
        W::End,
    ]);
    if modern {
        code.extend([
            W::LocalGet(POSITION),
            W::LocalGet(DISTANCE),
            W::I32Add,
            W::LocalSet(POSITION),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(POSITION),
        W::LocalGet(DISPLACED),
        W::Call(set),
        W::LocalSet(DISPLACED),
        W::LocalGet(MOVED),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(MOVED),
        W::LocalGet(POSITION),
        W::LocalGet(START),
        W::I32Ne,
        W::BrIf(0),
        W::End,
        W::LocalGet(START),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(START),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
