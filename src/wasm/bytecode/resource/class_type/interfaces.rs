//! Direct interface mirrors of classes defined through a Java class loader.

use super::*;
use crate::wasm::{bytecode::reflection::generic::Query, dynamic_class};

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const ID: u32 = 1;
    const LOADER: u32 = 2;
    const NAMES: u32 = 3;
    const OUTPUT: u32 = 4;
    const NAME: u32 = 5;
    const RESOLVED: u32 = 6;
    const LENGTH: u32 = 7;
    const INDEX: u32 = 8;
    let class = linker.builtin_instance(Builtin::Class);
    let refs = linker.classes.load("[Ljava/lang/Object;")?;
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let mut code = Vec::new();
    if linker.classes.shared_builtin_state() {
        code.extend(field(class, 0, CLASS_KIND));
        code.extend([
            W::I32Const(dynamic_class::PROXY_CLASS_KIND),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::I32Const(0),
            W::ArrayNewDefault(classes),
            W::Call(linker.import(Import::ReadProxyInterfaces)),
            W::Return,
            W::End,
        ]);
    }
    code.extend(field(class, 0, CLASS_ID));
    code.extend([
        W::LocalTee(ID),
        W::I32Const(dynamic_class::CLASS_ID_BASE),
        W::I32LtS,
        W::LocalGet(ID),
        W::I32Const(i32::MAX),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(ID),
        W::Call(linker.generic_query(Query::RawInterfaces)),
        W::Return,
        W::End,
    ]);
    code.extend(field(class, 0, DEFINING_LOADER));
    code.extend([
        W::LocalSet(LOADER),
        W::LocalGet(ID),
        W::I32Const(0),
        W::ArrayNewDefault(refs),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::ReadDefinedInterfaces)),
        W::LocalTee(NAMES),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(classes),
        W::LocalSet(OUTPUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NAMES),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::LocalGet(INDEX),
        W::ArrayGet(refs),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(NAME),
    ]);
    load_named(NAME, LOADER, RESOLVED, linker, &mut code)?;
    code.extend([
        W::LocalGet(OUTPUT),
        W::RefCastNonNull(HeapType::Concrete(classes)),
        W::LocalGet(INDEX),
        W::LocalGet(RESOLVED),
        W::ArraySet(classes),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUTPUT),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(classes)),
        },
        Body::new(
            [ValType::I32]
                .into_iter()
                .chain([PAYLOAD; 5])
                .chain([ValType::I32; 2]),
            code,
        ),
    ))
}
