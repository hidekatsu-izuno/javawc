//! Typed constant-pool views shared by ldc and ConstantValue attributes.
use super::*;
use crate::wasm::bytecode::Code;
use crate::wasm::bytecode::{boxing::Primitive, documents::throw, opcodes};
use W::*;

pub(super) const NAMES: [&str; 5] = [
    "java/lang/classfile/constantpool/IntegerEntry",
    "java/lang/classfile/constantpool/LongEntry",
    "java/lang/classfile/constantpool/FloatEntry",
    "java/lang/classfile/constantpool/DoubleEntry",
    "java/lang/classfile/constantpool/StringEntry",
];

#[derive(Clone, Copy)]
pub(crate) enum Op {
    Attribute,
    Factory(bool),
    Type,
}

fn query(class: u32, property: i32, c: &mut Code) {
    field(class, 1, 0, c);
    c.extend([
        RefAsNonNull,
        I32Const(abi::FIELD_CONSTANT),
        I32Const(property),
    ]);
    field(class, 3, 0, c);
}
pub(super) fn number<R: Read + Seek>(class: u32, property: i32, l: &mut Linker<R>, c: &mut Code) {
    query(class, property, c);
    c.push(Call(l.import(Import::ClassFileNumber)));
}
pub(super) fn emit<R: Read + Seek>(
    op: Op,
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match op {
        Op::Attribute => {
            cached(class, 4, c, |c| {
                field(class, 5, 0, c);
                model_entry(l, c, |l, c| number(class, decoded::D, l, c))
            })?;
            return Ok(vec![PAYLOAD]);
        }
        Op::Factory(desc) => {
            nonnull(0, l, c);
            c.push(Call(word("ConstantValue", l)));
            c.extend(unbound_utf8(l));
            c.extend([RefNull(HeapType::EXTERN), I32Const(abi::FIELD), I32Const(0)]);
            if desc {
                c.push(Block(BlockType::Result(PAYLOAD)));
                use crate::wasm::bytecode::memberentry::{Class as M, detached};
                for (p, name, desc, entry) in [
                    (Primitive::Int, "intValue", "()I", M::PoolIntegerEntry),
                    (Primitive::Long, "longValue", "()J", M::PoolLongEntry),
                    (Primitive::Float, "floatValue", "()F", M::PoolFloatEntry),
                    (Primitive::Double, "doubleValue", "()D", M::PoolDoubleEntry),
                ] {
                    let kind = Builtin::Wrapper(p);
                    c.extend([
                        LocalGet(0),
                        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(kind))),
                        If(BlockType::Empty),
                        LocalGet(0),
                        Call(virtual_call(kind, name, desc, l)?),
                    ]);
                    c.extend(detached(entry, l));
                    c.extend([Br(1), End]);
                }
                c.extend([
                    LocalGet(0),
                    RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::String))),
                    If(BlockType::Empty),
                    LocalGet(0),
                ]);
                c.extend(unbound_utf8(l));
                c.extend(detached(M::PoolStringEntry, l));
                c.extend([Br(1), End]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(End);
            } else {
                c.push(LocalGet(0));
            }
            c.push(RefNull(NULL_REF));
            c.push(StructNew(
                l.builtin_instance(Bound(Kind::ConstantValue).builtin()),
            ));
        }
        Op::Type => {
            let LiteralEntry(k) = owner else {
                unreachable!()
            };
            let kind = Builtin::Opcodes(opcodes::Class::TypeKind);
            let ty = l.builtin_instance(kind);
            c.extend([
                Call(l.initialize(ty)),
                GlobalGet(
                    l.object_constant(kind, ["INT", "LONG", "FLOAT", "DOUBLE"][usize::from(k - 1)])
                        .index,
                ),
            ]);
        }
    }
    Ok(vec![])
}
