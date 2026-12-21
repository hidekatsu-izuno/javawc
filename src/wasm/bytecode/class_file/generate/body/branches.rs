//! Builder-owned labels form a list in binding order. Jump operands are
//! resolved after the callback so forward and backward edges use the same checks.
use super::*;
use crate::wasm::bytecode::instruction;
pub(super) const OWNER: u32 = 0;
const FOLLOWING: u32 = 1;
pub(super) const BCI: u32 = 6;
pub(super) const HEIGHT: u32 = 7;
pub(super) const TARGET: u32 = 8;
pub(super) const TAG: u32 = 9;
const LOCAL: u32 = 3; // immutable extra-local slot snapshot
const BAD: Builtin = Builtin::IllegalArgumentException;
const UNSUPPORTED: Builtin = Builtin::UnsupportedOperationException;
const BIND: &str = "(Ljava/lang/classfile/Label;)Ljava/lang/classfile/CodeBuilder;";
const BRANCH: &str =
    "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/Label;)Ljava/lang/classfile/CodeBuilder;";
const LABEL: &str = "()Ljava/lang/classfile/Label;";

fn new_label(owner: u32, ty: u32, start: bool, c: &mut Code) {
    let pos = if start { 0 } else { -1 };
    c.push(LocalGet(owner));
    for _ in 0..5 {
        c.push(RefNull(NULL_REF));
    }
    c.extend([
        I32Const(pos),
        I32Const(pos),
        I32Const(0),
        I32Const(0),
        I32Const(0),
        StructNew(ty),
    ]);
}

pub(super) fn initialize<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) {
    let ty = instruction::label_type(l);
    for slot in [START, END_LABEL] {
        c.extend([LocalGet(8), cast(b)]);
        new_label(8, ty, slot == START, c);
        c.push(put(b, slot));
    }
    c.extend([LocalGet(8), cast(b)]);
    field(b, START, 8, c);
    c.push(put(b, LAST));
}

pub(super) fn set_tag(b: u32, tag: i32, c: &mut Code) {
    c.extend([LocalGet(0), cast(b), I32Const(tag), put(b, STACK_TAG)]);
}

pub(super) fn constant_tag<R: Read + Seek>(
    b: u32,
    width: i32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let tags = if width == 1 {
        [(3, 1), (4, 2)]
    } else {
        [(5, 4), (6, 3)]
    };
    for (pool_tag, verification_tag) in tags {
        c.extend([
            LocalGet(1),
            call(PoolEntry.builtin(), "tag", "()I", l)?,
            I32Const(pool_tag),
            I32Eq,
            If(E),
        ]);
        set_tag(b, verification_tag, c);
        c.push(End);
    }
    Ok(())
}

pub(super) fn fixed_tag(b: u32, op: i32, c: &mut Code) {
    let tag = match op {
        1 => 5,
        9 | 10 | 47 | 97 | 101 | 105 | 109 | 113 | 117 | 121 | 123 | 125 | 127 | 129 | 131
        | 133 | 140 | 143 => 4,
        14 | 15 | 49 | 99 | 103 | 107 | 111 | 115 | 119 | 135 | 138 | 141 => 3,
        11..=13 | 48 | 98 | 102 | 106 | 110 | 114 | 118 | 134 | 137 | 144 => 2,
        2..=8
        | 46
        | 51..=53
        | 96
        | 100
        | 104
        | 108
        | 112
        | 116
        | 120
        | 122
        | 124
        | 126
        | 128
        | 130
        | 136
        | 139
        | 142
        | 145..=152
        | 190 => 1,
        _ => return,
    };
    set_tag(b, tag, c);
}

pub(super) fn local<R: Read + Seek>(
    b: u32,
    op: i32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if op == 132 {
        return Ok(());
    }
    let tag = [1, 4, 2, 3, -1][(op - if op < 54 { 21 } else { 54 }) as usize];
    if op == 25 {
        c.extend([LocalGet(0), cast(b)]);
        field(b, EXTRA, 0, c);
        c.push(RefCastNullable(ARRAY_HEAP));
        field(b, PARAMS, 0, c);
        c.push(cast(l.classes.load("[I")?));
        field(b, INITIAL, 0, c);
        c.extend([
            LocalGet(1),
            Call(l.import(Import::ClassFileLoadLocal)),
            put(b, STACK_TAG),
        ]);
        return Ok(());
    }
    if op < 54 {
        set_tag(b, tag, c);
        return Ok(());
    }
    c.push(LocalGet(1));
    field(b, INITIAL, 0, c);
    c.extend([I32GeU, If(E), LocalGet(0), cast(b)]);
    field(b, EXTRA, 0, c);
    c.extend([RefCastNullable(ARRAY_HEAP), LocalGet(1)]);
    field(b, INITIAL, 0, c);
    c.push(I32Sub);
    if op == 58 {
        field(b, STACK_TAG, 0, c);
    } else {
        c.push(I32Const(tag));
    }
    c.extend([
        I32Const(0),
        ArrayNewDefault(l.classes.load("[I")?),
        Call(l.import(Import::ClassFileStoreLocal)),
        put(b, EXTRA),
        End,
    ]);
    Ok(())
}

pub(super) fn with<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let label = Builtin::by_name("java/lang/classfile/instruction/LabelTarget").unwrap();
    let ty = l.classes.load_builtin(label);
    c.push(LocalGet(1));
    l.type_test(ty, c);
    c.extend([
        If(E),
        LocalGet(0),
        LocalGet(1),
        call(label, "label", LABEL, l)?,
        call(CodeBuilder.builtin(), "labelBinding", BIND, l)?,
        Return,
        End,
    ]);
    let catch = Builtin::by_name("java/lang/classfile/instruction/ExceptionCatch").unwrap();
    let ty = l.classes.load_builtin(catch);
    c.push(LocalGet(1));
    l.type_test(ty, c);
    c.extend([If(E), LocalGet(0)]);
    for name in ["tryStart", "tryEnd", "handler"] {
        c.extend([LocalGet(1), call(catch, name, LABEL, l)?]);
    }
    c.extend([LocalGet(1),call(catch,"catchType",OPTIONAL,l)?,call(CodeBuilder.builtin(),"exceptionCatch","(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;Ljava/util/Optional;)Ljava/lang/classfile/CodeBuilder;",l)?,Return,End]);
    let branch = Builtin::by_name("java/lang/classfile/instruction/BranchInstruction").unwrap();
    let inst = Builtin::by_name("java/lang/classfile/Instruction").unwrap();
    let ty = l.classes.load_builtin(branch);
    c.push(LocalGet(1));
    l.type_test(ty, c);
    c.extend([
        If(E),
        LocalGet(0),
        LocalGet(1),
        call(inst, "opcode", "()Ljava/lang/classfile/Opcode;", l)?,
        LocalGet(1),
        call(branch, "target", LABEL, l)?,
        call(CodeBuilder.builtin(), "branch", BRANCH, l)?,
        Return,
        End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let ty = instruction::label_type(l);
    let cb = CodeBuilder.builtin();
    match op {
        Op::Start => field(b, START, 0, c),
        Op::End => field(b, END_LABEL, 0, c),
        Op::New => new_label(0, ty, false, c),
        Op::Bound => {
            c.extend([
                LocalGet(0),
                LocalGet(0),
                call(cb, "newLabel", LABEL, l)?,
                LocalTee(1),
                call(cb, "labelBinding", BIND, l)?,
                Drop,
                LocalGet(1),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Op::Branch => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                call(
                    Builtin::Opcodes(opcodes::Class::Opcode),
                    "bytecode",
                    "()I",
                    l,
                )?,
                LocalSet(3),
            ]);
            for (byte, name) in JUMPS {
                c.extend([
                    LocalGet(3),
                    I32Const(*byte),
                    I32Eq,
                    If(E),
                    LocalGet(0),
                    LocalGet(2),
                    call(cb, name, BIND, l)?,
                    Return,
                    End,
                ]);
            }
            throw(BAD, l, c);
            c.push(Unreachable);
            return Ok(vec![INT]);
        }
        Op::Bind | Op::Jump(_) => {
            nonnull(1, l, c);
            c.extend([LocalGet(0), LocalGet(1), mapping(l)?, LocalSet(1)]);
            field(ty, OWNER, 1, c);
            c.extend([LocalGet(0), RefEq, I32Eqz]);
            reject(BAD, l, c);
            if let Op::Jump(bytecode) = op {
                jump(b, ty, bytecode, l, c)?;
            } else {
                bind(b, ty, l, c)?;
            }
            c.push(LocalGet(0));
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
pub(super) const JUMPS: &[(i32, &str)] = &[
    (153, "ifeq"),
    (154, "ifne"),
    (155, "iflt"),
    (156, "ifge"),
    (157, "ifgt"),
    (158, "ifle"),
    (159, "if_icmpeq"),
    (160, "if_icmpne"),
    (161, "if_icmplt"),
    (162, "if_icmpge"),
    (163, "if_icmpgt"),
    (164, "if_icmple"),
    (165, "if_acmpeq"),
    (166, "if_acmpne"),
    (167, "goto_"),
    (198, "ifnull"),
    (199, "ifnonnull"),
    (200, "goto_w"),
];

fn merge<R: Read + Seek>(
    b: u32,
    ty: u32,
    target: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    field(ty, HEIGHT, target, c);
    c.extend([I32Const(-1), I32Eq, If(E)]);
    for (slot, source) in [(HEIGHT, DEPTH), (TAG, STACK_TAG), (LOCAL, EXTRA)] {
        c.extend([LocalGet(target), cast(ty)]);
        field(b, source, 0, c);
        c.push(put(ty, slot));
    }
    c.push(Else);
    field(ty, HEIGHT, target, c);
    field(b, DEPTH, 0, c);
    c.push(I32Ne);
    reject(BAD, l, c);
    field(b, DEPTH, 0, c);
    c.extend([If(E), LocalGet(target), cast(ty), LocalGet(0)]);
    field(ty, TAG, target, c);
    field(b, STACK_TAG, 0, c);
    c.push(call(DirectCodeBuilder.builtin(), "$joinTag", "(II)I", l)?);
    c.push(put(ty, TAG));
    field(ty, TAG, target, c);
    c.push(I32Eqz);
    reject(UNSUPPORTED, l, c);
    c.extend([LocalGet(0), cast(b)]);
    field(ty, TAG, target, c);
    c.extend([
        put(b, STACK_TAG),
        End,
        LocalGet(target),
        cast(ty),
        LocalGet(0),
    ]);
    field(ty, LOCAL, target, c);
    field(b, EXTRA, 0, c);
    c.extend([
        call(DirectCodeBuilder.builtin(), "$joinLocals", "([I[I)[I", l)?,
        put(ty, LOCAL),
        End,
    ]);
    Ok(())
}

fn bind<R: Read + Seek>(b: u32, ty: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(ty, BCI, 1, c);
    c.extend([I32Const(-1), I32Ne]);
    reject(BAD, l, c);
    field(b, END_LABEL, 0, c);
    c.extend([LocalGet(1), RefEq]);
    reject(BAD, l, c);
    field(b, TERMINATED, 0, c);
    c.push(If(E));
    field(ty, HEIGHT, 1, c);
    c.extend([I32Const(0), I32GeS, If(E)]);
    for (slot, source) in [(DEPTH, HEIGHT), (STACK_TAG, TAG), (EXTRA, LOCAL)] {
        c.extend([LocalGet(0), cast(b)]);
        field(ty, source, 1, c);
        c.push(put(b, slot));
    }
    field(b, DEPTH, 0, c);
    field(b, MAX_STACK, 0, c);
    c.extend([I32GtU, If(E), LocalGet(0), cast(b)]);
    field(b, DEPTH, 0, c);
    c.push(put(b, MAX_STACK));
    c.push(End);
    c.extend([
        LocalGet(0),
        cast(b),
        I32Const(0),
        put(b, TERMINATED),
        End,
        Else,
    ]);
    merge(b, ty, 1, l, c)?;
    c.extend([LocalGet(0), cast(b)]);
    field(ty, LOCAL, 1, c);
    c.push(put(b, EXTRA));
    c.extend([End, LocalGet(1), cast(ty)]);
    field(b, BUF, 0, c);
    c.extend([call(Buffer.builtin(), "size", "()I", l)?, put(ty, BCI)]);
    field(b, LAST, 0, c);
    c.extend([
        cast(ty),
        LocalGet(1),
        put(ty, FOLLOWING),
        LocalGet(0),
        cast(b),
        LocalGet(1),
        put(b, LAST),
    ]);
    Ok(())
}

fn jump<R: Read + Seek>(b: u32, ty: u32, op: i32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let width = if op == 200 { 4 } else { 2 };
    if matches!(op, 167 | 200) {
        field(b, TERMINATED, 0, c);
        reject(UNSUPPORTED, l, c);
        c.extend([LocalGet(0), cast(b), I32Const(1), put(b, TERMINATED)]);
    } else {
        stack(
            b,
            if (159..=166).contains(&op) { 2 } else { 1 },
            0,
            false,
            l,
            c,
        );
    }
    byte(b, I32Const(op), l, c)?;
    offset(b, ty, 1, None, width, l, c)
}

// Each switch instruction has many operands. Their displacements share
// the opcode's origin but have distinct byte positions in the output.
pub(super) fn offset<R: Read + Seek>(
    b: u32,
    ty: u32,
    target: u32,
    origin: Option<u32>,
    width: i32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let patch = l.builtin_instance(BranchPatch.builtin());
    let w = Buffer.builtin();
    if origin.is_some() {
        nonnull(target, l, c);
        c.extend([LocalGet(0), LocalGet(target), mapping(l)?, LocalSet(target)]);
        field(ty, OWNER, target, c);
        c.extend([LocalGet(0), RefEq, I32Eqz]);
        reject(BAD, l, c);
    }
    merge(b, ty, target, l, c)?;
    c.extend([
        LocalGet(target),
        cast(ty),
        I32Const(1),
        put(ty, TARGET),
        LocalGet(0),
        cast(b),
    ]);
    field(b, PATCHES, 0, c);
    c.push(LocalGet(target));
    if let Some(pc) = origin {
        c.push(LocalGet(pc));
    } else {
        field(b, BUF, 0, c);
        c.extend([call(w, "size", "()I", l)?, I32Const(1), I32Sub]);
    }
    c.push(I32Const(width));
    field(b, BUF, 0, c);
    c.extend([
        call(w, "size", "()I", l)?,
        StructNew(patch),
        put(b, PATCHES),
    ]);
    field(b, BUF, 0, c);
    c.extend([
        I32Const(0),
        call(
            w,
            if width == 4 { "writeInt" } else { "writeU2" },
            "(I)V",
            l,
        )?,
    ]);
    Ok(())
}

// GeneratedCode.$finish saves the major version in 9 before reusing 1 as scratch.
// 2 node, 3 writer, 4 frame count, 5 previous BCI, 6 delta, 7 extra local.
pub(super) fn finish<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let ty = instruction::label_type(l);
    let patch = l.builtin_instance(BranchPatch.builtin());
    let w = Buffer.builtin();
    let buf = l.builtin_instance(w);
    let bytes = l.classes.load("[B")?;
    field(b, BUF, 8, c);
    c.push(LocalSet(3));
    field(b, END_LABEL, 8, c);
    c.extend([
        cast(ty),
        LocalGet(3),
        call(w, "size", "()I", l)?,
        put(ty, BCI),
    ]);
    type_annotations::finish(b, l, c)?;
    scopes::finish(b, l, c)?;
    lines::finish(b, l, c)?;
    field(b, BUF, 8, c);
    c.push(LocalSet(3));
    field(b, PATCHES, 8, c);
    c.extend([LocalTee(2), RefIsNull, I32Eqz, If(E), Loop(E)]);
    field(patch, 1, 2, c);
    c.push(cast(ty));
    c.extend([
        StructGet {
            struct_type_index: ty,
            field_index: BCI,
        },
        LocalTee(6),
        LocalGet(3),
        call(w, "size", "()I", l)?,
        I32GeU,
    ]);
    reject(BAD, l, c);
    c.push(LocalGet(6));
    field(patch, 2, 2, c);
    c.extend([I32Sub, LocalSet(6)]);
    field(patch, 3, 2, c);
    c.extend([
        I32Const(2),
        I32Eq,
        If(E),
        LocalGet(6),
        LocalGet(6),
        I32Extend16S,
        I32Ne,
    ]);
    reject(BAD, l, c);
    c.extend([End, LocalGet(3)]);
    field(patch, 4, 2, c);
    field(patch, 3, 2, c);
    c.extend([LocalGet(6), call(w, "patchInt", "(III)V", l)?]);
    field(patch, 0, 2, c);
    c.extend([LocalTee(2), RefIsNull, I32Eqz, BrIf(0), End, End]);
    field(b, HANDLER_COUNT, 8, c);
    c.push(If(E));
    handlers::prepare(b, ty, l, c)?;
    c.push(End);
    field(b, HANDLER_COUNT, 8, c);
    field(b, PATCHES, 8, c);
    c.extend([RefIsNull, I32Eqz, I32Or, LocalGet(9), I32And, If(E)]);
    // The attribute name precedes any verification-only class references.
    field(b, 0, 8, c);
    c.extend([
        Call(word("StackMapTable", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        Drop,
        LocalGet(8),
        cast(b),
    ]);
    field(b, 0, 8, c);
    c.extend([
        I32Const(32),
        ArrayNewDefault(bytes),
        I32Const(0),
        StructNew(buf),
        LocalTee(3),
        put(b, FRAMES),
        I32Const(0),
        LocalSet(4),
        I32Const(-1),
        LocalSet(5),
        I32Const(0),
        LocalSet(7),
    ]);
    field(b, START, 8, c);
    c.extend([LocalSet(2), Loop(E)]);
    field(ty, TARGET, 2, c);
    field(ty, BCI, 2, c);
    c.extend([LocalGet(5), I32Ne, I32And, If(E)]);
    field(ty, BCI, 2, c);
    c.extend([LocalGet(5), I32Sub, I32Const(1), I32Sub, LocalSet(6)]);
    frame(ty, l, c)?;
    field(ty, BCI, 2, c);
    c.extend([
        LocalSet(5),
        LocalGet(4),
        I32Const(1),
        I32Add,
        LocalSet(4),
        End,
    ]);
    field(ty, FOLLOWING, 2, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        BrIf(0),
        End,
        LocalGet(8),
        cast(b),
        LocalGet(4),
        put(b, FRAME_COUNT),
        End,
    ]);
    Ok(())
}

// Scratch locals of GeneratedCode.$finish, after handler and debug tables.
const THIS_CLASS_ENTRY: u32 = 14;
const FORMAT: u32 = 15;
const ENTRIES: u32 = 16;
const PARAM_INDEX: u32 = 17;
const PARAM: u32 = 18;
const LETTER: u32 = 19;
const PARAM_COUNT: u32 = 20;
const PREVIOUS: u32 = 21;
const ENTRY_INDEX: u32 = 22;
const ENTRY_COUNT: u32 = 23;

fn stack_item<R: Read + Seek>(ty: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    // same_locals_1_stack_item_frame uses a single verification type,
    // including for long and double values which take two operand slots.
    field(ty, TAG, 2, c);
    c.extend([I32Const(0), I32LeS]);
    reject(UNSUPPORTED, l, c);
    field(ty, HEIGHT, 2, c);
    c.extend([I32Const(2), I32Const(1)]);
    field(ty, TAG, 2, c);
    c.extend([I32Const(3), I32Sub, I32Const(2), I32LtU, Select, I32Ne]);
    reject(UNSUPPORTED, l, c);
    Ok(())
}

fn frame<R: Read + Seek>(ty: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let w = Buffer.builtin();
    let u1 = call(w, "writeU1", "(I)V", l)?;
    let u2 = call(w, "writeU2", "(I)V", l)?;
    let tags = l.classes.load("[I")?;
    c.extend([LocalGet(PREVIOUS), RefCastNullable(ARRAY_HEAP)]);
    field(ty, LOCAL, 2, c);
    c.extend([LocalTee(PREVIOUS), RefCastNullable(ARRAY_HEAP)]);
    field(ty, HEIGHT, 2, c);
    c.extend([
        I32Const(0),
        ArrayNewDefault(tags),
        Call(l.import(Import::ClassFileFrameLocals)),
        LocalSet(ENTRIES),
        LocalTee(FORMAT),
        I32Const(0),
        I32LtS,
    ]);
    reject(UNSUPPORTED, l, c);
    c.extend([
        LocalGet(FORMAT),
        If(E),
        LocalGet(3),
        LocalGet(FORMAT),
        u1.clone(),
        LocalGet(3),
        LocalGet(6),
        u2.clone(),
        LocalGet(FORMAT),
        I32Const(255),
        I32Eq,
        If(E),
    ]);
    full_locals(l, c)?;
    c.extend([
        End,
        LocalGet(ENTRIES),
        cast(tags),
        ArrayLen,
        LocalSet(ENTRY_COUNT),
    ]);
    code::start(ENTRY_INDEX, ENTRY_COUNT, c);
    c.extend([
        LocalGet(ENTRIES),
        cast(tags),
        LocalGet(ENTRY_INDEX),
        ArrayGet(tags),
    ]);
    write_tag(l, c)?;
    code::end(ENTRY_INDEX, c);
    c.extend([LocalGet(FORMAT), I32Const(255), I32Eq, If(E), LocalGet(3)]);
    field(ty, HEIGHT, 2, c);
    c.extend([I32Eqz, I32Eqz, u2.clone()]);
    field(ty, HEIGHT, 2, c);
    c.push(If(E));
    stack_item(ty, l, c)?;
    field(ty, TAG, 2, c);
    write_tag(l, c)?;
    handlers::frame_class(ty, l, c)?;
    c.extend([End, End, Else]);
    field(ty, HEIGHT, 2, c);
    c.push(If(E));
    stack_item(ty, l, c)?;
    c.extend([
        LocalGet(6),
        I32Const(64),
        I32LtU,
        If(E),
        LocalGet(3),
        LocalGet(6),
        I32Const(64),
        I32Add,
        u1.clone(),
        Else,
        LocalGet(3),
        I32Const(247),
        u1.clone(),
        LocalGet(3),
        LocalGet(6),
        u2.clone(),
        End,
    ]);
    field(ty, TAG, 2, c);
    write_tag(l, c)?;
    handlers::frame_class(ty, l, c)?;
    c.extend([
        Else,
        LocalGet(6),
        I32Const(64),
        I32LtU,
        If(E),
        LocalGet(3),
        LocalGet(6),
        u1.clone(),
        Else,
        LocalGet(3),
        I32Const(251),
        u1,
        LocalGet(3),
        LocalGet(6),
        u2,
        End,
        End,
        End,
    ]);
    Ok(())
}

pub(super) fn enabled(b: u32, tmp: u32, c: &mut Code) {
    field(b, FRAME_COUNT, tmp, c);
    c.extend([I32Eqz, I32Eqz]);
}

pub(super) fn frame_size<R: Read + Seek>(
    b: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    enabled(b, tmp, c);
    // Keep the original length below the if block's stack boundary.
    c.push(If(BlockType::Result(INT)));
    field(b, FRAMES, tmp, c);
    c.extend([
        call(Buffer.builtin(), "size", "()I", l)?,
        I32Const(8),
        I32Add,
        Else,
        I32Const(0),
        End,
        I32Add,
    ]);
    Ok(())
}

pub(super) fn write_frames<R: Read + Seek>(
    b: u32,
    tmp: u32,
    tail: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    let buf = l.builtin_instance(w);
    let u2 = call(w, "writeU2", "(I)V", l)?;
    enabled(b, tmp, c);
    c.extend([If(E), LocalGet(tail)]);
    field(b, 0, tmp, c);
    c.extend([
        Call(word("StackMapTable", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        call(
            w,
            "writeIndex",
            "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
            l,
        )?,
        LocalGet(tail),
    ]);
    field(b, FRAMES, tmp, c);
    c.extend([
        call(w, "size", "()I", l)?,
        I32Const(2),
        I32Add,
        call(w, "writeInt", "(I)V", l)?,
        LocalGet(tail),
    ]);
    field(b, FRAME_COUNT, tmp, c);
    c.push(u2.clone());
    field(b, FRAMES, tmp, c);
    c.extend([LocalSet(tmp), LocalGet(tail)]);
    field(buf, writer::BYTES, tmp, c);
    c.push(I32Const(0));
    field(buf, writer::SIZE, tmp, c);
    c.extend([call(w, "writeBytes", "([BII)V", l)?, End]);
    Ok(())
}

// A decoded label has a BCI in its source model and no builder owner.
// Allocate a separate destination label for each identity. Two transforms
// of the same model can therefore change offsets independently.
pub(super) fn mapping<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    call(
        DirectCodeBuilder.builtin(),
        "$mapLabel",
        "(Ljava/lang/classfile/Label;)Ljava/lang/classfile/Label;",
        l,
    )
}
pub(super) fn map_label<R: Read + Seek>(
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const LABEL_MAP: u32 = 32;
    let ty = instruction::label_type(l);
    field(ty, OWNER, 1, c);
    c.extend([RefIsNull, I32Eqz, If(E), LocalGet(1), Return, End]);
    let map = Builtin::Collections(Collection::IdentityHashMap);
    let (m, init) = collections::constructor(b, map, "()V", l)?;
    field(b, LABEL_MAP, 0, c);
    c.extend([
        LocalTee(2),
        RefIsNull,
        If(E),
        StructNewDefault(m),
        LocalTee(2),
        Call(init),
        LocalGet(0),
        cast(b),
        LocalGet(2),
        put(b, LABEL_MAP),
        End,
        LocalGet(2),
        LocalGet(1),
        call(map, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?,
        LocalTee(3),
        RefIsNull,
        If(E),
        LocalGet(2),
        LocalGet(1),
    ]);
    new_label(0, ty, false, c);
    c.extend([
        LocalTee(3),
        call(
            map,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
        Drop,
        End,
        LocalGet(3),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

// A full_frame repeats the initial method parameters. They are verification
// entries, so a category-2 parameter contributes one entry, not two slots.
fn full_locals<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let b = l.classes.load_builtin(DirectCodeBuilder.builtin());
    let w = Buffer.builtin();
    let desc = MethodTypeDesc.builtin();
    c.push(LocalGet(3));
    field(b, SIGNATURE, 8, c);
    c.extend([
        call(desc, "parameterCount", "()I", l)?,
        LocalTee(PARAM_COUNT),
        LocalGet(ENTRIES),
        cast(l.classes.load("[I")?),
        ArrayLen,
        I32Add,
    ]);
    field(b, STATIC_METHOD, 8, c);
    c.extend([I32Eqz, I32Add, call(w, "writeU2", "(I)V", l)?]);
    field(b, STATIC_METHOD, 8, c);
    c.extend([I32Eqz, If(E), I32Const(9)]);
    write_tag(l, c)?;
    c.push(End);
    code::start(PARAM_INDEX, PARAM_COUNT, c);
    c.extend([LocalGet(PARAM_INDEX), I32Const(10), I32Add]);
    write_tag(l, c)?;
    code::end(PARAM_INDEX, c);
    Ok(())
}

// Tags 0..7 are JVM tags, 9 denotes the receiver, 10+n a parameter.
// A handler writes its own class index after tag 7.
fn write_tag<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let b = l.classes.load_builtin(DirectCodeBuilder.builtin());
    let w = Buffer.builtin();

    let u1 = call(w, "writeU1", "(I)V", l)?;
    let index = call(
        w,
        "writeIndex",
        "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
        l,
    )?;
    c.extend([
        LocalTee(LETTER),
        I32Const(9),
        I32LtU,
        If(E),
        LocalGet(3),
        LocalGet(LETTER),
        u1.clone(),
        Else,
        LocalGet(LETTER),
        I32Const(9),
        I32Eq,
        If(E),
        LocalGet(3),
        I32Const(7),
        u1.clone(),
        LocalGet(3),
        LocalGet(THIS_CLASS_ENTRY),
        index.clone(),
        Else,
    ]);
    c.extend([
        LocalGet(8),
        LocalGet(LETTER),
        call(
            DirectCodeBuilder.builtin(),
            "$tagDesc",
            "(I)Ljava/lang/constant/ClassDesc;",
            l,
        )?,
        LocalTee(PARAM),
        call(ClassDesc.builtin(), "descriptorString", TEXT, l)?,
        I32Const(0),
        call(Builtin::String, "charAt", "(I)C", l)?,
        LocalSet(LETTER),
        LocalGet(3),
        LocalGet(LETTER),
        I32Const(76),
        I32Eq,
        LocalGet(LETTER),
        I32Const(91),
        I32Eq,
        I32Or,
        If(BlockType::Result(INT)),
        I32Const(7),
        Else,
        I32Const(1),
    ]);
    for (letter, tag) in [(b'F', 2), (b'D', 3), (b'J', 4)] {
        c.extend([
            I32Const(tag),
            LocalGet(LETTER),
            I32Const(letter as i32),
            I32Ne,
            Select,
        ]);
    }
    c.extend([
        End,
        LocalTee(LETTER),
        u1,
        I32Const(7),
        LocalGet(LETTER),
        I32Eq,
        If(E),
        LocalGet(3),
    ]);
    field(b, 0, 8, c);
    c.extend([
        LocalGet(PARAM),
        call(CPB, "classEntry", CLASS_DESC, l)?,
        index,
        End,
    ]);
    c.extend([End, End]);
    Ok(())
}
