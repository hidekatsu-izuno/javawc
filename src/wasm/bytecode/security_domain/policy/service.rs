//! Construct Java PolicySpi services and retain the selected provider.
use super::*;
use crate::wasm::bytecode::{
    crypto,
    documents::{cast, nonnull, nonnull_with, throw},
};
use W::*;
use wasm_encoder::HeapType;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Selector {
    Preferred,
    Named,
    Object,
}

const PROVIDER: u32 = 2;
const SERVICE: u32 = 3;
const SPI: u32 = 4;
const PROVIDERS: u32 = 5;
const INDEX: u32 = 6;
const ALGORITHM: Builtin = Builtin::Crypto(crypto::Class::NoAlgorithm);

pub(super) fn factory<R: Read + Seek>(
    class: u32,
    selector: Selector,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    let security = Class::Security.builtin();
    let lookup = virtual_call(
        Class::Provider.builtin(),
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        linker,
    )?;
    let preferred = matches!(selector, Selector::Preferred);
    if preferred {
        let providers = linker.classes.load("[Ljava/security/Provider;")?;
        let list = static_call(
            class,
            security,
            "getProviders",
            "()[Ljava/security/Provider;",
            linker,
        )?;
        code.extend([
            Call(list),
            LocalSet(PROVIDERS),
            Block(BlockType::Empty),
            Loop(BlockType::Empty),
            LocalGet(INDEX),
            LocalGet(PROVIDERS),
            cast(providers),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(PROVIDERS),
            cast(providers),
            LocalGet(INDEX),
            ArrayGet(providers),
            LocalSet(PROVIDER),
        ]);
    } else {
        nonnull_with(PROVIDER, Builtin::IllegalArgumentException, linker, code);
        if matches!(selector, Selector::Named) {
            let get = static_call(
                class,
                security,
                "getProvider",
                "(Ljava/lang/String;)Ljava/security/Provider;",
                linker,
            )?;
            code.extend([
                LocalGet(PROVIDER),
                Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
                If(BlockType::Empty),
            ]);
            throw(Builtin::IllegalArgumentException, linker, code);
            code.extend([End, LocalGet(PROVIDER), Call(get), LocalSet(PROVIDER)]);
            nonnull_with(
                PROVIDER,
                Builtin::Crypto(crypto::Class::NoProvider),
                linker,
                code,
            );
        }
    }
    code.extend([
        LocalGet(PROVIDER),
        Call(word("Policy", linker)),
        LocalGet(0),
        Call(lookup),
        LocalSet(SERVICE),
    ]);
    if preferred {
        code.extend([
            LocalGet(SERVICE),
            RefIsNull,
            I32Eqz,
            BrIf(1),
            LocalGet(INDEX),
            I32Const(1),
            I32Add,
            LocalSet(INDEX),
            Br(0),
            End,
            End,
        ]);
    }
    nonnull_with(SERVICE, ALGORITHM, linker, code);

    let service = Class::ProviderService.builtin();
    let create = virtual_call(
        service,
        "newInstance",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let cause = virtual_call(
        Builtin::Throwable,
        "getCause",
        "()Ljava/lang/Throwable;",
        linker,
    )?;
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    let no_algorithm = linker.exception(ALGORITHM);
    code.push(Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        LocalGet(SERVICE),
        LocalGet(1),
        Call(create),
        LocalSet(SPI),
        Br(2),
    ]);
    exceptions::close_catch(code);
    // Policy unwraps IllegalArgumentException from a rejecting SPI constructor.
    code.extend([
        LocalTee(SERVICE),
        RefTestNonNull(HeapType::Concrete(no_algorithm)),
        If(BlockType::Empty),
        LocalGet(SERVICE),
        Call(cause),
        LocalTee(SPI),
        RefTestNonNull(HeapType::Concrete(invalid)),
        If(BlockType::Empty),
        LocalGet(SPI),
        Throw(exceptions::TAG),
        End,
        End,
        LocalGet(SERVICE),
        Throw(exceptions::TAG),
        End,
    ]);
    let spi = linker.classes.load_builtin(Class::PolicySpi.builtin());
    code.extend([
        LocalGet(SPI),
        RefTestNonNull(HeapType::Concrete(spi)),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    throw(ALGORITHM, linker, code);
    code.extend([
        End,
        LocalGet(SERVICE),
        Call(virtual_call(
            service,
            "getProvider",
            "()Ljava/security/Provider;",
            linker,
        )?),
        LocalGet(0),
        LocalGet(1),
        LocalGet(SPI),
        StructNew(linker.builtin_instance(Class::PolicyDelegate.builtin())),
    ]);
    Ok(if preferred {
        vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
    } else {
        vec![PAYLOAD, PAYLOAD]
    })
}
