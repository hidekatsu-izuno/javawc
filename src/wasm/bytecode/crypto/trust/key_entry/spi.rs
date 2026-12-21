//! KeyStoreSpi defaults operate on provider overrides, never the native store.
use super::*;
use W::*;
const E: BlockType = BlockType::Empty;
const SPI: Builtin = Builtin::Crypto(KeyStoreSpi);
const SECRET: Builtin = Builtin::Crypto(SecretKeyEntry);
const ERROR: Builtin = Builtin::Crypto(KeyStoreException);
const TEST: &str = "(Ljava/lang/String;)Z";
const GET_CERT: &str = "(Ljava/lang/String;)Ljava/security/cert/Certificate;";
const UNPROTECTED: &str = "trusted certificate entries are not password-protected";
type Code = Vec<W<'static>>;

fn query<R: Read + Seek>(name: &str, desc: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(0),
        LocalGet(1),
        Call(virtual_call(SPI, name, desc, l)?),
    ]);
    Ok(())
}

fn password<R: Read + Seek>(arg: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(arg),
        Call(virtual_call(PASSWORD, "getProtectionAlgorithm", STRING, l)?),
        RefIsNull,
        I32Eqz,
    ]);
    reject(ERROR, "unsupported password protection algorithm", l, c);
    c.extend([
        LocalGet(arg),
        Call(virtual_call(PASSWORD, "getPassword", "()[C", l)?),
    ]);
    Ok(())
}

pub(super) fn get<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    query("engineContainsAlias", TEST, l, c)?;
    c.extend([
        I32Eqz,
        If(E),
        RefNull(NULL_REF),
        Return,
        End,
        LocalGet(2),
        RefIsNull,
        If(E),
    ]);
    query("engineIsCertificateEntry", TEST, l, c)?;
    c.extend([I32Eqz]);
    reject(
        Builtin::Crypto(UnrecoverableKey),
        "requested entry requires a password",
        l,
        c,
    );
    let (ty, init) =
        collections::constructor(class, TRUSTED, "(Ljava/security/cert/Certificate;)V", l)?;
    c.extend([StructNewDefault(ty), LocalTee(4)]);
    query("engineGetCertificate", GET_CERT, l, c)?;
    c.extend([
        Call(init),
        LocalGet(4),
        Return,
        End,
        LocalGet(2),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(PASSWORD))),
        If(E),
    ]);
    query("engineIsCertificateEntry", TEST, l, c)?;
    reject(Builtin::UnsupportedOperationException, UNPROTECTED, l, c);
    query("engineIsKeyEntry", TEST, l, c)?;
    c.extend([If(E), LocalGet(0), LocalGet(1)]);
    password(2, l, c)?;
    c.extend([
        Call(virtual_call(
            SPI,
            "engineGetKey",
            "(Ljava/lang/String;[C)Ljava/security/Key;",
            l,
        )?),
        LocalSet(3),
    ]);
    for (key, entry, desc) in [
        (PrivateKey, PRIVATE, LOAD_KEY),
        (SecretKey, SECRET, "(Ljavax/crypto/SecretKey;)V"),
    ] {
        let (ty, init) = collections::constructor(class, entry, desc, l)?;
        c.push(LocalGet(3));
        let key_id = l.classes.load_builtin(Builtin::Crypto(key));
        l.type_test(key_id, c);
        c.extend([If(E), StructNewDefault(ty), LocalTee(4), LocalGet(3)]);
        if entry == PRIVATE {
            query(
                "engineGetCertificateChain",
                "(Ljava/lang/String;)[Ljava/security/cert/Certificate;",
                l,
                c,
            )?;
        }
        c.extend([Call(init), LocalGet(4), Return, End]);
    }
    c.extend([End, End]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::UnsupportedOperationException),
    ));
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn set<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    c.extend([
        LocalGet(3),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(3),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(PASSWORD))),
        I32Eqz,
    ]);
    reject(ERROR, "unsupported protection parameter", l, c);
    password(3, l, c)?;
    c.extend([
        LocalSet(4),
        End,
        LocalGet(2),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(TRUSTED))),
        If(E),
        LocalGet(4),
        RefIsNull,
        I32Eqz,
    ]);
    reject(ERROR, UNPROTECTED, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        Call(virtual_call(TRUSTED, "getTrustedCertificate", CERT, l)?),
        Call(virtual_call(
            SPI,
            "engineSetCertificateEntry",
            "(Ljava/lang/String;Ljava/security/cert/Certificate;)V",
            l,
        )?),
        Return,
        End,
    ]);
    for (entry, name, desc, message) in [
        (
            PRIVATE,
            "getPrivateKey",
            KEY,
            "non-null password required to create PrivateKeyEntry",
        ),
        (
            SECRET,
            "getSecretKey",
            "()Ljavax/crypto/SecretKey;",
            "non-null password required to create SecretKeyEntry",
        ),
    ] {
        c.extend([
            LocalGet(2),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(entry))),
            If(E),
            LocalGet(4),
            RefIsNull,
        ]);
        reject(ERROR, message, l, c);
        c.extend([
            LocalGet(0),
            LocalGet(1),
            LocalGet(2),
            Call(virtual_call(entry, name, desc, l)?),
            LocalGet(4),
        ]);
        if entry == PRIVATE {
            c.extend([
                LocalGet(2),
                Call(virtual_call(PRIVATE, "getCertificateChain", CHAIN, l)?),
            ]);
        } else {
            c.push(RefNull(NULL_REF));
        }
        c.extend([
            Call(virtual_call(
                SPI,
                "engineSetKeyEntry",
                "(Ljava/lang/String;Ljava/security/Key;[C[Ljava/security/cert/Certificate;)V",
                l,
            )?),
            Return,
            End,
        ]);
    }
    nonnull(2, l, c);
    c.extend([
        literal("unsupported entry type: ", l),
        LocalGet(2),
        Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
        Call(l.concatenate_strings(2)),
        LocalSet(4),
    ]);
    exceptions::throw_new_with_message(l.exception(ERROR), LocalGet(4), c);
    Ok(vec![PAYLOAD])
}

pub(super) fn is<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    for entry in [TRUSTED, PRIVATE, SECRET] {
        let id = l.classes.load_builtin(entry);
        c.extend([LocalGet(2), Call(l.class_mirror(id).1), RefEq, If(E)]);
        if entry == TRUSTED {
            query("engineIsCertificateEntry", TEST, l, c)?;
        } else {
            query("engineIsKeyEntry", TEST, l, c)?;
            c.extend([I32Eqz, If(E), I32Const(0), Return, End]);
            query("engineGetCertificate", GET_CERT, l, c)?;
            c.push(RefIsNull);
            if entry == PRIVATE {
                c.push(I32Eqz);
            }
        }
        c.extend([Return, End]);
    }
    c.push(I32Const(0));
    Ok(vec![])
}

pub(super) fn load<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    c.extend([
        LocalGet(1),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(1),
        Call(virtual_call(
            Builtin::Crypto(LoadStoreParameter),
            "getProtectionParameter",
            "()Ljava/security/KeyStore$ProtectionParameter;",
            l,
        )?),
        LocalSet(2),
        Block(E),
    ]);
    exceptions::open_catch(c);
    file::password(None, 2, 3, 4, l, c)?;
    c.push(Br(2));
    exceptions::close_catch(c);
    let err = l.exception(Builtin::Sasl(
        crate::wasm::bytecode::sasl::Class::UnsupportedCallbackException,
    ));
    c.extend([
        LocalTee(3),
        RefTestNonNull(HeapType::Concrete(err)),
        I32Eqz,
        If(E),
        LocalGet(3),
        Throw(exceptions::TAG),
        End,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::Crypto(NoAlgorithm)),
        LocalGet(3),
        literal("Could not obtain password", l),
        true,
    ));
    c.extend([
        Throw(exceptions::TAG),
        End,
        End,
        LocalGet(0),
        RefNull(NULL_REF),
        LocalGet(4),
        Call(virtual_call(
            SPI,
            "engineLoad",
            "(Ljava/io/InputStream;[C)V",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD; 3])
}
