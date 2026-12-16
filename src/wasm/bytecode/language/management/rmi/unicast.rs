//! Per-runtime export table keyed by guest identity. A new export always
//! receives a fresh revocable reference, even if the server is reused.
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
    substitute(0, 1, W::Return, l, c)
}

// Marshal exported receivers as their current stubs on a registry call.
// A registry accessed directly in its own VM still sees the original value.
pub(super) fn substitute<R: Read + Seek>(
    value: u32,
    tmp: u32,
    consume: W<'static>,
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
        W::LocalGet(value),
        W::Call(virtual_call(TABLE, "get", GET, l)?),
        W::LocalTee(tmp),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(
        l.classes.load_builtin(builtin(LocalRef)),
        local_ref::STUB,
        tmp,
        c,
    );
    c.extend([consume, W::End, W::End]);
    Ok(())
}

pub(super) fn fail<R: Read + Seek>(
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
                let ty = l.classes.load_builtin(builtin(LocalRef));
                c.extend([
                    W::GlobalGet(slot),
                    W::RefIsNull,
                    W::If(BlockType::Result(I32)),
                    W::I32Const(1),
                    W::Else,
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::Call(virtual_call(TABLE, "get", GET, l)?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::End,
                    W::If(BlockType::Empty),
                ]);
                fail(class, NoSuchObjectException, "object not exported", 2, l, c)?;
                c.extend([W::End, W::LocalGet(1), W::I32Eqz, W::If(BlockType::Empty)]);
                field(ty, local_ref::CALLS, 2, c);
                c.extend([
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::End,
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::Call(virtual_call(TABLE, "remove", GET, l)?),
                    W::Drop,
                ]);
                local_ref::revoke(ty, 2, c);
                c.push(W::I32Const(1));
                return Ok(vec![PAYLOAD]);
            }
            Self::Legacy => {
                nonnull(0, l, c);
                1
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
            W::GlobalGet(slot),
            W::LocalGet(0),
            W::Call(virtual_call(
                TABLE,
                "containsKey",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::If(BlockType::Empty),
        ]);
        fail(class, ExportException, "object already exported", tmp, l, c)?;
        c.push(W::End);
        let filter = matches!(self, Self::Export(3 | 5)).then_some(tmp - 1);
        let locals = local_ref::create(class, tmp, filter, matches!(self, Self::Legacy), l, c)?;
        c.extend([
            W::GlobalGet(slot),
            W::LocalGet(0),
            W::LocalGet(tmp),
            W::Call(virtual_call(TABLE, "put", PUT, l)?),
            W::Drop,
        ]);
        let remote_object = l.classes.load_builtin(builtin(RemoteObject));
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(remote_object)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(remote_object),
            W::LocalGet(tmp),
            W::StructSet {
                struct_type_index: remote_object,
                field_index: 0,
            },
            W::End,
        ]);
        match self {
            Self::Init(_) => {}
            Self::Clone => c.push(W::LocalGet(0)),
            _ => field(
                l.classes.load_builtin(builtin(LocalRef)),
                local_ref::STUB,
                tmp,
                c,
            ),
        }
        Ok(locals)
    }
}
