//! Java 11 callback selection. Native selectors leave selectedKeys alone;
//! the Selector base implementation uses and drains that set.
use super::*;
use crate::wasm::bytecode::{exceptions, sam};

fn accept<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        Builtin::Sam(sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )
}

pub(super) fn deliver<R: Read + Seek>(
    class: u32,
    pending: u32,
    iterator: u32,
    item: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    store(class, IN_ACTION, W::I32Const(1), code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.push(W::LocalGet(pending));
    iterate(iterator, item, linker, code)?;
    // An earlier callback may have cancelled a different key.
    let key = linker.classes.load_builtin(builtin(Kind::NativeKey));
    field(key, key::INVALID, item, code);
    code.extend([
        W::BrIf(0),
        W::LocalGet(1),
        W::LocalGet(item),
        W::Call(accept(linker)?),
    ]);
    check_open(class, 0, linker, code);
    next(code);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    store(class, IN_ACTION, W::I32Const(0), code);
    code.extend([W::Throw(exceptions::TAG), W::End]);
    store(class, IN_ACTION, W::I32Const(0), code);
    Ok(())
}

pub(super) fn fallback<R: Read + Seek>(
    mode: Mode,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let selector = builtin(Kind::Selector);
    let selected = 2 + u32::from(matches!(mode, Mode::Timed));
    let count = selected + 1;
    let snapshot = selected + 2;
    let iterator = selected + 3;
    let item = selected + 4;
    if matches!(mode, Mode::Timed) {
        code.extend([W::LocalGet(2), W::I64Const(0), W::I64LtS]);
        fail_if(Builtin::IllegalArgumentException, linker, code);
    }
    let clear = set_method("clear", "()V", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(selector, "selectedKeys", SET_RESULT, linker)?),
        W::LocalTee(selected),
        W::Call(clear),
        W::LocalGet(0),
    ]);
    if matches!(mode, Mode::Now) {
        code.push(W::Call(virtual_call(selector, "selectNow", "()I", linker)?));
    } else {
        code.push(if matches!(mode, Mode::Timed) {
            W::LocalGet(2)
        } else {
            W::I64Const(0)
        });
        code.push(W::Call(virtual_call(selector, "select", "(J)I", linker)?));
    }
    code.push(W::LocalSet(count));
    let owner = linker.classes.load_builtin(selector);
    new_set(owner, snapshot, linker, code)?;
    code.push(W::LocalGet(selected));
    iterate(iterator, item, linker, code)?;
    code.extend([
        W::LocalGet(snapshot),
        W::LocalGet(item),
        W::Call(set_method("add", ELEMENT_OP, linker)?),
        W::Drop,
    ]);
    next(code);
    code.extend([W::LocalGet(selected), W::Call(clear), W::LocalGet(snapshot)]);
    iterate(iterator, item, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(item),
        W::Call(accept(linker)?),
        W::LocalGet(0),
        W::Call(virtual_call(selector, "isOpen", "()Z", linker)?),
        W::I32Eqz,
    ]);
    fail_if(builtin(Kind::ClosedSelector), linker, code);
    next(code);
    code.push(W::LocalGet(count));
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD])
}
