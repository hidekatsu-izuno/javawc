use super::*;
use crate::wasm::bytecode::collections;

pub(super) fn emit<R: Read + Seek>(
    operation: i32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if operation == 0 {
        write(class, 0, 0, W::Call(l.import(Import::SaxNamespaceNew)), c);
        return Ok(vec![]);
    }
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    let arg = matches!(
        operation,
        op::DECLARE | op::URI | op::PREFIX | op::ELEMENT | op::FILTERED
    );
    if arg {
        nonnull(1, l, c);
    }
    if operation == op::DECLARE {
        nonnull(2, l, c);
    }
    field(class, 0, 0, c);
    c.push(W::RefAsNonNull);
    match operation {
        op::ELEMENT => c.extend([
            W::I32Const(op::ATTRIBUTE),
            W::I32Const(op::ELEMENT),
            W::LocalGet(3),
            W::Select,
        ]),
        op::ENABLE => c.extend([
            W::I32Const(op::ENABLE),
            W::I32Const(op::DISABLE),
            W::LocalGet(1),
            W::Select,
        ]),
        _ => c.push(W::I32Const(operation)),
    }
    if arg {
        c.extend(standard::text(1, string, chars));
    } else {
        c.push(W::RefNull(HeapType::Concrete(chars)));
    }
    if operation <= op::ENABLED {
        if operation == op::DECLARE {
            c.extend(standard::text(2, string, chars));
        } else {
            c.push(W::RefNull(HeapType::Concrete(chars)));
        }
        c.push(W::Call(l.import(Import::SaxNamespaceEdit)));
        match operation {
            op::ENABLE | op::POP => {
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(
                    if operation == op::POP {
                        Builtin::EmptyStackException
                    } else {
                        Builtin::IllegalStateException
                    },
                    l,
                    c,
                );
                c.push(W::End);
            }
            op::PUSH => c.push(W::Drop),
            _ => {}
        }
        return Ok(vec![]);
    }
    l.classes.load("[Ljava/lang/Object;")?;
    let a = l.classes.reference_array().unwrap();
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::StructNew(string),
        W::I32Const(0),
        W::ArrayNewDefault(a),
        W::Call(l.import(Import::SaxNamespaceQuery)),
    ]);
    if matches!(operation, op::PREFIXES | op::DECLARED | op::FILTERED) {
        collections::enumerate(1, l, c);
        return Ok(vec![]);
    }
    let out = if operation == op::ELEMENT { 4 } else { 2 };
    c.extend([
        W::LocalTee(out),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NO_REF,
        W::Return,
        W::End,
    ]);
    let intern = virtual_call(Builtin::String, "intern", STRING, l)?;
    if operation == op::ELEMENT {
        nonnull(2, l, c);
        for i in 0..3 {
            c.extend([
                W::LocalGet(2),
                cast(a),
                W::ArrayLen,
                W::I32Const(i),
                W::I32LeU,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
            c.push(W::End);
            c.extend([
                W::LocalGet(2),
                cast(a),
                W::I32Const(i),
                W::LocalGet(out),
                cast(a),
                W::I32Const(i),
                W::ArrayGet(a),
                W::Call(intern),
                W::ArraySet(a),
            ]);
        }
        c.push(W::LocalGet(2));
    } else {
        c.extend([
            W::LocalGet(out),
            cast(a),
            W::I32Const(0),
            W::ArrayGet(a),
            W::Call(intern),
        ]);
    }
    Ok(vec![PAYLOAD])
}
