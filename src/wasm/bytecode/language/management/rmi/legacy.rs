//! In-process implementation of the JDK 1.1 RemoteCall protocol. Request
//! and reply streams each have their own serialization handles and stubs.
use super::transfer::{BUF, STREAM};
use super::*;
use crate::wasm::bytecode::link::NULL_REF;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, I32, I64, PAYLOAD, PAYLOAD, PAYLOAD, I32];
const REF: u32 = 0;
const NUMBER: u32 = 1;
const HASH: u32 = 2;
const BUFFER: u32 = 3;
const OUTPUT: u32 = 4;
const INPUT: u32 = 5;
const STATE: u32 = 6;
const REQUEST: i32 = 0;
const DISPATCH: i32 = 1;
const SUCCESS: i32 = 2;
const FAILURE: i32 = 3;
const COMPLETE: i32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    New,
    Invoke,
    Dispatch,
    Release,
    Input,
    Output,
    Result,
    Flush,
    Execute,
    Done,
}

fn put(ty: u32, call: u32, slot: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(call),
        cast(ty),
        value,
        W::StructSet {
            struct_type_index: ty,
            field_index: slot,
        },
    ]);
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let call = l.builtin_instance(builtin(LocalCall));
        match self {
            Self::New => {
                transfer::output(class, false, l, c)?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::LocalGet(BUF),
                    W::LocalGet(STREAM),
                    W::RefNull(NULL_REF),
                    W::I32Const(REQUEST),
                    W::StructNew(call),
                ]);
                return Ok(vec![PAYLOAD; 3]);
            }
            Self::Invoke => return invoke(class, call, l, c),
            // A dedicated Wasm frame separates the client stub from the
            // server stack even when dispatch itself is devirtualized.
            Self::Dispatch => {
                c.extend((0..5).map(W::LocalGet));
                c.extend([W::Call(virtual_call(
                    builtin(Skeleton),
                    "dispatch",
                    "(Ljava/rmi/Remote;Ljava/rmi/server/RemoteCall;IJ)V",
                    l,
                )?)]);
            }
            Self::Execute => {
                field(call, REF, 0, c);
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        builtin(RemoteRef),
                        "invoke",
                        "(Ljava/rmi/server/RemoteCall;)V",
                        l,
                    )?),
                ]);
            }
            Self::Input => field(call, INPUT, 0, c),
            Self::Output => field(call, OUTPUT, 0, c),
            Self::Result => {
                field(call, STATE, 0, c);
                c.extend([W::I32Const(DISPATCH), W::I32Ne, W::If(BlockType::Empty)]);
                documents::throw(
                    Builtin::IoException(exceptions::io::Class::StreamCorrupted),
                    l,
                    c,
                );
                c.push(W::End);
                transfer::output(class, false, l, c)?;
                put(call, 0, BUFFER, W::LocalGet(BUF), c);
                put(call, 0, OUTPUT, W::LocalGet(STREAM), c);
                c.extend([
                    W::LocalGet(0),
                    cast(call),
                    W::I32Const(SUCCESS),
                    W::I32Const(FAILURE),
                    W::LocalGet(1),
                    W::Select,
                    W::StructSet {
                        struct_type_index: call,
                        field_index: STATE,
                    },
                    W::LocalGet(STREAM),
                ]);
                return Ok(vec![PAYLOAD; 6]);
            }
            Self::Flush => {
                field(call, OUTPUT, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(call, OUTPUT, 0, c);
                c.extend([
                    W::Call(virtual_call(
                        Builtin::ObjectOutputStream,
                        "flush",
                        EMPTY,
                        l,
                    )?),
                    W::End,
                ]);
            }
            Self::Done => put(call, 0, INPUT, W::RefNull(NULL_REF), c),
            Self::Release => {
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(builtin(RemoteCall), "done", EMPTY, l)?),
                ]);
            }
        }
        Ok(vec![])
    }
}

fn flip<R: Read + Seek>(
    class: u32,
    call: u32,
    request: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (slot, local) in [(BUFFER, BUF), (OUTPUT, STREAM)] {
        field(call, slot, 1, c);
        c.push(W::LocalSet(local));
        put(call, 1, slot, W::RefNull(NULL_REF), c);
    }
    transfer::flush(l, c)?;
    server::switch_host(request, l, c)?;
    transfer::input(class, request, l, c)?;
    put(call, 1, INPUT, W::LocalGet(STREAM), c);
    Ok(())
}

fn invoke<R: Read + Seek>(
    class: u32,
    call: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Match the scratch indices of RemoteRef.invoke(Remote,Method,Object[],long).
    let mut locals = vec![PAYLOAD; 3];
    locals.extend_from_slice(transfer::LOCALS);
    nonnull(1, l, c);
    c.push(W::LocalGet(1));
    l.checked_cast(call, 2, c);
    c.push(W::Drop);
    field(call, REF, 1, c);
    c.extend([W::LocalGet(0), W::RefEq, W::I32Eqz]);
    field(call, STATE, 1, c);
    c.extend([W::I32Or, W::If(BlockType::Empty)]);
    documents::throw(Builtin::IllegalStateException, l, c);
    c.push(W::End);
    field(class, local_ref::TARGET, 0, c);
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
    server::current_host(class, transfer::CALLER, l, c)?;
    local_ref::adjust_calls(class, 1, c);
    exceptions::open_catch(c);
    put(call, 1, STATE, W::I32Const(DISPATCH), c);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    field(class, local_ref::SKELETON, 0, c);
    c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
    unicast::fail(
        class,
        UnmarshalException,
        "skeleton class not found but required for client version",
        2,
        l,
        c,
    )?;
    c.push(W::End);
    flip(class, call, true, l, c)?;
    c.extend([W::LocalGet(2), W::LocalGet(5), W::LocalGet(1)]);
    field(call, NUMBER, 1, c);
    field(call, HASH, 1, c);
    c.extend([
        W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            builtin(LocalRef),
            "dispatchSkeleton",
            "(Ljava/rmi/server/Skeleton;Ljava/rmi/Remote;Ljava/rmi/server/RemoteCall;IJ)V",
            l,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    transfer::server_failure(class, l, c)?;
    transfer::copy(class, false, l, c)?;
    transfer::receive_exception(class, l, c)?;
    c.extend([W::LocalGet(5), W::Throw(exceptions::TAG), W::End]);
    field(call, STATE, 1, c);
    c.extend([W::I32Const(DISPATCH), W::I32Eq, W::If(BlockType::Empty)]);
    unicast::fail(class, UnmarshalException, "invalid return code", 5, l, c)?;
    c.push(W::End);
    flip(class, call, false, l, c)?;
    field(call, STATE, 1, c);
    c.extend([
        W::I32Const(FAILURE),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(STREAM),
        W::Call(virtual_call(
            Builtin::ObjectInputStream,
            "readObject",
            "()Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(5),
    ]);
    transfer::receive_exception(class, l, c)?;
    c.extend([W::LocalGet(5), W::Throw(exceptions::TAG), W::End]);
    put(call, 1, STATE, W::I32Const(COMPLETE), c);
    local_ref::adjust_calls(class, -1, c);
    c.push(W::Return);
    exceptions::close_catch(c);
    c.push(W::LocalSet(5));
    put(call, 1, STATE, W::I32Const(COMPLETE), c);
    server::switch_host(false, l, c)?;
    local_ref::adjust_calls(class, -1, c);
    c.extend([W::LocalGet(5), W::Throw(exceptions::TAG)]);
    Ok(locals)
}

// UnicastRef's Method overload writes the arguments using the *client*
// declaration. A skeleton receives operation -1 and the full method hash,
// including when that hash has no matching public method on the server.
pub(super) fn invoke_method<R: Read + Seek>(
    class: u32,
    network: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::boxing::{self, Primitive};
    const TYPES: u32 = 10;
    const TYPE: u32 = 11;
    const INDEX: u32 = 12;
    const VALUE: u32 = 8;
    const SCRATCH: u32 = 9;
    const RESULT: u32 = 5;
    const OUT: Builtin = Builtin::ObjectOutputStream;
    const IN: Builtin = Builtin::ObjectInputStream;
    let array = l.classes.reference_array().unwrap();
    let call = l.builtin_instance(builtin(LocalCall));
    let primitives = [
        (Primitive::Boolean, "Boolean"),
        (Primitive::Byte, "Byte"),
        (Primitive::Short, "Short"),
        (Primitive::Char, "Char"),
        (Primitive::Int, "Int"),
        (Primitive::Long, "Long"),
        (Primitive::Float, "Float"),
        (Primitive::Double, "Double"),
    ];
    nonnull(2, l, c);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    transfer::output(class, network, l, c)?;
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterTypes",
            "()[Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(TYPES),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(TYPES),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    nonnull(3, l, c);
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    documents::throw(Builtin::ArrayIndexOutOfBoundsException, l, c);
    c.extend([
        W::End,
        W::LocalGet(3),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(VALUE),
        W::LocalGet(TYPES),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(TYPE),
        W::Block(BlockType::Empty),
    ]);
    for (p, suffix) in primitives {
        let wrapper = l.classes.load_builtin(Builtin::Wrapper(p));
        let param = match p {
            Primitive::Byte | Primitive::Char | Primitive::Short => "I",
            _ => p.descriptor(),
        };
        c.extend([
            W::LocalGet(TYPE),
            W::Call(l.primitive_mirror(p).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        nonnull(VALUE, l, c);
        c.push(W::LocalGet(VALUE));
        l.checked_cast(wrapper, SCRATCH, c);
        c.extend([W::Drop, W::LocalGet(STREAM)]);
        c.extend(boxing::load_value(wrapper, VALUE));
        c.extend([
            W::Call(virtual_call(
                OUT,
                &format!("write{suffix}"),
                &format!("({param})V"),
                l,
            )?),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(STREAM),
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            OUT,
            "writeObject",
            "(Ljava/lang/Object;)V",
            l,
        )?),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    transfer::finish(class, true, true, l, c)?;

    if network {
        transfer::flush(l, c)?;
        network::exchange(class, l, c)?;
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        let stream = l.builtin_instance(builtin(NetworkInput));
        transfer::open_input(class, stream, l, c)?;
        c.push(W::LocalGet(STREAM));
    } else {
        // The legacy invocation owns in-flight accounting and exception delivery.
        c.extend([
            W::LocalGet(0),
            W::LocalGet(0),
            W::I32Const(-1),
            W::LocalGet(4),
            W::LocalGet(BUF),
            W::LocalGet(STREAM),
            W::RefNull(NULL_REF),
            W::I32Const(REQUEST),
            W::StructNew(call),
            W::LocalTee(1),
            W::Call(virtual_call(
                builtin(RemoteRef),
                "invoke",
                "(Ljava/rmi/server/RemoteCall;)V",
                l,
            )?),
            W::Block(BlockType::Empty),
        ]);
        exceptions::open_catch(c);
        field(call, INPUT, 1, c);
    }
    c.extend([
        W::LocalSet(STREAM),
        W::Block(BlockType::Result(PAYLOAD)),
        W::LocalGet(transfer::EXCEPTIONAL),
        W::If(BlockType::Empty),
        W::LocalGet(STREAM),
        W::Call(virtual_call(IN, "readObject", "()Ljava/lang/Object;", l)?),
        W::Br(1),
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Method,
            "getReturnType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(TYPE),
        W::LocalGet(TYPE),
        W::Call(l.primitive_mirror(Primitive::Void).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Br(1),
        W::End,
    ]);
    for (p, suffix) in primitives {
        c.extend([
            W::LocalGet(TYPE),
            W::Call(l.primitive_mirror(p).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(STREAM),
            W::Call(virtual_call(
                IN,
                &format!("read{suffix}"),
                &format!("(){}", p.descriptor()),
                l,
            )?),
            W::Call(l.wrapper_factory(p)),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(STREAM),
        W::Call(virtual_call(IN, "readObject", "()Ljava/lang/Object;", l)?),
        W::End,
        W::LocalSet(RESULT),
    ]);
    transfer::finish(class, false, false, l, c)?;
    if network {
        network::finish_response(class, l, c)?;
        c.extend([W::LocalGet(transfer::EXCEPTIONAL), W::If(BlockType::Empty)]);
        transfer::receive_exception(class, l, c)?;
        c.extend([W::LocalGet(RESULT), W::Throw(exceptions::TAG), W::End]);
    } else {
        put(call, 1, INPUT, W::RefNull(NULL_REF), c);
    }
    c.extend([W::LocalGet(RESULT), W::Return]);
    Ok(())
}
