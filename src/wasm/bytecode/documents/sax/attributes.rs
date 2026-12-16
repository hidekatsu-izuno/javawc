//! Read-only SAX attributes packed after the element's names.

use super::*;

const NAME: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const EXPANDED: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const INDEX: &str = "(I)Ljava/lang/String;";
const NAMED_INDEX: &str = "(Ljava/lang/String;)I";
const EXPANDED_INDEX: &str = "(Ljava/lang/String;Ljava/lang/String;)I";
const FIRST: i32 = 3;
const WIDTH: i32 = 4;
const URI: i32 = 0;
const LOCAL: i32 = 1;
const QNAME: i32 = 2;
const VALUE: i32 = 3;
const TYPE: i32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    Length,
    At(i32),
    Index(bool),
    Named(bool, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SaxAttributes | SaxAttributesImpl, "getLength", "()I") => Self::Length,
        (SaxAttributes | SaxAttributesImpl, "getURI", INDEX) => Self::At(URI),
        (SaxAttributes | SaxAttributesImpl, "getLocalName", INDEX) => Self::At(LOCAL),
        (SaxAttributes | SaxAttributesImpl, "getQName", INDEX) => Self::At(QNAME),
        (SaxAttributes | SaxAttributesImpl, "getType", INDEX) => Self::At(TYPE),
        (SaxAttributes | SaxAttributesImpl, "getValue", INDEX) => Self::At(VALUE),
        (SaxAttributes | SaxAttributesImpl, "getIndex", NAMED_INDEX | EXPANDED_INDEX) => Self::Index(descriptor == EXPANDED_INDEX),
        (SaxAttributes | SaxAttributesImpl, "getType" | "getValue", NAME | EXPANDED) =>
            Self::Named(descriptor == EXPANDED, name == "getType"),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        let len = |code: &mut Vec<W<'static>>| {
            field(class, 0, 0, code);
            code.extend([
                cast(array),
                W::ArrayLen,
                W::I32Const(FIRST),
                W::I32Sub,
                W::I32Const(2),
                W::I32ShrU,
            ]);
        };
        match self {
            Self::Length => len(code),
            Self::At(slot) => {
                code.push(W::LocalGet(1));
                len(code);
                code.extend([
                    W::I32GeU,
                    W::If(BlockType::Result(PAYLOAD)),
                    NO_REF,
                    W::Else,
                ]);
                if slot == TYPE {
                    // A missing flag string denotes an untyped CDATA row.
                    field(class, 0, 0, code);
                    code.extend([
                        cast(array),
                        W::ArrayLen,
                        W::I32Const(3),
                        W::I32And,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    field(class, 0, 0, code);
                    code.push(cast(array));
                    field(class, 0, 0, code);
                    code.extend([
                        cast(array),
                        W::ArrayLen,
                        W::I32Const(1),
                        W::I32Sub,
                        W::ArrayGet(array),
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
                        W::I32Const(i32::from(b'0')),
                        W::I32Sub,
                        W::I32Const(2),
                        W::I32ShrU,
                        W::LocalSet(1),
                    ]);
                    for (id, name) in abi::ATTRIBUTE_TYPES.iter().enumerate().skip(1) {
                        code.extend([
                            W::LocalGet(1),
                            W::I32Const(id as i32),
                            W::I32Eq,
                            W::If(BlockType::Empty),
                            W::Call(concat::word(name, linker)),
                            W::Return,
                            W::End,
                        ]);
                    }
                    code.push(W::End);
                    code.push(W::Call(crate::wasm::bytecode::concat::word(
                        "CDATA", linker,
                    )));
                } else {
                    item(class, array, 1, slot, code);
                }
                code.push(W::End);
            }
            Self::Named(expanded, type_name) => {
                let lookup = call(
                    SaxAttributes,
                    "getIndex",
                    if expanded {
                        EXPANDED_INDEX
                    } else {
                        NAMED_INDEX
                    },
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(0), W::LocalGet(1)]);
                if expanded {
                    code.push(W::LocalGet(2));
                }
                code.extend([
                    W::Call(lookup),
                    W::Call(call(
                        SaxAttributes,
                        if type_name { "getType" } else { "getValue" },
                        INDEX,
                        linker,
                    )?),
                ]);
            }
            Self::Index(expanded) => {
                let index = if expanded { 3 } else { 2 };
                let bound = index + 1;
                let equals = linker.string_equals();
                len(code);
                code.extend([
                    W::LocalSet(bound),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(index),
                    W::LocalGet(bound),
                    W::I32GeU,
                    W::BrIf(1),
                ]);
                for (arg, slot) in if expanded {
                    &[(1, URI), (2, LOCAL)][..]
                } else {
                    &[(1, QNAME)][..]
                } {
                    item(class, array, index, *slot, code);
                    code.extend([W::LocalGet(*arg), W::Call(equals)]);
                }
                if expanded {
                    code.push(W::I32And);
                }
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(index),
                    W::Return,
                    W::End,
                    W::LocalGet(index),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(index),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::I32Const(-1),
                ]);
                return Ok(vec![ValType::I32; 2]);
            }
        }
        Ok(Vec::new())
    }
}

fn item(class: u32, array: u32, index: u32, slot: i32, code: &mut Vec<W<'static>>) {
    field(class, 0, 0, code);
    code.extend([
        cast(array),
        W::LocalGet(index),
        W::I32Const(WIDTH),
        W::I32Mul,
        W::I32Const(FIRST + slot),
        W::I32Add,
        W::ArrayGet(array),
    ]);
}
