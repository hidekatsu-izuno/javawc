use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        concurrent, filesystem::path, instant::static_call, link::NULL_REF,
        zoned_date_time::Class as Zone,
    },
};

const FILE_TIME: Builtin = Builtin::NioPath(path::Class::FileTime);
const UNIT: Builtin = Builtin::Concurrent(concurrent::Class::TimeUnit);
pub(super) const MODIFIED: u32 = 9;
pub(super) const ACCESS: u32 = 10;
pub(super) const CREATION: u32 = 11;

fn micros<R: Read + Seek>(linker: &mut Linker<R>) -> [W<'static>; 2] {
    let unit = linker.classes.load_builtin(UNIT);
    [
        W::Call(linker.initialize(unit)),
        W::GlobalGet(linker.object_constant(UNIT, "MICROSECONDS").index),
    ]
}

pub(super) fn get_modified<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, MODIFIED, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    field(class, TIME, 0, code);
    code.extend([
        W::I64Const(MISSING_TIME),
        W::I64Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    unpack(class, linker, code);
    code.extend([
        W::Call(static_call(
            class,
            FILE_TIME,
            "fromMillis",
            "(J)Ljava/nio/file/attribute/FileTime;",
            linker,
        )?),
        W::End,
        W::Else,
    ]);
    field(class, MODIFIED, 0, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn store<R: Read + Seek>(
    class: u32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    require_argument(
        match slot {
            MODIFIED => "lastModifiedTime",
            ACCESS => "lastAccessTime",
            _ => "creationTime",
        },
        linker,
        code,
    );
    set(class, 0, slot, [W::LocalGet(1)], code);
    if slot == MODIFIED {
        set(
            class,
            0,
            TIME,
            [
                W::LocalGet(1),
                W::Call(virtual_call(FILE_TIME, "toMillis", "()J", linker)?),
                W::Call(linker.import(Import::ZipPackTime)),
                W::Drop,
            ],
            code,
        );
    }
    code.push(W::LocalGet(0));
    Ok(())
}

// All three paths (setExtra, streaming input and ZipFile) use the same decoder.
// Only fields explicitly present in the record replace previously set values.
pub(in crate::wasm::bytecode::zip_reader) fn decode<R: Read + Seek>(
    class: u32,
    object: u32,
    extra: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let from = static_call(
        class,
        FILE_TIME,
        "from",
        "(JLjava/util/concurrent/TimeUnit;)Ljava/nio/file/attribute/FileTime;",
        linker,
    )?;
    code.extend([
        W::LocalGet(extra),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(extra),
        cast(bytes),
        W::I32Const(i32::from(linker.classes.target_release() == 8)),
        W::Call(linker.import(Import::ZipExtraTimes)),
    ]);
    for slot in [CREATION, ACCESS, MODIFIED] {
        code.extend([
            W::LocalTee(scratch),
            W::I64Const(i64::MIN),
            W::I64Ne,
            W::If(BlockType::Empty),
        ]);
        code.extend([W::LocalGet(object), cast(class), W::LocalGet(scratch)]);
        code.extend(micros(linker));
        code.extend([
            W::Call(from),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
            W::End,
        ]);
    }
    code.push(W::End);
    Ok(())
}

pub(in crate::wasm::bytecode::zip_reader) fn encode<R: Read + Seek>(
    class: u32,
    object: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let to = virtual_call(
        FILE_TIME,
        "to",
        "(Ljava/util/concurrent/TimeUnit;)J",
        linker,
    )?;
    for slot in [MODIFIED, ACCESS, CREATION] {
        field(class, slot, object, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I64)),
            W::I64Const(i64::MIN),
            W::Else,
        ]);
        field(class, slot, object, code);
        code.extend(micros(linker));
        code.extend([W::Call(to), W::End]);
    }
    Ok(())
}

// TIME stores the local DOS fields in its low word and the remaining
// milliseconds in its high word. An explicit FileTime takes precedence.
fn unpack<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, TIME, 0, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release() == 8)),
        W::Call(linker.import(Import::ZipUnpackTime)),
    ]);
}

pub(super) fn get_time<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, MODIFIED, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I64))]);
    field(class, TIME, 0, code);
    code.extend([
        W::I64Const(MISSING_TIME),
        W::I64Eq,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(-1),
        W::Else,
    ]);
    unpack(class, linker, code);
    code.extend([W::End, W::Else]);
    field(class, MODIFIED, 0, code);
    code.extend([
        W::Call(virtual_call(FILE_TIME, "toMillis", "()J", linker)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn set_millis<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    set(
        class,
        0,
        TIME,
        [
            W::LocalGet(1),
            W::Call(linker.import(Import::ZipPackTime)),
            W::LocalSet(2),
        ],
        code,
    );
    set(
        class,
        0,
        MODIFIED,
        [
            W::LocalGet(2),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            W::Call(static_call(
                class,
                FILE_TIME,
                "fromMillis",
                "(J)Ljava/nio/file/attribute/FileTime;",
                linker,
            )?),
            W::Else,
            W::RefNull(NULL_REF),
            W::End,
        ],
        code,
    );
    Ok(vec![ValType::I32])
}

const LOCAL: Builtin = Builtin::LocalDateTime;
const ZONE: Builtin = Builtin::ZonedDateTime(Zone::ZoneId);
const ZONED: Builtin = Builtin::ZonedDateTime(Zone::Zoned);
const BEFORE_1980: i64 = 33 << 16;

pub(super) fn set_local<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const YEAR: u32 = 2;
    const PACKED: u32 = 3;
    super::super::super::documents::nonnull(1, linker, code);
    let second = virtual_call(LOCAL, "getSecond", "()I", linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(LOCAL, "getYear", "()I", linker)?),
        W::I32Const(1980),
        W::I32Sub,
        W::LocalTee(YEAR),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(BEFORE_1980),
        W::Else,
        W::LocalGet(YEAR),
        W::I32Const(25),
        W::I32Shl,
    ]);
    for (name, shift) in [
        ("getMonthValue", 21),
        ("getDayOfMonth", 16),
        ("getHour", 11),
        ("getMinute", 5),
    ] {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(LOCAL, name, "()I", linker)?),
            W::I32Const(shift),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::Call(second),
        W::I32Const(1),
        W::I32ShrU,
        W::I32Or,
        W::I64ExtendI32U,
        W::LocalGet(1),
        W::Call(second),
        W::I32Const(1),
        W::I32And,
        W::I32Const(1000),
        W::I32Mul,
        W::LocalGet(1),
        W::Call(virtual_call(LOCAL, "getNano", "()I", linker)?),
        W::I32Const(1_000_000),
        W::I32DivU,
        W::I32Add,
        W::I64ExtendI32U,
        W::I64Const(32),
        W::I64Shl,
        W::I64Or,
        W::End,
        W::LocalSet(PACKED),
    ]);
    set(class, 0, TIME, [W::LocalGet(PACKED)], code);
    set(
        class,
        0,
        MODIFIED,
        [
            W::LocalGet(PACKED),
            W::I64Const(BEFORE_1980),
            W::I64Eq,
            W::LocalGet(YEAR),
            W::I32Const(127),
            W::I32GtS,
            W::I32Or,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            W::Call(static_call(
                class,
                ZONE,
                "systemDefault",
                "()Ljava/time/ZoneId;",
                linker,
            )?),
            W::Call(virtual_call(
                LOCAL,
                "atZone",
                "(Ljava/time/ZoneId;)Ljava/time/ZonedDateTime;",
                linker,
            )?),
            W::Call(virtual_call(
                ZONED,
                "toInstant",
                "()Ljava/time/Instant;",
                linker,
            )?),
            W::Call(static_call(
                class,
                FILE_TIME,
                "from",
                "(Ljava/time/Instant;)Ljava/nio/file/attribute/FileTime;",
                linker,
            )?),
            W::Else,
            W::RefNull(NULL_REF),
            W::End,
        ],
        code,
    );
    Ok(vec![ValType::I32, ValType::I64])
}

pub(super) fn get_local<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, MODIFIED, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            FILE_TIME,
            "toInstant",
            "()Ljava/time/Instant;",
            linker,
        )?),
        W::Call(static_call(
            class,
            ZONE,
            "systemDefault",
            "()Ljava/time/ZoneId;",
            linker,
        )?),
        W::Call(static_call(
            class,
            LOCAL,
            "ofInstant",
            "(Ljava/time/Instant;Ljava/time/ZoneId;)Ljava/time/LocalDateTime;",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    field(class, TIME, 0, code);
    code.extend([
        W::LocalTee(2),
        W::I64Const(32),
        W::I64ShrS,
        W::I32WrapI64,
        W::LocalSet(3),
    ]);
    for (shift, mask) in [(25, 127), (21, 15), (16, 31), (11, 31), (5, 63), (0, 31)] {
        code.extend([
            W::LocalGet(2),
            W::I32WrapI64,
            W::I32Const(shift),
            W::I32ShrU,
            W::I32Const(mask),
            W::I32And,
        ]);
        if shift == 25 {
            code.extend([W::I32Const(1980), W::I32Add]);
        }
    }
    code.extend([
        W::I32Const(2),
        W::I32Mul,
        W::LocalGet(3),
        W::I32Const(1000),
        W::I32DivS,
        W::I32Add,
        W::LocalGet(3),
        W::I32Const(1000),
        W::I32RemS,
        W::I32Const(1_000_000),
        W::I32Mul,
        W::Call(static_call(
            class,
            LOCAL,
            "of",
            "(IIIIIII)Ljava/time/LocalDateTime;",
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD, ValType::I64, ValType::I32])
}
