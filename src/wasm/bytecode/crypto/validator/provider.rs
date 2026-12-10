//! Provider selection for Java certification-path validation and building.

use super::*;
use crate::wasm::bytecode::exceptions;

const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);
const PROVIDER_API: Builtin = Builtin::SecurityDomain(Security::Provider);
const SUN: Builtin = Builtin::SecurityDomain(Security::SunProvider);
const CONCAT: &str = "(Ljava/lang/String;)Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Engine {
    Validator,
    Builder,
}

impl Engine {
    fn api(self) -> Class {
        match self {
            Self::Validator => Class::CertPathValidator,
            Self::Builder => Class::CertPathBuilder,
        }
    }

    fn spi(self) -> Class {
        match self {
            Self::Validator => Class::CertPathValidatorSpi,
            Self::Builder => Class::CertPathBuilderSpi,
        }
    }

    fn implementation(self) -> Class {
        match self {
            Self::Validator => Class::PkixValidatorSpi,
            Self::Builder => Class::PkixBuilderSpi,
        }
    }

    fn service(self) -> &'static str {
        match self {
            Self::Validator => "CertPathValidator",
            Self::Builder => "CertPathBuilder",
        }
    }
}

pub(in crate::wasm::bytecode::crypto) fn open<R: Read + Seek>(
    class: u32,
    engine: Engine,
    mode: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 1 } else { 2 };
    let spi = provider + 1;
    let message = provider + 2;
    let concat = virtual_call(Builtin::String, "concat", CONCAT, linker)?;
    let modern = linker.classes.target_release() >= 11;
    if modern {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        fail(
            Builtin::NullPointerException,
            "null algorithm name",
            linker,
            code,
        );
        code.push(W::End);
    }
    super::super::factory::resolve_provider(
        class,
        mode,
        [1, provider, message],
        concat,
        linker,
        code,
    )?;
    if !modern {
        nonnull(0, linker, code);
    }
    if mode == 2 {
        let sun = linker.classes.load_builtin(SUN);
        code.extend([
            W::LocalGet(provider),
            W::RefTestNonNull(HeapType::Concrete(sun)),
            W::If(BlockType::Empty),
        ]);
    }
    let matches = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(word("PKIX", linker)),
        W::Call(matches),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    unavailable(
        engine,
        (mode != 0).then_some(provider),
        message,
        concat,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::StructNewDefault(instance(engine.implementation(), linker)),
        W::LocalSet(spi),
    ]);
    if mode == 2 {
        code.push(W::Else);
        custom(engine, provider, spi, message, concat, linker, code)?;
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(provider),
        W::LocalGet(spi),
        W::StructNew(instance(engine.api(), linker)),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn unavailable<R: Read + Seek>(
    engine: Engine,
    provider: Option<u32>,
    message: u32,
    concat: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Some(provider) = provider {
        let name = virtual_call(PROVIDER_API, "getName", STRING, linker)?;
        code.extend([
            W::Call(word("no such algorithm: ", linker)),
            W::LocalGet(0),
            W::Call(concat),
            W::Call(word(" for provider ", linker)),
            W::Call(concat),
            W::LocalGet(provider),
            W::Call(name),
            W::Call(concat),
        ]);
    } else {
        code.extend([
            W::LocalGet(0),
            W::Call(word(
                &format!(" {} not available", engine.service()),
                linker,
            )),
            W::Call(concat),
        ]);
    }
    algorithm_error(message, linker, code);
    Ok(())
}

fn algorithm_error<R: Read + Seek>(
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(message));
    let class = linker.exception(Builtin::Crypto(Class::NoAlgorithm));
    exceptions::throw_new_with_message(class, W::LocalGet(message), code);
}

fn custom<R: Read + Seek>(
    engine: Engine,
    provider: u32,
    spi: u32,
    message: u32,
    concat: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = virtual_call(
        PROVIDER_API,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        linker,
    )?;
    let create = virtual_call(
        SERVICE,
        "newInstance",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([
        W::LocalGet(provider),
        W::Call(word(engine.service(), linker)),
        W::LocalGet(0),
        W::Call(get),
        W::LocalTee(spi),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    unavailable(engine, Some(provider), message, concat, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(spi),
        W::RefNull(NULL_REF),
        W::Call(create),
        W::LocalTee(spi),
        W::RefTestNonNull(HeapType::Concrete(instance(engine.spi(), linker))),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    code.extend([
        W::Call(word(
            &format!("class configured for {}: ", engine.service()),
            linker,
        )),
        W::LocalGet(spi),
        W::Call(class),
        W::Call(name),
        W::Call(concat),
        W::Call(word(&format!(" not a {}", engine.service()), linker)),
        W::Call(concat),
    ]);
    algorithm_error(message, linker, code);
    code.push(W::End);
    Ok(())
}
