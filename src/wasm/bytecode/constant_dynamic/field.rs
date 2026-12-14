//! Direct field handles passed to ConstantBootstraps.invoke.

use std::io::{Read, Seek};

use anyhow::{Result, ensure};
use wasm_encoder::{HeapType, Instruction as W};

use crate::java::classfile::MethodHandle;

use super::{
    Builtin, Invocation, LinkageFailure, Linker, MethodCall, Resolution, TEMPORARY, Type, VOID,
    exceptions,
};
use crate::wasm::bytecode::link::{FieldSlot, narrow};

pub(super) struct Field {
    mirror: Option<u32>,
    slot: Option<FieldSlot>,
    is_static: bool,
    write: bool,
    descriptor: String,
    field: Type,
}

pub(super) fn resolve<R: Read + Seek>(
    caller: u32,
    handle: &MethodHandle,
    linker: &mut Linker<R>,
) -> Result<MethodCall> {
    let target = &handle.target;
    let is_static = matches!(handle.kind, 2 | 4);
    let write = matches!(handle.kind, 3 | 4);
    let symbolic = linker.classes.load(&target.class)?;
    linker.check_class_access(caller, symbolic)?;

    let mirror = linker.primitive_type_field(target, true, false)?;
    let slot = if mirror.is_some() {
        ensure!(
            is_static && !write,
            LinkageFailure::new(
                Builtin::IllegalAccessError,
                format_args!("invalid access to primitive type mirror")
            )
        );
        None
    } else {
        let slot = linker.constant_field(caller, target, is_static)?;
        ensure!(
            !write || !slot.is_final,
            LinkageFailure::new(
                Builtin::IllegalAccessError,
                format_args!("write to final field {}", target.name)
            )
        );
        Some(slot)
    };
    let mut descriptor = target.descriptor.as_str();
    let field = Type::parse(&mut descriptor, linker)?;
    ensure!(
        field != VOID && descriptor.is_empty(),
        "invalid field handle descriptor"
    );
    if let Type::Reference(class) = field {
        linker.check_class_access(caller, class)?;
    }
    let receiver = slot
        .as_ref()
        .filter(|_| !is_static)
        .map(|slot| Type::Reference(slot.receiver));
    let parameters: Vec<_> = receiver.into_iter().chain(write.then_some(field)).collect();
    Ok(MethodCall {
        declaring_class: slot.as_ref().map_or(symbolic, |slot| slot.owner),
        invocation: Invocation::Field(Field {
            mirror: mirror.map(|(_, function)| function),
            slot,
            is_static,
            write,
            descriptor: target.descriptor.clone(),
            field,
        }),
        parameters,
        result: if write { VOID } else { field },
        collector: None,
    })
}

impl Field {
    pub(super) fn emit<R: Read + Seek>(self, linker: &mut Linker<R>, resolution: &mut Resolution) {
        let Self {
            mirror,
            slot,
            is_static,
            write,
            descriptor,
            field,
        } = self;
        let code = &mut resolution.code;
        if let Some(mirror) = mirror {
            code.push(W::Call(mirror));
        } else {
            let slot = slot.unwrap();
            if let Some(check) = slot.constraint {
                code.push(W::Call(check));
            }
            if is_static {
                code.push(W::Call(linker.initialize(slot.owner)));
                if write {
                    code.extend(narrow(&descriptor));
                    code.push(W::GlobalSet(slot.index));
                } else {
                    code.push(W::GlobalGet(slot.index));
                }
            } else {
                let value = if write {
                    code.extend(narrow(&descriptor));
                    Some(resolution.save(field))
                } else {
                    None
                };
                let code = &mut resolution.code;
                exceptions::check_nonnull(
                    code,
                    TEMPORARY,
                    linker.exception(Builtin::NullPointerException),
                );
                code.push(W::RefCastNonNull(HeapType::Concrete(slot.owner)));
                if let Some(value) = value {
                    code.extend([
                        W::LocalGet(value),
                        W::StructSet {
                            struct_type_index: slot.owner,
                            field_index: slot.index,
                        },
                    ]);
                } else {
                    code.push(W::StructGet {
                        struct_type_index: slot.owner,
                        field_index: slot.index,
                    });
                }
            }
        }
    }
}
