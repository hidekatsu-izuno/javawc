//! String and binary reference addresses.

use wasm_encoder::BlockType;

use crate::wasm::bytecode::{boxing::Primitive, builder::TextBuilder, concat::word, exceptions};

use super::*;

const ADDRESS: Builtin = Builtin::Naming(RefAddr);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Type,
    String,
    Binary(bool),
    Equals(bool),
    Hash(bool),
    Text(bool),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Type => {
                code.extend(set(class, ADDRESS_TYPE, W::LocalGet(1)));
                Ok(Vec::new())
            }
            Self::String => {
                initialize_type(class, linker, code)?;
                code.extend(set(class, CONTENT, W::LocalGet(2)));
                Ok(Vec::new())
            }
            Self::Binary(range) => binary(class, range, linker, code),
            Self::Equals(bytes) => equals(class, bytes, linker, code),
            Self::Hash(false) => hash(class, linker, code),
            Self::Hash(true) => binary_hash(class, linker, code),
            Self::Text(bytes) => text(class, bytes, linker, code),
        }
    }
}

fn initialize_type<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parent = linker.classes.load_builtin(ADDRESS);
    let constructor = linker
        .construct(
            class,
            &method(ADDRESS, "<init>", "(Ljava/lang/String;)V"),
            parent,
            class,
        )?
        .expect("RefAddr constructor");
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(constructor)]);
    Ok(())
}

fn binary<R: Read + Seek>(
    class: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let (copy, length) = if range { (5, 4) } else { (3, 4) };
    if !range {
        code.push(W::LocalGet(2));
        exceptions::check_nonnull(code, 2, linker.exception(Builtin::NullPointerException));
        code.extend([cast(bytes), W::ArrayLen, W::LocalSet(length)]);
    }
    initialize_type(class, linker, code)?;
    if range {
        code.extend([
            W::LocalGet(length),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NegativeArraySizeException),
        ));
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(length),
        W::ArrayNewDefault(bytes),
        W::LocalSet(copy),
    ]);
    code.extend(set(class, CONTENT, W::LocalGet(copy)));
    let arraycopy = static_call(
        Builtin::System,
        "arraycopy",
        "(Ljava/lang/Object;ILjava/lang/Object;II)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(2),
        if range {
            W::LocalGet(3)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(copy),
        W::I32Const(0),
        W::LocalGet(length),
        W::Call(arraycopy),
    ]);
    Ok(if range {
        vec![PAYLOAD]
    } else {
        vec![PAYLOAD, ValType::I32]
    })
}

fn equals<R: Read + Seek>(
    class: u32,
    binary: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let compare = call(
        Builtin::String,
        "compareTo",
        "(Ljava/lang/String;)I",
        linker,
    )?;
    code.extend(get(class, ADDRESS_TYPE, 0));
    code.extend(get(class, ADDRESS_TYPE, 1));
    code.extend([
        W::Call(compare),
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    if binary {
        let arrays = Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays);
        let equals = static_call(arrays, "equals", "([B[B)Z", linker)?;
        code.extend(get(class, CONTENT, 0));
        code.extend(get(class, CONTENT, 1));
        code.push(W::Call(equals));
        return Ok(Vec::new());
    }

    let content = call(ADDRESS, "getContent", GET_OBJECT, linker)?;
    let equals = call(Builtin::Object, "equals", EQUALS, linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(content),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(content),
        W::LocalTee(3),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(equals),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let content = call(ADDRESS, "getContent", GET_OBJECT, linker)?;
    let string_hash = call(Builtin::String, "hashCode", "()I", linker)?;
    let hash = call(Builtin::Object, "hashCode", "()I", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(content),
        W::RefIsNull,
        W::LocalSet(1),
    ]);
    code.extend(get(class, ADDRESS_TYPE, 0));
    code.extend([
        W::Call(string_hash),
        W::LocalGet(1),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(content),
        W::Call(hash),
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Add,
    ]);
    Ok(vec![ValType::I32])
}

fn binary_hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let hash = call(Builtin::String, "hashCode", "()I", linker)?;
    code.extend(get(class, ADDRESS_TYPE, 0));
    code.extend([W::Call(hash), W::LocalSet(1)]);
    code.extend(get(class, CONTENT, 0));
    code.extend([
        W::LocalTee(2),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(3),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        cast(bytes),
        W::LocalGet(4),
        W::ArrayGetS(bytes),
        W::I32Add,
        W::LocalSet(1),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32, ValType::I32])
}

fn text<R: Read + Seek>(
    class: u32,
    binary: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builder = TextBuilder::start(1, linker, code)?;
    let (start, content) = if binary {
        ("Address Type: ", "\nAddressContents: ")
    } else {
        ("Type: ", "\nContent: ")
    };
    builder.append([W::Call(word(start, linker))], code);
    builder.append(get(class, ADDRESS_TYPE, 0), code);
    builder.append([W::Call(word(content, linker))], code);
    if !binary {
        let addr_content = call(ADDRESS, "getContent", GET_OBJECT, linker)?;
        let string = static_call(
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            linker,
        )?;
        builder.append(
            [W::LocalGet(0), W::Call(addr_content), W::Call(string)],
            code,
        );
        builder.append([W::Call(word("\n", linker))], code);
        builder.finish(code);
        return Ok(vec![PAYLOAD]);
    }

    let bytes = linker.classes.load("[B")?;
    let hex = static_call(
        Builtin::Wrapper(Primitive::Int),
        "toHexString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    code.extend(get(class, CONTENT, 0));
    code.extend([
        W::LocalTee(2),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(3),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(4),
        W::I32Const(32),
        W::I32GeU,
        W::BrIf(1),
    ]);
    builder.append(
        [
            W::LocalGet(2),
            cast(bytes),
            W::LocalGet(4),
            W::ArrayGetS(bytes),
            W::Call(hex),
        ],
        code,
    );
    builder.append([W::Call(word(" ", linker))], code);
    code.extend([
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
        W::I32Const(32),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    builder.append([W::Call(word(" ...\n", linker))], code);
    code.push(W::End);
    builder.finish(code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
