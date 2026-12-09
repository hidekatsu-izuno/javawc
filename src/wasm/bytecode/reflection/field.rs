use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{HeapType, Instruction as W};

use crate::java::classfile::{FINAL, STATIC};

use super::super::{
    Body, Signature,
    classes::Classes,
    exceptions::{self, Builtin},
    link::{Linker, narrow},
};
use super::{
    Call, Member, Type,
    invoke::{Adapter, argument, check_receiver},
};

pub(super) fn read_only<R>(member: &Member, classes: &Classes<R>) -> bool {
    member.access & STATIC != 0
        || classes.file(member.owner).is_some_and(|file| {
            file.record.is_some()
                && file.access & FINAL != 0
                && file.super_class.as_deref() == Some(Builtin::Record.name())
        })
}

pub(super) fn adapter<R: Read + Seek>(
    member: &Member,
    call: Call,
    signature: Signature,
    linker: &mut Linker<R>,
) -> Result<Adapter> {
    let unsupported = match (call, member.result) {
        (Call::Set(_), _) if member.access & FINAL != 0 && read_only(member, &linker.classes) => {
            Some(Builtin::IllegalAccessException)
        }
        (Call::Get(Some(target)), Type::Primitive(source)) if source.widens_to(target) => None,
        (Call::Set(Some(source)), Type::Primitive(target)) if source.widens_to(target) => None,
        (Call::Get(None) | Call::Set(None), _) => None,
        _ => Some(Builtin::IllegalArgumentException),
    };
    let initializer = linker.initialize(member.owner);
    let mut code = vec![W::Call(initializer)];
    if let Some(exception) = unsupported {
        code.extend(exceptions::throw_new(linker.exception(exception)));
    } else if call == Call::Get(None)
        && let Some((_, mirror)) = linker.primitive_type_field(&member.reference, true, false)?
    {
        code.push(W::Call(mirror));
    } else {
        let slot = linker.reflected_field_storage(member)?;
        let is_static = member.access & STATIC != 0;
        if !is_static {
            let null = linker.exception(Builtin::NullPointerException);
            let illegal = linker.exception(Builtin::IllegalArgumentException);
            check_receiver(slot.owner, 0, null, illegal, &mut code);
            code.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(slot.owner)),
            ]);
        }
        match call {
            Call::Get(primitive) => {
                if is_static {
                    code.push(W::GlobalGet(slot.index));
                } else {
                    code.push(W::StructGet {
                        struct_type_index: slot.owner,
                        field_index: slot.index,
                    });
                }
                if let Type::Primitive(source) = member.result {
                    match primitive {
                        Some(target) => source.convert(target, &mut code),
                        None => code.push(W::Call(linker.wrapper_factory(source))),
                    }
                }
            }
            Call::Set(primitive) => {
                if let Some(source) = primitive {
                    let Type::Primitive(target) = member.result else {
                        unreachable!("primitive fields were checked above")
                    };
                    code.push(W::LocalGet(1));
                    source.convert(target, &mut code);
                } else {
                    let illegal = linker.exception(Builtin::IllegalArgumentException);
                    argument(member.result, 1, illegal, linker, &mut code);
                }
                code.extend(narrow(&member.reference.descriptor));
                if is_static {
                    code.push(W::GlobalSet(slot.index));
                } else {
                    code.push(W::StructSet {
                        struct_type_index: slot.owner,
                        field_index: slot.index,
                    });
                }
            }
            _ => unreachable!("field adapter requires a field operation"),
        }
    }
    code.push(W::End);
    Ok(Adapter {
        signature,
        body: Body::new([], code),
        target: None,
        initializer: Some(initializer),
    })
}
