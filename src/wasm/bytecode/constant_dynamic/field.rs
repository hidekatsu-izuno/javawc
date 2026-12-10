//! Direct field handles passed to ConstantBootstraps.invoke.

use std::io::{Read, Seek};

use anyhow::{Result, ensure};
use wasm_encoder::{HeapType, Instruction as W};

use crate::java::classfile::MethodHandle;

use super::{
    Builtin, ClassFile, DynamicCall, LinkageFailure, Linker, NULL_REF, Resolution, TAG, TEMPORARY,
    Type, VOID, adapt_argument, adapt_result, check_result, exceptions, stage_arguments,
};
use crate::wasm::bytecode::link::narrow;

pub(super) fn invoke<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    handle: &MethodHandle,
    arguments: &[u16],
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<()> {
    let target = &handle.target;
    let is_static = matches!(handle.kind, 2 | 4);
    let write = matches!(handle.kind, 3 | 4);
    let symbolic = linker.classes.load(&target.class)?;
    linker.check_class_access(caller, symbolic)?;

    let mirror = linker.primitive_type_field(target, true, false)?;
    let slot = if mirror.is_some() {
        if !is_static || write {
            illegal_access(linker, &mut resolution.code);
            return Ok(());
        }
        None
    } else {
        match linker.constant_field(caller, target, is_static) {
            Ok(slot) if !write || !slot.is_final => Some(slot),
            Ok(_) => {
                illegal_access(linker, &mut resolution.code);
                return Ok(());
            }
            Err(error) => {
                if error
                    .downcast_ref::<LinkageFailure>()
                    .is_some_and(|failure| {
                        matches!(
                            failure.class,
                            Builtin::IllegalAccessError | Builtin::IncompatibleClassChangeError
                        )
                    })
                {
                    illegal_access(linker, &mut resolution.code);
                    return Ok(());
                }
                return Err(error);
            }
        }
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
    let loaded = stage_arguments(caller, file, arguments, linker, resolution)?;
    let from = if write { VOID } else { field };
    let code = &mut resolution.code;
    let Some(result) = check_result(site, from, linker, code)? else {
        return Ok(());
    };
    if loaded.len() != parameters.len() {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::WrongMethodTypeException),
        ));
        return Ok(());
    }
    for ((local, found), expected) in loaded.into_iter().zip(parameters) {
        code.push(W::LocalGet(local));
        adapt_argument(found, expected, linker, code)?;
    }
    if let Some((_, mirror)) = mirror {
        code.push(W::Call(mirror));
    } else {
        let slot = slot.unwrap();
        if is_static {
            code.push(W::Call(linker.initialize(slot.owner)));
            if write {
                code.extend(narrow(&target.descriptor));
                code.push(W::GlobalSet(slot.index));
            } else {
                code.push(W::GlobalGet(slot.index));
            }
        } else {
            let value = if write {
                code.extend(narrow(&target.descriptor));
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
    adapt_result(from, result, linker, &mut resolution.code)
}

fn illegal_access<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.exception(Builtin::IllegalAccessError);
    let cause = linker.exception(Builtin::IllegalAccessException);
    code.extend(exceptions::new_throwable(
        class,
        W::StructNewDefault(cause),
        W::RefNull(NULL_REF),
        true,
    ));
    code.push(W::Throw(TAG));
}
