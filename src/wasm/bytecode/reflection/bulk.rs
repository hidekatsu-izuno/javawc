//! AccessibleObject.setAccessible checks the entire array before granting
//! access. Use a private snapshot so callers cannot replace checked members.
use super::*;
use crate::wasm::bytecode::arrays::Helper;

pub(in crate::wasm::bytecode) const DESCRIPTOR: &str = "([Ljava/lang/reflect/AccessibleObject;Z)V";

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    linker: &mut Linker<R>,
    check: u32,
) -> Result<(Signature, Body)> {
    let array = linker
        .classes
        .load("[Ljava/lang/reflect/AccessibleObject;")?;
    // The argument may be a covariant Field[], Method[] or Constructor[].
    // Load through the shared Wasm reference-array supertype.
    let refs = linker.classes.reference_array().unwrap();
    let member = linker.classes.load_builtin(Builtin::AccessibleObject);
    let null = linker.exception(Builtin::NullPointerException);
    let mut code = vec![W::LocalGet(0)];
    exceptions::check_nonnull(&mut code, 0, null);
    code.push(W::Drop);
    for validate in [true, false] {
        if validate {
            code.extend([
                W::LocalGet(1),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Call(linker.array_helper(Helper::Clone)),
                W::LocalSet(0),
            ]);
        }
        code.extend([
            W::I32Const(0),
            W::LocalSet(2),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(0),
            W::RefCastNonNull(ARRAY_HEAP),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(refs)),
            W::LocalGet(2),
            W::ArrayGet(refs),
        ]);
        if validate {
            code.extend([W::I32Const(1), W::Call(check)]);
        } else {
            exceptions::check_nonnull(&mut code, 3, null);
            code.extend([
                W::RefCastNonNull(HeapType::Concrete(member)),
                W::LocalGet(1),
                W::StructSet {
                    struct_type_index: member,
                    field_index: ACCESSIBLE,
                },
            ]);
        }
        code.extend([
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(2),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if validate {
            code.push(W::End);
        }
    }
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(array), Value::Int],
            result: None,
        },
        Body::new([ValType::I32, PAYLOAD], code),
    ))
}
