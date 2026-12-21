//! SeBootstrap.Instance.stopOnShutdown registers a thread with the ordinary
//! Java runtime hook list. The completion callback can run after stop returns.
use super::*;
use crate::wasm::bytecode::{
    collections::constructor,
    documents::{field, virtual_call},
    instant::static_call,
};
use W::*;
pub(super) const HOOK: &str = "javawc/internal/RestShutdownHook";
pub(super) const INSTANCE: &str = "jakarta/ws/rs/SeBootstrap$Instance";

pub(super) fn register(api: &mut Vec<Interface>) {
    api.push(Interface {
        owner: HOOK,
        parents: vec!["java/lang/Runnable"],
        access: 0x10,
        signature: None,
        methods: vec![Entry {
            name: "run",
            descriptor: "()V",
            access: 1,
            exceptions: vec![],
            signature: None,
        }],
    });
}

pub(super) fn emit<R: Read + Seek>(
    owner: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if owner == HOOK {
        field(id, 0, 0, c);
        c.push(Call(virtual_call(
            builtin(INSTANCE),
            "stop",
            "()Ljava/util/concurrent/CompletionStage;",
            l,
        )?));
        field(id, 1, 0, c);
        c.extend([
            Call(virtual_call(
                builtin("java/util/concurrent/CompletionStage"),
                "thenAccept",
                "(Ljava/util/function/Consumer;)Ljava/util/concurrent/CompletionStage;",
                l,
            )?),
            Drop,
        ]);
        return Ok(vec![]);
    }
    let runtime = builtin("java/lang/Runtime");
    let (thread, init) = constructor(
        id,
        builtin("java/lang/Thread"),
        "(Ljava/lang/Runnable;)V",
        l,
    )?;
    c.extend([
        Call(static_call(
            id,
            runtime,
            "getRuntime",
            "()Ljava/lang/Runtime;",
            l,
        )?),
        StructNewDefault(thread),
        LocalTee(2),
        LocalGet(0),
        LocalGet(1),
        StructNew(l.builtin_instance(builtin(HOOK))),
        Call(init),
        LocalGet(2),
        Call(virtual_call(
            runtime,
            "addShutdownHook",
            "(Ljava/lang/Thread;)V",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD])
}
