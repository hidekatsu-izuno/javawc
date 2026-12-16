//! Per-runtime exports. A local call keeps the guest receiver, so neither a
//! serialized argument stream nor a transport socket is involved.
use super::*;
use crate::wasm::bytecode::collections::{self, Class as Collection};

const TABLE: Builtin = Builtin::Collections(Collection::IdentityHashMap);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(u32),
    Export(u32),
    Unexport,
    Legacy,
    Clone,
}

fn global<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.object_constant(TABLE, "javawcLocalRmiExports").index
}

pub(super) fn return_exported<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = global(l);
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(slot),
        W::LocalGet(0),
        W::Call(virtual_call(TABLE, "get", GET, l)?),
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn fail<R: Read + Seek>(
    class: u32,
    kind: Class,
    msg: &str,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ex, init) = collections::constructor(class, builtin(kind), MESSAGE, l)?;
    c.extend([
        W::StructNewDefault(ex),
        W::LocalTee(tmp),
        W::Call(word(msg, l)),
        W::Call(init),
        W::LocalGet(tmp),
        W::Throw(exceptions::TAG),
    ]);
    Ok(())
}

impl Op {
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init(_) => PROTECTED,
            Self::Clone => PUBLIC,
            _ => PUBLIC | STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let slot = global(l);
        let tmp = match self {
            Self::Unexport => {
                registry::unexport_registry(l, c)?;
                // Local dispatch has no outstanding transport calls to drain.
                c.extend([
                    W::GlobalGet(slot),
                    W::RefIsNull,
                    W::If(BlockType::Result(I32)),
                    W::I32Const(1),
                    W::Else,
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::Call(virtual_call(TABLE, "remove", GET, l)?),
                    W::RefIsNull,
                    W::End,
                    W::If(BlockType::Empty),
                ]);
                fail(class, NoSuchObjectException, "object not exported", 2, l, c)?;
                c.extend([W::End, W::I32Const(1)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Legacy => {
                nonnull(0, l, c);
                // The deprecated one-argument overload requires a generated _Stub.
                fail(
                    class,
                    StubNotFoundException,
                    "static stub not found",
                    1,
                    l,
                    c,
                )?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Clone => {
                let (clone, _) = l.special_call(
                    class,
                    &MethodRef {
                        class: Builtin::Object.name().into(),
                        name: "clone".into(),
                        descriptor: "()Ljava/lang/Object;".into(),
                    },
                    false,
                )?;
                c.extend([W::LocalGet(0), W::Call(clone), W::LocalSet(0)]);
                1
            }
            Self::Export(n) | Self::Init(n) => {
                nonnull(0, l, c);
                if n > 1 {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(65535),
                        W::I32GtU,
                        W::If(BlockType::Empty),
                    ]);
                    documents::throw(Builtin::IllegalArgumentException, l, c);
                    c.push(W::End);
                }
                n
            }
        };
        let (map, init) = collections::constructor(class, TABLE, EMPTY, l)?;
        c.extend([
            W::GlobalGet(slot),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(map),
            W::LocalTee(tmp),
            W::Call(init),
            W::LocalGet(tmp),
            W::GlobalSet(slot),
            W::End,
            // Identity keys bypass application-defined equals and hashCode.
            W::GlobalGet(slot),
            W::LocalGet(0),
            W::LocalGet(0),
            W::Call(virtual_call(TABLE, "put", PUT, l)?),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        fail(class, ExportException, "object already exported", tmp, l, c)?;
        c.push(W::End);
        if !matches!(self, Self::Init(_)) {
            c.push(W::LocalGet(0));
        }
        Ok(vec![PAYLOAD])
    }
}
