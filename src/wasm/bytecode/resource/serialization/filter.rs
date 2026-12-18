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

// Capture Config properties once, even when createFilter is the first entry point.
// An explicitly empty launch setting still takes precedence over Security.
pub(super) fn startup_setting<R: Read + Seek>(
    class: u32,
    key: &str,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::{instant::static_call, security_domain, standard};
    let security = Builtin::SecurityDomain(security_domain::Class::Security);
    standard::startup_property(key, linker, code)?;
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(concat::word(key, linker)),
        W::Call(static_call(
            class,
            security,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(local),
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn initialize_filters<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = Vec::new();
    let class = linker
        .classes
        .load_builtin(Builtin::Serialization(Class::FilterConfig));
    let initialized =
        linker.builtin_global("java/io/ObjectInputFilter$Config/initialized", Value::Int);
    let (global, error) = linker.serial_filter();
    let pattern = linker.builtin_instance(Builtin::Serialization(Class::PatternFilter));
    if linker.classes.target_release() == 17 {
        code.extend([
            W::GlobalGet(initialized),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NoClassDefFoundError),
            W::Call(concat::word(
                "Could not initialize class java.io.ObjectInputFilter$Config",
                linker,
            )),
            &mut code,
        );
        code.push(W::End);
    }
    code.extend([
        W::GlobalGet(initialized),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    startup_setting(class, "jdk.serialFilter", 0, linker, &mut code)?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(linker.runtime_string()),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::ParseSerialFilter)),
        W::Drop,
        W::LocalSet(2),
        W::LocalSet(1),
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(pattern),
        W::LocalSet(0),
    ]);
    linker.publish_shared_object(0, &mut code);
    code.extend([W::LocalGet(0), W::GlobalSet(global)]);
    if linker.classes.target_release() >= 21 {
        // An empty pattern and a malformed pattern both have no compiled
        // handle. Only the latter carries a parser diagnostic.
        code.extend([
            W::Else,
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Call(concat::word("Invalid jdk.serialFilter: ", linker)),
            W::LocalGet(2),
            W::Call(linker.concatenate_strings(2)),
            W::GlobalSet(error),
            W::End,
        ]);
    }
    code.extend([W::End, W::End, W::I32Const(1), W::GlobalSet(initialized)]);
    let mut locals = vec![PAYLOAD, EXTERN, PAYLOAD];
    if linker.classes.target_release() >= 17 {
        // Config is visible recursively while a user factory is initializing.
        filter_factory::initialize(class, initialized, linker, &mut code)?;
        locals.push(PAYLOAD);
    }
    code.extend([W::End, W::End]);
    Ok(Body::new(locals, code))
}

pub(super) fn access<R: Read + Seek>(
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (global, error) = linker.serial_filter();
    if set {
        composed_filter::require(0, "filter", linker, code);
    }
    if linker.classes.target_release() >= 21 {
        code.extend([
            W::GlobalGet(error),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalStateException),
            W::GlobalGet(error),
            code,
        );
        code.push(W::End);
    }
    code.push(W::GlobalGet(global));
    if set {
        code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalStateException),
            W::Call(concat::word("Serial filter can only be set once", linker)),
            code,
        );
        code.push(W::End);
        linker.publish_shared_object(0, code);
        code.extend([W::LocalGet(0), W::GlobalSet(global)]);
    }
}
