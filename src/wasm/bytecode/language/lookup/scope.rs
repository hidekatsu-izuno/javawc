//! Derive a lookup for a new caller, without acquiring additional privileges.

use super::*;

const REMAINING: u32 = 2;
const FROM: u32 = 3;
const PREVIOUS_CLASS: u32 = 4;
const MESSAGE: u32 = 5;
const LEFT: u32 = 6;
const RIGHT: u32 = 7;
const PARENT: u32 = 8;

fn retain(mask: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(REMAINING),
        W::I32Const(mask),
        W::I32And,
        W::LocalSet(REMAINING),
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    lookup: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let release = linker.classes.target_release();
    nonnull(1, linker, code);
    if release >= 17 {
        require_non_array_class(1, MESSAGE, linker, code)?;
    }
    field(lookup, LOOKUP_CLASS, 0, code);
    code.extend([
        W::LocalTee(FROM),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    reject_invoke_package(linker, code)?;
    field(lookup, MODES, 0, code);
    code.extend([
        W::I32Const(if release == 8 {
            FULL & !PROTECTED
        } else if release == 11 {
            FULL
        } else {
            FULL | UNCONDITIONAL
        }),
        W::I32And,
        W::LocalSet(REMAINING),
    ]);
    if release >= 11 {
        let module = virtual_call(Builtin::Class, "getModule", "()Ljava/lang/Module;", linker)?;
        field(lookup, PREVIOUS, 0, code);
        code.extend([
            W::LocalSet(PREVIOUS_CLASS),
            W::LocalGet(FROM),
            W::Call(module),
            W::LocalGet(1),
            W::Call(module),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        retain(PUBLIC | UNCONDITIONAL, code);
        if release >= 17 {
            // Unconditional lookups do not carry module provenance. A third
            // distinct module loses access even if the new target is public.
            code.extend([
                W::LocalGet(REMAINING),
                W::I32Const(UNCONDITIONAL),
                W::I32And,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(PREVIOUS_CLASS),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(PREVIOUS_CLASS),
                W::Call(module),
                W::LocalGet(1),
                W::Call(module),
                W::RefEq,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(REMAINING),
                W::End,
                W::End,
                W::LocalGet(FROM),
                W::LocalSet(PREVIOUS_CLASS),
                W::End,
            ]);
        }
        code.push(W::End);
    }
    let locals =
        super::super::var_handle::fields::policy::scope_access(lookup, REMAINING, linker, code)?;
    code.push(W::If(BlockType::Empty));
    code.extend([
        W::LocalGet(REMAINING),
        W::I32Const(PRIVATE),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    // Lookup.in tests the outermost enclosing class, including for class
    // files produced before the introduction of NestHost.
    let enclosing = virtual_call(Builtin::Class, "getEnclosingClass", CLASS, linker)?;
    for (source, root) in [(FROM, LEFT), (1, RIGHT)] {
        code.extend([
            W::LocalGet(source),
            W::LocalSet(root),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(root),
            W::Call(enclosing),
            W::LocalTee(PARENT),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(PARENT),
            W::LocalSet(root),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(LEFT),
        W::LocalGet(RIGHT),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    retain(!(PRIVATE | PROTECTED), code);
    code.extend([W::End, W::End, W::Else]);
    retain(!(PACKAGE | PRIVATE | PROTECTED), code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::LocalGet(REMAINING),
        W::LocalGet(PREVIOUS_CLASS),
        W::StructNew(lookup),
    ]);
    Ok(locals)
}

fn reject_invoke_package<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let text = "()Ljava/lang/String;";
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "getName", text, linker)?),
        W::Call(concat::word("java.lang.invoke.", linker)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::Call(concat::word("illegal lookupClass: ", linker)),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "toString", text, linker)?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.push(W::End);
    Ok(())
}
