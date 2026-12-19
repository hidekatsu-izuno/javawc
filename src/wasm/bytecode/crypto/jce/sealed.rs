//! javax.crypto.SealedObject serialization and encryption wrapper.
use super::*;
use crate::wasm::bytecode::documents;

const NULL: W<'static> = RefNull(NULL_REF);
const CIPHER_API: Builtin = Builtin::Crypto(Cipher);
const PARAMS_API: Builtin = Builtin::Crypto(AlgorithmParameters);
const SEALED_API: Builtin = Builtin::Crypto(SealedObject);
const BAOS: Builtin = Builtin::Document(documents::Class::ByteArrayOutput);
const BAIS: Builtin = Builtin::ByteArrayInputStream;
const OOS: Builtin = Builtin::ObjectOutputStream;
const OIS: Builtin = Builtin::ObjectInputStream;

// SealedObject struct slots:
// 0: protected byte[] encodedParams
// 1: private byte[] encryptedContent
// 2: private String sealAlg
// 3: private String paramsAlg
pub(in crate::wasm::bytecode::crypto) const ENCODED_PARAMS: u32 = 0;
const ENCRYPTED_CONTENT: u32 = 1;
const SEAL_ALG: u32 = 2;
const PARAMS_ALG: u32 = 3;

#[derive(Clone, Copy)]
pub(in super::super) enum SealedOp {
    Init,
    CopyInit,
    Algorithm,
    GetWithCipher,
    GetWithKey(bool),
}

impl SealedOp {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SealedObject, "<init>", "(Ljava/io/Serializable;Ljavax/crypto/Cipher;)V") => Self::Init,
        (SealedObject, "<init>", "(Ljavax/crypto/SealedObject;)V") => Self::CopyInit,
        (SealedObject, "getAlgorithm", STRING) => Self::Algorithm,
        (SealedObject, "getObject", "(Ljavax/crypto/Cipher;)Ljava/lang/Object;") => Self::GetWithCipher,
        (SealedObject, "getObject", "(Ljava/security/Key;)Ljava/lang/Object;") => Self::GetWithKey(false),
        (SealedObject, "getObject", "(Ljava/security/Key;Ljava/lang/String;)Ljava/lang/Object;") => Self::GetWithKey(true),
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init => PUBLIC,
            Self::CopyInit => PROTECTED,
            Self::Algorithm | Self::GetWithCipher | Self::GetWithKey(_) => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => init_sealed(id, l, c),
            Self::CopyInit => copy_sealed(id, l, c),
            Self::Algorithm => {
                field(id, SEAL_ALG, 0, c);
                Ok(vec![])
            }
            Self::GetWithCipher => get_with_cipher(id, l, c),
            Self::GetWithKey(with_provider) => get_with_key(with_provider, id, l, c),
        }
    }
}

fn init_sealed<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=object, 2=cipher
    // locals: 3=baos, 4=oos, 5=content/params, 6=err
    let (baos, oos, tmp, err) = (3, 4, 5, 6);
    let (baos_ty, baos_init) = constructor(id, BAOS, "()V", l)?;
    let (oos_ty, oos_init) = constructor(id, OOS, "(Ljava/io/OutputStream;)V", l)?;
    nonnull(2, l, c);
    c.extend([
        StructNewDefault(baos_ty),
        LocalTee(baos),
        Call(baos_init),
        StructNewDefault(oos_ty),
        LocalTee(oos),
        LocalGet(baos),
        Call(oos_init),
        LocalGet(oos),
        LocalGet(1),
        Call(virtual_call(OOS, "writeObject", "(Ljava/lang/Object;)V", l)?),
        LocalGet(oos),
        Call(virtual_call(OOS, "flush", "()V", l)?),
        LocalGet(baos),
        Call(virtual_call(BAOS, "toByteArray", "()[B", l)?),
        LocalSet(tmp),
    ]);
    // Encrypt serialized bytes with cipher; ignore BadPaddingException during sealing.
    c.push(Block(E));
    exceptions::open_catch(c);
    c.extend([
        LocalGet(2),
        LocalGet(tmp),
        Call(virtual_call(CIPHER_API, "doFinal", "([B)[B", l)?),
        LocalSet(tmp),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Crypto(BadPadding)))),
        I32Eqz,
        If(E),
        LocalGet(err),
        Throw(exceptions::TAG),
        End,
        NULL,
        LocalSet(tmp),
        End,
    ]);
    set_field(id, ENCRYPTED_CONTENT, [LocalGet(tmp)], c);
    // Capture AlgorithmParameters if present.
    c.extend([
        LocalGet(2),
        Call(virtual_call(
            CIPHER_API,
            "getParameters",
            "()Ljava/security/AlgorithmParameters;",
            l,
        )?),
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(E),
    ]);
    set_field(
        id,
        ENCODED_PARAMS,
        [
            LocalGet(tmp),
            Call(virtual_call(PARAMS_API, "getEncoded", "()[B", l)?),
        ],
        c,
    );
    set_field(
        id,
        PARAMS_ALG,
        [
            LocalGet(tmp),
            Call(virtual_call(PARAMS_API, "getAlgorithm", STRING, l)?),
        ],
        c,
    );
    c.push(End);
    set_field(
        id,
        SEAL_ALG,
        [
            LocalGet(2),
            Call(virtual_call(CIPHER_API, "getAlgorithm", STRING, l)?),
        ],
        c,
    );
    Ok(vec![PAYLOAD; 4])
}

fn copy_sealed<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=so
    // locals: 2=src, 3=dst, 4=len
    let bytes = l.classes.load("[B")?;
    nonnull(1, l, c);
    field(id, ENCRYPTED_CONTENT, 1, c);
    c.push(LocalSet(2));
    clone_array(bytes, 2, 3, 4, true, c);
    set_field(id, ENCRYPTED_CONTENT, [LocalGet(3)], c);
    c.extend([NULL, LocalSet(3)]);
    field(id, ENCODED_PARAMS, 1, c);
    c.push(LocalSet(2));
    clone_array(bytes, 2, 3, 4, true, c);
    set_field(id, ENCODED_PARAMS, [LocalGet(3)], c);
    c.extend([LocalGet(0), cast(id)]);
    field(id, SEAL_ALG, 1, c);
    c.push(StructSet {
        struct_type_index: id,
        field_index: SEAL_ALG,
    });
    c.extend([LocalGet(0), cast(id)]);
    field(id, PARAMS_ALG, 1, c);
    c.push(StructSet {
        struct_type_index: id,
        field_index: PARAMS_ALG,
    });
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn get_with_cipher<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=cipher
    // locals: 2=plain, 3=bais, 4=ois, 5=obj
    let (plain, bais, ois, obj) = (2, 3, 4, 5);
    let (bais_ty, bais_init) = constructor(id, BAIS, "([B)V", l)?;
    let (ois_ty, ois_init) = constructor(id, OIS, "(Ljava/io/InputStream;)V", l)?;
    nonnull(1, l, c);
    c.push(LocalGet(1));
    field(id, ENCRYPTED_CONTENT, 0, c);
    c.extend([
        Call(virtual_call(CIPHER_API, "doFinal", "([B)[B", l)?),
        LocalSet(plain),
        StructNewDefault(bais_ty),
        LocalTee(bais),
        LocalGet(plain),
        Call(bais_init),
        StructNewDefault(ois_ty),
        LocalTee(ois),
        LocalGet(bais),
        Call(ois_init),
        LocalGet(ois),
        Call(virtual_call(OIS, "readObject", "()Ljava/lang/Object;", l)?),
        LocalSet(obj),
        LocalGet(ois),
        Call(virtual_call(OIS, "close", "()V", l)?),
        LocalGet(obj),
    ]);
    Ok(vec![PAYLOAD; 4])
}

fn get_with_key<R: Read + Seek>(
    with_provider: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=key, [2=provider]
    let params = if with_provider { 3 } else { 2 };
    let cipher = params + 1;
    let err = cipher + 1;
    let msg = err + 1;

    nonnull(1, l, c);
    if with_provider {
        nonnull_with(2, Builtin::IllegalArgumentException, l, c);
        c.extend([
            LocalGet(2),
            Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        ]);
        fail_if(Builtin::IllegalArgumentException, l, c);
    }

    // Reconstruct AlgorithmParameters if encodedParams != null.
    field(id, ENCODED_PARAMS, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(id, PARAMS_ALG, 0, c);
    if with_provider {
        c.push(LocalGet(2));
        c.push(Call(static_call(
            id,
            PARAMS_API,
            "getInstance",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/AlgorithmParameters;",
            l,
        )?));
    } else {
        c.push(Call(static_call(
            id,
            PARAMS_API,
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/AlgorithmParameters;",
            l,
        )?));
    }
    c.extend([LocalTee(params)]);
    field(id, ENCODED_PARAMS, 0, c);
    c.extend([
        Call(virtual_call(PARAMS_API, "init", "([B)V", l)?),
        End,
    ]);

    // Obtain Cipher; translate NoSuchPaddingException -> NoSuchAlgorithmException.
    let get_msg = virtual_call(Builtin::Throwable, "getMessage", STRING, l)?;
    c.push(Block(E));
    exceptions::open_catch(c);
    field(id, SEAL_ALG, 0, c);
    if with_provider {
        c.push(LocalGet(2));
        c.push(Call(static_call(
            id,
            CIPHER_API,
            "getInstance",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/Cipher;",
            l,
        )?));
    } else {
        c.push(Call(static_call(
            id,
            CIPHER_API,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
            l,
        )?));
    }
    c.extend([LocalSet(cipher), Br(2)]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Crypto(NoPadding)))),
        If(E),
        LocalGet(err),
        Call(get_msg),
        LocalSet(msg),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Crypto(NoAlgorithm)),
        LocalGet(msg),
        c,
    );
    c.extend([End, LocalGet(err), Throw(exceptions::TAG), End]);

    // Initialize Cipher for DECRYPT_MODE; translate InvalidAlgorithmParameterException -> InvalidKeyException.
    c.push(Block(E));
    exceptions::open_catch(c);
    c.extend([
        LocalGet(params),
        RefIsNull,
        If(E),
        LocalGet(cipher),
        I32Const(2),
        LocalGet(1),
        Call(virtual_call(CIPHER_API, "init", "(ILjava/security/Key;)V", l)?),
        Else,
        LocalGet(cipher),
        I32Const(2),
        LocalGet(1),
        LocalGet(params),
        Call(virtual_call(
            CIPHER_API,
            "init",
            "(ILjava/security/Key;Ljava/security/AlgorithmParameters;)V",
            l,
        )?),
        End,
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(InvalidParameters)),
        )),
        If(E),
        LocalGet(err),
        Call(get_msg),
        LocalSet(msg),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Crypto(InvalidKey)),
        LocalGet(msg),
        c,
    );
    c.extend([End, LocalGet(err), Throw(exceptions::TAG), End]);

    // Unseal using getObject(Cipher); translate IllegalBlockSizeException | BadPaddingException -> InvalidKeyException.
    c.push(Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(c);
    c.extend([
        LocalGet(0),
        LocalGet(cipher),
        Call(virtual_call(
            SEALED_API,
            "getObject",
            "(Ljavax/crypto/Cipher;)Ljava/lang/Object;",
            l,
        )?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(IllegalBlockSize)),
        )),
        LocalGet(err),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Crypto(BadPadding)))),
        I32Or,
        If(E),
        LocalGet(err),
        Call(get_msg),
        LocalSet(msg),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Crypto(InvalidKey)),
        LocalGet(msg),
        c,
    );
    c.extend([End, LocalGet(err), Throw(exceptions::TAG), End]);
    Ok(vec![PAYLOAD; 4])
}
