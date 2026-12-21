//! Keep Java providers on the guest side. Native stores retain their native
//! handle, custom stores own an SPI reference and explicit initialization bit.
use super::*;
use crate::wasm::bytecode::{
    documents::virtual_call, instant::static_call, security_domain::Class as Security,
};
use W::*;
const E: BlockType = BlockType::Empty;
const SPI: Builtin = Builtin::Crypto(KeyStoreSpi);
const STORE: Builtin = Builtin::Crypto(KeyStore);
const ERROR: Builtin = Builtin::Crypto(KeyStoreException);
const LOAD: &str = "(Ljava/security/KeyStore$LoadStoreParameter;)V";
const STREAM: &str = "(Ljava/io/InputStream;[C)V";
type Code = Vec<W<'static>>;

pub(in crate::wasm::bytecode::crypto) fn dispatch<R: Read + Seek>(
    op: super::super::Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use super::super::Op::{KeyEntry, Trust};
    use key_entry::Method as M;
    let (name, desc, args) = match op {
        Trust(Op::Load(true)) => ("engineLoad", LOAD, 1),
        Trust(Op::Load(false)) => ("engineLoad", STREAM, 2),
        Trust(Op::Store) => ("engineStore", "(Ljava/io/OutputStream;[C)V", 2),
        Trust(Op::Size) => ("engineSize", "()I", 0),
        Trust(Op::StoreAliases) => ("engineAliases", "()Ljava/util/Enumeration;", 0),
        Trust(Op::FindCertificate) => ("engineGetCertificate", CERT, 1),
        Trust(Op::FindCertificateAlias) => (
            "engineGetCertificateAlias",
            "(Ljava/security/cert/Certificate;)Ljava/lang/String;",
            1,
        ),
        Trust(Op::CreationDate) => (
            "engineGetCreationDate",
            "(Ljava/lang/String;)Ljava/util/Date;",
            1,
        ),
        Trust(Op::AliasType(0)) => ("engineContainsAlias", ALIAS, 1),
        Trust(Op::AliasType(jca::STORE_TRUSTED_CERTIFICATE)) => {
            ("engineIsCertificateEntry", ALIAS, 1)
        }
        Trust(Op::AliasType(_)) => ("engineIsKeyEntry", ALIAS, 1),
        Trust(Op::StorePrivateKey) => (
            "engineGetKey",
            "(Ljava/lang/String;[C)Ljava/security/Key;",
            2,
        ),
        Trust(Op::SetPrivateKey) => (
            "engineSetKeyEntry",
            "(Ljava/lang/String;Ljava/security/Key;[C[Ljava/security/cert/Certificate;)V",
            4,
        ),
        Trust(Op::KeyChain(false)) => (
            "engineGetCertificateChain",
            "(Ljava/lang/String;)[Ljava/security/cert/Certificate;",
            1,
        ),
        Trust(Op::SetCertificate(false)) => (
            "engineSetCertificateEntry",
            "(Ljava/lang/String;Ljava/security/cert/Certificate;)V",
            2,
        ),
        Trust(Op::SetCertificate(true)) => ("engineDeleteEntry", "(Ljava/lang/String;)V", 1),
        KeyEntry(M::ProtectedBytes) => (
            "engineSetKeyEntry",
            "(Ljava/lang/String;[B[Ljava/security/cert/Certificate;)V",
            3,
        ),
        KeyEntry(M::Get) => (
            "engineGetEntry",
            "(Ljava/lang/String;Ljava/security/KeyStore$ProtectionParameter;)Ljava/security/KeyStore$Entry;",
            2,
        ),
        KeyEntry(M::Set) => (
            "engineSetEntry",
            "(Ljava/lang/String;Ljava/security/KeyStore$Entry;Ljava/security/KeyStore$ProtectionParameter;)V",
            3,
        ),
        KeyEntry(M::Is) => (
            "engineEntryInstanceOf",
            "(Ljava/lang/String;Ljava/lang/Class;)Z",
            2,
        ),
        KeyEntry(M::StoreAttributes) => (
            "engineGetAttributes",
            "(Ljava/lang/String;)Ljava/util/Set;",
            1,
        ),
        KeyEntry(M::StoreParameter) => ("engineStore", LOAD, 1),
        _ => return Ok(()),
    };
    field(class, 3, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    if matches!(op, KeyEntry(M::Get | M::Set | M::Is | M::StoreAttributes)) {
        nonnull(1, l, c);
        if matches!(op, KeyEntry(M::Set | M::Is)) {
            nonnull(2, l, c);
        }
    }
    if name != "engineLoad" {
        field(class, 4, 0, c);
        c.extend([I32Eqz, If(E)]);
        super::super::cert_path::fail(ERROR, "Uninitialized keystore", l, c);
        c.push(End);
    }
    if matches!(op, Trust(Op::SetPrivateKey)) {
        c.push(LocalGet(2));
        let key = l.classes.load_builtin(Builtin::Crypto(PrivateKey));
        l.type_test(key, c);
        c.extend([
            If(E),
            LocalGet(4),
            RefIsNull,
            If(BlockType::Result(ValType::I32)),
            I32Const(1),
            Else,
            LocalGet(4),
            RefCastNonNull(ARRAY),
            ArrayLen,
            I32Eqz,
            End,
            If(E),
        ]);
        super::super::cert_path::fail(
            Builtin::IllegalArgumentException,
            "Private key must be accompanied by certificate chain",
            l,
            c,
        );
        c.extend([End, End]);
    }
    field(class, 3, 0, c);
    c.extend((1..=args).map(LocalGet));
    c.push(Call(virtual_call(SPI, name, desc, l)?));
    if name == "engineLoad" {
        set_field(class, 4, [I32Const(1)], c);
    }
    c.extend([Return, End]);
    Ok(())
}

pub(super) fn lookup<R: Read + Seek>(
    class: u32,
    explicit: bool,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (provider, providers, i) = (scratch + 1, scratch + 2, scratch + 3);
    let arr = l.classes.load("[Ljava/security/Provider;")?;
    // A native match leaves the selected provider in its local. Java
    // services return a constructed store directly. Exhaustion is an error.
    c.push(Block(E));
    if explicit {
        c.extend([LocalGet(1), LocalSet(provider)]);
    } else {
        c.extend([
            Call(static_call(
                class,
                Builtin::SecurityDomain(Security::Security),
                "getProviders",
                "()[Ljava/security/Provider;",
                l,
            )?),
            LocalSet(providers),
            Block(E),
            Loop(E),
            LocalGet(i),
            LocalGet(providers),
            cast(arr),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(providers),
            cast(arr),
            LocalGet(i),
            ArrayGet(arr),
            LocalSet(provider),
            LocalGet(i),
            I32Const(1),
            I32Add,
            LocalSet(i),
        ]);
    }
    c.extend([
        LocalGet(provider),
        literal("KeyStore", l),
        LocalGet(0),
        Call(virtual_call(
            Builtin::SecurityDomain(Security::Provider),
            "getService",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
            l,
        )?),
        LocalTee(scratch),
        RefIsNull,
        I32Eqz,
        If(E),
    ]);
    for kind in [Security::SunProvider, Security::SunJsse] {
        c.extend([
            LocalGet(provider),
            RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::SecurityDomain(kind)),
            )),
        ]);
    }
    c.extend([I32Or, BrIf(if explicit { 1 } else { 3 })]);
    if l.classes.may_supply_spi("java/security/KeyStoreSpi") {
        c.extend([
            LocalGet(scratch),
            NULL.clone(),
            Call(virtual_call(
                Builtin::SecurityDomain(Security::ProviderService),
                "newInstance",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            LocalTee(scratch),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(SPI))),
            If(E),
            NULL_HANDLE.clone(),
            LocalGet(0),
            LocalGet(provider),
            LocalGet(scratch),
            I32Const(0),
            StructNew(instance(KeyStore, l)),
            Return,
            End,
        ]);
    }
    c.push(End);
    if !explicit {
        c.extend([Br(0), End, End]);
    }
    key_store::missing_type(explicit, scratch, l, c)?;
    c.push(End);
    Ok(())
}

pub(super) fn encoded<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    check_store(class, l, c);
    nonnull(1, l, c);
    nonnull(2, l, c);
    native(class, c);
    text(1, l, c)?;
    c.extend([LocalGet(2), RefCastNonNull(ARRAY)]);
    prepare_chain(
        ChainLocals {
            source: 3,
            prepared: 4,
            count: 5,
            index: 6,
            certificate: 7,
            handle: 8,
        },
        l,
        c,
    )?;
    c.extend([Call(l.import(Import::KeyStoreSetProtectedKey)), If(E)]);
    super::super::cert_path::fail(ERROR, "Cannot store protected key", l, c);
    c.push(End);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD, EXTERN])
}

fn wrap<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Code) {
    c.extend(exceptions::new_throwable(
        l.exception(ERROR),
        LocalGet(5),
        literal(message, l),
        true,
    ));
    c.push(Throw(exceptions::TAG));
}

// Typed builders open a fresh store on each successful call. Only a failed
// third callback password attempt is sticky across calls.
pub(super) fn build<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let store = instance(KeyStore, l);
    field(class, 4, 0, c);
    c.extend([LocalTee(5), RefIsNull, I32Eqz, If(E)]);
    wrap("Previous KeyStore instantiation failed", l, c);
    c.push(End);
    field(class, 1, 0, c);
    c.extend([
        LocalSet(2),
        Loop(E),
        LocalGet(6),
        I32Const(1),
        I32Add,
        LocalSet(6),
    ]);
    exceptions::open_catch(c);
    c.extend([LocalGet(1), RefIsNull, If(E)]);
    field(class, 3, 0, c);
    c.extend([RefIsNull, If(BlockType::Result(PAYLOAD))]);
    field(class, 0, 0, c);
    c.extend([
        Call(static_call(
            class,
            STORE,
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/KeyStore;",
            l,
        )?),
        Else,
    ]);
    field(class, 0, 0, c);
    field(class, 3, 0, c);
    c.extend([
        Call(static_call(
            class,
            STORE,
            "getInstance",
            "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/KeyStore;",
            l,
        )?),
        End,
        LocalSet(1),
        End,
    ]);
    field(store, 3, 1, c);
    c.extend([RefIsNull, If(E)]);
    key_entry::file::password(None, 2, 3, 4, l, c)?;
    c.extend([
        LocalGet(1),
        NULL.clone(),
        LocalGet(4),
        Call(virtual_call(STORE, "load", STREAM, l)?),
        Else,
        LocalGet(1),
        LocalGet(2),
        StructNew(instance(SimpleStoreParameter, l)),
        Call(virtual_call(STORE, "load", LOAD, l)?),
        End,
    ]);
    set_field(class, 2, [I32Const(1)], c);
    c.extend([LocalGet(1), Return]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(5),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        I32Eqz,
        If(E),
        LocalGet(5),
        Throw(exceptions::TAG),
        End,
        LocalGet(2),
        RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Crypto(CallbackProtection)),
        )),
        LocalGet(5),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::IOException))),
        I32And,
        If(E),
        LocalGet(5),
        Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(UnrecoverableKey)),
        )),
        If(E),
        LocalGet(6),
        I32Const(3),
        I32LtU,
        BrIf(2),
    ]);
    set_field(class, 4, [LocalGet(5)], c);
    c.extend([End, End]);
    wrap("KeyStore instantiation failed", l, c);
    c.extend([End, Unreachable]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}
