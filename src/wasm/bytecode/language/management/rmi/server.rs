//! RemoteServer local state. The call logger uses the application's JUL
//! registry; creating a server or installing a log does not export an object.
use super::*;
use crate::java::classfile::SYNCHRONIZED;
use crate::wasm::bytecode::{
    boxing::Primitive, collections::constructor, instant::static_call, logging::jul, threads,
};

pub(super) const HANDLER: Builtin = Builtin::Logging(jul::Class::StreamHandler);
const LOGGER: Builtin = jul::logger::LOGGER;
const OWNER: Builtin = builtin(RemoteServer);
const BUFFER: Builtin = Builtin::Document(documents::Class::ByteArrayOutput);
const STREAM: &str = "(Ljava/io/OutputStream;)V";
const SINK: &str = "(Ljava/util/logging/Handler;)V";
const PREVIOUS: u32 = log::FIRST_FIELD + 1;
const DATA: u32 = log::FIRST_FIELD;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Client,
    Log(bool),
    Byte,
    Range,
    Name,
    Publish,
    Close,
}
impl Op {
    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Client | Self::Log(_) => STATIC,
                Self::Byte | Self::Publish => SYNCHRONIZED,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Client => {
                current_host(class, 0, l, c)?;
                c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                clear_host(l, c)?;
                exceptions::throw_new_with_message(
                    l.exception(builtin(ServerNotActiveException)),
                    W::Call(word("not in a remote call", l)),
                    c,
                );
                c.extend([W::End, W::LocalGet(0)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Log(set) => return log(class, set, l, c),
            Self::Byte => return byte(class, l, c),
            Self::Range => log::range(builtin(CallLog), l, c)?,
            Self::Name => c.push(W::Call(word("RMI", l))),
            Self::Publish => return jul::handler::publish(class, true, l, c),
            Self::Close => c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(HANDLER, "flush", EMPTY, l)?),
            ]),
        }
        Ok(vec![])
    }
}

// Local callbacks can nest on the same guest thread. Keep the caller's
// binding in the invocation frame so a failed callback cannot clear it.
const LOCAL: Builtin = Builtin::ThreadLocal(threads::local::Class::ThreadLocal);

fn host_key<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.object_constant(OWNER, "clientHost").index
}

pub(super) fn current_host<R: Read + Seek>(
    class: u32,
    dest: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = host_key(l);
    let (ty, ctor) = constructor(class, LOCAL, EMPTY, l)?;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(dest),
        W::Call(ctor),
        W::LocalGet(dest),
        W::GlobalSet(slot),
        W::End,
        W::GlobalGet(slot),
        W::Call(virtual_call(LOCAL, "get", "()Ljava/lang/Object;", l)?),
        W::LocalSet(dest),
    ]);
    Ok(())
}

fn clear_host<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::GlobalGet(host_key(l)),
        W::Call(virtual_call(LOCAL, "remove", EMPTY, l)?),
    ]);
    Ok(())
}

pub(super) fn switch_host<R: Read + Seek>(
    request: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if !request {
        c.extend([
            W::LocalGet(transfer::CALLER),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        clear_host(l, c)?;
        c.push(W::Else);
    }
    c.extend([
        W::GlobalGet(host_key(l)),
        if request {
            W::Call(word("127.0.0.1", l))
        } else {
            W::LocalGet(transfer::CALLER)
        },
        W::Call(virtual_call(LOCAL, "set", "(Ljava/lang/Object;)V", l)?),
    ]);
    if !request {
        c.push(W::End);
    }
    Ok(())
}

// UnicastServerRef and Util snapshot their flags on first use. All export
// overloads must see the same value, including those emitted separately.
pub(super) const SUPPRESS: &str = "sun.rmi.server.suppressStackTraces";
pub(super) const IGNORE: &str = "java.rmi.server.ignoreStubClasses";
const BOOLEAN: Builtin = Builtin::Wrapper(Primitive::Boolean);

pub(super) fn init_flag<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let key = l.object_constant(OWNER, name).index;
    c.extend([
        W::GlobalGet(key),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word(name, l)),
        W::Call(static_call(
            class,
            BOOLEAN,
            "getBoolean",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::Call(static_call(
            class,
            BOOLEAN,
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?),
        W::GlobalSet(key),
        W::End,
    ]);
    Ok(())
}

pub(super) fn flag<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::GlobalGet(l.object_constant(OWNER, name).index),
        W::Call(virtual_call(BOOLEAN, "booleanValue", "()Z", l)?),
    ]);
    Ok(())
}

fn logger<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.object_constant(OWNER, "callLogger").index
}

fn verbose<R: Read + Seek>(logger: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::GlobalGet(logger));
    jul::level_constant("FINER", l, c);
    c.extend([
        W::Call(virtual_call(
            LOGGER,
            "isLoggable",
            "(Ljava/util/logging/Level;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(logger),
    ]);
    jul::level_constant("FINER", l, c);
    c.extend([
        W::Call(virtual_call(
            LOGGER,
            "setLevel",
            "(Ljava/util/logging/Level;)V",
            l,
        )?),
        W::End,
    ]);
    Ok(())
}

fn log<R: Read + Seek>(
    class: u32,
    set: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let logger = logger(l);
    let stream = l.object_constant(OWNER, "callPrintStream").index;
    let active = l.object_constant(OWNER, "activeLog").index;
    let last = l.object_constant(OWNER, "copyHandler").index;
    let tmp = u32::from(set);
    let ty = l.builtin_instance(builtin(CallLog));
    let (buffer, new) = constructor(class, BUFFER, EMPTY, l)?;
    let (print, open) = constructor(class, Builtin::PrintStream, STREAM, l)?;
    let add = virtual_call(LOGGER, "addHandler", SINK, l)?;
    c.extend([
        W::GlobalGet(logger),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("sun.rmi.server.call", l)),
        W::Call(static_call(
            class,
            LOGGER,
            "getLogger",
            "(Ljava/lang/String;)Ljava/util/logging/Logger;",
            l,
        )?),
        W::GlobalSet(logger),
        W::StructNewDefault(buffer),
        W::LocalTee(tmp),
        W::Call(new),
        W::StructNewDefault(ty),
        W::GlobalSet(stream),
        W::GlobalGet(stream),
        W::LocalGet(tmp),
        W::Call(open),
        W::GlobalGet(stream),
        cast(ty),
        W::LocalGet(tmp),
        W::StructSet {
            struct_type_index: ty,
            field_index: DATA,
        },
        W::Call(word("java.rmi.server.logCalls", l)),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Boolean),
            "getBoolean",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    verbose(logger, l, c)?;
    c.push(W::GlobalGet(logger));
    let (sys, err) = l.standard_error();
    jul::handler::stream_handler(
        l.builtin_instance(builtin(CallHandler)),
        "FINER",
        [W::Call(sys), W::GlobalGet(err)],
        l,
        c,
    );
    c.extend([
        W::Call(add),
        W::GlobalGet(stream),
        W::GlobalSet(active),
        W::End,
        W::End,
    ]);
    if !set {
        c.push(W::GlobalGet(active));
    } else {
        // JUL retains each explicitly added handler. A null output detaches
        // the most recently installed copy without closing the caller's stream.
        c.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::GlobalGet(last),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::GlobalGet(logger),
            W::GlobalGet(last),
            W::Call(virtual_call(LOGGER, "removeHandler", SINK, l)?),
            W::End,
            W::RefNull(super::super::NULL_REF),
            W::GlobalSet(last),
            W::RefNull(super::super::NULL_REF),
            W::GlobalSet(active),
            W::Else,
        ]);
        verbose(logger, l, c)?;
        c.extend([
            W::StructNewDefault(print),
            W::LocalTee(tmp),
            W::LocalGet(0),
            W::Call(open),
        ]);
        jul::handler::stream_handler(
            l.builtin_instance(builtin(CallHandler)),
            "FINER",
            [W::LocalGet(tmp)],
            l,
            c,
        );
        c.extend([
            W::GlobalSet(last),
            W::GlobalGet(logger),
            W::GlobalGet(last),
            W::Call(add),
            W::GlobalGet(stream),
            W::GlobalSet(active),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD])
}

fn byte<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (write, _) = l.special_call(
        class,
        &MethodRef {
            class: Builtin::PrintStream.name().into(),
            name: "write".into(),
            descriptor: "(I)V".into(),
        },
        false,
    )?;
    // CRLF is one terminator, including when split across calls.
    field(class, PREVIOUS, 0, c);
    c.extend([
        W::I32Const(13),
        W::I32Eq,
        W::LocalGet(1),
        W::I32Const(10),
        W::I32Eq,
        W::I32And,
        W::LocalSet(2),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::StructSet {
            struct_type_index: class,
            field_index: PREVIOUS,
        },
        W::LocalGet(2),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::I32Const(13),
        W::I32Ne,
        W::LocalGet(1),
        W::I32Const(10),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(write),
        W::Return,
        W::End,
    ]);
    field(class, DATA, 0, c);
    c.extend([W::LocalSet(3), W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.push(W::GlobalGet(logger(l)));
    jul::level_constant("INFO", l, c);
    c.extend([
        W::Call(word("LogStream", l)),
        W::Call(word("print", l)),
        W::Call(l.current_thread()),
        W::Call(virtual_call(Builtin::Thread, "getName", STR, l)?),
        W::Call(word(": ", l)),
        W::LocalGet(3),
        W::Call(virtual_call(BUFFER, "toString", STR, l)?),
        W::Call(l.concatenate_strings(3)),
        W::Call(virtual_call(
            LOGGER,
            "logp",
            "(Ljava/util/logging/Level;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            l,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(4),
        W::End,
        W::LocalGet(3),
        W::Call(virtual_call(BUFFER, "reset", EMPTY, l)?),
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(vec![I32, PAYLOAD, PAYLOAD])
}
