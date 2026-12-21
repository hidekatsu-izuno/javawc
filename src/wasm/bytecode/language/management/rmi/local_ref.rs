//! One reference per export, shared by the table and the proxy handler.
//! Revocation clears the target even when a client retains a stale proxy.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections::{self, Class as Collection},
    link::NULL_REF,
};
use wasm_encoder::HeapType;

pub(super) const TARGET: u32 = 0;
pub(super) const STUB: u32 = 1;
pub(super) const CALLS: u32 = 2;
pub(super) const FILTER: u32 = 3;
const METHODS: u32 = 4;
pub(super) const SKELETON: u32 = 5;
const DISPATCH: Builtin = Builtin::Collections(Collection::HashMap);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Invoke,
    Hash,
    Equal,
    Text,
    RefClass,
    Read,
    Write,
}

fn store(ty: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: ty,
        field_index: slot,
    }
}

pub(super) fn revoke(ty: u32, local: u32, c: &mut Vec<W<'static>>) {
    for slot in [TARGET, STUB, FILTER, METHODS, SKELETON] {
        c.extend([
            W::LocalGet(local),
            cast(ty),
            W::RefNull(NULL_REF),
            store(ty, slot),
        ]);
    }
}

// Build the remote interface list in base-to-derived declaration order. A
// server can also implement unrelated local interfaces. Never expose those.
pub(super) fn create<R: Read + Seek>(
    class: u32,
    tmp: u32,
    filter: Option<u32>,
    force_stub: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    server::init_flag(class, server::SUPPRESS, l, c)?;
    let list = Builtin::Collections(Collection::ArrayList);
    let (ty, init) = collections::constructor(class, list, EMPTY, l)?;
    let add = virtual_call(list, "add", "(Ljava/lang/Object;)Z", l)?;
    let contains = virtual_call(list, "contains", "(Ljava/lang/Object;)Z", l)?;
    let size = virtual_call(list, "size", "()I", l)?;
    let get = virtual_call(list, "get", "(I)Ljava/lang/Object;", l)?;
    let parent = virtual_call(Builtin::Class, "getSuperclass", "()Ljava/lang/Class;", l)?;
    let interfaces = virtual_call(Builtin::Class, "getInterfaces", "()[Ljava/lang/Class;", l)?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        l,
    )?;
    let loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        l,
    )?;
    let types = l.classes.load("[Ljava/lang/Class;")?;
    let array = l.classes.reference_array().unwrap();
    let remote = l.classes.load_builtin(builtin(Remote));
    let reference = l.builtin_instance(builtin(LocalRef));
    let handler = l.builtin_instance(builtin(Invocation));
    // expand_proxies registers exactly the lists selected here. Avoid
    // generating proxies for every unrelated class mirror in the image.
    let proxy = l.call_with_hint(class, &MethodRef {
        class: Builtin::Proxy.name().into(),
        name: "newProxyInstance".into(),
        descriptor: "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;".into(),
    }, false, None, None, true)?;
    let reference_local = tmp + 12;
    let remote_class = tmp + 13;
    let stub = tmp + 14;
    let hierarchy = tmp + 1;
    let selected = tmp + 2;
    let current = tmp + 3;
    let item = tmp + 4;
    let depth = tmp + 5;
    let index = tmp + 6;
    let (map, open_map) = collections::constructor(class, DISPATCH, EMPTY, l)?;
    c.extend([
        W::StructNewDefault(map),
        W::LocalTee(tmp + 11),
        W::Call(open_map),
    ]);
    for local in [hierarchy, selected] {
        c.extend([W::StructNewDefault(ty), W::LocalTee(local), W::Call(init)]);
    }
    c.extend([
        W::LocalGet(0),
        W::Call(l.object_class_function()),
        W::LocalSet(current),
        W::Loop(BlockType::Empty),
        W::LocalGet(hierarchy),
        W::LocalGet(current),
        W::Call(add),
        W::Drop,
        W::LocalGet(current),
        W::Call(parent),
        W::LocalTee(current),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(hierarchy),
        W::Call(size),
        W::LocalSet(depth),
        W::Loop(BlockType::Empty),
        W::LocalGet(hierarchy),
        W::LocalGet(depth),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(depth),
        W::Call(get),
        W::LocalTee(tmp),
        W::Call(interfaces),
        W::LocalSet(current),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(current),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::Call(l.class_mirror(remote).1),
        W::LocalGet(current),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalTee(item),
        W::Call(assignable),
        W::If(BlockType::Empty),
        W::LocalGet(tmp),
        W::LocalSet(remote_class),
        W::LocalGet(selected),
        W::LocalGet(item),
        W::Call(contains),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(selected),
        W::LocalGet(item),
        W::Call(add),
        W::Drop,
        W::End,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(depth),
        W::BrIf(0),
        W::End,
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        filter.map_or(W::RefNull(NULL_REF), W::LocalGet),
        W::LocalGet(tmp + 11),
        W::RefNull(NULL_REF),
        W::StructNew(reference),
        W::LocalSet(reference_local),
    ]);
    stubs::select(class, tmp, force_stub, l, c)?;
    // Static stubs and dynamic proxies share the same server dispatch table.
    c.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(selected),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(selected),
        W::LocalGet(index),
        W::Call(get),
        W::LocalSet(item),
    ]);
    validate_interface(class, tmp, remote, assignable, l, c)?;
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(reference_local),
        W::LocalTee(tmp),
        cast(reference),
        W::LocalGet(stub),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Call(l.object_class_function()),
        W::Call(loader),
        W::LocalGet(selected),
        W::I32Const(0),
        W::ArrayNewDefault(types),
        W::Call(virtual_call(
            list,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
        W::LocalGet(tmp),
        W::StructNew(handler),
        W::Call(proxy),
        W::Else,
        W::LocalGet(stub),
        W::End,
        store(reference, STUB),
    ]);
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32, I32, PAYLOAD, PAYLOAD, I32, I32, PAYLOAD,
        PAYLOAD, PAYLOAD, PAYLOAD,
    ])
}

// Class.getMethods includes inherited public declarations, even from
// non-Remote parents. Validate the interface before publishing its stub.
// A declaration must allow RemoteException itself, not just a subtype.
fn validate_interface<R: Read + Seek>(
    class: u32,
    tmp: u32,
    remote: u32,
    assignable: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let interface = tmp + 4;
    let methods = tmp + 7;
    let declared = tmp + 8;
    let method_index = tmp + 9;
    let exception_index = tmp + 10;
    let (get_methods, _) = l.virtual_call_with_hints(
        class,
        &MethodRef {
            class: Builtin::Class.name().into(),
            name: "getMethods".into(),
            descriptor: "()[Ljava/lang/reflect/Method;".into(),
        },
        false,
        Some(crate::wasm::bytecode::reflection::Hint::InterfaceBound(remote)),
        [None; 3],
    )?;
    let array = l.classes.reference_array().unwrap();
    let remote_exception = l.classes.load_builtin(builtin(RemoteException));
    let (invalid, init_invalid) =
        collections::constructor(class, Builtin::IllegalArgumentException, MESSAGE, l)?;
    let (export, init_export) =
        collections::constructor(class, builtin(ExportException), NESTED, l)?;
    c.extend([
        W::LocalGet(interface),
        W::Call(get_methods),
        W::LocalSet(methods),
        W::I32Const(0),
        W::LocalSet(method_index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(method_index),
        W::LocalGet(methods),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(methods),
        cast(array),
        W::LocalGet(method_index),
        W::ArrayGet(array),
        W::LocalSet(tmp),
        W::LocalGet(tmp + 14),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(tmp),
        W::Call(virtual_call(
            Builtin::Method,
            "getExceptionTypes",
            "()[Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(declared),
        W::I32Const(0),
        W::LocalSet(exception_index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(exception_index),
        W::LocalGet(declared),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
        W::StructNewDefault(invalid),
        W::LocalTee(declared),
        W::Call(word("illegal remote method encountered: ", l)),
        W::LocalGet(tmp),
        W::Call(virtual_call(Builtin::Method, "toString", STR, l)?),
        W::Call(l.concatenate_strings(2)),
        W::Call(init_invalid),
        W::StructNewDefault(export),
        W::LocalTee(tmp),
        W::Call(word("remote object implements illegal remote interface", l)),
        W::LocalGet(declared),
        W::Call(init_export),
        W::LocalGet(tmp),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(declared),
        cast(array),
        W::LocalGet(exception_index),
        W::ArrayGet(array),
        W::Call(l.class_mirror(remote_exception).1),
        W::Call(assignable),
        W::BrIf(1),
        W::LocalGet(exception_index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(exception_index),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(tmp + 11),
    ]);
    invocation::method_hash(class, tmp, declared, l, c)?;
    c.extend([
        W::Call(l.wrapper_factory(Primitive::Long)),
        W::LocalGet(tmp),
        W::Call(virtual_call(
            DISPATCH,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::LocalGet(method_index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(method_index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn adjust_calls(class: u32, delta: i32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, CALLS, 0, c);
    c.extend([W::I32Const(delta), W::I32Add, store(class, CALLS)]);
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Equal => c.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]),
            Self::Hash => c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
            ]),
            Self::Text => c.push(W::Call(word("LocalRef", l))),
            Self::RefClass => c.push(W::Call(word("", l))),
            Self::Read | Self::Write => documents::throw(Builtin::IOException, l, c),
            Self::Invoke => {
                // RemoteRef.invoke(Remote, Method, Object[], long). The long
                // occupies one Wasm local. Both normal and exceptional returns
                // must release the in-flight call before the client resumes.
                let remote = l.classes.load_builtin(builtin(Remote));
                let invoke = l.invoke_remote_method(class, remote)?;
                field(class, TARGET, 0, c);
                c.extend([W::LocalTee(5), W::RefIsNull, W::If(BlockType::Empty)]);
                unicast::fail(
                    class,
                    NoSuchObjectException,
                    "no such object in table",
                    5,
                    l,
                    c,
                )?;
                c.push(W::End);
                // A generated 1.2 stub can be paired with a 1.1-compatible
                // skeleton. Let the latter map the hash to its operation.
                if l.classes
                    .classpath_class_names()
                    .iter()
                    .any(|name| name.ends_with("_Skel"))
                {
                    field(class, SKELETON, 0, c);
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    legacy::invoke_method(class, false, l, c)?;
                    c.push(W::End);
                }
                server::current_host(class, transfer::CALLER, l, c)?;
                adjust_calls(class, 1, c);
                exceptions::open_catch(c);
                dispatch(class, l, c)?;
                transfer::copy(class, true, l, c)?;
                // Only exceptions thrown by the target arrive through the
                // reflection wrapper. Keep stream errors outside this catch.
                c.push(W::Block(BlockType::Empty));
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(5),
                    W::LocalGet(3),
                    W::Call(invoke),
                    W::LocalSet(5),
                ]);
                c.push(W::Br(2));
                exceptions::close_catch(c);
                c.push(W::LocalSet(5));
                c.extend([
                    W::LocalGet(5),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::InvocationTargetException),
                    )),
                    W::If(BlockType::Empty),
                    W::LocalGet(5),
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "getCause",
                        "()Ljava/lang/Throwable;",
                        l,
                    )?),
                ]);
                transfer::server_failure(class, l, c)?;
                c.extend([
                    W::Else,
                    W::LocalGet(5),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::End,
                ]);
                transfer::copy(class, false, l, c)?;
                c.extend([W::LocalGet(transfer::EXCEPTIONAL), W::If(BlockType::Empty)]);
                transfer::receive_exception(class, l, c)?;
                c.extend([W::LocalGet(5), W::Throw(exceptions::TAG), W::End]);
                adjust_calls(class, -1, c);
                c.extend([W::LocalGet(5), W::Return]);
                exceptions::close_catch(c);
                c.push(W::LocalSet(5));
                server::switch_host(false, l, c)?;
                adjust_calls(class, -1, c);
                c.extend([W::LocalGet(5), W::Throw(exceptions::TAG)]);
                return Ok(transfer::LOCALS.to_vec());
            }
        }
        Ok(vec![])
    }
}

// The Method supplied by a client describes its side of the call. Only
// methods recorded from the exported interfaces can run on the receiver.
fn dispatch<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (error, init) = collections::constructor(class, builtin(UnmarshalException), MESSAGE, l)?;
    let (server, wrap) = collections::constructor(class, builtin(ServerException), NESTED, l)?;
    let array = l.classes.reference_array().unwrap();
    field(class, METHODS, 0, c);
    c.extend([
        W::LocalGet(4),
        W::Call(l.wrapper_factory(Primitive::Long)),
        W::Call(virtual_call(
            DISPATCH,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word(
            "unrecognized method hash: method not supported by remote object",
            l,
        )),
        W::Else,
        // A direct RemoteRef invocation may supply a different signature.
        // Reject mismatched arity before indexing the parameter type array.
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterCount",
            "()I",
            l,
        )?),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Result(I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::End,
        W::I32Ne,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("error unmarshalling arguments", l)),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
        W::LocalTee(6),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(error),
        W::LocalTee(7),
        W::LocalGet(6),
        W::Call(init),
        W::StructNewDefault(server),
        W::LocalTee(6),
        W::Call(word("RemoteException occurred in server thread", l)),
        W::LocalGet(7),
        W::Call(wrap),
        W::LocalGet(6),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
