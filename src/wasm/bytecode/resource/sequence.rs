//! Sequential composition of Java InputStreams through a live Enumeration.

use super::*;
use crate::{
    java::classfile::{FINAL, PRIVATE, PUBLIC},
    wasm::bytecode::{
        collections::Class as Collection,
        concat,
        documents::{cast, field, virtual_call},
        instant,
    },
};

const STREAM: Builtin = Builtin::InputStream;
const THIS: Builtin = Builtin::SequenceInputStream;
const ENUM: Builtin = Builtin::Collections(Collection::Enumeration);

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];
pub(in crate::wasm::bytecode) const ELEMENTS: u32 = 0;
pub(in crate::wasm::bytecode) const CURRENT: u32 = 1;
const SINGLE: &str = "()I";
const RANGE: &str = "([BII)I";
const TRANSFER: &str = "(Ljava/io/OutputStream;)J";
const VOID: &str = "()V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Advance,
    Peek,
    Available,
    Read(bool),
    Close,
    Transfer,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "(Ljava/util/Enumeration;)V", Self::Init(false)),
        (
            "<init>",
            "(Ljava/io/InputStream;Ljava/io/InputStream;)V",
            Self::Init(true),
        ),
        ("nextStream", VOID, Self::Advance),
        ("peekNextStream", VOID, Self::Peek),
        ("available", SINGLE, Self::Available),
        ("read", SINGLE, Self::Read(false)),
        ("read", RANGE, Self::Read(true)),
        ("close", VOID, Self::Close),
        ("transferTo", TRANSFER, Self::Transfer),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Advance => FINAL,
            Self::Peek => PRIVATE,
            _ => PUBLIC,
        }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Transfer => 21,
            Self::Peek => 11,
            _ => 8,
        }
    }

    pub fn throws_io(self) -> bool {
        !matches!(self, Self::Init(_) | Self::Peek)
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init(pair) => init(class, pair, linker, &mut code)?,
            Self::Advance => {
                field(class, CURRENT, 0, &mut code);
                code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                field(class, CURRENT, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(STREAM, "close", VOID, linker)?),
                    W::End,
                ]);
                peek(class, 1, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Peek => {
                peek(class, 1, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Available => {
                field(class, CURRENT, 0, &mut code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(class, CURRENT, 0, &mut code);
                code.push(W::Call(virtual_call(STREAM, "available", SINGLE, linker)?));
                vec![]
            }
            Self::Read(range) => read(class, range, linker, &mut code)?,
            Self::Close => close(class, linker, &mut code)?,
            Self::Transfer => transfer(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn init<R: Read + Seek>(
    class: u32,
    pair: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    receiver(class, code);
    code.push(W::LocalGet(1));
    if pair {
        let array = linker.classes.load("[Ljava/io/InputStream;")?;
        let as_list = instant::static_call(
            class,
            Builtin::Streams(super::super::streams::Class::Arrays),
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            linker,
        )?;
        let enumeration = instant::static_call(
            class,
            Builtin::Collections(Collection::Collections),
            "enumeration",
            "(Ljava/util/Collection;)Ljava/util/Enumeration;",
            linker,
        )?;
        code.extend([
            W::LocalGet(2),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 2,
            },
            W::Call(as_list),
            W::Call(enumeration),
        ]);
    }
    code.push(store(class, ELEMENTS));
    peek(class, if pair { 3 } else { 2 }, linker, code)?;
    Ok(vec![PAYLOAD])
}

fn peek<R: Read + Seek>(
    class: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let has_next = virtual_call(ENUM, "hasMoreElements", "()Z", linker)?;
    let next = virtual_call(ENUM, "nextElement", "()Ljava/lang/Object;", linker)?;
    field(class, ELEMENTS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    let null = linker.exception(Builtin::NullPointerException);
    if linker.classes.target_release() >= 17 {
        let details = concat::word(
            "Cannot invoke \"java.util.Enumeration.hasMoreElements()\" because \"this.e\" is null",
            linker,
        );
        exceptions::throw_new_with_message(null, W::Call(details), code);
    } else {
        code.extend(exceptions::throw_new(null));
    }
    code.push(W::End);
    field(class, ELEMENTS, 0, code);
    code.extend([W::Call(has_next), W::If(BlockType::Empty)]);
    receiver(class, code);
    field(class, ELEMENTS, 0, code);
    code.push(W::Call(next));
    let stream = linker.classes.load_builtin(STREAM);
    linker.checked_cast(stream, temp, code);
    code.push(store(class, CURRENT));
    field(class, CURRENT, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(null));
    code.extend([W::End, W::Else]);
    receiver(class, code);
    code.extend([W::RefNull(NULL_REF), store(class, CURRENT), W::End]);
    Ok(())
}

fn next_stream<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    let method = MethodRef {
        class: THIS.name().into(),
        name: "nextStream".into(),
        descriptor: VOID.into(),
    };
    Ok(linker.special_call(class, &method, false)?.0)
}

fn read<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let end = if range { 5 } else { 1 };
    let next = next_stream(class, linker)?;
    let read = virtual_call(STREAM, "read", if range { RANGE } else { SINGLE }, linker)?;
    if range {
        // An exhausted sequence returns EOF before it examines the buffer arguments.
        field(class, CURRENT, 0, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]);
        let null = linker.exception(Builtin::NullPointerException);
        super::stream::buffer_capacity(4, null, code);
        if linker.classes.target_release() >= 21 {
            let check = instant::static_call(
                class,
                Builtin::Objects,
                "checkFromIndexSize",
                "(III)I",
                linker,
            )?;
            code.extend([
                W::LocalGet(2),
                W::LocalGet(3),
                W::LocalGet(4),
                W::Call(check),
                W::Drop,
            ]);
        } else {
            let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
            super::stream::check_buffer(2, 3, 4, bounds, code);
        }
        code.extend([
            W::LocalGet(3),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }

    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, CURRENT, 0, code);
    code.extend([W::RefIsNull, W::BrIf(1)]);
    field(class, CURRENT, 0, code);
    if range {
        code.extend((1..=3).map(W::LocalGet));
    }
    code.extend([
        W::Call(read),
        W::LocalTee(end),
        W::I32Const(if range { 0 } else { -1 }),
        if range { W::I32GtS } else { W::I32Ne },
        W::If(BlockType::Empty),
        W::LocalGet(end),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(next),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(-1),
    ]);
    Ok(vec![ValType::I32; if range { 2 } else { 1 }])
}

fn close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() < 17 {
        let next = next_stream(class, linker)?;
        code.extend([W::Loop(BlockType::Empty), W::LocalGet(0), W::Call(next)]);
        field(class, CURRENT, 0, code);
        code.extend([W::RefIsNull, W::I32Eqz, W::BrIf(0), W::End]);
        return Ok(vec![]);
    }

    const PRIMARY: u32 = 1;
    const FAILURE: u32 = 2;
    const TEMP: u32 = 3;
    let io = linker.exception(Builtin::IOException);
    let close = virtual_call(STREAM, "close", VOID, linker)?;
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, CURRENT, 0, code);
    code.extend([W::RefIsNull, W::BrIf(1), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    field(class, CURRENT, 0, code);
    code.extend([W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::LocalSet(PRIMARY),
        W::Else,
        W::LocalGet(PRIMARY),
        W::LocalGet(FAILURE),
        W::Call(suppress),
        W::End,
        W::End,
    ]);
    peek(class, TEMP, linker, code)?;
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PRIMARY),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn transfer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TOTAL: u32 = 2;
    const COUNT: u32 = 3;
    const SUM: u32 = 4;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let error = linker.exception(Builtin::NullPointerException);
    let details = concat::word("out", linker);
    exceptions::throw_new_with_message(error, W::Call(details), code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(class).1),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
    ]);
    let base = MethodRef {
        class: STREAM.name().into(),
        name: "transferTo".into(),
        descriptor: TRANSFER.into(),
    };
    code.extend([
        W::Call(linker.special_call(class, &base, false)?.0),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    let transfer = virtual_call(STREAM, "transferTo", TRANSFER, linker)?;
    let next = next_stream(class, linker)?;
    field(class, CURRENT, 0, code);
    code.extend([W::RefIsNull, W::BrIf(1)]);
    field(class, CURRENT, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(transfer),
        W::LocalSet(COUNT),
        W::LocalGet(TOTAL),
        W::I64Const(i64::MAX),
        W::I64Ne,
        W::If(BlockType::Empty),
        W::LocalGet(TOTAL),
        W::LocalGet(COUNT),
        W::I64Add,
        W::LocalSet(SUM),
        // The sign bit changes relative to both operands only on signed overflow.
        W::I64Const(i64::MAX),
        W::LocalGet(SUM),
        W::LocalGet(TOTAL),
        W::LocalGet(SUM),
        W::I64Xor,
        W::LocalGet(COUNT),
        W::LocalGet(SUM),
        W::I64Xor,
        W::I64And,
        W::I64Const(0),
        W::I64LtS,
        W::Select,
        W::LocalSet(TOTAL),
        W::End,
        W::LocalGet(0),
        W::Call(next),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
    ]);
    Ok(vec![ValType::I64; 3])
}

fn receiver(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
}

fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
