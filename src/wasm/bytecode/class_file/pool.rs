//! Typed constant-pool views shared by ldc and ConstantValue attributes.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, documents::throw, opcodes};
use W::*;
use crate::wasm::bytecode::Code;

pub(super) const NAMES: [(&str, &str); 5] = [
    (
        "java/lang/classfile/constantpool/IntegerEntry",
        "javawc/internal/IntegerEntry",
    ),
    (
        "java/lang/classfile/constantpool/LongEntry",
        "javawc/internal/LongEntry",
    ),
    (
        "java/lang/classfile/constantpool/FloatEntry",
        "javawc/internal/FloatEntry",
    ),
    (
        "java/lang/classfile/constantpool/DoubleEntry",
        "javawc/internal/DoubleEntry",
    ),
    (
        "java/lang/classfile/constantpool/StringEntry",
        "javawc/internal/StringEntry",
    ),
];

#[derive(Clone, Copy)]
pub(crate) enum Op {
    Attribute,
    Factory(bool),
    Type,
    Utf8,
    Equals,
    Unbox,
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
pub(super) fn text<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    query(class, 0, c);
    chars(l, c)?;
    c.push(Call(l.import(Import::ClassFileText)));
    Ok(())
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
                number(class, decoded::A, l, c);
                c.push(LocalSet(2));
                code::constant(class, 2, true, l, c)
            })?;
            return Ok(vec![PAYLOAD, ValType::I32]);
        }
        Op::Factory(desc) => {
            nonnull(0, l, c);
            c.extend([
                Call(word("ConstantValue", l)),
                StructNew(l.builtin_instance(ParsedUtf8.builtin())),
                RefNull(HeapType::EXTERN),
                I32Const(abi::FIELD),
                I32Const(0),
            ]);
            if desc {
                c.push(Block(BlockType::Result(PAYLOAD)));
                for (i, kind) in [
                    Builtin::Wrapper(Primitive::Int),
                    Builtin::Wrapper(Primitive::Long),
                    Builtin::Wrapper(Primitive::Float),
                    Builtin::Wrapper(Primitive::Double),
                    Builtin::String,
                ]
                .into_iter()
                .enumerate()
                {
                    let k = i as u8 + 1;
                    c.extend([
                        LocalGet(0),
                        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(kind))),
                        If(BlockType::Empty),
                        I32Const(-1),
                        LocalGet(0),
                        I32Const(i32::from(k)),
                        StructNew(l.builtin_instance(LiteralValue(k).builtin())),
                        Br(1),
                        End,
                    ]);
                }
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(End);
            } else {
                c.push(LocalGet(0));
            }
            c.push(StructNew(
                l.builtin_instance(Bound(Kind::ConstantValue).builtin()),
            ));
        }
        Op::Unbox => {
            let (p, n, d) = match owner {
                LiteralValue(1) => (Primitive::Int, "intValue", "()I"),
                LiteralValue(2) => (Primitive::Long, "longValue", "()J"),
                LiteralValue(3) => (Primitive::Float, "floatValue", "()F"),
                LiteralValue(4) => (Primitive::Double, "doubleValue", "()D"),
                _ => unreachable!(),
            };
            field(class, 1, 0, c);
            c.push(Call(virtual_call(Builtin::Wrapper(p), n, d, l)?));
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
        Op::Equals => {
            field(class, 1, 0, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call(
                    Builtin::String,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
            ]);
        }
        Op::Utf8 => {
            field(class, 1, 0, c);
            c.push(StructNew(l.builtin_instance(ParsedUtf8.builtin())));
        }
    }
    Ok(vec![])
}
