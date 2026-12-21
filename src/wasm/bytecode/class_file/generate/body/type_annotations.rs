//! Defer type annotations until all instruction and range labels are bound.
use super::*;
use crate::wasm::bytecode::instruction;

const FIRST: u32 = 33;
const LAST_ATTR: u32 = 34;
const LIST_T: Builtin = Builtin::Collections(Collection::List);
const LABEL: &str = "()Ljava/lang/classfile/Label;";
const KINDS: [Kind; 2] = [
    Kind::RuntimeVisibleTypeAnnotations,
    Kind::RuntimeInvisibleTypeAnnotations,
];

// Each visibility occurs at most once. A replacement moves to the end.
pub(super) fn with<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) {
    for kind in KINDS {
        let ty = l.classes.load_builtin(AttributeType(kind).builtin());
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.push(If(E));
        field(b, LAST_ATTR, 0, c);
        l.type_test(ty, c);
        c.extend([I32Eqz, If(E), LocalGet(0), cast(b)]);
        field(b, LAST_ATTR, 0, c);
        c.extend([
            put(b, FIRST),
            End,
            LocalGet(0),
            cast(b),
            LocalGet(1),
            put(b, LAST_ATTR),
            LocalGet(0),
            Return,
            End,
        ]);
    }
}

// OpenJDK 25 copies an unchanged bound attribute verbatim when the
// destination pool shares its reader, even if instructions have moved.
// A new attribute built from the same annotation list instead maps labels.
fn copy_bound<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    const READER: u32 = 13;
    const OFFSET: u32 = 6;
    let reader = ClassReader.builtin();
    for kind in KINDS {
        let ty = l.classes.load_builtin(Bound(kind).builtin());
        c.extend([LocalGet(2), RefTestNonNull(HeapType::Concrete(ty)), If(E)]);
        field(ty, 7, 2, c);
        c.extend([LocalTee(OFFSET), If(E), LocalGet(3)]);
        field(ty, 6, 2, c);
        c.extend([
            call(
                ClassModel.builtin(),
                "constantPool",
                "()Ljava/lang/classfile/constantpool/ConstantPool;",
                l,
            )?,
            LocalTee(READER),
            call(
                Buffer.builtin(),
                "canWriteDirect",
                "(Ljava/lang/classfile/constantpool/ConstantPool;)Z",
                l,
            )?,
            If(E),
            LocalGet(READER),
            LocalGet(3),
            LocalGet(OFFSET),
            I32Const(6),
            I32Sub,
            LocalGet(READER),
            LocalGet(OFFSET),
            I32Const(4),
            I32Sub,
            call(reader, "readInt", "(I)I", l)?,
            I32Const(6),
            I32Add,
            call(
                reader,
                "copyBytesTo",
                "(Ljava/lang/classfile/BufWriter;II)V",
                l,
            )?,
            Br(3),
            End,
            End,
            End,
        ]);
    }
    Ok(())
}

// $finish has already bound endLabel. Locals 2 and 3 are the list and
// output buffer, 4..6 are the cursor, count and length patch position.
pub(super) fn finish<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let w = Buffer.builtin();
    let size = call(w, "size", "()I", l)?;
    for slot in [FIRST, LAST_ATTR] {
        field(b, slot, 8, c);
        c.extend([LocalTee(2), RefIsNull, I32Eqz, If(E)]);
        scopes::begin_attribute(b, l, c)?;
        c.push(Block(E));
        copy_bound(l, c)?;
        c.extend([
            LocalGet(3),
            LocalGet(2),
            call(Attribute.builtin(), "attributeName", UTF8, l)?,
            call(
                w,
                "writeIndex",
                "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
                l,
            )?,
            LocalGet(3),
            size.clone(),
            LocalSet(6),
            LocalGet(3),
            I32Const(0),
            call(w, "writeInt", "(I)V", l)?,
            LocalGet(2),
        ]);
        let visible = AttributeType(KINDS[0]).builtin();
        let ty = l.classes.load_builtin(visible);
        l.type_test(ty, c);
        c.extend([
            If(BlockType::Result(PAYLOAD)),
            LocalGet(2),
            call(visible, "annotations", LIST, l)?,
            Else,
            LocalGet(2),
            call(AttributeType(KINDS[1]).builtin(), "annotations", LIST, l)?,
            End,
            LocalSet(2),
            LocalGet(3),
            LocalGet(2),
            call(LIST_T, "size", "()I", l)?,
            LocalTee(5),
            call(w, "writeU2", "(I)V", l)?,
        ]);
        code::start(4, 5, c);
        c.extend([
            LocalGet(3),
            LocalGet(2),
            LocalGet(4),
            call(LIST_T, "get", "(I)Ljava/lang/Object;", l)?,
            LocalGet(8),
            annotation_writer::write_type(l)?,
        ]);
        code::end(4, c);
        c.extend([
            LocalGet(3),
            LocalGet(6),
            I32Const(4),
            LocalGet(3),
            size.clone(),
            LocalGet(6),
            I32Sub,
            I32Const(4),
            I32Sub,
            call(w, "patchInt", "(III)V", l)?,
            End,
            End,
        ]);
    }
    Ok(())
}

const BUILDER: u32 = 2;
const TAG: u32 = 3;
const COUNT: u32 = 4;
const TARGET: u32 = 5;
const TABLE: u32 = 6;
const ROW: u32 = 7;
const START_PC: u32 = 8;
const RESOLVED: u32 = 9;

fn offset<R: Read + Seek>(
    local: u32,
    owner: Builtin,
    getter: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let label = instruction::label_type(l);
    c.extend([LocalGet(BUILDER), RefIsNull]);
    reject(Builtin::IllegalArgumentException, l, c);
    c.extend([
        LocalGet(BUILDER),
        LocalGet(local),
        call(owner, getter, LABEL, l)?,
        branches::mapping(l)?,
        LocalTee(RESOLVED),
        cast(label),
        StructGet {
            struct_type_index: label,
            field_index: branches::OWNER,
        },
        LocalGet(BUILDER),
        RefEq,
        I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, l, c);
    c.extend([
        LocalGet(RESOLVED),
        cast(label),
        StructGet {
            struct_type_index: label,
            field_index: branches::BCI,
        },
    ]);
    Ok(())
}

// writeTypeAnnotation calls this only for target_type 0x40 and above.
pub(in crate::wasm::bytecode::class_file::generate) fn target<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    let u2 = call(w, "writeU2", "(I)V", l)?;
    let range = LocalVarTargetInfo.builtin();
    c.extend([
        LocalGet(TAG),
        I32Const(0x41),
        I32LeU,
        If(E),
        LocalGet(0),
        LocalGet(TARGET),
        call(LocalVarTarget.builtin(), "table", LIST, l)?,
        LocalTee(TABLE),
        call(LIST_T, "size", "()I", l)?,
        LocalTee(COUNT),
        u2.clone(),
    ]);
    code::start(TAG, COUNT, c);
    c.extend([
        LocalGet(TABLE),
        LocalGet(TAG),
        call(LIST_T, "get", "(I)Ljava/lang/Object;", l)?,
        LocalSet(ROW),
        LocalGet(0),
    ]);
    offset(ROW, range, "startLabel", l, c)?;
    c.extend([LocalTee(START_PC), u2.clone(), LocalGet(0)]);
    offset(ROW, range, "endLabel", l, c)?;
    c.extend([
        LocalGet(START_PC),
        I32Sub,
        u2.clone(),
        LocalGet(0),
        LocalGet(ROW),
        call(range, "index", "()I", l)?,
        u2.clone(),
    ]);
    code::end(TAG, c);
    c.extend([
        Else,
        LocalGet(0),
        LocalGet(TAG),
        I32Const(0x42),
        I32Eq,
        If(BlockType::Result(INT)),
        LocalGet(TARGET),
        call(CatchTarget.builtin(), "exceptionTableIndex", "()I", l)?,
        Else,
        LocalGet(TAG),
        I32Const(0x47),
        I32LtU,
        If(BlockType::Result(INT)),
    ]);
    offset(TARGET, OffsetTarget.builtin(), "target", l, c)?;
    c.push(Else);
    offset(TARGET, TypeArgumentTarget.builtin(), "target", l, c)?;
    c.extend([
        End,
        End,
        u2,
        LocalGet(TAG),
        I32Const(0x47),
        I32GeU,
        If(E),
        LocalGet(0),
        LocalGet(TARGET),
        call(TypeArgumentTarget.builtin(), "typeArgumentIndex", "()I", l)?,
        call(w, "writeU1", "(I)V", l)?,
        End,
        End,
    ]);
    Ok(())
}
