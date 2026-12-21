//! Structured code generation. Block views share one terminal builder, so
//! nested scopes can target outer labels and participate in the same frames.
use super::*;
use crate::wasm::bytecode::instruction;
const LABEL: &str = "()Ljava/lang/classfile/Label;";
const BIND: &str = "(Ljava/lang/classfile/Label;)Ljava/lang/classfile/CodeBuilder;";
const BAD: Builtin = Builtin::IllegalArgumentException;
const ROOT: u32 = 4;
const FIRST: u32 = 5;
const LAST_LABEL: u32 = 6;
const EXIT: u32 = 7;
const OTHER: u32 = 8;
const SLOT: u32 = 9;
const OPCODE: u32 = 10;
const SEEN: u32 = 11;
const LIST_T: Builtin = Builtin::Collections(Collection::List);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const CONSUMER: Builtin = Builtin::Sam(sam::CONSUMER);

pub(super) fn forward<T: Read + Seek>(
    id: u32,
    name: &str,
    desc: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let count = l.signature(desc)?.params.len() as u32;
    field(id, 0, 0, c);
    c.extend((1..=count).map(LocalGet));
    let owner = if matches!(name, "constantPool" | "with") {
        ClassFileBuilder
    } else {
        CodeBuilder
    };
    c.push(call(owner.builtin(), name, desc, l)?);
    if desc.ends_with(")Ljava/lang/classfile/CodeBuilder;") || name == "with" {
        c.extend([Drop, LocalGet(0)]);
    }
    Ok(vec![])
}
pub(super) fn allocate<T: Read + Seek>(
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    field(id, 4, 0, c);
    c.extend([LocalGet(0), cast(id)]);
    field(id, 4, 0, c);
    c.extend([
        LocalGet(1),
        call(TK, "slotSize", "()I", l)?,
        I32Add,
        put(id, 4),
    ]);
    Ok(vec![])
}

fn label<T: Read + Seek>(slot: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(ROOT),
        call(CodeBuilder.builtin(), "newLabel", LABEL, l)?,
        LocalSet(slot),
    ]);
    Ok(())
}
fn emit_at<T: Read + Seek>(name: &str, slot: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(ROOT),
        LocalGet(slot),
        call(CodeBuilder.builtin(), name, BIND, l)?,
        Drop,
    ]);
    Ok(())
}
fn skip<T: Read + Seek>(b: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    field(b, TERMINATED, ROOT, c);
    c.extend([I32Eqz, If(E)]);
    emit_at("goto_", EXIT, l, c)?;
    c.push(End);
    Ok(())
}
fn run<T: Read + Seek>(
    handler: u32,
    b: u32,
    skip_else: bool,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    emit_at("labelBinding", FIRST, l, c)?;
    c.extend([
        LocalGet(handler),
        LocalGet(ROOT),
        LocalGet(FIRST),
        LocalGet(LAST_LABEL),
        LocalGet(EXIT),
        LocalGet(SLOT),
        StructNew(l.builtin_instance(BlockImpl.builtin())),
        call(CONSUMER, "accept", "(Ljava/lang/Object;)V", l)?,
    ]);
    if skip_else {
        skip(b, l, c)?;
    }
    emit_at("labelBinding", LAST_LABEL, l, c)
}
fn locals(n: u32) -> Vec<ValType> {
    let mut types = vec![PAYLOAD; (8 - n) as usize];
    types.extend([INT, INT, PAYLOAD]);
    types
}
pub(super) fn structured<T: Read + Seek>(
    mode: u8,
    explicit: bool,
    b: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let cb = CodeBuilder.builtin();
    let handler = 1 + u32::from(explicit);
    let n = handler + u32::from(mode >= 2);
    for arg in 1..=n {
        nonnull(arg, l, c);
    }
    let view = l.builtin_instance(BlockImpl.builtin());
    c.extend([LocalGet(0), RefTestNonNull(HeapType::Concrete(view)), If(E)]);
    field(view, 0, 0, c);
    c.push(LocalSet(ROOT));
    field(view, 4, 0, c);
    c.extend([LocalSet(SLOT), Else, LocalGet(0), LocalSet(ROOT)]);
    field(b, NEXT, 0, c);
    c.extend([LocalSet(SLOT), End]);
    for slot in [FIRST, LAST_LABEL, EXIT] {
        label(slot, l, c)?;
    }
    if mode == 2 {
        label(OTHER, l, c)?;
    }
    if mode == 1 || mode == 2 {
        let target = if mode == 1 { LAST_LABEL } else { OTHER };
        if explicit {
            c.extend([
                LocalGet(1),
                call(
                    Builtin::Opcodes(opcodes::Class::Opcode),
                    "bytecode",
                    "()I",
                    l,
                )?,
                LocalSet(OPCODE),
                Block(E),
            ]);
            // JVM conditional opcodes occur in complementary pairs.
            for pair in branches::JUMPS
                .iter()
                .filter(|(op, _)| !matches!(op, 167 | 200))
                .collect::<Vec<_>>()
                .chunks_exact(2)
            {
                for i in 0..2 {
                    c.extend([LocalGet(OPCODE), I32Const(pair[i].0), I32Eq, If(E)]);
                    emit_at(pair[1 - i].1, target, l, c)?;
                    c.extend([Br(1), End]);
                }
            }
            throw(BAD, l, c);
            c.push(End);
        } else {
            emit_at("ifeq", target, l, c)?;
        }
    }
    run(handler, b, mode == 2, l, c)?;
    if mode == 2 {
        c.extend([LocalGet(OTHER), LocalSet(FIRST)]);
        label(LAST_LABEL, l, c)?;
        run(n, b, false, l, c)?;
    }
    if mode == 3 {
        let ty = instruction::label_type(l);
        for slot in [FIRST, LAST_LABEL] {
            field(ty, branches::BCI, slot, c);
        }
        c.push(I32Eq);
        reject(BAD, l, c);
        let (list, init) = collections::constructor(b, ARRAY_LIST, "()V", l)?;
        c.extend([
            StructNewDefault(list),
            LocalTee(SEEN),
            Call(init),
            LocalGet(2),
            LocalGet(ROOT),
            LocalGet(FIRST),
            LocalGet(LAST_LABEL),
            LocalGet(EXIT),
            LocalGet(SLOT),
            LocalGet(SEEN),
            StructNew(l.builtin_instance(Catches.builtin())),
            call(CONSUMER, "accept", "(Ljava/lang/Object;)V", l)?,
        ]);
    }
    c.extend([
        LocalGet(ROOT),
        LocalGet(EXIT),
        call(cb, "labelBinding", BIND, l)?,
        Drop,
        LocalGet(0),
    ]);
    Ok(locals(n))
}

const ONE: &str = "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/CodeBuilder;";
const ALL: &str = "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/CodeBuilder;";
fn entry<T: Read + Seek>(all: bool, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(ROOT),
        LocalGet(FIRST),
        LocalGet(LAST_LABEL),
        LocalGet(OTHER),
    ]);
    if all {
        c.push(call(CodeBuilder.builtin(), "exceptionCatchAll", ALL, l)?);
    } else {
        c.extend([
            LocalGet(3),
            call(CodeBuilder.builtin(), "exceptionCatch", ONE, l)?,
        ]);
    }
    c.push(Drop);
    Ok(())
}

pub(super) fn catching<T: Read + Seek>(
    mode: u8,
    id: u32,
    b: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let handler = if mode == 0 { 1 } else { 2 };
    nonnull(handler, l, c);
    for (field_id, local) in [ROOT, FIRST, LAST_LABEL, EXIT, SLOT, SEEN]
        .into_iter()
        .enumerate()
    {
        field(id, field_id as u32, 0, c);
        c.push(LocalSet(local));
    }
    // Branch past the handlers only if the preceding block falls through.
    skip(b, l, c)?;
    label(OTHER, l, c)?;
    if mode == 0 {
        entry(true, l, c)?;
    } else {
        if mode == 2 {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                call(LIST_T, "size", "()I", l)?,
                LocalSet(OPCODE),
            ]);
        } else {
            c.extend([LocalGet(1), RefIsNull, I32Eqz, LocalSet(OPCODE)]);
        }
        c.extend([LocalGet(OPCODE), I32Eqz, If(E)]);
        entry(true, l, c)?;
        c.push(Else);
        const INDEX: u32 = 12;
        code::start(INDEX, OPCODE, c);
        c.push(LocalGet(1));
        if mode == 2 {
            c.extend([
                LocalGet(INDEX),
                call(LIST_T, "get", "(I)Ljava/lang/Object;", l)?,
            ]);
        }
        c.push(LocalSet(3));
        nonnull(3, l, c);
        c.extend([
            LocalGet(SEEN),
            LocalGet(3),
            call(ARRAY_LIST, "contains", "(Ljava/lang/Object;)Z", l)?,
        ]);
        reject(BAD, l, c);
        c.extend([
            LocalGet(SEEN),
            LocalGet(3),
            call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", l)?,
            Drop,
        ]);
        entry(false, l, c)?;
        code::end(INDEX, c);
        c.push(End);
    }
    c.extend([LocalGet(OTHER), LocalSet(FIRST)]);
    label(LAST_LABEL, l, c)?;
    run(handler, b, false, l, c)?;
    if mode != 0 {
        c.push(LocalGet(0));
    }
    let mut types = locals(handler);
    types.push(INT);
    Ok(types)
}
