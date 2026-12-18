//! Calendar subclasses can inspect or change these fields between calls.
//! Instances produced directly by factories never expose protected storage.
use super::super::link::NULL_REF;
use super::*;

pub(in crate::wasm::bytecode) const PROTECTED_FIELDS: &[(u16, &str, &str)] = &[
    (PROTECTED, "fields", "[I"),
    (PROTECTED, "isSet", "[Z"),
    (PROTECTED, "time", "J"),
    (PROTECTED, "isTimeSet", "Z"),
    (PROTECTED, "areFieldsSet", "Z"),
];

pub(super) fn new_instance(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I64Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(class),
    ]);
}

fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

pub(super) fn set_flag(class: u32, index: u32, flag: bool, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(i32::from(flag)),
        store(class, index),
    ]);
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for (index, desc) in [(abi::FIELDS, "[I"), (abi::IS_SET_ARRAY, "[Z")] {
        code.extend([
            W::LocalGet(local),
            cast(class),
            W::I32Const(17),
            W::ArrayNewDefault(linker.classes.load(desc)?),
            store(class, index),
        ]);
    }
    sync(class, local, false, linker, code);
    Ok(())
}

pub(super) fn clone_arrays<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, abi::FIELDS, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    for (index, desc) in [(abi::FIELDS, "[I"), (abi::IS_SET_ARRAY, "[Z")] {
        let array = linker.classes.load(desc)?;
        code.extend([
            W::LocalGet(1),
            cast(class),
            W::I32Const(17),
            W::ArrayNewDefault(array),
            store(class, index),
        ]);
        for local in [1, 0] {
            field(class, index, local, code);
            code.extend([cast(array), W::I32Const(0)]);
        }
        code.extend([
            W::I32Const(17),
            W::ArrayCopy {
                array_type_index_dst: array,
                array_type_index_src: array,
            },
        ]);
    }
    code.push(W::End);
    Ok(())
}

pub(super) fn sync<R: Read + Seek>(
    class: u32,
    local: u32,
    input: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, abi::FIELDS, local, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        cast(class),
    ]);
    field(class, STATE, local, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(i32::from(input)),
        W::Call(linker.import(Import::CalendarSync)),
        W::End,
    ]);
}

fn update_time<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, abi::TIME_SET, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call_from(
            class,
            Class::Calendar.builtin(),
            "computeTime",
            "()V",
            linker,
        )?),
    ]);
    set_flag(class, abi::TIME_SET, true, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn time<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, abi::FIELDS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I64))]);
    operation(
        class,
        abi::TIME,
        W::I32Const(0),
        &[W::I64Const(0)],
        linker,
        code,
    );
    code.push(W::Else);
    update_time(class, linker, code)?;
    field(class, abi::MILLIS, 0, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn complete<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, abi::FIELDS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    operation(
        class,
        abi::COMPLETE,
        W::I32Const(0),
        &[W::I64Const(0)],
        linker,
        code,
    );
    code.extend([W::Drop, W::Return, W::End]);
    update_time(class, linker, code)?;
    field(class, abi::FIELDS_SET, 0, code);
    field(class, abi::ALL_FIELDS, 0, code);
    code.extend([
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call_from(
            class,
            Class::Calendar.builtin(),
            "computeFields",
            "()V",
            linker,
        )?),
    ]);
    set_flag(class, abi::FIELDS_SET, true, code);
    set_flag(class, abi::ALL_FIELDS, true, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn internal_get<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, abi::FIELDS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
    operation(
        class,
        abi::RAW_FIELD,
        W::LocalGet(1),
        &[W::I64Const(0)],
        linker,
        code,
    );
    code.extend([W::I32WrapI64, W::Else]);
    let array = linker.classes.load("[I")?;
    code.push(W::LocalGet(1));
    field(class, abi::FIELDS, 0, code);
    code.extend([cast(array), W::ArrayLen, W::I32GeU, W::If(BlockType::Empty)]);
    throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.push(W::End);
    field(class, abi::FIELDS, 0, code);
    code.extend([cast(array), W::LocalGet(1), W::ArrayGet(array), W::End]);
    Ok(())
}
