//! PrivateCredentialPermission retains its original permission name and
//! parses its principal requirements once when the permission is created.
use super::*;
use crate::wasm::archive_runtime::Import;
const HANDLE: u32 = 1;
const COUNT: u32 = 2;
const EXTERN: ValType = ValType::Ref(wasm_encoder::RefType::EXTERNREF);
pub(super) fn emit<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "<init>" => {
            c.extend([
                W::Call(concat::word("read", l)),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            invalid("actions can only be 'read'", l, c);
            c.extend([
                W::End,
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            invalid("invalid empty name", l, c);
            c.push(W::End);
            c.extend(super::super::standard::text(
                1,
                l.runtime_string(),
                l.classes.load("[C")?,
            ));
            c.extend([
                W::Call(l.import(Import::CredentialPermissionOpen)),
                W::LocalSet(4),
                W::LocalTee(3),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(W::End);
            for (slot, local) in [(0, 1), (HANDLE, 3), (COUNT, 4)] {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(local),
                    set(class, slot),
                ])
            }
            return Ok(vec![EXTERN, INT]);
        }
        "getActions" => c.push(W::Call(concat::word("read", l))),
        "newPermissionCollection" => c.push(NIL),
        "getCredentialClass" | "hashCode" => {
            part(class, None, l, c)?;
            if name == "hashCode" {
                c.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    l,
                )?))
            }
        }
        "getPrincipals" => {
            let outer = l.classes.load("[[Ljava/lang/String;")?;
            let inner = l.classes.load("[Ljava/lang/String;")?;
            field(class, COUNT, 0, c);
            c.extend([
                l.new_array(outer),
                W::LocalSet(1),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
            ]);
            field(class, COUNT, 0, c);
            c.extend([
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(1),
                cast(outer),
                W::LocalGet(2),
            ]);
            part(class, Some(1), l, c)?;
            part(class, Some(2), l, c)?;
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: inner,
                    array_size: 2,
                },
                W::ArraySet(outer),
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(1),
            ]);
            return Ok(vec![PAYLOAD, INT]);
        }
        "implies" | "equals" => {
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Result(INT)),
            ]);
            for local in 0..=1 {
                field(class, HANDLE, local, c);
                c.push(W::RefAsNonNull)
            }
            c.extend([
                W::I32Const(i32::from(name == "equals")),
                W::Call(l.import(Import::CredentialPermissionImplies)),
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn part<R: Read + Seek>(
    class: u32,
    offset: Option<i32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, HANDLE, 0, c);
    c.push(W::RefAsNonNull);
    if let Some(n) = offset {
        c.extend([
            W::LocalGet(2),
            W::I32Const(2),
            W::I32Mul,
            W::I32Const(n),
            W::I32Add,
        ])
    } else {
        c.push(W::I32Const(0))
    }
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load("[C")?),
        W::Call(l.import(Import::CredentialPermissionPart)),
        cast(l.classes.load("[C")?),
        W::StructNew(l.runtime_string()),
    ]);
    Ok(())
}

fn invalid<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word(message, l)),
        c,
    );
}
