//! Unsafe entry points backed by shared thread, NIO and OS services.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, management},
    bytecode::{concurrent, instant::static_call, nio},
};

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    let mut locals = vec![];
    let mut park_call = |method: &str, desc: &str| {
        let caller = l.classes.load_builtin(Builtin::Unsupported(Unsafe));
        static_call(
            caller,
            Builtin::Concurrent(concurrent::Class::LockSupport),
            method,
            desc,
            l,
        )
        .map(W::Call)
    };
    match name {
        "park" => c.extend([
            W::LocalGet(1),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            park_call("parkUntil", "(J)V")?,
            W::Else,
            W::LocalGet(2),
            W::I64Eqz,
            W::If(BlockType::Empty),
            park_call("park", "()V")?,
            W::Else,
            W::LocalGet(2),
            park_call("parkNanos", "(J)V")?,
            W::End,
            W::End,
        ]),
        "unpark" => {
            let call = park_call("unpark", "(Ljava/lang/Thread;)V")?;
            let thread = l.classes.load_builtin(Builtin::Thread);
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(thread)),
                W::If(BlockType::Empty),
                W::LocalGet(1),
                call,
                W::End,
            ]);
        }
        "invokeCleaner" => nio::clean_direct(l, &mut c)?,
        "getLoadAverage" => {
            let doubles = l.classes.load("[D")?;
            locals.push(ValType::F64);
            c.extend([
                W::LocalGet(2),
                W::I32Const(3),
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::ArrayIndexOutOfBoundsException, l, &mut c);
            c.push(W::End);
            nonnull(1, l, &mut c);
            c.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                cast(doubles),
                W::ArrayLen,
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::ArrayIndexOutOfBoundsException, l, &mut c);
            c.push(W::End);
            for (i, metric) in [
                management::LOAD_AVERAGE,
                management::LOAD_AVERAGE_FIVE,
                management::LOAD_AVERAGE_FIFTEEN,
            ]
            .into_iter()
            .enumerate()
            {
                let index = i as i32;
                c.extend([
                    W::LocalGet(2),
                    W::I32Const(index),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::I32Const(metric),
                    W::Call(l.import(Import::OperatingSystemLoad)),
                    W::LocalTee(3),
                    W::F64Const(0.0.into()),
                    W::F64Lt,
                    W::If(BlockType::Empty),
                    W::I32Const(if index == 0 { -1 } else { index }),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    cast(doubles),
                    W::I32Const(index),
                    W::LocalGet(3),
                    W::ArraySet(doubles),
                    W::End,
                ]);
            }
            c.push(W::LocalGet(2));
        }
        _ => unreachable!(),
    }
    c.push(W::End);
    Ok(Body::new(locals, c))
}
