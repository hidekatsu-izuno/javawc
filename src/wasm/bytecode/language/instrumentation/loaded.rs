//! Per-deployment mirror publication for executable archive agents.
//! The immutable list captures first use, never the linker's candidate set.
use super::*;
use crate::wasm::bytecode::{Value, resource::lookup};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Registry {
    node: u32,
    head: u32,
    count: u32,
}

impl Registry {
    pub(in crate::wasm::bytecode) fn new<R: Read + Seek>(l: &mut Linker<R>) -> Result<Self> {
        let node = l.classes.load("[Ljava/lang/Object;")?;
        Ok(Self {
            node,
            head: l.builtin_global("java/lang/instrument/loadedHead", Value::Ref(node)),
            count: l.builtin_global("java/lang/instrument/loadedCount", Value::Int),
        })
    }

    pub(in crate::wasm::bytecode) fn record(self, mirror: W<'static>, code: &mut Vec<W<'static>>) {
        code.extend([
            mirror,
            W::GlobalGet(self.head),
            W::ArrayNewFixed {
                array_type_index: self.node,
                array_size: 2,
            },
            W::GlobalSet(self.head),
            W::GlobalGet(self.count),
            W::I32Const(1),
            W::I32Add,
            W::GlobalSet(self.count),
        ]);
    }
}

pub(super) fn snapshot<R: Read + Seek>(
    initiated: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Class;")?;
    if l.agent_classes.is_none() && l.classes.shared_builtin_state() && l.uses_runtime_modules() {
        // A class defined by the system loader may receive the launcher image's
        // instrumentation instance. Its snapshot must see the same mirrors.
        l.agent_classes = Some(Registry::new(l)?);
    }
    let Some(reg) = l.agent_classes else {
        // Only a launcher with a two-argument agentmain creates the implementation.
        c.push(W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        });
        return Ok(vec![]);
    };
    let node = if initiated { 2 } else { 1 };
    let (mirror, result, size, used) = (node + 1, node + 2, node + 3, node + 4);
    c.extend([
        W::GlobalGet(reg.head),
        W::LocalSet(node),
        W::GlobalGet(reg.count),
        W::LocalTee(size),
        W::ArrayNewDefault(array),
        W::LocalSet(result),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(node),
        cast(reg.node),
        W::I32Const(0),
        W::ArrayGet(reg.node),
        W::LocalSet(mirror),
        W::LocalGet(node),
        cast(reg.node),
        W::I32Const(1),
        W::ArrayGet(reg.node),
        W::LocalSet(node),
    ]);
    if initiated {
        let class = l.classes.load_builtin(Builtin::Class);
        if l.classes.target_release() >= 15 {
            c.extend([
                W::LocalGet(mirror),
                W::Call(virtual_call(Builtin::Class, "isHidden", "()Z", l)?),
                W::BrIf(0),
            ]);
        }
        // Every defining loader initiates its classes. A delegating loader
        // participates only if lookup has already recorded the same mirror.
        c.extend([
            W::LocalGet(mirror),
            W::Call(virtual_call(
                Builtin::Class,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
            W::LocalGet(1),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(1),
        ]);
        field(class, lookup::NAME, mirror, c);
        c.extend([
            W::Call(l.find_loaded_class()),
            W::LocalGet(mirror),
            W::RefEq,
            W::I32Eqz,
            W::BrIf(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(result),
        cast(array),
        W::LocalGet(used),
        W::LocalGet(mirror),
        W::ArraySet(array),
        W::LocalGet(used),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(used),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if initiated {
        c.extend([
            W::LocalGet(used),
            W::LocalGet(size),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::LocalGet(used),
            W::ArrayNewDefault(array),
            W::LocalTee(node),
            cast(array),
            W::I32Const(0),
            W::LocalGet(result),
            cast(array),
            W::I32Const(0),
            W::LocalGet(used),
            copy(array),
            W::LocalGet(node),
            W::LocalSet(result),
            W::End,
        ]);
    }
    c.push(W::LocalGet(result));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
