//! The plain text handler is a byte stream wrapper, independent of charset.
use super::*;

pub(super) fn fallback<R: Read + Seek>(
    mime: u32,
    scratch: u32,
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wrapper = linker.builtin_instance(Builtin::PlainTextInputStream);
    code.extend([
        // The fast path for an embedded resource can leave mime null.
        W::Call(concat::word("text/plain", linker)),
        W::LocalGet(mime),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
        W::If(BlockType::Result(PAYLOAD)),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    // The connection already did its initial open outside this handler.
    // Custom connections can return a different stream on every call.
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(stream),
        W::Drop,
        W::LocalGet(0),
        W::Call(stream),
        W::StructNew(wrapper),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        W::Throw(TAG),
        W::End,
        W::Call(concat::word("Error reading document:\n", linker)),
        W::LocalGet(scratch),
        W::Call(virtual_call(
            Builtin::Throwable,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::End,
        W::Else,
        W::LocalGet(0),
        W::Call(stream),
        W::End,
    ]);
    Ok(())
}
