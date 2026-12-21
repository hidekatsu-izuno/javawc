//! Delay the last mapping so a later line at the same PC can replace it.
//! Adjacent ranges with the same line share the earliest starting PC.
use super::*;

pub(super) fn with<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let owner = Builtin::by_name("java/lang/classfile/instruction/LineNumber").unwrap();
    let ty = l.classes.load_builtin(owner);
    c.push(LocalGet(1));
    l.type_test(ty, c);
    c.extend([
        If(E),
        LocalGet(0),
        LocalGet(1),
        call(owner, "line", "()I", l)?,
        call(
            CodeBuilder.builtin(),
            "lineNumber",
            "(I)Ljava/lang/classfile/CodeBuilder;",
            l,
        )?,
        Return,
        End,
    ]);
    Ok(())
}

fn flush<R: Read + Seek>(b: u32, local: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(b, LINE_PC, local, c);
    c.extend([I32Const(0), I32GeS]);
    field(b, LINE_NO, local, c);
    field(b, WRITTEN_LINE, local, c);
    c.extend([I32Ne, I32And, If(E)]);
    for slot in [LINE_PC, LINE_NO] {
        field(b, LINES, local, c);
        field(b, slot, local, c);
        c.push(call(Buffer.builtin(), "writeU2", "(I)V", l)?);
    }
    c.extend([LocalGet(local), cast(b)]);
    field(b, LINE_NO, local, c);
    c.extend([put(b, WRITTEN_LINE), End]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let w = Buffer.builtin();
    let bytes = l.classes.load("[B")?;
    field(b, LINES, 0, c);
    c.extend([RefIsNull, If(E), LocalGet(0), cast(b)]);
    field(b, 0, 0, c);
    c.extend([
        I32Const(32),
        ArrayNewDefault(bytes),
        I32Const(0),
        StructNew(l.builtin_instance(w)),
        put(b, LINES),
        End,
    ]);
    field(b, BUF, 0, c);
    c.extend([call(w, "size", "()I", l)?, LocalTee(2)]);
    field(b, LINE_PC, 0, c);
    c.push(I32Ne);
    field(b, LINE_NO, 0, c);
    c.extend([LocalGet(1), I32Ne, I32And, If(E)]);
    flush(b, 0, l, c)?;
    c.extend([
        LocalGet(0),
        cast(b),
        LocalGet(2),
        put(b, LINE_PC),
        End,
        LocalGet(0),
        cast(b),
        LocalGet(1),
        put(b, LINE_NO),
        LocalGet(0),
    ]);
    Ok(vec![INT])
}

pub(super) fn enabled(b: u32, tmp: u32, c: &mut Code) {
    field(b, LINES, tmp, c);
    c.extend([RefIsNull, I32Eqz]);
}

pub(super) fn finish<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    enabled(b, 8, c);
    c.push(If(E));
    flush(b, 8, l, c)?;
    field(b, 0, 8, c);
    c.extend([
        Call(word("LineNumberTable", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        Drop,
        End,
    ]);
    Ok(())
}

fn length<R: Read + Seek>(b: u32, tmp: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(b, LINES, tmp, c);
    c.push(call(Buffer.builtin(), "size", "()I", l)?);
    Ok(())
}

pub(super) fn size<R: Read + Seek>(
    b: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    enabled(b, tmp, c);
    c.push(If(BlockType::Result(INT)));
    length(b, tmp, l, c)?;
    c.extend([I32Const(8), I32Add, Else, I32Const(0), End, I32Add]);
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
    enabled(b, tmp, c);
    c.extend([If(E), LocalGet(tail)]);
    field(b, 0, tmp, c);
    c.extend([
        Call(word("LineNumberTable", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        call(
            w,
            "writeIndex",
            "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
            l,
        )?,
        LocalGet(tail),
    ]);
    length(b, tmp, l, c)?;
    c.extend([
        I32Const(2),
        I32Add,
        call(w, "writeInt", "(I)V", l)?,
        LocalGet(tail),
    ]);
    length(b, tmp, l, c)?;
    c.extend([
        I32Const(2),
        I32ShrU,
        call(w, "writeU2", "(I)V", l)?,
        LocalGet(tail),
    ]);
    field(b, LINES, tmp, c);
    c.extend([
        cast(l.builtin_instance(w)),
        StructGet {
            struct_type_index: l.builtin_instance(w),
            field_index: writer::BYTES,
        },
        I32Const(0),
    ]);
    length(b, tmp, l, c)?;
    c.extend([call(w, "writeBytes", "([BII)V", l)?, End]);
    Ok(())
}
