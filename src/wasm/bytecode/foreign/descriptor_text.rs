//! Object methods for Java 25 foreign function descriptors.
use super::*;
use crate::wasm::bytecode::{collections, concat::word, formatter::new_builder};
use wasm_encoder::HeapType;

const RETURN: u32 = 0;
const ARGUMENTS: u32 = 1;
const LIST: Builtin = Builtin::Collections(collections::Class::List);

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = l.classes.load_builtin(Builtin::Foreign(DescriptorImpl));
    match method {
        "equals" => {
            let equals = static_call(
                class,
                Builtin::Objects,
                "equals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?;
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(ty)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(ty, RETURN, 0, c);
            field(ty, RETURN, 1, c);
            c.extend([
                W::Call(equals),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(ty, ARGUMENTS, 0, c);
            field(ty, ARGUMENTS, 1, c);
            c.push(W::Call(equals));
        }
        "hashCode" => {
            // Objects.hash(argumentLayouts, returnLayout) with zero for void.
            let hash = static_call(
                class,
                Builtin::Objects,
                "hashCode",
                "(Ljava/lang/Object;)I",
                l,
            )?;
            field(ty, ARGUMENTS, 0, c);
            c.extend([
                W::Call(hash),
                W::I32Const(31),
                W::I32Add,
                W::I32Const(31),
                W::I32Mul,
            ]);
            field(ty, RETURN, 0, c);
            c.extend([W::Call(hash), W::I32Add]);
        }
        "toString" => return text(class, ty, l, c),
        _ => unreachable!("unknown function descriptor method"),
    }
    Ok(vec![])
}

fn text<R: Read + Seek>(
    class: u32,
    ty: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const ARGS: u32 = 2;
    const COUNT: u32 = 3;
    const INDEX: u32 = 4;

    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    let string = "()Ljava/lang/String;";
    let render = virtual_call(Builtin::Foreign(Layout), "toString", string, l)?;
    let finish = virtual_call(Builtin::StringBuilder, "toString", string, l)?;
    let size = virtual_call(LIST, "size", "()I", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;

    new_builder(class, BUILDER, l, c)?;
    c.extend([W::Call(word("(", l)), W::Call(append), W::Drop]);
    field(ty, ARGUMENTS, 0, c);
    c.extend([
        W::LocalTee(ARGS),
        W::Call(size),
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(BUILDER),
        W::LocalGet(ARGS),
        W::LocalGet(INDEX),
        W::Call(get),
        W::Call(render),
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
        W::Call(word(")", l)),
        W::Call(append),
    ]);
    field(ty, RETURN, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("v", l)),
        W::Else,
    ]);
    field(ty, RETURN, 0, c);
    c.extend([W::Call(render), W::End, W::Call(append), W::Call(finish)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
