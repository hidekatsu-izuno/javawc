//! Decode the exception graph carried by TC_EXCEPTION.

use super::*;
use crate::java::classfile::MethodRef;

pub(super) fn read<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (token, cause, message) = (1, 2, 3);
    let release = linker.classes.target_release();
    for builtin in Builtin::all()
        .filter(|&builtin| serialization::platform::descriptor(builtin, release).is_some())
    {
        linker.classes.load_builtin(builtin);
    }
    let abort = Builtin::IoException(io::Class::WriteAborted);
    let abort_class = linker.builtin_instance(abort);
    let io = linker.classes.load_builtin(Builtin::IOException);
    let constructor = linker
        .construct(
            abort_class,
            &MethodRef {
                class: abort.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;Ljava/lang/Exception;)V".into(),
            },
            abort_class,
            abort_class,
        )?
        .expect("WriteAbortedException constructor");
    let mut code = Vec::new();
    reset(stream, &mut code);
    field(stream, FRAMING, 0, &mut code);
    code.extend([
        W::Call(block_call(stream, "peekRaw", SINGLE, linker)?),
        W::LocalTee(token),
        W::I32Const(TC_OBJECT),
        W::I32Ne,
        W::LocalGet(token),
        W::I32Const(TC_REFERENCE),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    hex_error(
        "invalid type code: ",
        &[(token, 2)],
        message,
        linker,
        &mut code,
    )?;
    code.extend([
        W::End,
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(linker.object_graph(Helper::Read)),
        W::LocalSet(cause),
        W::LocalGet(cause),
    ]);
    linker.checked_cast(io, cause, &mut code);
    code.push(W::Drop);
    // OpenJDK retains the fatal record's handles until a subsequent TC_RESET.
    code.extend([
        W::StructNewDefault(abort_class),
        W::LocalTee(message),
        W::Call(concat::word("writing aborted", linker)),
        W::LocalGet(cause),
        W::Call(constructor),
        W::LocalGet(message),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream)],
            result: None,
        },
        Body::new([ValType::I32, PAYLOAD, PAYLOAD], code),
    ))
}
