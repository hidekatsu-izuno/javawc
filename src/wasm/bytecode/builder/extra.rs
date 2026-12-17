//! Operations shared by the mutable UTF-16 classes.
use super::*;
use crate::wasm::bytecode::documents::nonnull;

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    b: Layout,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let owner = l.classes.builtin(b.class).unwrap();
    let mut locals = vec![];
    match method {
        Method::InsertValue(desc) => {
            c.extend([W::LocalGet(0), W::LocalGet(1)]);
            c.push(W::LocalGet(2));
            if desc == "[CII" {
                c.extend([W::LocalGet(3), W::LocalGet(4)]);
            }
            c.push(W::Call(l.call(
                b.class,
                &MethodRef {
                    class: "java/lang/String".into(),
                    name: "valueOf".into(),
                    descriptor: format!("({desc})Ljava/lang/String;"),
                },
                false,
            )?));
            c.push(W::Call(virtual_call(
                owner,
                "insert",
                &format!("(ILjava/lang/String;)L{};", owner.name()),
                l,
            )?));
        }
        Method::Compare(bridge) => {
            nonnull(1, l, c);
            if bridge {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(b.class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::ClassCastException),
                ));
                c.extend([
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        owner,
                        "compareTo",
                        &format!("(L{};)I", owner.name()),
                        l,
                    )?),
                ]);
            } else {
                for i in 0..2 {
                    c.extend([
                        W::LocalGet(i),
                        W::RefCastNonNull(HeapType::Concrete(b.class)),
                        b.get(LENGTH),
                        W::LocalSet(2 + i),
                    ]);
                }
                c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
                for i in 0..2 {
                    c.extend([W::LocalGet(4), W::LocalGet(2 + i), W::I32GeU, W::BrIf(1)]);
                }
                for i in 0..2 {
                    c.extend([
                        W::LocalGet(i),
                        W::RefCastNonNull(HeapType::Concrete(b.class)),
                        b.get(VALUE),
                        b.cast_chars(),
                        W::LocalGet(4),
                        W::ArrayGetU(b.chars),
                    ]);
                }
                c.extend([
                    W::I32Sub,
                    W::LocalTee(5),
                    W::If(BlockType::Empty),
                    W::LocalGet(5),
                    W::Return,
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32Sub,
                ]);
                locals.extend([ValType::I32; 4]);
            }
        }
        Method::Resize(trim) => {
            b.receiver(c);
            c.extend([b.get(LENGTH), W::LocalSet(2)]);
            if trim {
                b.receiver(c);
                c.extend([
                    b.get(VALUE),
                    W::LocalSet(3),
                    W::LocalGet(2),
                    W::ArrayNewDefault(b.chars),
                    W::LocalSet(5),
                ]);
                b.copy(5, W::I32Const(0), 3, 2, c);
                b.store(VALUE, 5, c);
                locals.push(ValType::I32);
            } else {
                prepare_growth(b, [3, 2, 1, 4, 5], None, c);
                b.store(VALUE, 3, c);
            }
            locals.extend([ValType::I32, PAYLOAD, ValType::I32, PAYLOAD]);
        }
        Method::Reverse => {
            reverse(b, c);
            locals.extend([PAYLOAD, ValType::I32, ValType::I32, ValType::I32]);
        }
        Method::Repeat(point) => {
            repeat(b, point, owner, l, c)?;
            locals.extend([
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

fn reverse(b: Layout, c: &mut Vec<W<'static>>) {
    let (buf, left, right, tmp) = (1, 2, 3, 4);
    let a = || [W::LocalGet(buf), b.cast_chars()];
    b.receiver(c);
    c.extend([b.get(VALUE), W::LocalSet(buf)]);
    b.receiver(c);
    c.extend([b.get(LENGTH), W::I32Const(1), W::I32Sub, W::LocalSet(right)]);
    // Reverse all code units, then repair reversed surrogate pairs.
    for repair in [false, true] {
        if repair {
            b.receiver(c);
            c.extend([
                b.get(LENGTH),
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(right),
                W::I32Const(0),
                W::LocalSet(left),
            ]);
        }
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(left),
            W::LocalGet(right),
            W::I32GeS,
            W::BrIf(1),
        ]);
        let other = |c: &mut Vec<W<'static>>| {
            if repair {
                c.extend([W::LocalGet(left), W::I32Const(1), W::I32Add])
            } else {
                c.push(W::LocalGet(right))
            }
        };
        c.extend(a());
        c.extend([W::LocalGet(left), W::ArrayGetU(b.chars), W::LocalSet(tmp)]);
        if repair {
            c.extend([
                W::LocalGet(tmp),
                W::I32Const(0xfc00),
                W::I32And,
                W::I32Const(0xdc00),
                W::I32Eq,
            ]);
            c.extend(a());
            other(c);
            c.extend([
                W::ArrayGetU(b.chars),
                W::I32Const(0xfc00),
                W::I32And,
                W::I32Const(0xd800),
                W::I32Eq,
                W::I32And,
                W::If(BlockType::Empty),
            ]);
        }
        c.extend(a());
        c.push(W::LocalGet(left));
        c.extend(a());
        other(c);
        c.extend([W::ArrayGetU(b.chars), W::ArraySet(b.chars)]);
        c.extend(a());
        other(c);
        c.extend([W::LocalGet(tmp), W::ArraySet(b.chars)]);
        if repair {
            c.extend([
                W::LocalGet(left),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(left),
                W::End,
            ]);
        } else {
            c.extend([
                W::LocalGet(right),
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(right),
            ]);
        }
        c.extend([
            W::LocalGet(left),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(left),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.push(W::LocalGet(0));
}

fn repeat<R: Read + Seek>(
    b: Layout,
    point: bool,
    owner: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (offset, filled, total, buf, chunk, grown) = (3, 4, 5, 6, 7, 8);
    c.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    let int = l.call(
        b.class,
        &MethodRef {
            class: "java/lang/Integer".into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    exceptions::throw_new_with_detail(
        l.exception(Builtin::IllegalArgumentException),
        [
            W::Call(concat::word("count is negative: ", l)),
            W::LocalGet(2),
            W::Call(int),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(2),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    b.receiver(c);
    c.extend([b.get(LENGTH), W::LocalSet(offset)]);
    let (name, desc) = if point {
        ("appendCodePoint", "I")
    } else {
        ("append", "Ljava/lang/CharSequence;")
    };
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            owner,
            name,
            &format!("({desc})L{};", owner.name()),
            l,
        )?),
        W::Drop,
    ]);
    b.receiver(c);
    c.extend([
        b.get(LENGTH),
        W::LocalTee(filled),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalTee(chunk),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    c.extend([
        W::LocalGet(chunk),
        W::I32Const(i32::MAX),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalGet(2),
        W::I32DivU,
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    b.store(LENGTH, offset, c);
    exceptions::throw_new_with_message(
        l.exception(Builtin::OutOfMemoryError),
        W::Call(concat::word(
            "Required length exceeds implementation limit",
            l,
        )),
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(offset),
        W::LocalGet(chunk),
        W::LocalGet(2),
        W::I32Mul,
        W::I32Add,
        W::LocalSet(total),
    ]);
    prepare_growth(b, [buf, filled, total, chunk, grown], None, c);
    b.store(VALUE, buf, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(filled),
        W::LocalGet(total),
        W::I32GeU,
        W::BrIf(1),
        // Copy at most the already initialized prefix, capped by free space.
        W::LocalGet(filled),
        W::LocalGet(offset),
        W::I32Sub,
        W::LocalTee(chunk),
        W::LocalGet(total),
        W::LocalGet(filled),
        W::I32Sub,
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(total),
        W::LocalGet(filled),
        W::I32Sub,
        W::LocalSet(chunk),
        W::End,
    ]);
    b.copy_range(buf, W::LocalGet(filled), buf, W::LocalGet(offset), chunk, c);
    c.extend([
        W::LocalGet(filled),
        W::LocalGet(chunk),
        W::I32Add,
        W::LocalSet(filled),
        W::Br(0),
        W::End,
        W::End,
    ]);
    b.store(LENGTH, total, c);
    c.push(W::LocalGet(0));
    Ok(())
}
