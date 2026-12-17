//! RFC 6455 close codes and UTF-8 payload limits.
use super::*;
use crate::wasm::bytecode::enums;

pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let codes = B(CloseReasonCloseCodes);
    match (owner, name) {
        (CloseReasonCloseCodes, "values") => enums::values(codes, l, c)?,
        (CloseReasonCloseCodes, "valueOf") => enums::value_of(codes, l, c),
        (CloseReasonCloseCodes, "getCode") => {
            field(class, 1, 0, c);
            c.push(I32Const(1000));
            c.push(I32Add);
            field(class, 1, 0, c);
            c.extend([I32Const(14), I32Eq, I32Add]); // 1014 is not an enum constant
        }
        (CloseReasonCloseCodes, "getCloseCode") => {
            c.extend([
                LocalGet(0),
                I32Const(1000),
                I32Sub,
                I32Const(3999),
                I32GtU,
                If(E),
            ]);
            exceptions::throw_new_with_detail(
                l.exception(Builtin::IllegalArgumentException),
                [
                    Call(concat::word("Invalid code: ", l)),
                    LocalGet(0),
                    Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    Call(l.concatenate_strings(2)),
                ],
                c,
            );
            c.push(End);
            for (i, name) in CODES.iter().enumerate() {
                let slot = l.object_constant(codes, name);
                c.extend([
                    LocalGet(0),
                    I32Const(if i == 14 { 1015 } else { 1000 + i as i32 }),
                    I32Eq,
                    If(E),
                    Call(l.initialize(slot.owner)),
                    GlobalGet(slot.index),
                    Return,
                    End,
                ]);
            }
            c.extend([LocalGet(0), StructNew(l.builtin_instance(B(CustomCode)))]);
        }
        (CustomCode, "getCode") => field(class, 0, 0, c),
        (CloseReason, "<init>") => {
            let invalid = l.exception(Builtin::IllegalArgumentException);
            c.extend([LocalGet(1), RefIsNull, If(E)]);
            exceptions::throw_new_with_message(
                invalid,
                Call(concat::word("closeCode cannot be null", l)),
                c,
            );
            c.extend([
                End,
                LocalGet(2),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(2),
                Call(concat::word("UTF-8", l)),
                Call(virtual_call(
                    Builtin::String,
                    "getBytes",
                    "(Ljava/lang/String;)[B",
                    l,
                )?),
                RefCastNonNull(HeapType::Concrete(l.classes.load("[B")?)),
                ArrayLen,
                I32Const(123),
                I32GtU,
                If(E),
            ]);
            exceptions::throw_new_with_detail(
                invalid,
                [
                    Call(concat::word(
                        "Reason Phrase cannot exceed 123 UTF-8 encoded bytes: ",
                        l,
                    )),
                    LocalGet(2),
                    Call(l.concatenate_strings(2)),
                ],
                c,
            );
            c.extend([
                End,
                LocalGet(2),
                Call(virtual_call(Builtin::String, "length", "()I", l)?),
                If(E),
            ]);
            set(class, 1, LocalGet(2), c);
            c.extend([End, End]);
            set(class, 0, LocalGet(1), c);
        }
        (CloseReason, "getReasonPhrase") => field(class, 1, 0, c),
        (CloseReason, "getCloseCode") => field(class, 0, 0, c),
        (CloseReason, "toString") => {
            c.push(Call(concat::word("CloseReason[", l)));
            field(class, 0, 0, c);
            c.extend([
                Call(virtual_call(B(CloseReasonCloseCode), "getCode", "()I", l)?),
                Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
            ]);
            field(class, 1, 0, c);
            c.extend([
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                Call(concat::word("]", l)),
                Else,
                Call(concat::word(",", l)),
            ]);
            field(class, 1, 0, c);
            c.extend([
                Call(concat::word("]", l)),
                Call(l.concatenate_strings(3)),
                End,
                Call(l.concatenate_strings(3)),
            ]);
        }
        _ => unreachable!(),
    }
    Ok(())
}
