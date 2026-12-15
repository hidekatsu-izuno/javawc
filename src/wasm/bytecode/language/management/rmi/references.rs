//! RemoteObject delegates identity to a RemoteRef supplied by the application.
//! A plain object with no ref keeps the normal Java object identity.
use super::*;
use wasm_encoder::HeapType;

pub(super) fn emit<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    let reference = builtin(RemoteRef);
    match op {
        Method::RefHash => {
            let identity = l.call(
                class,
                &MethodRef {
                    class: "java/lang/System".into(),
                    name: "identityHashCode".into(),
                    descriptor: "(Ljava/lang/Object;)I".into(),
                },
                false,
            )?;
            field(class, 0, 0, c);
            c.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(I32)),
                W::LocalGet(0),
                W::Call(identity),
                W::Else,
                W::LocalGet(1),
                W::Call(virtual_call(reference, "remoteHashCode", "()I", l)?),
                W::End,
            ]);
            locals.push(PAYLOAD);
        }
        Method::RefEquals => {
            // A proxy may define equality with its corresponding stub.
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::Return,
                W::End,
            ]);
            field(class, 0, 0, c);
            c.extend([
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Result(I32)),
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::Else,
                W::LocalGet(2),
            ]);
            field(class, 0, 1, c);
            c.extend([
                W::Call(virtual_call(
                    reference,
                    "remoteEquals",
                    "(Ljava/rmi/server/RemoteRef;)Z",
                    l,
                )?),
                W::End,
            ]);
            locals.push(PAYLOAD);
        }
        Method::RefText => {
            // Keep the enclosing name of nested classes, e.g. App$Stub.
            c.extend([
                W::LocalGet(0),
                W::Call(l.object_class_function()),
                W::Call(virtual_call(Builtin::Class, "getName", STR, l)?),
                W::LocalTee(1),
                W::LocalGet(1),
                W::I32Const('.' as i32),
                W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
                W::I32Const(1),
                W::I32Add,
                W::Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(1),
            ]);
            field(class, 0, 0, c);
            c.extend([
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(1),
                W::Else,
                W::LocalGet(1),
                W::Call(word("[", l)),
                W::LocalGet(2),
                W::Call(virtual_call(reference, "remoteToString", STR, l)?),
                W::Call(word("]", l)),
                W::Call(l.concatenate_strings(4)),
                W::End,
            ]);
            locals.extend([PAYLOAD; 2]);
        }
        Method::ToStub => {
            // Without transport there are no exported objects in a runtime
            // object table. Explicit stubs already are their own client view.
            let stub = l.classes.load_builtin(builtin(RemoteStub));
            let (ex, ctor) = super::super::collections::constructor(
                class,
                builtin(NoSuchObjectException),
                MESSAGE,
                l,
            )?;
            c.extend([W::LocalGet(0), W::RefTestNonNull(HeapType::Concrete(stub))]);
            invocation::handler(0, class, l, c)?;
            c.extend([
                W::RefTestNonNull(HeapType::Concrete(
                    l.classes.load_builtin(builtin(Invocation)),
                )),
                W::I32Or,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::StructNewDefault(ex),
                W::LocalTee(1),
                W::Call(word("object not exported", l)),
                W::Call(ctor),
                W::LocalGet(1),
                W::Throw(exceptions::TAG),
            ]);
            locals.push(PAYLOAD);
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
