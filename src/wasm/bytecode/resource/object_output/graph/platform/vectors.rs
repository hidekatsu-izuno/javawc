//! Snapshot all three serialized Vector fields under the receiver monitor.

use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, collections::vector, monitor};

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (increment, count, snapshot, caught) = (2, 3, 4, 5);
    let enter = linker.monitor(monitor::Operation::Enter);
    let exit = linker.monitor(monitor::Operation::Exit);
    let clone = linker.array_helper(ArrayHelper::Clone);

    code.extend([W::LocalGet(1), W::Call(enter), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    field(class, vector::CAPACITY_INCREMENT, 1, code);
    code.push(W::LocalSet(increment));
    field(class, vector::ELEMENT_COUNT, 1, code);
    code.push(W::LocalSet(count));
    field(class, vector::ELEMENT_DATA, 1, code);
    code.extend([W::Call(clone), W::LocalSet(snapshot), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(caught),
        W::LocalGet(1),
        W::Call(exit),
        W::LocalGet(caught),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
        W::Call(exit),
    ]);

    // Nested writeObject callbacks run outside the monitor and see the
    // original vector, while this stream writes the captured array.
    primitive(stream, b'I', [W::LocalGet(increment)], linker, code)?;
    primitive(stream, b'I', [W::LocalGet(count)], linker, code)?;
    write_member([W::LocalGet(snapshot)], linker, code);
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}
