//! Resolve and construct collection-backed or application-supplied CertStore providers.

use super::*;

const PROVIDER_API: Builtin = Builtin::SecurityDomain(Security::Provider);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);
const SUN: Builtin = Builtin::SecurityDomain(Security::SunProvider);

pub(super) fn open<R: Read + Seek>(
    class: u32,
    mode: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 2 } else { 3 };
    let spi = provider + 1;
    let message = provider + 2;
    let copied = provider + 3;
    let concat = virtual_call(Builtin::String, "concat", CONCAT, linker)?;
    if linker.classes.target_release() >= 11 {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        fail(
            Builtin::NullPointerException,
            "null type name",
            linker,
            code,
        );
        code.push(W::End);
    }
    super::super::factory::resolve_provider(
        class,
        mode,
        [2, provider, message],
        concat,
        linker,
        code,
    )?;
    if mode == 2 {
        code.extend([
            W::LocalGet(provider),
            W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(SUN))),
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
        W::Call(word("Collection", linker)),
        W::LocalGet(0),
        W::Call(matches),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    unavailable(
        (mode != 0).then_some(provider),
        message,
        concat,
        linker,
        code,
    )?;
    code.push(W::End);
    configured_collection(1, linker, code)?;
    code.extend([
        W::StructNew(instance(Class::CollectionCertStore, linker)),
        W::LocalSet(spi),
    ]);
    if mode == 2 {
        code.push(W::Else);
        custom(provider, spi, message, concat, linker, code)?;
        code.push(W::End);
    }
    code.extend([W::LocalGet(spi), W::LocalGet(provider), W::LocalGet(0)]);
    clone_parameters(1, copied, linker, code)?;
    code.push(W::StructNew(instance(Class::CertStore, linker)));
    Ok(vec![PAYLOAD; 4])
}

fn unavailable<R: Read + Seek>(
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
            W::Call(word(" CertStore not available", linker)),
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
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Crypto(Class::NoAlgorithm)),
        W::LocalGet(message),
        code,
    );
}

fn custom<R: Read + Seek>(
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
        W::Call(word("CertStore", linker)),
        W::LocalGet(0),
        W::Call(get),
        W::LocalTee(spi),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    unavailable(Some(provider), message, concat, linker, code)?;
    code.extend([W::End, W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(spi),
        W::LocalGet(1),
        W::Call(create),
        W::LocalSet(spi),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let no_algorithm = linker.exception(Builtin::Crypto(Class::NoAlgorithm));
    let invalid = linker.exception(Builtin::Crypto(Class::InvalidParameters));
    let get_cause = virtual_call(
        Builtin::Throwable,
        "getCause",
        "()Ljava/lang/Throwable;",
        linker,
    )?;
    code.extend([
        W::LocalTee(message),
        W::RefTestNonNull(HeapType::Concrete(no_algorithm)),
        W::If(BlockType::Empty),
        W::LocalGet(message),
        W::Call(get_cause),
        W::LocalTee(spi),
        W::RefTestNonNull(HeapType::Concrete(invalid)),
        W::If(BlockType::Empty),
        W::LocalGet(spi),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::LocalGet(message),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(spi),
        W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(SPI))),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    code.extend([
        W::Call(word("class configured for CertStore: ", linker)),
        W::LocalGet(spi),
        W::Call(class),
        W::Call(name),
        W::Call(concat),
        W::Call(word(" not a CertStore", linker)),
        W::Call(concat),
    ]);
    algorithm_error(message, linker, code);
    code.push(W::End);
    Ok(())
}
