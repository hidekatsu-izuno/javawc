//! XML mappings use the packaged resource index. The normal validation path
//! consumes the precompiled rules, so only an SPI reader needs stream objects.
use super::*;
use crate::wasm::bytecode::resource;

// getMappingStreams locals: 1 = snapshot, 2 = owned array, 3 = current stream.
pub(in crate::wasm::bytecode::bean_validation) fn add_xml<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let Some(spec) = l.classes.validation_xml()? else {
        return Ok(());
    };
    if spec.mappings.is_empty() {
        return Ok(());
    }
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let (buffer, init) = collections::constructor(
        class,
        Builtin::BufferedInputStream,
        "(Ljava/io/InputStream;)V",
        l,
    )?;
    let close_stream = virtual_call(Builtin::InputStream, "close", "()V", l)?;
    let add = virtual_call(J(C::Set), "add", "(Ljava/lang/Object;)Z", l)?;
    field(class, XML_STREAMS, 0, c);
    c.extend([W::LocalTee(2), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    for (index, path) in spec.mappings.iter().enumerate() {
        let index = index as i32;
        c.extend([
            W::LocalGet(2),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
            W::LocalTee(3),
            W::RefIsNull,
            W::If(EMPTY),
            W::StructNewDefault(buffer),
            W::LocalTee(3),
            W::Call(concat::word(path.trim_start_matches('/'), l)),
            W::RefNull(NULL_REF),
            W::I32Const(i32::from(resource::SYSTEM)),
            W::I32Const(0),
            W::Call(l.indexed_resources(resource::Lookup::Stream)),
            W::Call(init),
            W::LocalGet(2),
            cast(array),
            W::I32Const(index),
            W::LocalGet(3),
            W::ArraySet(array),
        ]);
        // After buildValidatorFactory the configuration exposes the same
        // closed handles, even when the provider never asked to read them.
        field(class, ACTIVE_FACTORY, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(EMPTY),
            W::LocalGet(3),
            W::Call(close_stream),
            W::End,
            W::End,
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(add),
            W::Drop,
        ]);
    }
    c.push(W::End);
    Ok(())
}

// Only close XML streams owned by this build. Programmatic streams can
// coexist in the SPI set and must remain usable by the caller.
pub(super) fn close<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    field(class, XML_STREAMS, 0, c);
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::I32Const(0),
        W::LocalSet(5),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(5),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(5),
        W::ArrayGet(array),
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(3),
        W::Call(virtual_call(Builtin::InputStream, "close", "()V", l)?),
        W::End,
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}
