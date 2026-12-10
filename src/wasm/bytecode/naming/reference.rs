//! Ordered Reference addresses backed by java.util.Vector.

use wasm_encoder::BlockType;

use crate::wasm::bytecode::{builder::TextBuilder, collections, concat::word, link::NULL_REF};

use super::*;

const VECTOR: Builtin = Builtin::Collections(collections::Class::Vector);
const ENUMERATION: Builtin = Builtin::Collections(collections::Class::Enumeration);
const REFERENCE: Builtin = Builtin::Naming(Reference);
const ADDRESS: Builtin = Builtin::Naming(RefAddr);
const ELEMENT_AT: &str = "(I)Ljava/lang/Object;";
const APPEND: &str = "(Ljava/lang/Object;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Construct { address: bool, factory: bool },
    At,
    Find,
    Addresses,
    Size,
    Add(bool),
    Remove,
    Clear,
    Equals,
    Hash,
    Text,
    Clone,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Construct { address, factory } => {
                code.extend(set(class, CLASS_NAME, W::LocalGet(1)));
                code.extend([W::LocalGet(0), cast(class)]);
                let vector = 2 + u32::from(address) + 2 * u32::from(factory);
                new_vector(vector, linker, code)?;
                code.push(W::StructSet {
                    struct_type_index: class,
                    field_index: ADDRESSES,
                });
                if address {
                    code.extend([
                        W::LocalGet(vector),
                        W::LocalGet(2),
                        W::Call(call(VECTOR, "addElement", APPEND, linker)?),
                    ]);
                }
                if factory {
                    let first = 2 + u32::from(address);
                    code.extend(set(class, FACTORY, W::LocalGet(first)));
                    code.extend(set(class, LOCATION, W::LocalGet(first + 1)));
                }
                Ok(vec![PAYLOAD])
            }
            Self::Find => find(class, linker, code),
            Self::Equals => equals(class, linker, code),
            Self::Hash => hash(class, linker, code),
            Self::Text => text(class, linker, code),
            Self::Clone => clone(class, linker, code),
            other => {
                code.extend(get(class, ADDRESSES, 0));
                match other {
                    Self::At => {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(call(VECTOR, "elementAt", ELEMENT_AT, linker)?),
                        ]);
                        let addr = linker.classes.load_builtin(ADDRESS);
                        linker.checked_cast(addr, 2, code);
                        return Ok(vec![PAYLOAD]);
                    }
                    Self::Addresses => {
                        code.push(W::Call(call(VECTOR, "elements", GET_ENUMERATION, linker)?))
                    }
                    Self::Size => code.push(W::Call(call(VECTOR, "size", "()I", linker)?)),
                    Self::Add(false) => code.extend([
                        W::LocalGet(1),
                        W::Call(call(VECTOR, "addElement", APPEND, linker)?),
                    ]),
                    Self::Add(true) => code.extend([
                        W::LocalGet(2),
                        W::LocalGet(1),
                        W::Call(call(
                            VECTOR,
                            "insertElementAt",
                            "(Ljava/lang/Object;I)V",
                            linker,
                        )?),
                    ]),
                    Self::Remove => {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(call(VECTOR, "elementAt", ELEMENT_AT, linker)?),
                        ]);
                        code.extend(get(class, ADDRESSES, 0));
                        code.extend([
                            W::LocalGet(1),
                            W::Call(call(VECTOR, "removeElementAt", "(I)V", linker)?),
                        ]);
                    }
                    Self::Clear => code.extend([
                        W::I32Const(0),
                        W::Call(call(VECTOR, "setSize", "(I)V", linker)?),
                    ]),
                    _ => unreachable!("Reference vector operation"),
                }
                Ok(Vec::new())
            }
        }
    }
}

fn new_vector<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(VECTOR);
    let constructor = linker
        .construct(OBJECT, &method(VECTOR, "<init>", "()V"), class, class)?
        .expect("Vector constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(local),
        W::Call(constructor),
        W::LocalGet(local),
    ]);
    Ok(())
}

fn find<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 2;
    const INDEX: u32 = 3;
    const CURRENT: u32 = 4;
    let size = call(VECTOR, "size", "()I", linker)?;
    let at = call(VECTOR, "elementAt", ELEMENT_AT, linker)?;
    let compare = call(
        Builtin::String,
        "compareTo",
        "(Ljava/lang/String;)I",
        linker,
    )?;
    let get_type = call(ADDRESS, "getType", GET_STRING, linker)?;
    let addr = linker.classes.load_builtin(ADDRESS);
    code.extend(get(class, ADDRESSES, 0));
    code.extend([
        W::Call(size),
        W::LocalSet(LENGTH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    code.extend(get(class, ADDRESSES, 0));
    code.extend([W::LocalGet(INDEX), W::Call(at)]);
    linker.checked_cast(addr, CURRENT, code);
    code.extend([
        W::Call(get_type),
        W::LocalGet(1),
        W::Call(compare),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string_equals = call(Builtin::String, "equals", EQUALS, linker)?;
    let size = call(REFERENCE, "size", "()I", linker)?;
    let all = call(REFERENCE, "getAll", GET_ENUMERATION, linker)?;
    let more = call(ENUMERATION, "hasMoreElements", "()Z", linker)?;
    let next = call(ENUMERATION, "nextElement", GET_OBJECT, linker)?;
    let equals = call(Builtin::Object, "equals", EQUALS, linker)?;
    let address = linker.classes.load_builtin(ADDRESS);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
    ]);
    return_false_if(code);
    code.extend(get(class, CLASS_NAME, 1));
    code.extend(get(class, CLASS_NAME, 0));
    code.extend([W::Call(string_equals), W::I32Eqz]);
    return_false_if(code);
    code.extend([
        W::LocalGet(1),
        W::Call(size),
        W::LocalGet(0),
        W::Call(size),
        W::I32Ne,
    ]);
    return_false_if(code);
    code.extend([
        W::LocalGet(0),
        W::Call(all),
        W::LocalSet(2),
        W::LocalGet(1),
        W::Call(all),
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(next),
    ]);
    linker.checked_cast(address, 4, code);
    code.extend([W::LocalGet(3), W::Call(next), W::Call(equals), W::I32Eqz]);
    return_false_if(code);
    code.extend([W::Br(0), W::End, W::End, W::I32Const(1)]);
    Ok(vec![PAYLOAD; 3])
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string_hash = call(Builtin::String, "hashCode", "()I", linker)?;
    let all = call(REFERENCE, "getAll", GET_ENUMERATION, linker)?;
    let more = call(ENUMERATION, "hasMoreElements", "()Z", linker)?;
    let next = call(ENUMERATION, "nextElement", GET_OBJECT, linker)?;
    let hash = call(Builtin::Object, "hashCode", "()I", linker)?;
    let address = linker.classes.load_builtin(ADDRESS);
    code.extend(get(class, CLASS_NAME, 0));
    code.extend([
        W::Call(string_hash),
        W::LocalSet(1),
        W::LocalGet(0),
        W::Call(all),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(next),
    ]);
    linker.checked_cast(address, 3, code);
    code.extend([
        W::Call(hash),
        W::I32Add,
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builder = TextBuilder::start(1, linker, code)?;
    builder.append([W::Call(word("Reference Class Name: ", linker))], code);
    builder.append(get(class, CLASS_NAME, 0), code);
    builder.append([W::Call(word("\n", linker))], code);
    let size = call(VECTOR, "size", "()I", linker)?;
    let at = call(REFERENCE, "get", GET_ADDRESS, linker)?;
    let string = call(Builtin::Object, "toString", GET_STRING, linker)?;
    code.extend(get(class, ADDRESSES, 0));
    code.extend([
        W::Call(size),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::I32GeU,
        W::BrIf(1),
    ]);
    builder.append(
        [W::LocalGet(0), W::LocalGet(3), W::Call(at), W::Call(string)],
        code,
    );
    code.extend([
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    builder.finish(code);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn clone<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let instance = linker.builtin_instance(REFERENCE);
    let all = call(REFERENCE, "getAll", GET_ENUMERATION, linker)?;
    let more = call(ENUMERATION, "hasMoreElements", "()Z", linker)?;
    let next = call(ENUMERATION, "nextElement", GET_OBJECT, linker)?;
    let append = call(VECTOR, "addElement", APPEND, linker)?;
    let address = linker.classes.load_builtin(ADDRESS);
    code.extend(get(class, CLASS_NAME, 0));
    new_vector(1, linker, code)?;
    code.extend(get(class, FACTORY, 0));
    code.extend(get(class, LOCATION, 0));
    code.extend([
        W::StructNew(instance),
        W::LocalSet(2),
        W::LocalGet(0),
        W::Call(all),
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(3),
        W::Call(next),
    ]);
    linker.checked_cast(address, 4, code);
    code.extend([W::Call(append), W::Br(0), W::End, W::End, W::LocalGet(2)]);
    Ok(vec![PAYLOAD; 4])
}

fn return_false_if(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}
