//! Interpolate a replacement template supplied by an application. Read only
//! the input, never the value or attribute strings appended to the output.
use super::*;

const INPUT: u32 = 1;
const ID: u32 = 4;
const OUT: u32 = EL_RIGHT;
const KEY: u32 = EL_RIGHT - 1;
const TRIMMED: u32 = EL_RIGHT - 2;
const POS: u32 = EL_RIGHT + 1;
const LEN: u32 = POS + 1;
const CH: u32 = POS + 2;
const EL: u32 = POS + 3;
const END: u32 = POS + 4;
pub(super) const LOCALS: [ValType; 5] = [ValType::I32; 5];

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    attributes: BTreeMap<(String, String), Vec<i32>>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let index = virtual_call(Builtin::String, "indexOf", "(I)I", l)?;
    c.extend([
        W::LocalGet(INPUT),
        W::I32Const(b'{' as i32),
        W::Call(index),
        W::LocalGet(INPUT),
        W::I32Const(b'\\' as i32),
        W::Call(index),
        W::I32And,
        W::I32Const(0),
        W::I32LtS,
        W::If(EMPTY),
        W::LocalGet(INPUT),
        W::Return,
        W::End,
    ]);
    let (builder, init) = collections::constructor(class, Builtin::StringBuilder, "()V", l)?;
    let char_at = virtual_call(Builtin::String, "charAt", "(I)C", l)?;
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    let append_char = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(C)Ljava/lang/StringBuilder;",
        l,
    )?;
    let next = [
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::Call(char_at),
    ];
    c.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::LocalSet(LEN),
        W::StructNewDefault(builder),
        W::LocalTee(OUT),
        W::Call(init),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(POS),
        W::LocalGet(LEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::Call(char_at),
        W::LocalSet(CH),
        W::I32Const(0),
        W::LocalSet(EL),
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(LEN),
        W::I32LtU,
        W::If(EMPTY),
        W::LocalGet(CH),
        W::I32Const(b'\\' as i32),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    c.extend(next.clone());
    c.push(W::LocalSet(END));
    for (i, escape) in b"\\${}".iter().enumerate() {
        c.extend([W::LocalGet(END), W::I32Const(*escape as i32), W::I32Eq]);
        if i > 0 {
            c.push(W::I32Or);
        }
    }
    c.extend([
        W::If(EMPTY),
        W::LocalGet(OUT),
        W::LocalGet(END),
        W::Call(append_char),
        W::Drop,
        W::LocalGet(POS),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(POS),
        W::Br(3),
        W::End,
        W::End,
        W::LocalGet(CH),
        W::I32Const(b'$' as i32),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    c.extend(next);
    c.extend([
        W::I32Const(b'{' as i32),
        W::I32Eq,
        W::LocalSet(EL),
        W::End,
        W::End,
        W::LocalGet(CH),
        W::I32Const(b'{' as i32),
        W::I32Eq,
        W::LocalGet(EL),
        W::I32Or,
        W::If(EMPTY),
        W::LocalGet(INPUT),
        W::I32Const(b'}' as i32),
        W::LocalGet(POS),
        W::Call(virtual_call(Builtin::String, "indexOf", "(II)I", l)?),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32LtS,
        W::If(EMPTY),
        // No closing brace remains. Avoid rescanning an unterminated suffix.
        W::LocalGet(OUT),
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::LocalGet(LEN),
        W::Call(slice),
        W::Call(append),
        W::Drop,
        W::Br(3),
        W::End,
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::LocalGet(EL),
        W::I32Add,
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(END),
        W::Call(slice),
        W::LocalTee(KEY),
        W::Call(virtual_call(Builtin::String, "trim", STRING, l)?),
        W::LocalSet(TRIMMED),
        W::LocalGet(END),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(END),
        W::LocalGet(OUT),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for ((name, value), ids) in attributes {
        for (i, id) in ids.into_iter().enumerate() {
            c.extend([W::LocalGet(ID), W::I32Const(id), W::I32Eq]);
            if i > 0 {
                c.push(W::I32Or);
            }
        }
        let key = concat::word(&name, l);
        c.extend([
            W::If(EMPTY),
            // Attribute interpolation runs first, so ${min} retains '$'.
            W::LocalGet(KEY),
            W::Call(key),
            W::Call(l.string_equals()),
            W::If(EMPTY),
            W::LocalGet(EL),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word(&format!("${value}"), l)),
            W::Else,
            W::Call(concat::word(&value, l)),
            W::End,
            W::Br(2),
            W::End,
            W::LocalGet(EL),
            W::LocalGet(TRIMMED),
            W::Call(key),
            W::Call(l.string_equals()),
            W::I32And,
            W::If(EMPTY),
            W::Call(concat::word(&value, l)),
            W::Br(2),
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(EL),
        W::LocalGet(TRIMMED),
        W::Call(concat::word("validatedValue", l)),
        W::Call(l.string_equals()),
        W::I32And,
        W::If(EMPTY),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("", l)),
        W::Else,
        W::LocalGet(CURRENT),
        W::Call(virtual_call(Builtin::Object, "toString", STRING, l)?),
        W::End,
        W::Br(1),
        W::End,
        W::LocalGet(INPUT),
        W::LocalGet(POS),
        W::LocalGet(END),
        W::Call(slice),
        W::End,
        W::Call(append),
        W::Drop,
        W::LocalGet(END),
        W::LocalSet(POS),
        W::Else,
        W::LocalGet(OUT),
        W::LocalGet(CH),
        W::Call(append_char),
        W::Drop,
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
        W::Call(virtual_call(Builtin::StringBuilder, "toString", STRING, l)?),
        W::Return,
    ]);
    Ok(())
}
