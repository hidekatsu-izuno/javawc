//! Class and reflection operations use the same runtime nest resolution.

use super::*;
use wasm_encoder::AbstractHeapType;

pub(in crate::wasm::bytecode) fn host<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = Vec::new();
    query(class, linker, &mut code)?;
    code.extend([W::Call(linker.import(Import::GetNestHost)), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(class)),
        },
        Body::new([], code),
    ))
}

pub(super) fn members<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    query(class, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::I32Const(i32::from(linker.classes.target_release() == 11)),
        W::Call(linker.import(Import::GetNestMembers)),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IncompatibleClassChangeError),
    ));
    code.extend([W::End, W::LocalGet(1)]);
    Ok(vec![PAYLOAD])
}

pub(in crate::wasm::bytecode) fn same<R: Read + Seek>(linker: &mut Linker<R>) -> (Signature, Body) {
    let class = linker.builtin_instance(Builtin::Class);
    let host = linker.nest_host();
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ];
    for operand in [0, 1] {
        if operand == 1 {
            nonnull(1, linker, &mut code);
        }
        code.extend(field(class, operand, CLASS_ID));
        code.extend([W::I32Const(0), W::I32LtS]);
        code.extend(field(class, operand, COMPONENT));
        code.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(host),
        W::LocalGet(1),
        W::Call(host),
        W::RefEq,
        W::End,
    ]);
    (
        Signature {
            params: vec![Value::Ref(class); 2],
            result: Some(Value::Int),
        },
        Body::new([], code),
    )
}

fn query<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::RefFunc(linker.load_verification_class()),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn register<R: Read + Seek>(
    global: u32,
    scope: u8,
    host: Option<&str>,
    members: &[String],
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let class = linker.builtin_instance(Builtin::Class);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let refs = linker.classes.load("[Ljava/lang/Object;")?;
    let structure = HeapType::Abstract {
        shared: false,
        ty: AbstractHeapType::Struct,
    };
    let mut code = vec![
        W::GlobalGet(global),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ];
    if scope == 0 {
        code.push(W::RefNull(structure));
    } else {
        let loader = linker.builtin_instance(Builtin::ClassLoader);
        code.extend([
            W::Call(linker.loader(scope)),
            W::RefCastNonNull(HeapType::Concrete(loader)),
        ]);
    }
    let mut name_array = |name: &str| {
        [
            W::Call(concat::word(name, linker)),
            W::RefCastNonNull(HeapType::Concrete(string)),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
            W::RefCastNonNull(HeapType::Concrete(chars)),
        ]
    };
    if let Some(host) = host {
        code.extend(name_array(host));
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    for member in members {
        code.extend(name_array(member));
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: refs,
            array_size: members.len() as u32,
        },
        W::Call(linker.import(Import::RegisterNest)),
    ]);
    Ok(code)
}
