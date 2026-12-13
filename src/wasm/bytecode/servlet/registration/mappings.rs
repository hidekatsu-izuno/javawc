//! Servlet and filter registrations share the deployment request router.

use super::*;
use crate::wasm::{
    archive_runtime::{Import, servlet_registration_mappings as abi},
    bytecode::exceptions,
};
use wasm_encoder::BlockType;

pub(super) fn servlet_mappings<R: Read + Seek>(
    class: u32,
    add: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let operation = if add { abi::ADD } else { abi::READ };
    registration_mappings(class, operation, SERVLET_SLOT, linker, code)
}

pub(super) fn filter_mappings<R: Read + Seek>(
    class: u32,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let operation = if named {
        abi::READ_FILTER_SERVLET_NAMES
    } else {
        abi::READ_FILTER_URL_PATTERNS
    };
    registration_mappings(class, operation, FILTER_SLOT, linker, code)
}

pub(super) fn set_security<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_argument(1, linker, code);
    context_settings::check_starting(linker, code);
    let mut locals = super::super::constraints::security_rows(linker, code)?;
    // The security element is dead after snapshotting. Reuse its local for the rows.
    code.push(W::LocalSet(1));
    locals.extend(registration_mappings(
        class,
        abi::SET_SECURITY,
        SERVLET_SLOT,
        linker,
        code,
    )?);
    Ok(locals)
}

fn registration_mappings<R: Read + Seek>(
    class: u32,
    operation: i32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let add = operation == abi::ADD;
    let security = operation == abi::SET_SECURITY;
    let patterns = if security {
        super::super::constraints::ROWS_END
    } else if add {
        2
    } else {
        1
    };
    let result = patterns + 1;
    let status = patterns + 2;
    let strings = linker.classes.load(if security {
        "[Ljava/lang/Object;"
    } else {
        "[Ljava/lang/String;"
    })?;
    let chars = linker.classes.load("[C")?;
    let template = linker.runtime_string();
    if add {
        check_argument(1, linker, code);
    }
    code.push(W::I32Const(operation));
    code.extend(get(class, slot, 0));
    if add || security {
        code.extend([W::LocalGet(1), cast(strings)]);
    } else {
        code.push(W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 0,
        });
    }
    code.extend([
        W::StructNewDefault(template),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::ServletRegistrationMappings)),
        W::LocalSet(patterns),
    ]);
    check_status(status, linker, code);

    if add {
        let empty = linker.call(
            class,
            &MethodRef {
                class: "java/util/Collections".into(),
                name: "emptySet".into(),
                descriptor: "()Ljava/util/Set;".into(),
            },
            false,
        )?;
        code.extend([
            W::LocalGet(patterns),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(empty),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::LocalGet(patterns));
    mapping_set(class, strings, patterns, result, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn add_filter_mappings<R: Read + Seek>(
    class: u32,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MASK: u32 = 4;
    const ITERATOR: u32 = 5;
    const DISPATCHER: u32 = 6;
    const STATUS: u32 = 7;
    let iterator = collection_call(
        class,
        "java/util/EnumSet",
        "iterator",
        "()Ljava/util/Iterator;",
        linker,
    )?;
    let more = collection_call(class, "java/util/Iterator", "hasNext", "()Z", linker)?;
    let next = collection_call(
        class,
        "java/util/Iterator",
        "next",
        "()Ljava/lang/Object;",
        linker,
    )?;
    let dispatcher = linker
        .classes
        .load_builtin(Builtin::Servlet(Class::DispatcherType));
    let enum_class = linker.classes.load_builtin(Builtin::Enum);
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    check_argument(3, linker, code);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(iterator),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
    ]);
    linker.checked_cast(dispatcher, DISPATCHER, code);
    code.extend([W::Drop, W::I32Const(1)]);
    code.extend(get(enum_class, 1, DISPATCHER));
    code.extend([
        W::I32Shl,
        W::LocalGet(MASK),
        W::I32Or,
        W::LocalSet(MASK),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    code.extend(get(class, FILTER_SLOT, 0));
    code.extend([
        W::I32Const(i32::from(named)),
        W::LocalGet(2),
        W::LocalGet(MASK),
        W::LocalGet(3),
        cast(strings),
        W::Call(linker.import(Import::ServletFilterMappingAdd)),
    ]);
    check_status(STATUS, linker, code);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

fn collection_call<R: Read + Seek>(
    class: u32,
    owner: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &MethodRef {
                class: owner.into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            owner == "java/util/Iterator",
        )?
        .0)
}

fn check_argument<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(
        code,
        local,
        linker.exception(Builtin::IllegalArgumentException),
    );
    code.push(W::Drop);
}

pub(super) fn check_status<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalTee(local),
        W::I32Const(abi::OK),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::I32Const(abi::INITIALIZED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.push(W::End);
}
