//! Structural equality, hashing and display for immutable struct and union layouts.
use super::*;
use crate::wasm::bytecode::{collections, concat::word, formatter::new_builder};
use wasm_encoder::HeapType;

const ALIGNMENT: u32 = 0;
const SIZE: u32 = 1;
const NAME: u32 = 2;
const MEMBERS: u32 = 3;
const NATURAL_ALIGNMENT: u32 = 4;
const LIST: Builtin = Builtin::Collections(collections::Class::List);

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    owner: Class,
    method: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = l.classes.load_builtin(Builtin::Foreign(owner));
    match method {
        "equals" => {
            let equal = static_call(
                class,
                Builtin::Objects,
                "equals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?;
            // The two group kinds have distinct final concrete types.
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(ty)),
                W::I32Eqz,
            ]);
            return_false_if(c);
            for index in [SIZE, ALIGNMENT] {
                field(ty, index, 0, c);
                field(ty, index, 1, c);
                c.push(W::I64Ne);
                return_false_if(c);
            }
            field(ty, NAME, 0, c);
            field(ty, NAME, 1, c);
            c.extend([W::Call(equal), W::I32Eqz]);
            return_false_if(c);
            // List.equals preserves order and invokes each layout's own equals.
            field(ty, MEMBERS, 0, c);
            field(ty, MEMBERS, 1, c);
            c.push(W::Call(equal));
        }
        "hashCode" => {
            let hash = static_call(
                class,
                Builtin::Objects,
                "hashCode",
                "(Ljava/lang/Object;)I",
                l,
            )?;
            let identity = static_call(
                class,
                Builtin::System,
                "identityHashCode",
                "(Ljava/lang/Object;)I",
                l,
            )?;
            // Objects.hash(Objects.hash(name, size, alignment), kind, members).
            c.push(W::I32Const(31));
            field(ty, NAME, 0, c);
            c.extend([W::Call(hash), W::I32Add]);
            for index in [SIZE, ALIGNMENT] {
                c.extend([W::I32Const(31), W::I32Mul]);
                field(ty, index, 0, c);
                field(ty, index, 0, c);
                c.extend([
                    W::I64Const(32),
                    W::I64ShrU,
                    W::I64Xor,
                    W::I32WrapI64,
                    W::I32Add,
                ]);
            }
            // OpenJDK uses the identity hash of a private enum singleton.
            // Each kind's class mirror provides a stable identity per runtime.
            c.extend([
                W::I32Const(31),
                W::I32Add,
                W::I32Const(31),
                W::I32Mul,
                W::Call(l.class_mirror(ty).1),
                W::Call(identity),
                W::I32Add,
                W::I32Const(31),
                W::I32Mul,
            ]);
            field(ty, MEMBERS, 0, c);
            c.extend([W::Call(hash), W::I32Add]);
        }
        "toString" => return text(class, ty, owner == UnionImpl, l, c),
        _ => unreachable!("unknown group layout method"),
    }
    Ok(vec![])
}

fn return_false_if(c: &mut Vec<W<'static>>) {
    c.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

fn text<R: Read + Seek>(
    class: u32,
    ty: u32,
    union: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const LIST_LOCAL: u32 = 2;
    const COUNT: u32 = 3;
    const INDEX: u32 = 4;

    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    let append_number = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(J)Ljava/lang/StringBuilder;",
        l,
    )?;
    let string = "()Ljava/lang/String;";
    let member_text = virtual_call(Builtin::Foreign(Layout), "toString", string, l)?;
    let finish = virtual_call(Builtin::StringBuilder, "toString", string, l)?;
    let size = virtual_call(LIST, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;

    new_builder(class, BUILDER, l, c)?;
    c.push(W::Drop);
    field(ty, ALIGNMENT, 0, c);
    field(ty, NATURAL_ALIGNMENT, 0, c);
    c.extend([W::I64Ne, W::If(BlockType::Empty), W::LocalGet(BUILDER)]);
    field(ty, ALIGNMENT, 0, c);
    c.extend([
        W::Call(append_number),
        W::Call(word("%", l)),
        W::Call(append),
        W::Drop,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(word("[", l)),
        W::Call(append),
        W::Drop,
    ]);
    field(ty, MEMBERS, 0, c);
    c.extend([
        W::LocalTee(LIST_LOCAL),
        W::Call(size),
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::BrIf(1),
    ]);
    if union {
        c.extend([
            W::LocalGet(INDEX),
            W::If(BlockType::Empty),
            W::LocalGet(BUILDER),
            W::Call(word("|", l)),
            W::Call(append),
            W::Drop,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(BUILDER),
        W::LocalGet(LIST_LOCAL),
        W::LocalGet(INDEX),
        W::Call(get),
        W::Call(member_text),
        W::Call(append),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(word("]", l)),
        W::Call(append),
        W::Drop,
    ]);
    field(ty, NAME, 0, c);
    c.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BUILDER),
        W::Call(word("(", l)),
        W::Call(append),
    ]);
    field(ty, NAME, 0, c);
    c.extend([
        W::Call(append),
        W::Call(word(")", l)),
        W::Call(append),
        W::Drop,
        W::End,
        W::LocalGet(BUILDER),
        W::Call(finish),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
