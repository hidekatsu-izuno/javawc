//! Stateless callback objects create fresh mutable state for each traversal.
use super::*;

const VALUE: u32 = 0;
const AT: u32 = 1;
const FULL: u32 = 2;

pub(super) fn factory<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let local = if matches!(kind, GatherFold | GatherScan) {
        let name = if kind == GatherFold {
            "folder"
        } else {
            "scanner"
        };
        for (i, param) in ["initial", name].into_iter().enumerate() {
            c.extend([W::LocalGet(i as u32), W::RefIsNull, W::If(BlockType::Empty)]);
            let message = W::Call(concat::word(&format!("'{param}' must not be null"), l));
            exceptions::throw_new_with_message(
                l.exception(Builtin::NullPointerException),
                message,
                c,
            );
            c.push(W::End);
        }
        c.extend([W::LocalGet(0), W::LocalGet(1)]);
        2
    } else {
        c.extend([
            W::LocalGet(0),
            W::I32Const(1),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        let message = W::Call(concat::word("'windowSize' must be greater than zero", l));
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            message,
            c,
        );
        c.extend([W::End, W::LocalGet(0)]);
        1
    };
    let default = l.stream_helper(Helper::GatherSingleton(GatherDefault));
    c.extend([
        W::StructNew(instance(kind, l)),
        W::LocalTee(local),
        W::LocalGet(local),
        W::Call(default),
        if kind == GatherScan {
            W::Call(default)
        } else {
            W::LocalGet(local)
        },
        W::StructNew(instance(GathererImpl, l)),
    ]);
    vec![PAYLOAD]
}

pub(super) fn init<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend(field(instance(kind, l), 0, 0));
    if matches!(kind, GatherFold | GatherScan) {
        c.push(W::Call(call(SUPPLIER, "get", OBJECT, l)?));
    } else {
        c.push(W::ArrayNewDefault(references(l)?));
    }
    c.extend([
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(instance(GatherState, l)),
    ]);
    Ok(())
}

fn push<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(call(
        Downstream.name(),
        "push",
        "(Ljava/lang/Object;)Z",
        l,
    )?))
}

pub(super) fn step<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let state = instance(GatherState, l);
    let callback = instance(kind, l);
    if matches!(kind, GatherFold | GatherScan) {
        c.extend([W::LocalGet(1), cast(state)]);
        c.extend(field(callback, 0, 1));
        c.extend(field(state, 1, VALUE));
        c.extend([
            W::LocalGet(2),
            W::Call(call(BI_FUNCTION, "apply", APPLY, l)?),
            set(state, VALUE),
        ]);
        if kind == GatherScan {
            c.push(W::LocalGet(3));
            c.extend(field(state, 1, VALUE));
            c.push(push(l)?);
        } else {
            c.push(W::I32Const(1));
        }
        return Ok(vec![]);
    }
    let array = references(l)?;
    const OLD: u32 = 4;
    const NEXT: u32 = 5;
    c.extend(field(state, 1, VALUE));
    c.extend([W::LocalTee(OLD), cast(array)]);
    c.extend(field(state, 1, AT));
    c.extend([
        W::LocalGet(2),
        W::ArraySet(array),
        W::LocalGet(1),
        cast(state),
    ]);
    c.extend(field(state, 1, AT));
    c.extend([W::I32Const(1), W::I32Add, set(state, AT)]);
    c.extend(field(state, 1, AT));
    c.extend(field(callback, 0, 0));
    c.extend([
        W::I32LtU,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    // Publish the old array as an immutable list. Sliding windows carry
    // every element except the first into a fresh array.
    c.extend(field(callback, 0, 0));
    c.extend([W::ArrayNewDefault(array), W::LocalSet(NEXT)]);
    if kind == GatherSliding {
        c.extend([W::LocalGet(1), cast(state)]);
        c.extend(field(callback, 0, 0));
        c.extend([W::I32Const(1), W::I32Sub, set(state, AT)]);
        c.extend([
            W::LocalGet(NEXT),
            cast(array),
            W::I32Const(0),
            W::LocalGet(OLD),
            cast(array),
            W::I32Const(1),
        ]);
        c.extend(field(state, 1, AT));
        c.push(copy(array));
        c.extend(write(state, 1, FULL, W::I32Const(1)));
    } else {
        c.extend(write(state, 1, AT, W::I32Const(0)));
    }
    c.extend(write(state, 1, VALUE, W::LocalGet(NEXT)));
    c.push(W::LocalGet(3));
    collections::stream_list(l, c, OLD)?;
    c.push(push(l)?);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn copy(array: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    }
}

pub(super) fn finish<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let state = instance(GatherState, l);
    if kind == GatherScan {
        return Ok(vec![]);
    }
    if kind == GatherFold {
        c.push(W::LocalGet(2));
        c.extend(field(state, 1, VALUE));
        c.extend([push(l)?, W::Drop]);
        return Ok(vec![]);
    }
    // A short sliding window is only emitted if no full one was pushed.
    c.extend(field(state, 1, AT));
    c.push(W::I32Eqz);
    c.extend(field(state, 1, FULL));
    c.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::Call(call(Downstream.name(), "isRejecting", "()Z", l)?),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    let array = references(l)?;
    c.extend(field(state, 1, AT));
    c.extend([
        W::ArrayNewDefault(array),
        W::LocalTee(3),
        cast(array),
        W::I32Const(0),
    ]);
    c.extend(field(state, 1, VALUE));
    c.extend([cast(array), W::I32Const(0)]);
    c.extend(field(state, 1, AT));
    c.push(copy(array));
    c.extend(write(state, 1, AT, W::I32Const(0)));
    c.extend(write(state, 1, VALUE, W::RefNull(NULL_REF)));
    c.push(W::LocalGet(2));
    collections::stream_list(l, c, 3)?;
    c.extend([push(l)?, W::Drop]);
    Ok(vec![PAYLOAD])
}
