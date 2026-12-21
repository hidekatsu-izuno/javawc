//! Exception table records retain labels until all protected ranges are bound.
use super::branches::{BCI, HEIGHT, OWNER, TAG, TARGET};
use super::*;
use crate::wasm::bytecode::instruction;
const BAD: Builtin = Builtin::IllegalArgumentException;
const CATCH_CLASS: u32 = 2;
const NEXT_RECORD: u32 = 4;
const ENTRY_CATCH: &str = "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/CodeBuilder;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Catch {
    Entry,
    Symbol,
    Optional,
    All,
}

pub(super) fn emit<R: Read + Seek>(
    b: u32,
    mode: Catch,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let ty = instruction::label_type(l);
    let record = l.builtin_instance(CatchRecord.builtin());
    if !matches!(mode, Catch::Entry) {
        c.extend([LocalGet(0), LocalGet(1), LocalGet(2), LocalGet(3)]);
        match mode {
            Catch::All => c.push(RefNull(NULL_REF)),
            Catch::Symbol => {
                nonnull(4, l, c);
                field(b, 0, 0, c);
                c.extend([LocalGet(4), call(CPB, "classEntry", CLASS_DESC, l)?]);
            }
            Catch::Optional => {
                nonnull(4, l, c);
                c.extend([
                    LocalGet(4),
                    RefNull(NULL_REF),
                    call(
                        Builtin::Http(http::Class::Optional),
                        "orElse",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?,
                ]);
            }
            _ => unreachable!(),
        }
        c.push(call(
            CodeBuilder.builtin(),
            "exceptionCatch",
            ENTRY_CATCH,
            l,
        )?);
        return Ok(vec![]);
    }
    for i in 1..=3 {
        nonnull(i, l, c);
        c.extend([LocalGet(0), LocalGet(i), branches::mapping(l)?, LocalSet(i)]);
        field(ty, OWNER, i, c);
        c.extend([LocalGet(0), RefEq, I32Eqz]);
        reject(BAD, l, c);
    }
    field(ty, HEIGHT, 3, c);
    c.extend([I32Const(-2), I32Eq, If(E), LocalGet(0), cast(b)]);
    field(b, PENDING, 0, c);
    c.extend([I32Const(1), I32Sub, put(b, PENDING), End]);
    // Handler entry has exactly one exception on the stack.
    field(ty, TARGET, 3, c);
    c.push(If(E));
    // A multi-catch shares one handler and stack-map entry. Use Throwable
    // as the common verification type, keeping each catch table type.
    field(ty, TAG, 3, c);
    c.extend([I32Const(7), I32Ne]);
    reject(Builtin::UnsupportedOperationException, l, c);
    c.extend([
        LocalGet(3),
        cast(ty),
        RefNull(NULL_REF),
        put(ty, CATCH_CLASS),
        Else,
    ]);
    c.extend([
        LocalGet(3),
        cast(ty),
        I32Const(1),
        put(ty, TARGET),
        LocalGet(3),
        cast(ty),
        I32Const(1),
        put(ty, HEIGHT),
        LocalGet(3),
        cast(ty),
        I32Const(7),
        put(ty, TAG),
        LocalGet(3),
        cast(ty),
        LocalGet(4),
        put(ty, CATCH_CLASS),
        End,
        LocalGet(1),
        LocalGet(2),
        LocalGet(3),
        LocalGet(4),
        RefNull(NULL_REF),
        StructNew(record),
        LocalSet(5),
    ]);
    field(b, LAST_HANDLER, 0, c);
    c.extend([
        RefIsNull,
        If(E),
        LocalGet(0),
        cast(b),
        LocalGet(5),
        put(b, FIRST_HANDLER),
        Else,
    ]);
    field(b, LAST_HANDLER, 0, c);
    c.extend([
        cast(record),
        LocalGet(5),
        put(record, NEXT_RECORD),
        End,
        LocalGet(0),
        cast(b),
        LocalGet(5),
        put(b, LAST_HANDLER),
        LocalGet(0),
        cast(b),
    ]);
    field(b, HANDLER_COUNT, 0, c);
    c.extend([I32Const(1), I32Add, put(b, HANDLER_COUNT), LocalGet(0)]);
    Ok(vec![PAYLOAD])
}

pub(super) fn prepare<R: Read + Seek>(
    b: u32,
    ty: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    let buf = l.builtin_instance(w);
    let rec = l.builtin_instance(CatchRecord.builtin());
    let bytes = l.classes.load("[B")?;

    c.extend([LocalGet(8), cast(b)]);
    field(b, 0, 8, c);
    c.extend([
        I32Const(32),
        ArrayNewDefault(bytes),
        I32Const(0),
        StructNew(buf),
        LocalTee(3),
        put(b, HANDLERS),
    ]);
    field(b, FIRST_HANDLER, 8, c);
    c.extend([LocalSet(2), Loop(E)]);
    for slot in 0..3 {
        field(rec, slot, 2, c);
        c.push(LocalSet(1));
        field(ty, BCI, 1, c);
        c.push(LocalSet(4 + slot));
    }
    c.extend([
        LocalGet(4),
        LocalGet(5),
        I32Or,
        LocalGet(6),
        I32Or,
        I32Const(0),
        I32LtS,
        If(E),
        LocalGet(10),
        I32Const(options::DROP_DEAD_LABELS),
        I32And,
        I32Eqz,
    ]);
    reject(BAD, l, c);
    c.extend([LocalGet(8), cast(b)]);
    field(b, HANDLER_COUNT, 8, c);
    c.extend([I32Const(1), I32Sub, put(b, HANDLER_COUNT)]);
    // A handler registered with no live range must not add a frame.
    field(rec, 2, 2, c);
    c.extend([cast(ty), I32Const(0), put(ty, TARGET), Else]);
    for slot in 0..3 {
        c.extend([
            LocalGet(3),
            LocalGet(4 + slot),
            call(w, "writeU2", "(I)V", l)?,
        ]);
    }
    c.extend([LocalGet(4), LocalGet(5), I32GeU]);
    reject(BAD, l, c);
    for slot in [5, 6] {
        c.push(LocalGet(slot));
        field(b, BUF, 8, c);
        c.extend([
            call(w, "size", "()I", l)?,
            if slot == 5 { I32GtU } else { I32GeU },
        ]);
        reject(BAD, l, c);
    }
    c.push(LocalGet(3));
    field(rec, 3, 2, c);
    c.push(call(
        w,
        "writeIndexOrZero",
        "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
        l,
    )?);
    c.push(End);
    field(rec, NEXT_RECORD, 2, c);
    c.extend([LocalTee(2), RefIsNull, I32Eqz, BrIf(0), End]);
    field(b, HANDLER_COUNT, 8, c);
    c.extend([I32Const(65535), I32GtU]);
    reject(BAD, l, c);
    Ok(())
}

pub(super) fn frame_class<R: Read + Seek>(ty: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(ty, TAG, 2, c);
    c.extend([I32Const(7), I32Eq, If(E), LocalGet(3)]);
    field(ty, CATCH_CLASS, 2, c);
    c.extend([LocalTee(1), RefIsNull, If(BlockType::Result(PAYLOAD))]);
    let b = l.builtin_instance(DirectCodeBuilder.builtin());
    field(b, 0, 8, c);
    field(b, 0, 8, c);
    c.extend([
        Call(word("java/lang/Throwable", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        call(CPB, "classEntry", CLASS_UTF, l)?,
        Else,
        LocalGet(1),
        End,
        call(
            Buffer.builtin(),
            "writeIndex",
            "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
            l,
        )?,
        End,
    ]);
    Ok(())
}

pub(super) fn write<R: Read + Seek>(
    b: u32,
    tmp: u32,
    tail: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    let buf = l.builtin_instance(w);
    c.push(LocalGet(tail));
    field(b, HANDLER_COUNT, tmp, c);
    c.push(call(w, "writeU2", "(I)V", l)?);
    field(b, HANDLERS, tmp, c);
    c.extend([LocalTee(tmp), RefIsNull, I32Eqz, If(E), LocalGet(tail)]);
    field(buf, writer::BYTES, tmp, c);
    c.push(I32Const(0));
    field(buf, writer::SIZE, tmp, c);
    c.extend([call(w, "writeBytes", "([BII)V", l)?, End]);
    Ok(())
}

// ExceptionCatch can be submitted after the handler instructions. A label
// following a terminal instruction can then acquire its incoming edge late.
// Keep it provisional until the matching table record is registered.
pub(super) fn resume<R: Read + Seek>(
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let ty = instruction::label_type(l);
    field(b, LAST, 0, c);
    c.push(LocalSet(1));
    field(ty, BCI, 1, c);
    field(b, BUF, 0, c);
    c.extend([call(Buffer.builtin(), "size", "()I", l)?, I32Ne]);
    reject(Builtin::UnsupportedOperationException, l, c);
    field(ty, HEIGHT, 1, c);
    c.extend([
        I32Const(-1),
        I32Eq,
        If(E),
        LocalGet(1),
        cast(ty),
        I32Const(-2),
        put(ty, HEIGHT),
        LocalGet(0),
        cast(b),
    ]);
    field(b, PENDING, 0, c);
    c.extend([I32Const(1), I32Add, put(b, PENDING), Else]);
    field(ty, TAG, 1, c);
    c.extend([I32Const(7), I32Ne]);
    reject(Builtin::UnsupportedOperationException, l, c);
    c.extend([
        End,
        LocalGet(0),
        cast(b),
        I32Const(0),
        put(b, TERMINATED),
        LocalGet(0),
        cast(b),
        I32Const(1),
        put(b, DEPTH),
        LocalGet(0),
        cast(b),
        RefNull(NULL_REF),
        put(b, EXTRA),
    ]);
    field(b, MAX_STACK, 0, c);
    c.extend([
        I32Eqz,
        If(E),
        LocalGet(0),
        cast(b),
        I32Const(1),
        put(b, MAX_STACK),
        End,
    ]);
    Ok(vec![PAYLOAD])
}
