//! Output of compiled primitive and reference arrays.

use super::*;
use crate::wasm::bytecode::arrays::Component;

const LENGTH: u32 = 3;
const INDEX: u32 = 4;

pub(super) fn emit<R: Read + Seek>(
    stream: u32,
    array: u32,
    component: Component,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    tag(stream, 0x75, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_output_descriptor(serialization::Target::Linked(array))),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.object_output_graph(Helper::AssignHandle)),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    data(
        stream,
        0,
        "writeInt",
        INT,
        [W::LocalGet(LENGTH)],
        linker,
        code,
    )?;
    if component == Component::Primitive(b'B') {
        data(
            stream,
            0,
            "write",
            RANGE,
            [W::LocalGet(1), W::I32Const(0), W::LocalGet(LENGTH)],
            linker,
            code,
        )?;
        return Ok(vec![ValType::I32]);
    }

    let mut locals = vec![ValType::I32, ValType::I32];
    if let Component::Primitive(tag) = component
        && let Some(target) = linker.classes.loaded("java/io/ByteArrayOutputStream")
    {
        locals.extend([PAYLOAD, ValType::I32]);
        let bulk = serialization::array_block::Block {
            heap: array,
            array: 1,
            length: LENGTH,
            index: INDEX,
            scratch: 5,
            count: 6,
            tag,
        };
        let framing = linker.classes.load_builtin(BLOCK);
        field(stream, FRAME, 0, code);
        code.push(W::LocalSet(5));
        field(framing, block::TARGET, 5, code);
        bulk.guard(target, linker, code);
        bulk.transfer(true, linker, code, |linker, code| {
            data(stream, 0, "write", RANGE, bulk.range(), linker, code)
        })?;
    }

    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    let value = [
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        component.get(array),
    ];
    if let Component::Primitive(tag) = component {
        primitive(stream, tag, value, linker, code)?;
    } else {
        code.push(W::LocalGet(0));
        code.extend(value);
        code.extend([
            W::I32Const(0),
            W::Call(linker.object_output_graph(Helper::Value)),
        ]);
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(locals)
}
