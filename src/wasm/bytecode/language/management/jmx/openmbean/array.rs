//! ArrayType flattens nested array descriptors to a rank and a leaf OpenType.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections, instant::static_call};
mod init;
pub(super) use init::wire;
mod value;
const DIM: u32 = 4;
const ELEMENT: u32 = 5;
const PRIM: u32 = 6;
const INT: ValType = ValType::I32;
const OPEN: Builtin = builtin(OpenType);
const THIS: Builtin = builtin(ArrayType);
const STANDARD: &str = "(ILjavax/management/openmbean/OpenType;)V";
const SIMPLE: &str = "(Ljavax/management/openmbean/SimpleType;Z)V";
const COMPONENT: &str = "()Ljava/lang/Class;";
const ELEMENT_TYPE: &str = "()Ljavax/management/openmbean/OpenType;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(bool),
    Factory(bool),
    Value,
    Assign,
    Equal,
    Hash,
    Text,
}

fn number<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )
}
pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Init(simple) => return init::emit(simple, class, l, c),
        Op::Factory(primitive) => return init::factory(primitive, class, l, c),
        Op::Value => return value::emit(class, l, c),
        Op::Equal | Op::Assign => {
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            composite::reject(c);
            if matches!(op, Op::Equal) {
                field(class, DIM, 0, c);
                field(class, DIM, 1, c);
                c.push(W::I32Eq);
                composite::reject(c);
                field(class, ELEMENT, 0, c);
                field(class, ELEMENT, 1, c);
                c.push(W::Call(virtual_call(OPEN, "equals", TEST, l)?));
                composite::reject(c);
                field(class, PRIM, 0, c);
                field(class, PRIM, 1, c);
                c.push(W::I32Eq);
            } else {
                for (name, desc) in [("getDimension", "()I"), ("isPrimitiveArray", "()Z")] {
                    let get = virtual_call(THIS, name, desc, l)?;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(get),
                        W::LocalGet(0),
                        W::Call(get),
                        W::I32Eq,
                    ]);
                    composite::reject(c);
                }
                // ArrayType asks the candidate's element type to accept the declared one.
                let get = virtual_call(THIS, "getElementOpenType", ELEMENT_TYPE, l)?;
                c.extend([
                    W::LocalGet(1),
                    W::Call(get),
                    W::LocalGet(0),
                    W::Call(get),
                    W::Call(composite::assign(class, OpenType, l)?),
                ]);
            }
        }
        Op::Hash => {
            field(class, DIM, 0, c);
            field(class, ELEMENT, 0, c);
            c.extend([
                W::Call(virtual_call(OPEN, "hashCode", "()I", l)?),
                W::I32Add,
            ]);
            field(class, PRIM, 0, c);
            c.extend([
                W::If(BlockType::Result(INT)),
                W::I32Const(1231),
                W::Else,
                W::I32Const(1237),
                W::End,
                W::I32Add,
            ]);
        }
        Op::Text => {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::Object, "getClass", COMPONENT, l)?),
                W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                W::Call(word("(name=", l)),
                W::LocalGet(0),
                W::Call(virtual_call(OPEN, "getTypeName", TEXT, l)?),
                W::Call(word(",dimension=", l)),
            ]);
            field(class, DIM, 0, c);
            c.extend([
                W::Call(number(class, l)?),
                W::Call(l.concatenate_strings(5)),
                W::Call(word(",elementType=", l)),
            ]);
            field(class, ELEMENT, 0, c);
            c.extend([
                W::Call(virtual_call(OPEN, "toString", TEXT, l)?),
                W::Call(word(",primitiveArray=", l)),
            ]);
            field(class, PRIM, 0, c);
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("true", l)),
                W::Else,
                W::Call(word("false", l)),
                W::End,
                W::Call(word(")", l)),
                W::Call(l.concatenate_strings(6)),
            ]);
        }
    }
    Ok(vec![])
}
