//! Selection of platform and archive-defined SecureRandom services.

use super::*;
use crate::wasm::bytecode::security_domain::Class as SecurityClass;

const PROVIDER_CLASS: Builtin = Builtin::SecurityDomain(SecurityClass::Provider);
const SUN: Builtin = Builtin::SecurityDomain(SecurityClass::SunProvider);
const SECURITY: Builtin = Builtin::SecurityDomain(SecurityClass::Security);
const SERVICE: Builtin = Builtin::SecurityDomain(SecurityClass::ProviderService);
const GET_PROVIDER: &str = "(Ljava/lang/String;)Ljava/security/Provider;";
const GET_SERVICE: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;";
const STRING: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Selection {
    Preferred,
    Named,
    Object,
}

pub(super) fn factory<R: Read + Seek>(
    selection: Selection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(SECURE);
    let modern = linker.classes.target_release() >= 11;
    if modern {
        check_algorithm(true, linker, code);
    }
    if !matches!(selection, Selection::Preferred) {
        lookup_provider(selection, class, linker, code)?;
    }
    if !modern {
        check_algorithm(false, linker, code);
    }
    if matches!(selection, Selection::Preferred) {
        platform_instance(None, class, linker, code)?;
        return Ok(Vec::new());
    }
    let sun = linker.classes.load_builtin(SUN);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(sun)),
        W::If(BlockType::Empty),
    ]);
    platform_instance(Some(1), class, linker, code)?;
    code.extend([W::Return, W::End]);
    service_instance(class, None, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn check_algorithm<R: Read + Seek>(
    modern: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if modern {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        raise(
            Builtin::NullPointerException,
            "null algorithm name",
            linker,
            code,
        );
        code.push(W::End);
    } else {
        nonnull(0, linker, code);
    }
}

fn lookup_provider<R: Read + Seek>(
    selection: Selection,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    raise(
        Builtin::IllegalArgumentException,
        "missing provider",
        linker,
        code,
    );
    code.push(W::End);
    if matches!(selection, Selection::Named) {
        let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
        code.extend([W::LocalGet(1), W::Call(empty), W::If(BlockType::Empty)]);
        raise(
            Builtin::IllegalArgumentException,
            "missing provider",
            linker,
            code,
        );
        code.push(W::End);
        let lookup = provider_lookup(class, linker)?;
        code.extend([
            W::LocalGet(1),
            W::Call(lookup),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(concat::word("no such provider: ", linker)),
            W::LocalGet(1),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(1),
        ]);
        throw_detail(Builtin::Crypto(NoProvider), 1, linker, code);
        code.extend([W::End, W::LocalGet(2), W::LocalSet(1)]);
    }
    Ok(())
}

fn provider_lookup<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &reference(SECURITY, "getProvider", GET_PROVIDER),
        false,
    )
}

pub(super) fn get<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, PROVIDER, 0, code);
    code.push(W::RefIsNull);
    field(class, ALGORITHM, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(concat::word("SUN", linker)),
        W::Call(provider_lookup(class, linker)?),
        W::Return,
        W::End,
    ]);
    field(class, PROVIDER, 0, code);
    Ok(())
}

fn platform_instance<R: Read + Seek>(
    provider: Option<u32>,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let equal = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    code.extend([
        W::I64Const(0),
        W::F64Const(0.0.into()),
        W::I32Const(0),
        W::LocalGet(0),
        W::LocalGet(0),
        W::Call(concat::word("SHA1PRNG", linker)),
        W::Call(equal),
        W::If(BlockType::Result(EXTERN)),
        W::I32Const(i32::from(linker.classes.target_release() == 8)),
        W::Call(linker.import(Import::SecureRandomSha1)),
        W::Else,
        W::LocalGet(0),
        W::Call(concat::word("NativePRNG", linker)),
        W::Call(equal),
        W::If(BlockType::Result(EXTERN)),
        W::RefNull(HeapType::EXTERN),
        W::Else,
    ]);
    missing_algorithm(provider, linker, code)?;
    code.extend([
        W::End,
        W::End,
        provider.map_or(W::RefNull(NULL_REF), W::LocalGet),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(class),
    ]);
    Ok(())
}

fn service_instance<R: Read + Seek>(
    class: u32,
    parameters: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (service, implementation) = (2, 3);
    let lookup = virtual_call(PROVIDER_CLASS, "getService", GET_SERVICE, linker)?;
    let instantiate = virtual_call(
        SERVICE,
        "newInstance",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(concat::word("SecureRandom", linker)),
        W::LocalGet(0),
        W::Call(lookup),
        W::LocalTee(service),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    missing_algorithm(Some(1), linker, code)?;
    let spi = linker.classes.load_builtin(SPI_CLASS);
    code.extend([
        W::End,
        W::LocalGet(service),
        parameters.map_or(W::RefNull(NULL_REF), W::LocalGet),
        W::Call(instantiate),
        W::LocalSet(implementation),
    ]);
    nonnull(implementation, linker, code);
    code.extend([
        W::LocalGet(implementation),
        W::RefTestNonNull(HeapType::Concrete(spi)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("class configured for SecureRandom: ", linker)),
        W::LocalGet(implementation),
        W::Call(linker.object_class_function()),
        W::Call(virtual_call(Builtin::Class, "getName", STRING, linker)?),
        W::Call(concat::word(" not a SecureRandom", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(0),
    ]);
    throw_detail(Builtin::Crypto(NoAlgorithm), 0, linker, code);
    code.extend([
        W::End,
        W::I64Const(0),
        W::F64Const(0.0.into()),
        W::I32Const(0),
        W::LocalGet(0),
        W::RefNull(HeapType::EXTERN),
        W::LocalGet(service),
        W::Call(virtual_call(
            SERVICE,
            "getProvider",
            "()Ljava/security/Provider;",
            linker,
        )?),
        W::LocalGet(implementation),
    ]);
    threadsafe(service, class, linker, code)?;
    code.push(W::StructNew(class));
    Ok(())
}

fn threadsafe<R: Read + Seek>(
    service: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() < 11 {
        code.push(W::I32Const(0));
        return Ok(());
    }
    let attribute = virtual_call(
        SERVICE,
        "getAttribute",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let parse = reference(
        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Boolean),
        "parseBoolean",
        "(Ljava/lang/String;)Z",
    );
    code.extend([
        W::LocalGet(service),
        W::Call(concat::word("ThreadSafe", linker)),
        W::Call(attribute),
        W::Call(linker.call(class, &parse, false)?),
    ]);
    Ok(())
}

fn missing_algorithm<R: Read + Seek>(
    provider: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Some(provider) = provider {
        code.extend([
            W::Call(concat::word("no such algorithm: ", linker)),
            W::LocalGet(0),
            W::Call(concat::word(" for provider ", linker)),
            W::LocalGet(provider),
            W::Call(virtual_call(PROVIDER_CLASS, "getName", STRING, linker)?),
            W::Call(linker.concatenate_strings(4)),
        ]);
    } else {
        code.extend([
            W::LocalGet(0),
            W::Call(concat::word(" SecureRandom not available", linker)),
            W::Call(linker.concatenate_strings(2)),
        ]);
    }
    code.push(W::LocalSet(0));
    throw_detail(Builtin::Crypto(NoAlgorithm), 0, linker, code);
    Ok(())
}

fn throw_detail<R: Read + Seek>(
    kind: Builtin,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::new_throwable(
        linker.exception(kind),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        false,
    ));
    code.push(W::Throw(exceptions::TAG));
}

pub(super) fn reference(owner: Builtin, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

// Preserve the existing provider lookup layout (algorithm, provider, service,
// SPI) while forwarding the caller's request object to Service.newInstance.
pub(super) fn parameterized<R: Read + Seek>(
    selection: Selection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(SECURE);
    check_algorithm(true, linker, code);
    require_parameters(1, linker, code);
    code.extend([W::LocalGet(1), W::LocalSet(4)]);
    let preferred = matches!(selection, Selection::Preferred);
    if preferred {
        code.extend([
            W::Call(concat::word("SUN", linker)),
            W::Call(provider_lookup(class, linker)?),
            W::LocalSet(1),
        ]);
    } else {
        code.extend([W::LocalGet(2), W::LocalSet(1)]);
        lookup_provider(selection, class, linker, code)?;
    }
    service_instance(class, Some(4), linker, code)?;
    Ok(vec![PAYLOAD; if preferred { 3 } else { 2 }])
}
