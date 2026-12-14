//! Proxy classes defined after linking lack an entry in the class-id dispatch.
use super::*;
use crate::wasm::{bytecode::resource::class_type::CLASS_KIND, dynamic_class::PROXY_CLASS_KIND};

pub(super) fn test(mirror: u32, local: u32, code: &mut Vec<W<'static>>) {
    // Same class metadata flag as Proxy.isProxyClass, not an instanceof test.
    field(mirror, CLASS_KIND, local, code);
    code.extend([W::I32Const(PROXY_CLASS_KIND), W::I32And]);
}

pub(super) fn object<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let proxy = linker.classes.load_builtin(Builtin::Proxy);
    let mut signature = value_signature(stream);
    signature
        .params
        .push(Value::Ref(linker.classes.load_builtin(Builtin::Class)));
    let mut code = Vec::new();
    tag(stream, TC_OBJECT, linker, &mut code)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(3),
        W::Call(linker.object_output_graph(Helper::RuntimeProxyDescriptor)),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.object_output_graph(Helper::AssignHandle)),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(linker.object_output_fields(proxy)),
        W::End,
    ]);
    Ok((signature, Body::new([], code)))
}

pub(super) fn descriptor<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let mirror = linker.classes.load_builtin(Builtin::Class);
    let proxy = linker.classes.load_builtin(Builtin::Proxy);
    let interfaces = virtual_call(
        Builtin::Class,
        "getInterfaces",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    linker.classes.load("[Ljava/lang/Class;")?;
    let array = linker
        .classes
        .reference_array()
        .expect("class array storage");
    let (metadata, handle, classes, index, frame) = (2, 3, 4, 5, 6);
    // The Class object can itself be serialized inside annotateProxyClass,
    // so the descriptor must have a distinct, canonical handle key.
    let mut code = vec![
        W::LocalGet(1),
        W::I32Const(1),
        W::Call(linker.serialization_lookup()),
        W::LocalSet(metadata),
    ];
    try_reference(stream, metadata, handle, linker, &mut code)?;
    tag(stream, TC_PROXYCLASSDESC, linker, &mut code)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(metadata),
        W::I32Const(0),
        W::Call(linker.object_output_graph(Helper::AssignHandle)),
        W::LocalGet(1),
        W::Call(interfaces),
        W::LocalSet(classes),
    ]);
    data(
        stream,
        0,
        "writeInt",
        INT,
        [W::LocalGet(classes), cast(array), W::ArrayLen],
        linker,
        &mut code,
    )?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(classes),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    data(
        stream,
        0,
        "writeUTF",
        TEXT,
        [
            W::LocalGet(classes),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::Call(name),
        ],
        linker,
        &mut code,
    )?;
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    finish_descriptor(
        stream,
        W::LocalGet(1),
        frame,
        "annotateProxyClass",
        Some(proxy),
        linker,
        &mut code,
    )?;
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(mirror)],
            result: None,
        },
        Body::new(
            [PAYLOAD, ValType::I32, PAYLOAD, ValType::I32, PAYLOAD],
            code,
        ),
    ))
}
