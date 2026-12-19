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
    invoke::{Adapter, Helper, argument},
};

pub(super) fn read_only<R>(member: &Member, classes: &Classes<R>) -> bool {
    member.access & STATIC != 0
        || classes.file(member.owner).is_some_and(|file| {
            file.record.is_some()
                && file.access & FINAL != 0
                && file.super_class.as_deref() == Some(Builtin::Record.name())
        })
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Failure {
    ReadOnly,
    IncompatibleType,
}

pub(super) fn failure<R>(member: &Member, call: Call, classes: &Classes<R>) -> Option<Failure> {
    let compatible = match (call, member.result) {
        (Call::Get(Some(target)), Type::Primitive(source)) => source.widens_to(target),
        (Call::Set(Some(source)), Type::Primitive(target)) => source.widens_to(target),
        (Call::Get(None) | Call::Set(None), _) => true,
        _ => false,
    };
    // A typed setter rejects an incompatible field before checking whether
    // that field can be written.
    if !compatible {
        Some(Failure::IncompatibleType)
    } else if call.writes() && member.access & FINAL != 0 && read_only(member, classes) {
        Some(Failure::ReadOnly)
    } else {
        None
    }
}

pub(super) fn adapter<R: Read + Seek>(
    member: &Member,
    call: Call,
    signature: Signature,
    linker: &mut Linker<R>,
) -> Result<Adapter> {
    let unsupported = failure(member, call, &linker.classes);
    let is_static = member.access & STATIC != 0;
    // Legacy instance field accessors check the receiver without initializing
    // its class. Method-handle based accessors initialize their owner first.
    let initializer = (is_static || linker.classes.target_release() >= 21)
        .then(|| linker.initialize(member.owner));
    let mut code = Vec::new();
    if let Some(function) = initializer {
        code.push(W::Call(function));
    }
    if let Some(failure) = unsupported {
        let exception = match failure {
            Failure::ReadOnly => Builtin::IllegalAccessException,
            Failure::IncompatibleType => Builtin::IllegalArgumentException,
        };
        code.extend(exceptions::throw_new(linker.exception(exception)));
    } else if linker.is_proxy_class(member.owner) {
        if call == Call::Get(None) {
            code.push(W::Call(linker.proxy_field_getter(member)?));
        } else {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalAccessException),
            ));
        }
    } else if call == Call::Get(None)
        && let Some((_, mirror)) = linker.primitive_type_field(&member.reference, true, false)?
    {
        code.push(W::Call(mirror));
    } else {
        let slot = linker.reflected_field_storage(member)?;
        if !is_static {
            code.extend([
                W::LocalGet(0),
                W::Call(linker.reflect_helper(Helper::Receiver(slot.owner))),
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
                    code.push(W::LocalGet(1));
                    argument(member.result, linker, &mut code);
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
        initializer,
    })
}
