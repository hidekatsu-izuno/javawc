//! Java-facing adapter for compiled object-input filter patterns.
use super::*;
use crate::wasm::archive_runtime::Import;
use crate::wasm::bytecode::language;

pub(super) const EXTERN: ValType = ValType::Ref(wasm_encoder::RefType::EXTERNREF);

pub(super) fn parse<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    nonnull(0, linker, code);
    let target = linker.builtin_instance(Builtin::Serialization(Class::PatternFilter));
    code.extend([
        W::LocalGet(0),
        cast(linker.builtin_instance(Builtin::String)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::ParseSerialFilter)),
        W::LocalSet(3),
        W::LocalSet(2),
        W::LocalSet(1),
    ]);
    for (kind, exception) in [
        (1, Builtin::IllegalArgumentException),
        (2, Builtin::NumberFormatException),
    ] {
        code.extend([
            W::LocalGet(3),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(linker.exception(exception), W::LocalGet(2), code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        null(),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(target),
        W::End,
    ]);
    vec![EXTERN, PAYLOAD, ValType::I32]
}

pub(super) fn check<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INFO: Builtin = Builtin::Serialization(Class::FilterInfo);
    const STATUS: Builtin = Builtin::Serialization(Class::FilterStatus);
    const MODULE: Builtin = Builtin::Language(language::Class::Module);
    let status = linker.classes.load_builtin(STATUS);
    nonnull(1, linker, code);
    code.extend([
        W::Call(linker.initialize(status)),
        W::LocalGet(1),
        W::Call(virtual_call(
            INFO,
            "serialClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(INFO, "arrayLength", "()J", linker)?),
        W::LocalSet(5),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(2),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(3),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Class,
            "getModule",
            "()Ljava/lang/Module;",
            linker,
        )?),
        W::Call(virtual_call(
            MODULE,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(4),
        W::End,
        W::End,
    ]);
    field(class, 1, 0, code);
    let string = HeapType::Concrete(linker.builtin_instance(Builtin::String));
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(3),
        W::RefCastNullable(string),
        W::LocalGet(4),
        W::RefCastNullable(string),
    ]);
    for getter in ["depth", "references", "streamBytes"] {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(INFO, getter, "()J", linker)?),
        ]);
    }
    code.extend([
        W::LocalGet(5),
        W::Call(linker.import(Import::CheckSerialFilter)),
        W::LocalSet(6),
    ]);
    for (answer, name) in [(-1, "REJECTED"), (1, "ALLOWED")] {
        code.extend([
            W::LocalGet(6),
            W::I32Const(answer),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(linker.object_constant(STATUS, name).index),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::GlobalGet(
        linker.object_constant(STATUS, "UNDECIDED").index,
    ));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I64, ValType::I32])
}

// Capture the launch configuration exactly once per guest, including an
// absent filter. System.setProperty cannot retroactively change this setting.
pub(super) fn get<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let initialized =
        linker.builtin_global("java/io/ObjectInputFilter$Config/initialized", Value::Int);
    let global = linker.serial_filter();
    let pattern = linker.builtin_instance(Builtin::Serialization(Class::PatternFilter));
    code.extend([
        W::GlobalGet(initialized),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("", linker)),
        cast(linker.builtin_instance(Builtin::String)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::StartupSerialFilter)),
        W::LocalSet(1),
        W::LocalSet(0),
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(pattern),
        W::LocalSet(0),
    ]);
    linker.publish_shared_object(0, code);
    code.extend([
        W::LocalGet(0),
        W::GlobalSet(global),
        W::End,
        W::I32Const(1),
        W::GlobalSet(initialized),
        W::End,
        W::GlobalGet(global),
    ]);
    vec![PAYLOAD, EXTERN]
}
