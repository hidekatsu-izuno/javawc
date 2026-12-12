//! Invokes an archive-defined bootstrap method with JVM-provided metadata.

use std::io::{Read, Seek};

use anyhow::{Result, ensure};
use wasm_encoder::Instruction as W;

use super::{
    Builtin, ClassFile, DynamicCall, Linker, MethodCall, MethodHandle, NULL_REF, Resolution, Type,
    VOID, adapt_argument, exceptions, stage_arguments,
};
use crate::wasm::bytecode::{classes::OBJECT, language::lookup};

pub(super) fn emit<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
    invocation: bool,
) -> Result<()> {
    ensure!(
        matches!(site.handle_kind, 6 | 8),
        "unsupported dynamic constant bootstrap handle kind {}",
        site.handle_kind
    );
    let handle = MethodHandle {
        kind: site.handle_kind,
        target: site.bootstrap.clone(),
        interface: site.interface,
    };
    let call = MethodCall::resolve(caller, &handle, linker)?;
    let lookup_class = Type::Reference(linker.classes.load_builtin(lookup::BUILTIN));
    if !invocation && (call.parameters.len() < 2 || call.parameters[0] != lookup_class) {
        resolution.code.extend(exceptions::throw_new(
            linker.exception(Builtin::BootstrapMethodError),
        ));
        return Ok(());
    }
    let static_arguments = stage_arguments(caller, file, site.arguments, linker, resolution)?;
    if !call.check_arity(3 + static_arguments.len(), linker, &mut resolution.code) {
        return Ok(());
    }
    let (expected, metadata, load_metadata) = if invocation {
        (
            Type::Reference(
                linker
                    .classes
                    .load_builtin(super::language::call_site::BASE),
            ),
            Type::Reference(
                linker
                    .classes
                    .load_builtin(super::language::method_type::BUILTIN),
            ),
            linker.method_type_constant(caller, &site.descriptor)?,
        )
    } else {
        let expected = Type::parse(&mut site.descriptor.as_str(), linker)?;
        (
            expected,
            Type::Reference(linker.classes.load_builtin(Builtin::Class)),
            expected.mirror(linker),
        )
    };
    let mut arguments = Vec::with_capacity(3 + static_arguments.len());
    lookup::original(caller, linker, &mut resolution.code);
    arguments.push((resolution.save(lookup_class), lookup_class));

    let (name_kind, load_name) =
        linker.string_literal(&site.name.encode_utf16().collect::<Vec<_>>());
    let super::Value::Ref(name_class) = name_kind else {
        unreachable!()
    };
    let name = Type::Reference(name_class);
    resolution.code.push(W::Call(load_name));
    arguments.push((resolution.save(name), name));

    resolution.code.push(W::Call(load_metadata));
    arguments.push((resolution.save(metadata), metadata));
    arguments.extend(static_arguments);

    let found = call.result;
    call.emit(&arguments, linker, resolution)?;
    // Bootstrap results are converted after the call, as if from Object.
    let found = if found == VOID {
        resolution.code.push(W::RefNull(NULL_REF));
        Type::Reference(OBJECT)
    } else {
        found
    };
    adapt_argument(found, expected, linker, &mut resolution.code)?;
    if invocation {
        // The bootstrap result is checked once, before publishing the site.
        let local = resolution.save(expected);
        let code = &mut resolution.code;
        super::documents::nonnull(local, linker, code);
        let handle_type = super::documents::virtual_call(
            super::language::method_handle::HANDLE,
            "type",
            "()Ljava/lang/invoke/MethodType;",
            linker,
        )?;
        code.extend([
            W::LocalGet(local),
            W::Call(super::language::call_site::get_target(linker)?),
            W::Call(handle_type),
            W::Call(load_metadata),
            W::RefEq,
            W::I32Eqz,
            W::If(wasm_encoder::BlockType::Empty),
        ]);
        super::documents::throw(Builtin::WrongMethodTypeException, linker, code);
        code.extend([W::End, W::LocalGet(local)]);
    }
    Ok(())
}
