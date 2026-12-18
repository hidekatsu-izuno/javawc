//! Java object output framing and default serialization of linked classes.

pub(in crate::wasm::bytecode) mod block;
mod fatal;
pub(in crate::wasm::bytecode) mod graph;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PROTECTED, PUBLIC};
use crate::wasm::bytecode::{
    Body, concat,
    documents::{self, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
];
pub(in crate::wasm::bytecode) const OBJECT_OUTPUT: Builtin =
    Builtin::Document(documents::Class::ObjectOutput);

const STREAM: Builtin = Builtin::ObjectOutputStream;
const OUTPUT: Builtin = Builtin::OutputStream;
const BLOCK: Builtin = Builtin::ObjectBlockOutputStream;
const DATA: Builtin = Builtin::DataOutputStream;
const MAP: Builtin =
    Builtin::Collections(crate::wasm::bytecode::collections::Class::IdentityHashMap);
const FRAME: u32 = 0;
const WRITER: u32 = 1;
const HANDLES: u32 = 2;
const NEXT_HANDLE: u32 = 3;
const OVERRIDE: u32 = 4;
const DEPTH: u32 = 5;
const SUBSTITUTIONS: u32 = 6;
const ACTIVE_SLOT: u32 = 7;
const ACTIVE_OBJECT: u32 = 8;
const ACTIVE_MIRROR: u32 = 9;
const ACTIVE_PUT: u32 = 10;
const LEGACY_PROTOCOL: u32 = 11;
pub(in crate::wasm::bytecode) const SUBSTITUTION_ENABLED: u32 = 12;
const SUBSTITUTE: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const INITIALIZE: &str = "(Ljava/io/OutputStream;)V";
const VOID: &str = "()V";
const WRITE_DESCRIPTOR: &str = "(Ljava/io/ObjectStreamClass;)V";
const CLASS_ARG: &str = "(Ljava/lang/Class;)V";
const OBJECT: &str = "(Ljava/lang/Object;)V";
const INT: &str = "(I)V";
const RANGE: &str = "([BII)V";
const TEXT: &str = "(Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Header,
    AnnotateClass,
    WriteDescriptor,
    EnableSubstitution,
    Substitute,
    Write(bool),
    DefaultFields,
    PutFields,
    WriteFields,
    Override,
    RawArray,
    Primitive(&'static str, &'static str, u32),
    Reset,
    Drain,
    Flush,
    Close,
    Protocol,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", INITIALIZE, Self::Init(false)),
        ("enableReplaceObject", "(Z)Z", Self::EnableSubstitution),
        ("replaceObject", SUBSTITUTE, Self::Substitute),
        ("<init>", VOID, Self::Init(true)),
        ("writeStreamHeader", VOID, Self::Header),
        (
            "writeClassDescriptor",
            WRITE_DESCRIPTOR,
            Self::WriteDescriptor,
        ),
        ("annotateClass", CLASS_ARG, Self::AnnotateClass),
        ("annotateProxyClass", CLASS_ARG, Self::AnnotateClass),
        ("writeObject", OBJECT, Self::Write(true)),
        ("writeUnshared", OBJECT, Self::Write(false)),
        ("defaultWriteObject", VOID, Self::DefaultFields),
        (
            "putFields",
            "()Ljava/io/ObjectOutputStream$PutField;",
            Self::PutFields,
        ),
        ("writeFields", VOID, Self::WriteFields),
        ("writeObjectOverride", OBJECT, Self::Override),
        ("write", "([B)V", Self::RawArray),
        ("reset", VOID, Self::Reset),
        ("drain", VOID, Self::Drain),
        ("flush", VOID, Self::Flush),
        ("close", VOID, Self::Close),
        ("useProtocolVersion", INT, Self::Protocol),
    ];

    const PRIMITIVES: &[(&str, &str, u32)] = &[
        ("write", INT, 1),
        ("write", RANGE, 3),
        ("writeBoolean", "(Z)V", 1),
        ("writeByte", INT, 1),
        ("writeShort", INT, 1),
        ("writeChar", INT, 1),
        ("writeInt", INT, 1),
        ("writeLong", "(J)V", 1),
        ("writeFloat", "(F)V", 1),
        ("writeDouble", "(D)V", 1),
        ("writeBytes", TEXT, 1),
        ("writeChars", TEXT, 1),
        ("writeUTF", TEXT, 1),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
            .or_else(|| {
                Self::PRIMITIVES.iter().find_map(|&(n, d, arity)| {
                    ((name, descriptor) == (n, d)).then_some(Self::Primitive(n, d, arity))
                })
            })
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
            .chain(
                Self::PRIMITIVES
                    .iter()
                    .map(|&(name, descriptor, _)| (name, descriptor)),
            )
    }

    pub fn flags(self) -> u16 {
        match self {
            Self::EnableSubstitution | Self::Substitute => PROTECTED,
            Self::Init(true)
            | Self::Header
            | Self::WriteDescriptor
            | Self::AnnotateClass
            | Self::Override
            | Self::Drain => PROTECTED,
            Self::Write(true) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        stream: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let block = linker.classes.load_builtin(BLOCK);
        let locals = match self {
            Self::EnableSubstitution => {
                field(stream, SUBSTITUTION_ENABLED, 0, &mut code);
                put(stream, SUBSTITUTION_ENABLED, 0, [W::LocalGet(1)], &mut code);
                vec![]
            }
            Self::Substitute => {
                code.push(W::LocalGet(1));
                vec![]
            }
            Self::Init(false) => initialize(stream, linker, &mut code)?,
            Self::Init(true) => {
                put(stream, OVERRIDE, 0, [W::I32Const(1)], &mut code);
                vec![]
            }
            Self::Header => {
                for part in [0xaced, 5] {
                    data(
                        stream,
                        0,
                        "writeShort",
                        INT,
                        [W::I32Const(part)],
                        linker,
                        &mut code,
                    )?;
                }
                vec![]
            }
            Self::Write(shared) => object(stream, block, shared, linker, &mut code)?,
            Self::DefaultFields => graph::callback::default_fields(stream, linker, &mut code)?,
            Self::PutFields => graph::named_fields::create(stream, linker, &mut code)?,
            Self::WriteFields => graph::named_fields::write(stream, linker, &mut code)?,
            Self::WriteDescriptor => graph::write_descriptor(stream, linker, &mut code)?,
            Self::Override | Self::AnnotateClass => vec![],
            Self::RawArray => {
                let bytes = linker.classes.load("[B")?;
                nonnull(1, linker, &mut code);
                field(stream, FRAME, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(bytes),
                    W::ArrayLen,
                    W::Call(block_call(stream, "write", RANGE, linker)?),
                ]);
                vec![]
            }
            Self::Primitive(name, descriptor, arity) => {
                data(
                    stream,
                    0,
                    name,
                    descriptor,
                    (1..=arity).map(W::LocalGet),
                    linker,
                    &mut code,
                )?;
                vec![]
            }
            Self::Reset => {
                field(stream, DEPTH, 0, &mut code);
                code.push(W::If(BlockType::Empty));
                fail(Builtin::IOException, "stream active", linker, &mut code);
                code.push(W::End);
                field(stream, FRAME, 0, &mut code);
                code.push(W::LocalSet(1));
                drain(stream, 1, linker, &mut code)?;
                put(block, block::MODE, 1, [W::I32Const(0)], &mut code);
                data(
                    stream,
                    0,
                    "writeByte",
                    INT,
                    [W::I32Const(0x79)],
                    linker,
                    &mut code,
                )?;
                put(block, block::MODE, 1, [W::I32Const(1)], &mut code);
                graph::clear(stream, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Drain | Self::Flush => {
                field(stream, FRAME, 0, &mut code);
                code.push(W::LocalSet(1));
                drain(stream, 1, linker, &mut code)?;
                if !matches!(self, Self::Drain) {
                    field(block, block::TARGET, 1, &mut code);
                    code.push(W::Call(virtual_call(OUTPUT, "flush", VOID, linker)?));
                }
                vec![PAYLOAD]
            }
            Self::Close => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(protected(stream, "flush", VOID, linker)?),
                ]);
                graph::clear(stream, linker, &mut code)?;
                field(stream, FRAME, 0, &mut code);
                code.push(W::LocalSet(1));
                field(block, block::TARGET, 1, &mut code);
                code.push(W::Call(virtual_call(OUTPUT, "close", VOID, linker)?));
                vec![PAYLOAD]
            }
            Self::Protocol => protocol(stream, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn initialize<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let block = linker.builtin_instance(BLOCK);
    let data_class = linker.builtin_instance(DATA);
    let map = linker.builtin_instance(MAP);
    let bytes = linker.classes.load("[B")?;

    code.extend([
        W::LocalGet(1),
        W::I32Const(block::CAPACITY),
        W::ArrayNewDefault(bytes),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(block),
        W::LocalSet(2),
    ]);
    put(stream, FRAME, 0, [W::LocalGet(2)], code);
    code.extend([
        W::StructNewDefault(data_class),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(constructor(stream, DATA, data_class, INITIALIZE, linker)?),
    ]);
    put(stream, WRITER, 0, [W::LocalGet(3)], code);
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(3),
        W::Call(constructor(stream, MAP, map, VOID, linker)?),
    ]);
    put(stream, HANDLES, 0, [W::LocalGet(3)], code);
    code.extend([
        W::LocalGet(0),
        W::Call(protected(stream, "writeStreamHeader", VOID, linker)?),
    ]);
    put(block, block::MODE, 2, [W::I32Const(1)], code);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn object<R: Read + Seek>(
    stream: u32,
    block: u32,
    shared: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (frame, mode, error) = (2, 3, 4);
    if shared {
        field(stream, OVERRIDE, 0, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(protected(stream, "writeObjectOverride", OBJECT, linker)?),
            W::Return,
            W::End,
        ]);
    }
    field(stream, FRAME, 0, code);
    code.push(W::LocalSet(frame));
    nonnull(frame, linker, code);
    field(block, block::MODE, frame, code);
    code.push(W::LocalSet(mode));
    change_depth(stream, 1, code);
    exceptions::open_catch(code);
    drain(stream, frame, linker, code)?;
    put(block, block::MODE, frame, [W::I32Const(0)], code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(i32::from(!shared)),
        W::Call(linker.object_output_graph(graph::Helper::Value)),
    ]);
    change_depth(stream, -1, code);
    put(block, block::MODE, frame, [W::LocalGet(mode)], code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalSet(error));
    change_depth(stream, -1, code);
    put(block, block::MODE, frame, [W::LocalGet(mode)], code);
    let io = linker.classes.load_builtin(Builtin::IOException);
    field(stream, DEPTH, 0, code);
    code.extend([
        W::I32Eqz,
        W::LocalGet(error),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(error),
        W::Call(linker.object_output_graph(graph::Helper::Fatal)),
        W::End,
    ]);
    code.extend([W::LocalGet(error), W::Throw(exceptions::TAG)]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn change_depth(stream: u32, amount: i32, code: &mut Vec<W<'static>>) {
    let mut value = Vec::new();
    field(stream, DEPTH, 0, &mut value);
    value.extend([W::I32Const(amount), W::I32Add]);
    put(stream, DEPTH, 0, value, code);
}

fn protocol<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(stream, NEXT_HANDLE, 0, code);
    code.push(W::If(BlockType::Empty));
    fail(
        Builtin::IllegalStateException,
        "stream non-empty",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::Call(concat::word("unknown version: ", linker)),
        W::LocalGet(1),
        W::Call(linker.call(
            stream,
            &MethodRef {
                class: Builtin::String.name().into(),
                name: "valueOf".into(),
                descriptor: "(I)Ljava/lang/String;".into(),
            },
            false,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(2),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(2),
        code,
    );
    code.push(W::End);
    put(
        stream,
        LEGACY_PROTOCOL,
        0,
        [W::LocalGet(1), W::I32Const(1), W::I32Eq],
        code,
    );
    Ok(vec![PAYLOAD])
}

fn data<R: Read + Seek>(
    class: u32,
    stream: u32,
    name: &str,
    descriptor: &str,
    arguments: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, WRITER, stream, code);
    code.extend(arguments);
    code.push(W::Call(virtual_call(DATA, name, descriptor, linker)?));
    Ok(())
}

fn drain<R: Read + Seek>(
    stream: u32,
    frame: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(frame, linker, code);
    code.extend([
        W::LocalGet(frame),
        W::Call(block_call(stream, "drain", VOID, linker)?),
    ]);
    Ok(())
}

fn put(
    class: u32,
    member: u32,
    receiver: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(receiver), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: member,
    });
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn fail<R: Read + Seek>(
    class: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let text = concat::word(message, linker);
    exceptions::throw_new_with_message(linker.exception(class), W::Call(text), code);
}

fn constructor<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    class: u32,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .construct(
            caller,
            &MethodRef {
                class: owner.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .expect("object stream support constructor"))
}

fn protected<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &MethodRef {
                class: STREAM.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}

fn block_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &MethodRef {
                class: BLOCK.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}
