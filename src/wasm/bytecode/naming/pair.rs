use wasm_encoder::BlockType;

use crate::wasm::bytecode::{
    builder::TextBuilder,
    concat::{object_string, word},
    exceptions,
    link::NULL_REF,
};

use super::*;

pub(super) const NAME: u32 = 0;
pub(super) const CLASS: u32 = 1;
pub(super) const FULL_NAME: u32 = 2;
pub(super) const RELATIVE: u32 = 3;
pub(super) const OBJECT_FIELD: u32 = 4;

pub(super) const FIELDS: [(u32, u16, &str, &str); 4] = [
    (NAME, PRIVATE, "name", STR),
    (CLASS, PRIVATE, "className", STR),
    (FULL_NAME, PRIVATE, "fullName", STR),
    (RELATIVE, PRIVATE, "isRel", "Z"),
];
pub(super) const BINDING_FIELDS: [(u32, u16, &str, &str); 1] =
    [(OBJECT_FIELD, PRIVATE, "boundObj", "Ljava/lang/Object;")];

const PAIR: Builtin = Builtin::Naming(NameClassPair);
const BINDING: Builtin = Builtin::Naming(Binding);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    PairInit(bool),
    BindingInit { named: bool, relative: bool },
    Set(u32),
    FullName,
    PairText,
    BindingText,
    BindingClass,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::PairInit(relative) => {
                initialize(class, W::LocalGet(2), relative.then_some(3), code);
                Ok(Vec::new())
            }
            Self::BindingInit { named, relative } => {
                let object = if named { 3 } else { 2 };
                let class_name = if named {
                    W::LocalGet(2)
                } else {
                    W::RefNull(NULL_REF)
                };
                initialize(class, class_name, relative.then_some(object + 1), code);
                code.extend(set(class, OBJECT_FIELD, W::LocalGet(object)));
                Ok(Vec::new())
            }
            Self::Set(index) => {
                code.extend(set(class, index, W::LocalGet(1)));
                Ok(Vec::new())
            }
            Self::FullName => {
                let error = linker.exception(Builtin::UnsupportedOperationException);
                code.extend(get(class, FULL_NAME, 0));
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(error));
                code.extend([W::End, W::LocalGet(1)]);
                Ok(vec![PAYLOAD])
            }
            Self::PairText => pair_text(linker, code),
            Self::BindingText => binding_text(class, linker, code),
            Self::BindingClass => binding_class(class, linker, code),
        }
    }
}

fn initialize(
    class: u32,
    class_name: W<'static>,
    relative_argument: Option<u32>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(set(class, NAME, W::LocalGet(1)));
    code.extend(set(class, CLASS, class_name));
    code.extend(set(
        class,
        RELATIVE,
        relative_argument.map_or(W::I32Const(1), W::LocalGet),
    ));
}

fn pair_text<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builder = TextBuilder::start(1, linker, code)?;
    let relative = call(PAIR, "isRelative", "()Z", linker)?;
    builder.append(
        [
            W::LocalGet(0),
            W::Call(relative),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("", linker)),
            W::Else,
            W::Call(word("(not relative)", linker)),
            W::End,
        ],
        code,
    );
    let name = call(PAIR, "getName", GET_STRING, linker)?;
    let class = call(PAIR, "getClassName", GET_STRING, linker)?;
    builder.append([W::LocalGet(0), W::Call(name)], code);
    builder.append([W::Call(word(": ", linker))], code);
    builder.append([W::LocalGet(0), W::Call(class)], code);
    builder.finish(code);
    Ok(vec![PAYLOAD])
}

fn binding_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (base, _) = linker.special_call(class, &method(PAIR, "toString", GET_STRING), false)?;
    let object = call(BINDING, "getObject", GET_OBJECT, linker)?;
    let builder = TextBuilder::start(1, linker, code)?;
    builder.append([W::LocalGet(0), W::Call(base)], code);
    builder.append([W::Call(word(":", linker))], code);
    code.extend([W::LocalGet(0), W::Call(object), W::LocalSet(2)]);
    let mut value = Vec::new();
    object_string(2, linker, &mut value)?;
    builder.append(value, code);
    builder.finish(code);
    Ok(vec![PAYLOAD; 2])
}

fn binding_class<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get_class = call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let get_name = call(Builtin::Class, "getName", GET_STRING, linker)?;
    code.extend(get(class, CLASS, 0));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, OBJECT_FIELD, 0));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(1),
        W::Call(get_class),
        W::Call(get_name),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}
