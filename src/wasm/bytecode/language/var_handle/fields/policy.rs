//! Shared class and member visibility checks for MethodHandles.Lookup.

use super::*;
use crate::java::classfile::{PRIVATE, PROTECTED, PUBLIC};

const MODULE: Builtin = Builtin::Language(Class::Module);
const MODULE_RESULT: &str = "()Ljava/lang/Module;";
const PACKAGE: i32 = 0x08;
const UNCONDITIONAL: i32 = 0x20;
const MODE: u32 = 9;
const CALLER: u32 = 10;
const CALLER_MODULE: u32 = 11;
const TARGET_MODULE: u32 = 12;
const TARGET_PACKAGE: u32 = 13;
const PREVIOUS_MODULE: u32 = 14;

pub(in crate::wasm::bytecode::language) fn reference_access<R: Read + Seek>(
    lookup: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_reference(lookup, Request::Member(temp), linker, code)
}

/// Lookup class operations keep the original mirror for array diagnostics.
/// Reserve the same local slots used by field and method lookups.
pub(in crate::wasm::bytecode::language) fn class_access<R: Read + Seek>(
    lookup: u32,
    original: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![PAYLOAD; MODE as usize - 2];
    locals.extend(check_reference(
        lookup,
        Request::Class { original, temp },
        linker,
        code,
    )?);
    Ok(locals)
}

enum Request {
    Member(u32),
    Class { original: u32, temp: u32 },
    Scope { remaining: u32 },
}

/// Lookup.in returns a lookup with no access when the target is inaccessible.
/// Leave the same-runtime-package test on the stack for mode reduction.
pub(in crate::wasm::bytecode::language) fn scope_access<R: Read + Seek>(
    lookup: u32,
    remaining: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![PAYLOAD; MODE as usize - 2];
    locals[remaining as usize - 2] = ValType::I32;
    locals.extend(check_reference(
        lookup,
        Request::Scope { remaining },
        linker,
        code,
    )?);
    let class = linker.classes.load_builtin(Builtin::Class);
    let loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    same_package(1, class, loader, linker, code);
    Ok(locals)
}

fn check_reference<R: Read + Seek>(
    lookup: u32,
    request: Request,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let package = linker.classes.load_builtin(Builtin::Class);
    let loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    if linker.classes.target_release() == 8 {
        field(lookup, 0, 0, code);
        code.push(W::LocalSet(CALLER));
        field(lookup, 1, 0, code);
        code.push(W::LocalSet(MODE));
        same_package(1, package, loader, linker, code);
        mode(PACKAGE, code);
        code.extend([
            W::I32And,
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::Class, "getModifiers", "()I", linker)?),
            W::I32Const(i32::from(PUBLIC)),
            W::I32And,
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if let Request::Scope { remaining } = request {
            code.extend([W::I32Const(0), W::LocalSet(remaining)]);
        } else {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalAccessException),
            ));
        }
        code.push(W::End);
        return Ok(vec![ValType::I32, PAYLOAD]);
    }
    let module = virtual_call(Builtin::Class, "getModule", MODULE_RESULT, linker)?;
    let can_read = virtual_call(MODULE, "canRead", "(Ljava/lang/Module;)Z", linker)?;
    let exported = virtual_call(
        MODULE,
        "isExported",
        "(Ljava/lang/String;Ljava/lang/Module;)Z",
        linker,
    )?;
    let unconditional = virtual_call(MODULE, "isExported", "(Ljava/lang/String;)Z", linker)?;
    let flags_of = virtual_call(Builtin::Class, "getModifiers", "()I", linker)?;
    field(lookup, 0, 0, code);
    code.extend([
        W::LocalTee(CALLER),
        W::Call(module),
        W::LocalSet(CALLER_MODULE),
    ]);
    field(lookup, 1, 0, code);
    code.push(W::LocalSet(MODE));

    code.push(W::Block(BlockType::Empty));
    same_package(1, package, loader, linker, code);
    mode(PACKAGE, code);
    code.extend([W::I32And, W::BrIf(0)]);
    code.extend([
        W::LocalGet(1),
        W::Call(flags_of),
        W::I32Const(i32::from(PUBLIC)),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(module),
        W::LocalSet(TARGET_MODULE),
    ]);
    field(
        package,
        crate::wasm::bytecode::resource::lookup::PACKAGE_NAME,
        1,
        code,
    );
    code.extend([W::LocalSet(TARGET_PACKAGE)]);
    mode(UNCONDITIONAL, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(TARGET_MODULE),
        W::LocalGet(TARGET_PACKAGE),
        W::Call(unconditional),
        W::BrIf(2),
        W::Else,
    ]);
    mode(i32::from(PUBLIC), code);
    code.push(W::If(BlockType::Empty));
    accessible_module(CALLER_MODULE, can_read, exported, code);
    field(lookup, 2, 0, code);
    code.extend([
        W::LocalTee(PREVIOUS_MODULE),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(PREVIOUS_MODULE),
        W::Call(module),
        W::LocalSet(PREVIOUS_MODULE),
    ]);
    accessible_module(PREVIOUS_MODULE, can_read, exported, code);
    code.extend([W::End, W::I32And, W::BrIf(3), W::End, W::End, W::End]);
    if let Request::Scope { remaining } = request {
        code.extend([W::I32Const(0), W::LocalSet(remaining)]);
    } else {
        let (prefix, target, temp) = match request {
            Request::Member(temp) => ("symbolic reference class is not accessible: ", 1, temp),
            Request::Class { original, temp } => ("access violation: ", original, temp),
            Request::Scope { .. } => unreachable!(),
        };
        let type_text = virtual_call(Builtin::Class, "toString", STRING, linker)?;
        code.extend([
            W::Call(concat::word(prefix, linker)),
            W::LocalGet(target),
            W::Call(type_text),
            W::Call(concat::word(", from ", linker)),
        ]);
        lookup_description(linker, code)?;
        code.extend([W::Call(linker.concatenate_strings(4)), W::LocalSet(temp)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalAccessException),
            W::LocalGet(temp),
            code,
        );
    }
    code.push(W::End);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn accessible_module(from: u32, can_read: u32, exported: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(from),
        W::LocalGet(TARGET_MODULE),
        W::RefEq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(from),
        W::LocalGet(TARGET_MODULE),
        W::Call(can_read),
        W::LocalGet(TARGET_MODULE),
        W::LocalGet(TARGET_PACKAGE),
        W::LocalGet(from),
        W::Call(exported),
        W::I32And,
        W::End,
    ]);
}

/// Array clone is public for this lookup. The actual Method mirror keeps
/// Object.clone's protected modifiers for revealDirect and reflectAs.
pub(in crate::wasm::bytecode::language) fn array_clone(
    flags: u32,
    receiver: u32,
    release: u16,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::I32Const(i32::from(PUBLIC)), W::LocalSet(flags)]);
    if release <= 17 {
        // Older lookups with protected access narrow the receiver to
        // the lookup class. A public lookup keeps the array receiver.
        mode(i32::from(PROTECTED), code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(CALLER),
            W::LocalSet(receiver),
            W::End,
        ]);
    }
}

pub(in crate::wasm::bytecode::language) fn member_access<R: Read + Seek>(
    [flags, owner, coordinate, temp]: [u32; 4],
    static_field: bool,
    field_access: Option<Access>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let package = linker.classes.load_builtin(Builtin::Class);
    let loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    bit(flags, PUBLIC, code);
    mode(i32::from(PUBLIC) | UNCONDITIONAL, code);
    code.extend([W::I32And, W::BrIf(0)]);
    bit(flags, PRIVATE, code);
    code.push(W::If(BlockType::Empty));
    mode(i32::from(PRIVATE), code);
    code.extend([
        W::LocalGet(CALLER),
        W::LocalGet(owner),
        W::Call(linker.nestmates()),
        W::I32And,
        W::BrIf(1),
    ]);
    if let Some(access) = field_access {
        member_error(
            Builtin::IllegalAccessException,
            "member is private: ",
            owner,
            (static_field, access),
            temp,
            linker,
            code,
        )?;
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalAccessException),
        ));
    }
    code.push(W::End);
    same_package(owner, package, loader, linker, code);
    mode(PACKAGE, code);
    code.extend([W::I32And, W::BrIf(0)]);
    bit(flags, PROTECTED, code);
    code.push(W::If(BlockType::Empty));
    mode(i32::from(PROTECTED), code);
    code.extend([
        W::LocalGet(owner),
        W::LocalGet(CALLER),
        W::Call(assignable),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(CALLER),
        W::Call(assignable),
        W::If(BlockType::Empty),
    ]);
    if !static_field {
        code.extend([W::LocalGet(CALLER), W::LocalSet(coordinate)]);
    }
    code.extend([
        W::Br(3),
        W::End,
        W::LocalGet(CALLER),
        W::LocalGet(1),
        W::Call(assignable),
        W::BrIf(2),
        W::End,
    ]);
    if let Some(access) = field_access {
        member_error(
            Builtin::IllegalAccessException,
            "member is protected: ",
            owner,
            (static_field, access),
            temp,
            linker,
            code,
        )?;
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalAccessException),
        ));
    }
    code.push(W::End);
    if let Some(access) = field_access {
        member_error(
            Builtin::IllegalAccessException,
            "member is private to package: ",
            owner,
            (static_field, access),
            temp,
            linker,
            code,
        )?;
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalAccessException),
        ));
    }
    code.push(W::End);
    Ok(())
}

pub(super) fn lookup_description<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() == 8 {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                super::super::super::lookup::BUILTIN,
                "toString",
                STRING,
                linker,
            )?),
        ]);
        return Ok(());
    }
    mode(UNCONDITIONAL, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("public Lookup", linker)),
        W::Else,
        W::LocalGet(CALLER),
        W::Call(virtual_call(
            Builtin::Class,
            if linker.classes.target_release() == 11 {
                "getName"
            } else {
                "toString"
            },
            STRING,
            linker,
        )?),
        W::Call(concat::word(" (", linker)),
        W::LocalGet(CALLER_MODULE),
        W::Call(virtual_call(MODULE, "toString", STRING, linker)?),
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(4)),
        W::End,
    ]);
    Ok(())
}

fn mode(bits: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(MODE),
        W::I32Const(bits),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
    ]);
}

fn bit(flags: u32, bit: u16, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(flags),
        W::I32Const(i32::from(bit)),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
    ]);
}

fn same_package<R: Read + Seek>(
    target: u32,
    package: u32,
    loader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(CALLER),
        W::Call(loader),
        W::LocalGet(target),
        W::Call(loader),
        W::RefEq,
    ]);
    for local in [CALLER, target] {
        field(
            package,
            crate::wasm::bytecode::resource::lookup::PACKAGE_NAME,
            local,
            code,
        );
    }
    code.extend([W::Call(linker.string_equals()), W::I32And]);
}
