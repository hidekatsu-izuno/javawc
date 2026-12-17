//! Select a JCA XML transform with the requested mechanism before instantiation.
use super::*;
use crate::wasm::bytecode::{instant::static_call, security_domain::Class as Security};
use W::*;
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const PROVIDER: Builtin = Builtin::SecurityDomain(Security::Provider);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);
const E: BlockType = BlockType::Empty;

pub(super) fn resolve<R: Read + Seek>(
    mode: u8,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    nonnull(1, l, c);
    let provider = if mode == 0 { 2 } else { 3 };
    let service = provider + 1;
    let value = service + 1;
    let providers = value + 1;
    let index = providers + 1;
    if mode == 0 {
        c.extend([
            Call(static_call(
                id,
                SECURITY,
                "getProviders",
                "()[Ljava/security/Provider;",
                l,
            )?),
            LocalSet(providers),
        ]);
        let storage = l.classes.load("[Ljava/security/Provider;")?;
        c.extend([
            Block(E),
            Loop(E),
            LocalGet(index),
            LocalGet(providers),
            cast(storage),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(providers),
            cast(storage),
            LocalGet(index),
            ArrayGet(storage),
            LocalSet(provider),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
        ]);
    } else {
        nonnull(2, l, c);
        c.push(LocalGet(2));
        if mode == 1 {
            c.extend([
                Call(static_call(
                    id,
                    SECURITY,
                    "getProvider",
                    "(Ljava/lang/String;)Ljava/security/Provider;",
                    l,
                )?),
                LocalTee(provider),
                RefIsNull,
            ]);
            fail_if(Builtin::Crypto(NoProvider), l, c);
        } else {
            c.push(LocalSet(provider));
        }
    }
    // A missing MechanismType denotes DOM only. Reject mismatches without
    // invoking the provider's constructor.
    c.extend([
        Block(E),
        LocalGet(provider),
        literal("TransformService", l),
        LocalGet(0),
        Call(virtual_call(
            PROVIDER,
            "getService",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
            l,
        )?),
        LocalTee(service),
        RefIsNull,
        BrIf(0),
        LocalGet(1),
        LocalGet(service),
        literal("MechanismType", l),
        Call(virtual_call(
            SERVICE,
            "getAttribute",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        LocalTee(value),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        literal("DOM", l),
        Else,
        LocalGet(value),
        End,
        Call(l.string_equals()),
        I32Eqz,
        BrIf(0),
        LocalGet(service),
        NONE,
        Call(virtual_call(
            SERVICE,
            "newInstance",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(value),
        RefTestNonNull(HeapType::Concrete(id)),
        I32Eqz,
        BrIf(0),
    ]);
    for (field_index, local) in [0, 1, provider].into_iter().enumerate() {
        c.extend([
            LocalGet(value),
            cast(id),
            LocalGet(local),
            StructSet {
                struct_type_index: id,
                field_index: field_index as u32,
            },
        ]);
    }
    c.extend([LocalGet(value), Return, End]);
    if mode == 0 {
        c.extend([Br(0), End, End]);
    }
    exceptions::throw_new_with_detail(
        l.exception(Builtin::Crypto(NoAlgorithm)),
        [
            LocalGet(0),
            literal(" algorithm and ", l),
            LocalGet(1),
            literal(" mechanism not available", l),
            Call(l.concatenate_strings(4)),
        ],
        c,
    );
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
