use super::*;
const SEQUENCE: Builtin = Builtin::Language(language::Class::CharSequence);
const DESCRIPTOR: Builtin = Builtin::ClassFileApi(class_file::Class::TypeDescriptor);
const CONSTANTS: Builtin = Builtin::ClassFileApi(class_file::Class::ConstantDescs);
const TEXT: &str = "()Ljava/lang/String;";
const NEWARRAY: &[i32] = &[4, 8, 5, 9, 10, 11, 6, 7, -1, -1];
const SLOTS: &[i32] = &[1, 1, 1, 1, 1, 2, 1, 2, 1, 0];
const BOUNDS: &[&str] = &[
    "CD_boolean",
    "CD_byte",
    "CD_char",
    "CD_short",
    "CD_int",
    "CD_long",
    "CD_float",
    "CD_double",
    "CD_Object",
    "CD_void",
];

pub(super) fn emit<Rd: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "slotSize" => lookup(class, SLOTS, l, c)?,
        "newarrayCode" => {
            lookup(class, NEWARRAY, l, c)?;
            c.push(W::I32Extend16S)
        }
        "upperBound" => {
            field(class, 1, 0, c);
            c.push(W::LocalSet(1));
            choices(
                CONSTANTS,
                1,
                BOUNDS.iter().enumerate().map(|(i, &s)| (i as i32, s)),
                l,
                c,
            );
            c.push(W::Unreachable);
            return Ok(vec![I]);
        }
        "asLoadable" => {
            field(class, 1, 0, c);
            c.extend([
                W::I32Const(4),
                W::I32LtU,
                W::If(BlockType::Result(R)),
                W::Call(l.initialize(class)),
                W::GlobalGet(l.object_constant(B(TypeKind), "INT").index),
                W::Else,
                W::LocalGet(0),
                W::End,
            ]);
        }
        "from" => {
            nonnull(0, l, c);
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(DESCRIPTOR, "descriptorString", TEXT, l)?),
                W::Call(static_call(
                    class,
                    B(TypeKind),
                    "fromDescriptor",
                    "(Ljava/lang/CharSequence;)Ljava/lang/classfile/TypeKind;",
                    l,
                )?),
            ]);
        }
        "fromNewarrayCode" => {
            choices(
                B(TypeKind),
                0,
                NEWARRAY
                    .iter()
                    .copied()
                    .zip(table::TYPES.iter().copied())
                    .take(8),
                l,
                c,
            );
            c.extend([
                W::Call(concat::word("Bad newarray code: ", l)),
                W::LocalGet(0),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "toString",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(1),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                W::LocalGet(1),
                c,
            );
            return Ok(vec![R]);
        }
        "fromDescriptor" => {
            nonnull(0, l, c);
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(SEQUENCE, "length", "()I", l)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                W::Call(concat::word("Empty descriptor", l)),
                c,
            );
            c.extend([
                W::End,
                W::LocalGet(0),
                W::I32Const(0),
                W::Call(virtual_call(SEQUENCE, "charAt", "(I)C", l)?),
                W::LocalSet(1),
            ]);
            let leading = b"ZBCSIJFDLV"
                .iter()
                .map(|&b| b as i32)
                .zip(table::TYPES.iter().copied())
                .chain([(b'[' as i32, "REFERENCE")]);
            choices(B(TypeKind), 1, leading, l, c);
            c.extend([
                W::Call(concat::word("Bad type: ", l)),
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::Object, "toString", TEXT, l)?),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(0),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::IllegalArgumentException),
                W::LocalGet(0),
                c,
            );
            return Ok(vec![I]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
