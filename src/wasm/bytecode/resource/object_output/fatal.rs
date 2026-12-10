//! The top-level IOException record and its independent output handles.

use super::*;
use crate::wasm::bytecode::{Signature, Value};

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (frame, mode, failure) = (2, 3, 4);
    let block = linker.classes.load_builtin(BLOCK);
    let io = linker.classes.load_builtin(Builtin::IOException);
    let mut code = Vec::new();
    graph::clear(stream, linker, &mut code)?;
    field(stream, FRAME, 0, &mut code);
    code.push(W::LocalSet(frame));
    field(block, block::MODE, frame, &mut code);
    code.push(W::LocalSet(mode));
    drain(stream, frame, linker, &mut code)?;
    put(block, block::MODE, frame, [W::I32Const(0)], &mut code);
    change_depth(stream, 1, &mut code);
    exceptions::open_catch(&mut code);
    data(
        stream,
        0,
        "writeByte",
        INT,
        [W::I32Const(0x7b)],
        linker,
        &mut code,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::Call(linker.object_output_graph(graph::Helper::Value)),
    ]);
    graph::clear(stream, linker, &mut code)?;
    change_depth(stream, -1, &mut code);
    put(block, block::MODE, frame, [W::LocalGet(mode)], &mut code);
    code.push(W::Return);
    exceptions::close_catch(&mut code);
    code.push(W::LocalSet(failure));
    change_depth(stream, -1, &mut code);
    put(block, block::MODE, frame, [W::LocalGet(mode)], &mut code);
    code.extend([W::LocalGet(failure), W::Throw(exceptions::TAG), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(io)],
            result: None,
        },
        Body::new([PAYLOAD, ValType::I32, PAYLOAD], code),
    ))
}
