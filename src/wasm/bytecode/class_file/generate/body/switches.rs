//! Sparse and dense JVM switch tables. Alignment is relative to the start
//! of the Code array and every offset is relative to the opcode.
use super::*;
use crate::wasm::bytecode::{instruction, streams};
const LIST_TYPE: Builtin = Builtin::Collections(Collection::List);
const LABEL: &str = "()Ljava/lang/classfile/Label;";
const TABLE: &str =
    "(IILjava/lang/classfile/Label;Ljava/util/List;)Ljava/lang/classfile/CodeBuilder;";
const LOOKUP: &str =
    "(Ljava/lang/classfile/Label;Ljava/util/List;)Ljava/lang/classfile/CodeBuilder;";
const BAD: Builtin = Builtin::IllegalArgumentException;
const N: u32 = 5;
const I: u32 = 6;
const PC: u32 = 7;
const BUFFER: u32 = 8;
const ORDER: u32 = 9;
const TARGET: u32 = 10;
const KEY: u32 = 11;
const LEN: u32 = 12;

pub(super) fn with<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    for (name, method, desc) in [
        (
            "java/lang/classfile/instruction/LookupSwitchInstruction",
            "lookupswitch",
            LOOKUP,
        ),
        (
            "java/lang/classfile/instruction/TableSwitchInstruction",
            "tableswitch",
            TABLE,
        ),
    ] {
        let owner = Builtin::by_name(name).unwrap();
        let ty = l.classes.load_builtin(owner);
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.extend([If(E), LocalGet(0)]);
        if desc == TABLE {
            for getter in ["lowValue", "highValue"] {
                c.extend([LocalGet(1), call(owner, getter, "()I", l)?]);
            }
        }
        c.extend([
            LocalGet(1),
            call(owner, "defaultTarget", LABEL, l)?,
            LocalGet(1),
            call(owner, "cases", LIST, l)?,
            call(CodeBuilder.builtin(), method, desc, l)?,
            Return,
            End,
        ]);
    }
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    id: u32,
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let case = Builtin::by_name("java/lang/classfile/instruction/SwitchCase").unwrap();
    let get = call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?;
    let key = call(case, "caseValue", "()I", l)?;
    let target = call(case, "target", LABEL, l)?;
    let table = matches!(op, Op::TableSwitch(true));
    let (default, list) = if table { (3, 4) } else { (1, 2) };
    nonnull(default, l, c);
    nonnull(list, l, c);
    c.extend([
        LocalGet(list),
        call(LIST_TYPE, "size", "()I", l)?,
        LocalSet(N),
    ]);
    if matches!(op, Op::TableSwitch(false)) {
        c.extend([
            I32Const(i32::MAX),
            LocalSet(3),
            I32Const(i32::MIN),
            LocalSet(4),
        ]);
        code::start(I, N, c);
        c.extend([LocalGet(list), LocalGet(I), get, key, LocalSet(7)]);
        for (slot, test) in [(3, I32LtS), (4, I32GtS)] {
            c.extend([
                LocalGet(7),
                LocalGet(slot),
                test,
                If(E),
                LocalGet(7),
                LocalSet(slot),
                End,
            ]);
        }
        code::end(I, c);
        c.extend([
            LocalGet(0),
            LocalGet(3),
            LocalGet(4),
            LocalGet(default),
            LocalGet(list),
            call(CodeBuilder.builtin(), "tableswitch", TABLE, l)?,
        ]);
        return Ok(vec![INT; 5]);
    }
    let ty = instruction::label_type(l);
    let w = Buffer.builtin();
    let write = call(w, "writeInt", "(I)V", l)?;
    let array = l
        .classes
        .load(if table { "[Ljava/lang/Object;" } else { "[J" })?;
    if table {
        // Check the span before allocating. Subtraction is unsigned so
        // ranges crossing zero and the full signed key space are safe.
        c.extend([
            LocalGet(1),
            LocalGet(2),
            I32GtS,
            LocalGet(2),
            LocalGet(1),
            I32Sub,
            I32Const(16384),
            I32GeU,
            I32Or,
        ]);
        reject(BAD, l, c);
        c.extend([
            LocalGet(2),
            LocalGet(1),
            I32Sub,
            I32Const(1),
            I32Add,
            LocalSet(LEN),
        ]);
    } else {
        c.extend([LocalGet(N), I32Const(8192), I32GeU]);
        reject(BAD, l, c);
        c.extend([LocalGet(N), LocalSet(LEN)]);
    }
    c.extend([LocalGet(LEN), ArrayNewDefault(array), LocalSet(ORDER)]);
    code::start(I, N, c);
    c.extend([
        LocalGet(list),
        LocalGet(I),
        get.clone(),
        LocalTee(TARGET),
        key,
        LocalSet(KEY),
    ]);
    if table {
        c.extend([
            LocalGet(KEY),
            LocalGet(1),
            I32Sub,
            LocalTee(KEY),
            LocalGet(LEN),
            I32LtU,
            If(E),
            LocalGet(ORDER),
            cast(array),
            LocalGet(KEY),
            LocalGet(TARGET),
            target.clone(),
            ArraySet(array),
            End,
        ]);
    } else {
        // Signed high word sorts keys. The low word preserves input order
        // and lets us look up each original label without mutating the list.
        c.extend([
            LocalGet(ORDER),
            cast(array),
            LocalGet(I),
            LocalGet(KEY),
            I64ExtendI32S,
            I64Const(32),
            I64Shl,
            LocalGet(I),
            I64ExtendI32U,
            I64Or,
            ArraySet(array),
        ]);
    }
    code::end(I, c);
    if !table {
        c.extend([
            LocalGet(ORDER),
            Call(static_call(
                id,
                Builtin::Streams(streams::Class::Arrays),
                "sort",
                "([J)V",
                l,
            )?),
        ]);
    }
    stack(b, 1, 0, true, l, c);
    field(b, BUF, 0, c);
    c.extend([LocalTee(BUFFER), call(w, "size", "()I", l)?, LocalSet(PC)]);
    byte(b, I32Const(if table { 170 } else { 171 }), l, c)?;
    c.extend([
        LocalGet(BUFFER),
        I32Const(3),
        LocalGet(PC),
        I32Sub,
        I32Const(3),
        I32And,
        I64Const(0),
        call(w, "writeIntBytes", "(IJ)V", l)?,
    ]);
    branches::offset(b, ty, default, Some(PC), 4, l, c)?;
    if table {
        c.extend([
            LocalGet(BUFFER),
            LocalGet(1),
            write.clone(),
            LocalGet(BUFFER),
            LocalGet(2),
            write.clone(),
        ]);
    } else {
        c.extend([LocalGet(BUFFER), LocalGet(N), write.clone()]);
    }
    code::start(I, LEN, c);
    if table {
        c.extend([
            LocalGet(ORDER),
            cast(array),
            LocalGet(I),
            ArrayGet(array),
            LocalTee(TARGET),
            RefIsNull,
            If(E),
            LocalGet(default),
            LocalSet(TARGET),
            End,
        ]);
    } else {
        c.extend([
            LocalGet(BUFFER),
            LocalGet(ORDER),
            cast(array),
            LocalGet(I),
            ArrayGet(array),
            I64Const(32),
            I64ShrS,
            I32WrapI64,
            write,
            LocalGet(list),
            LocalGet(ORDER),
            cast(array),
            LocalGet(I),
            ArrayGet(array),
            I32WrapI64,
            get,
            target,
            LocalSet(TARGET),
        ]);
    }
    branches::offset(b, ty, TARGET, Some(PC), 4, l, c)?;
    code::end(I, c);
    c.push(LocalGet(0));
    let mut locals = vec![INT; (BUFFER - list - 1) as usize];
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, INT, INT]);
    Ok(locals)
}
