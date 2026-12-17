//! Invokes an archive-defined bootstrap method with JVM-provided metadata.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use super::{
    Builtin, ClassFile, DynamicCall, Linker, MethodCall, MethodHandle, NULL_REF, Resolution, Type,
    VOID, adapt_argument, exceptions, stage_arguments,
};
use crate::wasm::bytecode::{classes::OBJECT, concat, documents::virtual_call, language::lookup};

pub(super) fn emit<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
    invocation: bool,
) -> Result<()> {
    // Resolve every legal CONSTANT_MethodHandle kind before adapting the
    // VM-supplied arguments. An incompatible handle fails at the use site.
    let handle = MethodHandle {
        kind: site.handle_kind,
        target: site.bootstrap.clone(),
        interface: site.interface,
    };
    linker.begin_module_reference(caller, site.bootstrap_class_index);
    let call = MethodCall::resolve(caller, &handle, linker);
    resolution
        .code
        .extend(linker.finish_module_operand().into_iter().map(W::Call));
    let call = call?;
    let lookup_class = Type::Reference(linker.classes.load_builtin(lookup::BUILTIN));
    if !invocation && (call.parameters.len() < 2 || call.parameters[0] != lookup_class) {
        // ConstantBootstraps checks the lookup parameter before requesting
        // the static arguments, which may themselves run bootstrap code.
        let message = format!(
            "Invalid bootstrap method declared for resolving a dynamic constant: MethodHandle{}",
            call.display_type(call.result, linker)
        );
        exceptions::throw_new_with_message(
            linker.exception(Builtin::BootstrapMethodError),
            W::Call(concat::word(&message, linker)),
            &mut resolution.code,
        );
        return Ok(());
    }
    let static_arguments = stage_arguments(caller, file, site.arguments, linker, resolution)?;
    // BootstrapMethodInvoker uses typed invoke sites for up to six static
    // arguments. Its invokeWithArguments fallback erases the metadata types.
    let prefix: &[&str] = if static_arguments.len() > 6 {
        &[]
    } else if invocation {
        &["Lookup", "String", "MethodType"]
    } else {
        &["Lookup", "String", "Class"]
    };
    if !call.check_arity(
        3 + static_arguments.len(),
        prefix,
        linker,
        &mut resolution.code,
    ) {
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
    if !invocation {
        return adapt_argument(found, expected, linker, &mut resolution.code);
    }
    let legacy = linker.classes.target_release() == 8;
    let site_class = linker
        .classes
        .load_builtin(super::language::call_site::BASE);
    adapt_argument(found, Type::Reference(OBJECT), linker, &mut resolution.code)?;
    let local = resolution.save(Type::Reference(OBJECT));
    let code = &mut resolution.code;
    // Modern bootstrap invocation adapts non-null results to CallSite before
    // validating the site. Java 8 tests the returned Object directly.
    if !legacy {
        code.extend([
            W::Call(expected.mirror(linker)),
            W::LocalGet(local),
            W::Call(virtual_call(
                Builtin::Class,
                "cast",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?),
            W::Drop,
        ]);
    }
    code.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(site_class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let detail = if legacy {
        "bootstrap method failed to produce a CallSite"
    } else {
        "CallSite bootstrap method failed to produce an instance of CallSite"
    };
    code.push(W::Call(concat::word(detail, linker)));
    invalid_site(Builtin::ClassCastException, legacy, linker, code);
    code.push(W::End);

    let handle_type = virtual_call(
        super::language::method_handle::HANDLE,
        "type",
        "()Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let display = virtual_call(
        super::language::method_type::BUILTIN,
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(local),
        W::Call(super::language::call_site::get_target(linker)?),
        W::Call(handle_type),
        W::LocalTee(super::TEMPORARY),
        W::Call(load_metadata),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("MethodHandle", linker)),
        W::LocalGet(super::TEMPORARY),
        W::Call(display),
        W::Call(concat::word(" should be of type ", linker)),
        W::Call(load_metadata),
        W::Call(display),
        W::Call(linker.concatenate_strings(4)),
    ]);
    invalid_site(Builtin::WrongMethodTypeException, legacy, linker, code);
    code.extend([W::End, W::LocalGet(local)]);
    Ok(())
}

// Failures during CallSite validation have a different wrapper message from
// exceptions raised by the bootstrap itself. The detail is on the stack.
fn invalid_site<R: Read + Seek>(
    cause: Builtin,
    legacy: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(super::TEMPORARY));
    code.extend(exceptions::new_throwable(
        linker.exception(cause),
        W::RefNull(NULL_REF),
        W::LocalGet(super::TEMPORARY),
        false,
    ));
    if !legacy {
        code.push(W::LocalSet(super::TEMPORARY));
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::BootstrapMethodError),
            W::LocalGet(super::TEMPORARY),
            W::Call(concat::word(
                "CallSite bootstrap method initialization exception",
                linker,
            )),
            true,
        ));
    }
    code.push(W::Throw(exceptions::TAG));
}
