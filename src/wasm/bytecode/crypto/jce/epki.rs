//! javax.crypto.EncryptedPrivateKeyInfo (RFC 5208 / PKCS#8 + Java 25 helpers).
use super::*;

const NULL: W<'static> = RefNull(NULL_REF);
const CIPHER_API: Builtin = Builtin::Crypto(Cipher);
const PARAMS_API: Builtin = Builtin::Crypto(AlgorithmParameters);
const EPKI_API: Builtin = Builtin::Crypto(EncryptedPrivateKeyInfo);
const SKF_API: Builtin = Builtin::Crypto(SecretKeyFactory);
const KF_API: Builtin = Builtin::Crypto(AsymmetricKeyFactory);
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);

// Struct slots of EncryptedPrivateKeyInfo:
// 0: algName (String)
// 1: algParams (AlgorithmParameters, nullable)
// 2: encryptedData (byte[])
// 3: encoded (byte[], cached DER, nullable)
// 4: algOid (byte[], raw DER OID content bytes)
// 5: rawParams (byte[], raw DER bytes of AlgorithmIdentifier parameters, nullable)
const ALG_NAME: u32 = 0;
const ALG_PARAMS: u32 = 1;
const ENC_DATA: u32 = 2;
const ENCODED: u32 = 3;
const ALG_OID: u32 = 4;
const RAW_PARAMS: u32 = 5;

const OIDS: &[(&str, &[u8], Option<&str>)] = &[
    ("PBEWithMD5AndDES", &[42, 134, 72, 134, 247, 13, 1, 5, 3], None),
    ("PBEWithMD5AndTripleDES", &[42, 134, 72, 134, 247, 13, 1, 5, 6], None),
    ("PBEWithSHA1AndDESede", &[42, 134, 72, 134, 247, 13, 1, 12, 1, 3], None),
    ("PBEWithSHA1AndRC2_40", &[42, 134, 72, 134, 247, 13, 1, 12, 1, 6], None),
    ("PBEWithSHA1AndRC2_128", &[42, 134, 72, 134, 247, 13, 1, 12, 1, 5], None),
    ("PBEWithSHA1AndRC4_40", &[42, 134, 72, 134, 247, 13, 1, 12, 1, 2], None),
    ("PBEWithSHA1AndRC4_128", &[42, 134, 72, 134, 247, 13, 1, 12, 1, 1], None),
    ("PBES2", &[42, 134, 72, 134, 247, 13, 1, 5, 13], None),
    ("AES", &[96, 134, 72, 1, 101, 3, 4, 1], Some("AES")),
    ("AES_128/ECB/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 1], None),
    ("AES_128/CBC/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 2], Some("AES")),
    ("AES_128/GCM/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 6], Some("GCM")),
    ("AES_192/ECB/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 21], None),
    ("AES_192/CBC/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 22], Some("AES")),
    ("AES_192/GCM/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 26], Some("GCM")),
    ("AES_256/ECB/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 41], None),
    ("AES_256/CBC/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 42], Some("AES")),
    ("AES_256/GCM/NoPadding", &[96, 134, 72, 1, 101, 3, 4, 1, 46], Some("GCM")),
    ("DES", &[43, 14, 3, 2, 7], None),
    ("DESede", &[42, 134, 72, 134, 247, 13, 3, 7], None),
    ("RC2", &[42, 134, 72, 134, 247, 13, 3, 2], None),
    ("ARCFOUR", &[42, 134, 72, 134, 247, 13, 3, 4], None),
];

const PBES2_OID: &[u8] = &[42, 134, 72, 134, 247, 13, 1, 5, 13];
const PBES2_ALIASES: &[&str] = &[
    "PBEWithHmacSHA1AndAES_128",
    "PBEWithHmacSHA224AndAES_128",
    "PBEWithHmacSHA256AndAES_128",
    "PBEWithHmacSHA384AndAES_128",
    "PBEWithHmacSHA512AndAES_128",
    "PBEWithHmacSHA1AndAES_256",
    "PBEWithHmacSHA224AndAES_256",
    "PBEWithHmacSHA256AndAES_256",
    "PBEWithHmacSHA384AndAES_256",
    "PBEWithHmacSHA512AndAES_256",
];

const PRIVATE_KEY_OIDS: &[(&str, &[u8])] = &[
    ("RSA", &[42, 134, 72, 134, 247, 13, 1, 1, 1]),
    ("RSASSA-PSS", &[42, 134, 72, 134, 247, 13, 1, 1, 10]),
    ("EC", &[42, 134, 72, 206, 61, 2, 1]),
    ("DSA", &[42, 134, 72, 206, 56, 4, 1]),
    ("DH", &[42, 134, 72, 134, 247, 13, 1, 3, 1]),
    ("X25519", &[43, 101, 110]),
    ("X448", &[43, 101, 111]),
    ("Ed25519", &[43, 101, 112]),
    ("Ed448", &[43, 101, 113]),
];

const EPKI_ENCRYPT_PW: &str = "(Ljava/security/PrivateKey;[CLjava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/Provider;)Ljavax/crypto/EncryptedPrivateKeyInfo;";
const EPKI_ENCRYPT_KEY: &str = "(Ljava/security/PrivateKey;Ljava/security/Key;Ljava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/Provider;Ljava/security/SecureRandom;)Ljavax/crypto/EncryptedPrivateKeyInfo;";

#[derive(Clone, Copy)]
pub(in super::super) enum EpkiOp {
    InitDer,
    InitName,
    InitParams,
    AlgName,
    AlgParams,
    EncryptedData,
    Encoded,
    KeySpecCipher,
    KeySpecKey(u8),
    EncryptPasswordDefault,
    EncryptPassword,
    EncryptKey,
    GetKeyPassword,
    GetKey,
}

impl EpkiOp {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (EncryptedPrivateKeyInfo, "<init>", "([B)V") => Self::InitDer,
        (EncryptedPrivateKeyInfo, "<init>", "(Ljava/lang/String;[B)V") => Self::InitName,
        (EncryptedPrivateKeyInfo, "<init>", "(Ljava/security/AlgorithmParameters;[B)V") => Self::InitParams,
        (EncryptedPrivateKeyInfo, "getAlgName", STRING) => Self::AlgName,
        (EncryptedPrivateKeyInfo, "getAlgParameters", "()Ljava/security/AlgorithmParameters;") => Self::AlgParams,
        (EncryptedPrivateKeyInfo, "getEncryptedData", "()[B") => Self::EncryptedData,
        (EncryptedPrivateKeyInfo, "getEncoded", "()[B") => Self::Encoded,
        (EncryptedPrivateKeyInfo, "getKeySpec", "(Ljavax/crypto/Cipher;)Ljava/security/spec/PKCS8EncodedKeySpec;") => Self::KeySpecCipher,
        (EncryptedPrivateKeyInfo, "getKeySpec", "(Ljava/security/Key;)Ljava/security/spec/PKCS8EncodedKeySpec;") => Self::KeySpecKey(0),
        (EncryptedPrivateKeyInfo, "getKeySpec", "(Ljava/security/Key;Ljava/lang/String;)Ljava/security/spec/PKCS8EncodedKeySpec;") => Self::KeySpecKey(1),
        (EncryptedPrivateKeyInfo, "getKeySpec", "(Ljava/security/Key;Ljava/security/Provider;)Ljava/security/spec/PKCS8EncodedKeySpec;") => Self::KeySpecKey(2),
        (EncryptedPrivateKeyInfo, "encryptKey", "(Ljava/security/PrivateKey;[C)Ljavax/crypto/EncryptedPrivateKeyInfo;") => Self::EncryptPasswordDefault,
        (EncryptedPrivateKeyInfo, "encryptKey", EPKI_ENCRYPT_PW) => Self::EncryptPassword,
        (EncryptedPrivateKeyInfo, "encryptKey", EPKI_ENCRYPT_KEY) => Self::EncryptKey,
        (EncryptedPrivateKeyInfo, "getKey", "([C)Ljava/security/PrivateKey;") => Self::GetKeyPassword,
        (EncryptedPrivateKeyInfo, "getKey", "(Ljava/security/Key;Ljava/security/Provider;)Ljava/security/PrivateKey;") => Self::GetKey,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::EncryptPasswordDefault | Self::EncryptPassword | Self::EncryptKey => {
                PUBLIC | STATIC
            }
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::EncryptPasswordDefault
            | Self::EncryptPassword
            | Self::EncryptKey
            | Self::GetKeyPassword
            | Self::GetKey => 25,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::InitDer => init_der(id, l, c),
            Self::InitName => init_name(id, l, c),
            Self::InitParams => init_params(id, l, c),
            Self::AlgName => {
                field(id, ALG_NAME, 0, c);
                Ok(vec![])
            }
            Self::AlgParams => {
                field(id, ALG_PARAMS, 0, c);
                Ok(vec![])
            }
            Self::EncryptedData => {
                field(id, ENC_DATA, 0, c);
                c.push(LocalSet(1));
                clone_array(l.classes.load("[B")?, 1, 2, 3, false, c);
                c.push(LocalGet(2));
                Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
            }
            Self::Encoded => get_encoded(id, l, c),
            Self::KeySpecCipher => get_key_spec_cipher(id, l, c),
            Self::KeySpecKey(mode) => get_key_spec_key(mode, id, l, c),
            Self::EncryptPasswordDefault => encrypt_password_default(id, l, c),
            Self::EncryptPassword => encrypt_password(id, l, c),
            Self::EncryptKey => encrypt_key(id, l, c),
            Self::GetKeyPassword => get_key_password(id, l, c),
            Self::GetKey => get_key(id, l, c),
        }
    }
}

// Reads a strict DER TLV at `pos` within `[0..end)`, validating `expected_tag`.
// Sets `val_start`, `val_len`, and updates `pos = val_start + val_len`.
// Uses `tmp1` and `tmp2` (I32). Throws `error` on malformed DER.
fn emit_read_tlv<R: Read + Seek>(
    bytes: u32,
    arr: u32,
    pos: u32,
    end: u32,
    expected_tag: u8,
    val_start: u32,
    val_len: u32,
    tmp1: u32,
    tmp2: u32,
    error: Builtin,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    c.extend([LocalGet(pos), LocalGet(end), I32GeU]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(arr),
        cast(bytes),
        LocalGet(pos),
        ArrayGetU(bytes),
        I32Const(i32::from(expected_tag)),
        I32Ne,
    ]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(pos),
        I32Const(1),
        I32Add,
        LocalTee(pos),
        LocalGet(end),
        I32GeU,
    ]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(arr),
        cast(bytes),
        LocalGet(pos),
        ArrayGetU(bytes),
        LocalSet(tmp1),
        LocalGet(pos),
        I32Const(1),
        I32Add,
        LocalSet(pos),
        LocalGet(tmp1),
        I32Const(0x80),
        I32LtU,
        If(E),
        LocalGet(tmp1),
        LocalSet(val_len),
        Else,
        LocalGet(tmp1),
        I32Const(0x7f),
        I32And,
        LocalTee(tmp2),
        I32Eqz,
        LocalGet(tmp2),
        I32Const(4),
        I32GtU,
        I32Or,
        LocalGet(end),
        LocalGet(pos),
        I32Sub,
        LocalGet(tmp2),
        I32LtU,
        I32Or,
    ]);
    fail_if(error, l, c);
    // Reject leading zero length byte in long form.
    c.extend([
        LocalGet(arr),
        cast(bytes),
        LocalGet(pos),
        ArrayGetU(bytes),
        I32Eqz,
    ]);
    fail_if(error, l, c);
    c.extend([
        I32Const(0),
        LocalSet(val_len),
        Block(E),
        Loop(E),
        LocalGet(tmp2),
        I32Eqz,
        BrIf(1),
        LocalGet(val_len),
        I32Const(8),
        I32Shl,
        LocalGet(arr),
        cast(bytes),
        LocalGet(pos),
        ArrayGetU(bytes),
        I32Or,
        LocalSet(val_len),
        LocalGet(pos),
        I32Const(1),
        I32Add,
        LocalSet(pos),
        LocalGet(tmp2),
        I32Const(1),
        I32Sub,
        LocalSet(tmp2),
        Br(0),
        End,
        End,
        LocalGet(val_len),
        I32Const(0x80),
        I32LtS,
    ]);
    fail_if(error, l, c);
    c.extend([
        End,
        LocalGet(val_len),
        I32Const(0),
        I32LtS,
        LocalGet(end),
        LocalGet(pos),
        I32Sub,
        LocalGet(val_len),
        I32LtU,
        I32Or,
    ]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(pos),
        LocalSet(val_start),
        LocalGet(pos),
        LocalGet(val_len),
        I32Add,
        LocalSet(pos),
    ]);
}

// Slices `arr[start..start+len]` into `dst`.
fn emit_slice(bytes: u32, arr: u32, start: u32, len: u32, dst: u32, c: &mut Code) {
    c.extend([
        LocalGet(len),
        ArrayNewDefault(bytes),
        LocalTee(dst),
        cast(bytes),
        I32Const(0),
        LocalGet(arr),
        cast(bytes),
        LocalGet(start),
        LocalGet(len),
        copy(bytes),
    ]);
}

// Compares byte array in `arr` against constant `expected`. Leaves i32 (0/1) on stack.
fn emit_bytes_eq(bytes: u32, arr: u32, expected: &[u8], c: &mut Code) {
    array_length(arr, bytes, c);
    c.extend([
        I32Const(expected.len() as i32),
        I32Eq,
        If(BlockType::Result(ValType::I32)),
        I32Const(1),
    ]);
    for (i, &b) in expected.iter().enumerate() {
        c.extend([
            LocalGet(arr),
            cast(bytes),
            I32Const(i as i32),
            ArrayGetU(bytes),
            I32Const(i32::from(b)),
            I32Eq,
            I32And,
        ]);
    }
    c.extend([Else, I32Const(0), End]);
}

// Builds a constant byte array on the stack.
fn emit_const_bytes(bytes: u32, data: &[u8], c: &mut Code) {
    for &b in data {
        c.push(I32Const(i32::from(b)));
    }
    c.push(ArrayNewFixed {
        array_type_index: bytes,
        array_size: data.len() as u32,
    });
}

// Wraps `content` byte array in a DER TLV with `tag`, placing result in `out`.
// Uses `len` and `hdr` (I32).
fn emit_write_tlv(
    bytes: u32,
    tag: u8,
    content: u32,
    out: u32,
    len: u32,
    hdr: u32,
    c: &mut Code,
) {
    array_length(content, bytes, c);
    c.extend([
        LocalTee(len),
        I32Const(0x80),
        I32LtU,
        If(E),
        I32Const(2),
        LocalSet(hdr),
        Else,
        LocalGet(len),
        I32Const(0x100),
        I32LtU,
        If(E),
        I32Const(3),
        LocalSet(hdr),
        Else,
        LocalGet(len),
        I32Const(0x10000),
        I32LtU,
        If(E),
        I32Const(4),
        LocalSet(hdr),
        Else,
        I32Const(5),
        LocalSet(hdr),
        End,
        End,
        End,
        LocalGet(hdr),
        LocalGet(len),
        I32Add,
        ArrayNewDefault(bytes),
        LocalTee(out),
        cast(bytes),
        I32Const(0),
        I32Const(i32::from(tag)),
        ArraySet(bytes),
        LocalGet(hdr),
        I32Const(2),
        I32Eq,
        If(E),
        LocalGet(out),
        cast(bytes),
        I32Const(1),
        LocalGet(len),
        ArraySet(bytes),
        Else,
        LocalGet(out),
        cast(bytes),
        I32Const(1),
        I32Const(0x80),
        LocalGet(hdr),
        I32Const(2),
        I32Sub,
        I32Or,
        ArraySet(bytes),
        LocalGet(hdr),
        I32Const(3),
        I32Eq,
        If(E),
        LocalGet(out),
        cast(bytes),
        I32Const(2),
        LocalGet(len),
        ArraySet(bytes),
        Else,
        LocalGet(hdr),
        I32Const(4),
        I32Eq,
        If(E),
        LocalGet(out),
        cast(bytes),
        I32Const(2),
        LocalGet(len),
        I32Const(8),
        I32ShrU,
        ArraySet(bytes),
        LocalGet(out),
        cast(bytes),
        I32Const(3),
        LocalGet(len),
        ArraySet(bytes),
        Else,
        LocalGet(out),
        cast(bytes),
        I32Const(2),
        LocalGet(len),
        I32Const(16),
        I32ShrU,
        ArraySet(bytes),
        LocalGet(out),
        cast(bytes),
        I32Const(3),
        LocalGet(len),
        I32Const(8),
        I32ShrU,
        ArraySet(bytes),
        LocalGet(out),
        cast(bytes),
        I32Const(4),
        LocalGet(len),
        ArraySet(bytes),
        End,
        End,
        End,
        LocalGet(out),
        cast(bytes),
        LocalGet(hdr),
        LocalGet(content),
        cast(bytes),
        I32Const(0),
        LocalGet(len),
        copy(bytes),
    ]);
}

// Concatenates byte arrays `a` and `b` into `out`, using `len` (I32).
fn emit_concat_bytes(bytes: u32, a: u32, b: u32, out: u32, len: u32, c: &mut Code) {
    array_length(a, bytes, c);
    c.push(LocalTee(len));
    array_length(b, bytes, c);
    c.extend([
        I32Add,
        ArrayNewDefault(bytes),
        LocalTee(out),
        cast(bytes),
        I32Const(0),
        LocalGet(a),
        cast(bytes),
        I32Const(0),
        LocalGet(len),
        copy(bytes),
        LocalGet(out),
        cast(bytes),
        LocalGet(len),
        LocalGet(b),
        cast(bytes),
        I32Const(0),
    ]);
    array_length(b, bytes, c);
    c.push(copy(bytes));
}

// Formats a DER OID content byte array into dotted decimal string (e.g. "1.2.840...").
fn emit_format_oid<R: Read + Seek>(
    id: u32,
    bytes: u32,
    oid: u32,
    out_str: u32,
    idx: u32,
    val: u32,
    byte_v: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let sb = Builtin::StringBuilder;
    let (sb_ty, sb_init) = constructor(id, sb, "()V", l)?;
    let append_i = virtual_call(sb, "append", "(I)Ljava/lang/StringBuilder;", l)?;
    let append_c = virtual_call(sb, "append", "(C)Ljava/lang/StringBuilder;", l)?;
    let to_str = virtual_call(sb, "toString", STRING, l)?;
    c.extend([
        StructNewDefault(sb_ty),
        LocalTee(out_str),
        Call(sb_init),
        I32Const(0),
        LocalSet(idx),
        Block(E),
        Loop(E),
        I32Const(0),
        LocalSet(val),
        // The first two arcs share one base-128 subidentifier, which may
        // itself occupy several octets. Reject non-minimal encodings.
        LocalGet(oid),
        cast(bytes),
        LocalGet(idx),
        ArrayGetU(bytes),
        I32Const(0x80),
        I32Eq,
    ]);
    fail_if(Builtin::IOException, l, c);
    c.extend([Loop(E), LocalGet(idx)]);
    array_length(oid, bytes, c);
    c.extend([
        I32GeU,
        LocalGet(val),
        I32Const(i32::MAX >> 7),
        I32GtU,
        I32Or,
    ]);
    fail_if(Builtin::IOException, l, c);
    c.extend([
        LocalGet(val),
        I32Const(7),
        I32Shl,
        LocalGet(oid),
        cast(bytes),
        LocalGet(idx),
        ArrayGetU(bytes),
        LocalTee(byte_v),
        I32Const(127),
        I32And,
        I32Or,
        LocalSet(val),
        LocalGet(idx),
        I32Const(1),
        I32Add,
        LocalSet(idx),
        LocalGet(byte_v),
        I32Const(128),
        I32And,
        BrIf(0),
        End,
        LocalGet(out_str),
        Call(virtual_call(sb, "length", "()I", l)?),
        I32Eqz,
        If(E),
        LocalGet(out_str),
        LocalGet(val),
        I32Const(80),
        I32GeU,
        If(BlockType::Result(ValType::I32)),
        I32Const(2),
        Else,
        LocalGet(val),
        I32Const(40),
        I32DivU,
        End,
        LocalTee(byte_v),
        Call(append_i),
        Drop,
        LocalGet(val),
        LocalGet(byte_v),
        I32Const(40),
        I32Mul,
        I32Sub,
        LocalSet(val),
        End,
        LocalGet(out_str),
        I32Const(b'.' as i32),
        Call(append_c),
        LocalGet(val),
        Call(append_i),
        Drop,
        LocalGet(idx),
    ]);
    array_length(oid, bytes, c);
    c.extend([
        I32LtU,
        BrIf(0),
        End,
        End,
        LocalGet(out_str),
        Call(to_str),
        LocalSet(out_str),
    ]);
    Ok(())
}

fn init_der<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=encoded
    let bytes = l.classes.load("[B")?;
    let io_err = Builtin::IOException;
    // Locals:
    // 2: cloned (PAYLOAD), 3: oid (PAYLOAD), 4: tmp_arr/str (PAYLOAD), 5: params_obj (PAYLOAD)
    // 6: pos (I32), 7: end (I32), 8: vstart (I32), 9: vlen (I32),
    // 10: outer_end (I32), 11: alg_end (I32), 12: tmp1 (I32), 13: tmp2 (I32)
    let (cloned, oid, tmp_ref, params_obj) = (2, 3, 4, 5);
    let (pos, end, vstart, vlen, outer_end, alg_end, tmp1, tmp2) = (6, 7, 8, 9, 10, 11, 12, 13);

    nonnull(1, l, c);
    clone_array(bytes, 1, cloned, end, false, c);
    set_field(id, ENCODED, [LocalGet(cloned)], c);

    // Outer SEQUENCE covering entire array.
    c.extend([I32Const(0), LocalSet(pos)]);
    emit_read_tlv(bytes, cloned, pos, end, 0x30, vstart, vlen, tmp1, tmp2, io_err, l, c);
    c.extend([LocalGet(pos), LocalGet(end), I32Ne]);
    fail_if(io_err, l, c);
    c.extend([
        LocalGet(vstart),
        LocalSet(pos),
        LocalGet(vstart),
        LocalGet(vlen),
        I32Add,
        LocalSet(outer_end),
    ]);

    // Element 1: AlgorithmIdentifier SEQUENCE.
    emit_read_tlv(bytes, cloned, pos, outer_end, 0x30, vstart, vlen, tmp1, tmp2, io_err, l, c);
    c.extend([
        LocalGet(pos),
        LocalSet(alg_end),
        LocalGet(vstart),
        LocalSet(pos),
    ]);

    // OID inside AlgorithmIdentifier.
    emit_read_tlv(bytes, cloned, pos, alg_end, 0x06, vstart, vlen, tmp1, tmp2, io_err, l, c);
    c.extend([LocalGet(vlen), I32Eqz]);
    fail_if(io_err, l, c);
    emit_slice(bytes, cloned, vstart, vlen, oid, c);
    set_field(id, ALG_OID, [LocalGet(oid)], c);

    // Optional parameters inside AlgorithmIdentifier.
    c.extend([
        LocalGet(alg_end),
        LocalGet(pos),
        I32Sub,
        LocalTee(vlen),
        I32Const(0),
        I32GtS,
        If(E),
    ]);
    emit_slice(bytes, cloned, pos, vlen, tmp_ref, c);
    set_field(id, RAW_PARAMS, [LocalGet(tmp_ref)], c);
    c.push(End);

    // Element 2: encryptedData OCTET STRING ending at outer_end.
    c.extend([LocalGet(alg_end), LocalSet(pos)]);
    emit_read_tlv(bytes, cloned, pos, outer_end, 0x04, vstart, vlen, tmp1, tmp2, io_err, l, c);
    c.extend([LocalGet(pos), LocalGet(outer_end), I32Ne]);
    fail_if(io_err, l, c);
    emit_slice(bytes, cloned, vstart, vlen, tmp_ref, c);
    set_field(id, ENC_DATA, [LocalGet(tmp_ref)], c);

    // Map OID bytes -> canonical algName (and optionally decode AlgorithmParameters).
    c.extend([NULL, LocalSet(tmp_ref), NULL, LocalSet(params_obj)]);
    for &(name, raw_oid, param_alg) in OIDS {
        c.extend([LocalGet(tmp_ref), RefIsNull, If(E)]);
        emit_bytes_eq(bytes, oid, raw_oid, c);
        c.push(If(E));
        c.extend([literal(name, l), LocalSet(tmp_ref)]);
        if let Some(pa) = param_alg {
            c.extend([literal(pa, l), LocalSet(params_obj)]);
        }
        c.extend([End, End]);
    }
    c.extend([LocalGet(tmp_ref), RefIsNull, If(E)]);
    emit_format_oid(id, bytes, oid, tmp_ref, pos, tmp1, tmp2, l, c)?;
    c.push(End);
    set_field(id, ALG_NAME, [LocalGet(tmp_ref)], c);

    // Decode AlgorithmParameters if rawParams present (and not ASN.1 NULL 05 00) and param alg known.
    field(id, RAW_PARAMS, 0, c);
    c.extend([
        LocalTee(tmp_ref),
        RefIsNull,
        I32Eqz,
        LocalGet(params_obj),
        RefIsNull,
        I32Eqz,
        I32And,
        If(E),
    ]);
    emit_bytes_eq(bytes, tmp_ref, &[0x05, 0x00], c);
    c.extend([
        I32Eqz,
        If(E),
        Block(E),
    ]);
    exceptions::open_catch(c);
    c.extend([
        LocalGet(params_obj),
        Call(static_call(
            id,
            PARAMS_API,
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/AlgorithmParameters;",
            l,
        )?),
        LocalTee(params_obj),
        LocalGet(tmp_ref),
        Call(virtual_call(PARAMS_API, "init", "([B)V", l)?),
    ]);
    set_field(id, ALG_PARAMS, [LocalGet(params_obj)], c);
    c.push(Br(2));
    exceptions::close_catch(c);
    c.extend([Drop, End, End, End]);

    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

// Resolves algorithm name in local `name_local` to `(canonical_name -> out_name, oid_bytes -> out_oid)`.
// Throws NoSuchAlgorithmException if unrecognized.
fn emit_resolve_alg<R: Read + Seek>(
    id: u32,
    bytes: u32,
    name_local: u32,
    out_name: u32,
    out_oid: u32,
    tmp_ref: u32,
    i1: u32,
    i2: u32,
    i3: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let eq_ic = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    c.extend([NULL, LocalSet(out_oid), NULL, LocalSet(out_name)]);
    for &(name, raw_oid, _) in OIDS {
        let dotted = format_oid_rust(raw_oid);
        c.extend([
            LocalGet(out_oid),
            RefIsNull,
            If(E),
            LocalGet(name_local),
            literal(name, l),
            Call(eq_ic),
            LocalGet(name_local),
            literal(&dotted, l),
            Call(eq_ic),
            I32Or,
            If(E),
            literal(name, l),
            LocalSet(out_name),
        ]);
        emit_const_bytes(bytes, raw_oid, c);
        c.extend([LocalSet(out_oid), End, End]);
    }
    for &alias in PBES2_ALIASES {
        c.extend([
            LocalGet(out_oid),
            RefIsNull,
            If(E),
            LocalGet(name_local),
            literal(alias, l),
            Call(eq_ic),
            If(E),
            literal(alias, l),
            LocalSet(out_name),
        ]);
        emit_const_bytes(bytes, PBES2_OID, c);
        c.extend([LocalSet(out_oid), End, End]);
    }
    // Also support arbitrary dotted numeric OIDs like "1.2.3.4" (simple base-128 arcs).
    c.extend([LocalGet(out_oid), RefIsNull, If(E)]);
    emit_parse_dotted_oid(id, bytes, name_local, out_oid, tmp_ref, i1, i2, i3, l, c)?;
    c.extend([
        LocalGet(out_oid),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(name_local),
        LocalSet(out_name),
        End,
        End,
        LocalGet(out_oid),
        RefIsNull,
    ]);
    fail_if(Builtin::Crypto(NoAlgorithm), l, c);
    Ok(())
}

fn format_oid_rust(raw: &[u8]) -> String {
    let mut s = String::new();
    let first = raw[0];
    if first < 40 {
        s.push_str(&format!("0.{first}"));
    } else if first < 80 {
        s.push_str(&format!("1.{}", first - 40));
    } else {
        s.push_str(&format!("2.{}", first - 80));
    }
    let mut val: u64 = 0;
    for &b in &raw[1..] {
        val = (val << 7) | u64::from(b & 0x7f);
        if b & 0x80 == 0 {
            s.push_str(&format!(".{val}"));
            val = 0;
        }
    }
    s
}

// Parses a dotted numeric OID string (e.g. "1.2.840.113549.1.5.13") into DER OID bytes in `out_oid`,
// or leaves `out_oid = null` if invalid.
fn emit_parse_dotted_oid<R: Read + Seek>(
    id: u32,
    bytes: u32,
    name_local: u32,
    out_oid: u32,
    baos: u32,
    idx: u32,
    arc: u32,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    let baos_cls = Builtin::Document(crate::wasm::bytecode::documents::Class::ByteArrayOutput);
    let (baos_ty, baos_init) = constructor(id, baos_cls, "()V", l)?;
    let write_b = virtual_call(baos_cls, "write", "(I)V", l)?;
    let to_arr = virtual_call(baos_cls, "toByteArray", "()[B", l)?;
    // Use `out_oid` temporarily to hold char[] of name_local, then replace with byte[].
    c.push(Block(E));
    field(l.runtime_string(), 0, name_local, c);
    c.extend([
        LocalTee(out_oid),
        cast(chars),
        ArrayLen,
        I32Const(3),
        I32LtS,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(1),
        End,
        StructNewDefault(baos_ty),
        LocalTee(baos),
        Call(baos_init),
        I32Const(0),
        LocalSet(idx),
        I32Const(0),
        LocalSet(count),
    ]);
    // Parse arcs separated by '.'
    // arc holds current arc value; use a simple loop.
    // Note: first two arcs combine into 40*arc0 + arc1.
    // Reuse a dedicated block to abort cleanly on any non-digit / bad format.
    c.extend([
        Block(E),
        Loop(E),
        // Must start each arc with a digit.
        LocalGet(idx),
        LocalGet(out_oid),
        cast(chars),
        ArrayLen,
        I32GeU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(3),
        End,
        LocalGet(out_oid),
        cast(chars),
        LocalGet(idx),
        ArrayGetU(chars),
        I32Const(b'0' as i32),
        I32Sub,
        LocalTee(arc),
        I32Const(9),
        I32GtU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(3),
        End,
        LocalGet(idx),
        I32Const(1),
        I32Add,
        LocalSet(idx),
        // Consume remaining digits of this arc.
        Block(E),
        Loop(E),
        LocalGet(idx),
        LocalGet(out_oid),
        cast(chars),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(out_oid),
        cast(chars),
        LocalGet(idx),
        ArrayGetU(chars),
        I32Const(b'.' as i32),
        I32Eq,
        BrIf(1),
        LocalGet(out_oid),
        cast(chars),
        LocalGet(idx),
        ArrayGetU(chars),
        I32Const(b'0' as i32),
        I32Sub,
        I32Const(9),
        I32GtU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(5),
        End,
        // Bound every decimal step before narrowing to the guest i32.
        LocalGet(arc),
        I32Const(i32::MAX / 10),
        I32GtU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(5),
        End,
        LocalGet(arc),
        I32Const(10),
        I32Mul,
        LocalGet(out_oid),
        cast(chars),
        LocalGet(idx),
        ArrayGetU(chars),
        I32Const(b'0' as i32),
        I32Sub,
        I32Add,
        LocalTee(arc),
        I32Const(i32::MAX),
        I32GtU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(5),
        End,
        LocalGet(idx),
        I32Const(1),
        I32Add,
        LocalSet(idx),
        Br(0),
        End,
        End,
        // Emit arc.
        LocalGet(count),
        I32Eqz,
        If(E),
        // count is zero at the start, 100 + 40 * first arc while
        // waiting for the second arc, and 2 for all later arcs.
        LocalGet(arc),
        I32Const(2),
        I32GtU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(4),
        End,
        LocalGet(arc),
        I32Const(40),
        I32Mul,
        I32Const(100),
        I32Add,
        LocalSet(count),
        Else,
        LocalGet(count),
        I32Const(100),
        I32GeU,
        If(E),
        // Only the 2.x subtree allows a second arc above 39.
        LocalGet(arc),
        LocalGet(count),
        I32Const(180),
        I32Eq,
        If(BlockType::Result(ValType::I32)),
        I32Const(i32::MAX - 80),
        Else,
        I32Const(39),
        End,
        I32GtU,
        If(E),
        NULL,
        LocalSet(out_oid),
        Br(5),
        End,
        LocalGet(count),
        I32Const(100),
        I32Sub,
        LocalGet(arc),
        I32Add,
        LocalSet(arc),
        I32Const(2),
        LocalSet(count),
        End,
    ]);
    for shift in [28, 21, 14, 7] {
        c.extend([
            LocalGet(arc),
            I32Const(1 << shift),
            I32GeU,
            If(E),
            LocalGet(baos),
            LocalGet(arc),
            I32Const(shift),
            I32ShrU,
            I32Const(0x7f),
            I32And,
            I32Const(0x80),
            I32Or,
            Call(write_b),
            End,
        ]);
    }
    c.extend([
        LocalGet(baos),
        LocalGet(arc),
        I32Const(0x7f),
        I32And,
        Call(write_b),
        End,
        // If at end of string, break.
        LocalGet(idx),
        LocalGet(out_oid),
        cast(chars),
        ArrayLen,
        I32GeU,
        BrIf(1),
        // Skip '.'
        LocalGet(idx),
        I32Const(1),
        I32Add,
        LocalSet(idx),
        Br(0),
        End,
        End,
        // Must have at least 2 arcs (count == 2).
        LocalGet(count),
        I32Const(2),
        I32Ne,
        If(E),
        NULL,
        LocalSet(out_oid),
        Else,
        LocalGet(baos),
        Call(to_arr),
        LocalSet(out_oid),
        End,
        End,
    ]);
    let _ = bytes;
    Ok(())
}

fn init_name<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=algName, 2=encryptedData
    let bytes = l.classes.load("[B")?;
    nonnull(1, l, c);
    nonnull(2, l, c);
    array_length(2, bytes, c);
    c.push(I32Eqz);
    fail_if(Builtin::IllegalArgumentException, l, c);
    // locals: 3=out_name, 4=out_oid, 5=tmp, 6=i1, 7=i2, 8=i3
    emit_resolve_alg(id, bytes, 1, 3, 4, 5, 6, 7, 8, l, c)?;
    set_field(id, ALG_NAME, [LocalGet(3)], c);
    set_field(id, ALG_OID, [LocalGet(4)], c);
    clone_array(bytes, 2, 5, 6, false, c);
    set_field(id, ENC_DATA, [LocalGet(5)], c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32])
}

fn init_params<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=algParams, 2=encryptedData
    let bytes = l.classes.load("[B")?;
    nonnull(1, l, c);
    nonnull(2, l, c);
    array_length(2, bytes, c);
    c.push(I32Eqz);
    fail_if(Builtin::IllegalArgumentException, l, c);
    // locals: 3=name, 4=out_name, 5=out_oid, 6=tmp, 7=i1, 8=i2, 9=i3
    c.extend([
        LocalGet(1),
        Call(virtual_call(PARAMS_API, "getAlgorithm", STRING, l)?),
        LocalSet(3),
    ]);
    nonnull_with(3, Builtin::Crypto(NoAlgorithm), l, c);
    emit_resolve_alg(id, bytes, 3, 4, 5, 6, 7, 8, 9, l, c)?;
    set_field(id, ALG_NAME, [LocalGet(4)], c);
    set_field(id, ALG_PARAMS, [LocalGet(1)], c);
    set_field(id, ALG_OID, [LocalGet(5)], c);
    clone_array(bytes, 2, 6, 7, false, c);
    set_field(id, ENC_DATA, [LocalGet(6)], c);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn get_encoded<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    // locals: 1=a, 2=b, 3=c_ref, 4=d_ref, 5=len, 6=hdr
    let (a, b, c_ref, d_ref, len, hdr) = (1, 2, 3, 4, 5, 6);
    field(id, ENCODED, 0, c);
    c.extend([LocalTee(a), RefIsNull, If(E)]);
    // Encode OID TLV.
    field(id, ALG_OID, 0, c);
    c.push(LocalSet(b));
    emit_write_tlv(bytes, 0x06, b, a, len, hdr, c);
    // Append optional parameters DER (from algParams.getEncoded() or rawParams).
    field(id, ALG_PARAMS, 0, c);
    c.extend([LocalTee(c_ref), RefIsNull, I32Eqz, If(E)]);
    c.extend([
        LocalGet(c_ref),
        Call(virtual_call(PARAMS_API, "getEncoded", "()[B", l)?),
        LocalSet(b),
        Else,
    ]);
    field(id, RAW_PARAMS, 0, c);
    c.extend([LocalSet(b), End]);
    c.extend([LocalGet(b), RefIsNull, I32Eqz, If(E)]);
    emit_concat_bytes(bytes, a, b, c_ref, len, c);
    c.extend([LocalGet(c_ref), LocalSet(a), End]);
    // Wrap AlgorithmIdentifier SEQUENCE.
    emit_write_tlv(bytes, 0x30, a, b, len, hdr, c);
    // Wrap encryptedData OCTET STRING.
    field(id, ENC_DATA, 0, c);
    c.push(LocalSet(c_ref));
    emit_write_tlv(bytes, 0x04, c_ref, d_ref, len, hdr, c);
    // Concatenate AlgorithmIdentifier + encryptedData and wrap outer SEQUENCE.
    emit_concat_bytes(bytes, b, d_ref, c_ref, len, c);
    emit_write_tlv(bytes, 0x30, c_ref, a, len, hdr, c);
    set_field(id, ENCODED, [LocalGet(a)], c);
    c.push(End);
    clone_array(bytes, a, b, len, false, c);
    c.push(LocalGet(b));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

// Validates minimal PKCS#8 PrivateKeyInfo DER: SEQUENCE { INTEGER, SEQUENCE { OID, ... }, OCTET STRING, ... }
// Throws `error` if invalid. Leaves OID bytes in `oid_out` if `oid_out` is Some.
fn emit_check_pkcs8<R: Read + Seek>(
    bytes: u32,
    arr: u32,
    oid_out: Option<u32>,
    [pos, end, vstart, vlen, inner_end, tmp1, tmp2]: [u32; 7],
    error: Builtin,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    nonnull_with(arr, error, l, c);
    array_length(arr, bytes, c);
    c.extend([LocalSet(end), I32Const(0), LocalSet(pos)]);
    // Outer SEQUENCE
    emit_read_tlv(bytes, arr, pos, end, 0x30, vstart, vlen, tmp1, tmp2, error, l, c);
    c.extend([LocalGet(pos), LocalGet(end), I32Ne]);
    fail_if(error, l, c);
    c.extend([
        LocalGet(vstart),
        LocalSet(pos),
        LocalGet(vstart),
        LocalGet(vlen),
        I32Add,
        LocalSet(end),
    ]);
    // version INTEGER
    emit_read_tlv(bytes, arr, pos, end, 0x02, vstart, vlen, tmp1, tmp2, error, l, c);
    // privateKeyAlgorithm SEQUENCE
    emit_read_tlv(bytes, arr, pos, end, 0x30, vstart, vlen, tmp1, tmp2, error, l, c);
    c.extend([
        LocalGet(pos),
        LocalSet(inner_end),
        LocalGet(vstart),
        LocalSet(pos),
    ]);
    // OID inside privateKeyAlgorithm
    emit_read_tlv(bytes, arr, pos, inner_end, 0x06, vstart, vlen, tmp1, tmp2, error, l, c);
    if let Some(oid_local) = oid_out {
        emit_slice(bytes, arr, vstart, vlen, oid_local, c);
    }
    // privateKey OCTET STRING
    c.extend([LocalGet(inner_end), LocalSet(pos)]);
    emit_read_tlv(bytes, arr, pos, end, 0x04, vstart, vlen, tmp1, tmp2, error, l, c);
}

fn get_key_spec_cipher<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=cipher
    let bytes = l.classes.load("[B")?;
    let (plain, err) = (2, 3);
    let i = [4, 5, 6, 7, 8, 9, 10];
    let spec_err = Builtin::Crypto(InvalidKeySpec);
    nonnull(1, l, c);
    c.push(Block(E));
    exceptions::open_catch(c);
    c.push(LocalGet(1));
    field(id, ENC_DATA, 0, c);
    c.extend([
        Call(virtual_call(CIPHER_API, "doFinal", "([B)[B", l)?),
        LocalSet(plain),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(SecurityException)),
        )),
        LocalGet(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::IllegalStateException),
        )),
        I32Or,
        If(E),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(spec_err),
        LocalGet(err),
        literal("Cannot retrieve the PKCS8EncodedKeySpec", l),
        true,
    ));
    c.extend([Throw(exceptions::TAG), End, LocalGet(err), Throw(exceptions::TAG), End]);
    emit_check_pkcs8(bytes, plain, None, i, spec_err, l, c);
    let (spec_ty, spec_init) = constructor(id, Builtin::Crypto(Pkcs8KeySpec), "([B)V", l)?;
    c.extend([
        StructNewDefault(spec_ty),
        LocalTee(err),
        LocalGet(plain),
        Call(spec_init),
        LocalGet(err),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn get_key_spec_key<R: Read + Seek>(
    mode: u8,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=decryptKey, [2=providerName/provider]
    let bytes = l.classes.load("[B")?;
    let base = if mode == 0 { 2 } else { 3 };
    let (prov, cipher, plain, err) = (base, base + 1, base + 2, base + 3);
    let i = [base + 4, base + 5, base + 6, base + 7, base + 8, base + 9, base + 10];
    let get_msg = virtual_call(Builtin::Throwable, "getMessage", STRING, l)?;

    nonnull(1, l, c);
    if mode == 1 {
        nonnull(2, l, c);
        c.extend([
            LocalGet(2),
            Call(static_call(
                id,
                SECURITY,
                "getProvider",
                "(Ljava/lang/String;)Ljava/security/Provider;",
                l,
            )?),
            LocalTee(prov),
            RefIsNull,
        ]);
        fail_if(Builtin::Crypto(NoProvider), l, c);
    } else if mode == 2 {
        nonnull(2, l, c);
        c.extend([LocalGet(2), LocalSet(prov)]);
    }

    // Obtain Cipher; translate NoSuchPaddingException -> NoSuchAlgorithmException.
    c.push(Block(E));
    exceptions::open_catch(c);
    field(id, ALG_NAME, 0, c);
    if mode == 0 {
        c.push(Call(static_call(
            id,
            CIPHER_API,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
            l,
        )?));
    } else {
        c.push(LocalGet(prov));
        c.push(Call(static_call(
            id,
            CIPHER_API,
            "getInstance",
            "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/Cipher;",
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
        LocalSet(plain),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Crypto(NoAlgorithm)),
        LocalGet(plain),
        c,
    );
    c.extend([End, LocalGet(err), Throw(exceptions::TAG), End]);

    // Init Cipher & decrypt; translate InvalidAlgorithmParameterException / IllegalBlockSize / BadPadding -> InvalidKeyException.
    c.push(Block(E));
    exceptions::open_catch(c);
    field(id, ALG_PARAMS, 0, c);
    c.extend([RefIsNull, If(E), LocalGet(cipher), I32Const(2), LocalGet(1)]);
    c.push(Call(virtual_call(
        CIPHER_API,
        "init",
        "(ILjava/security/Key;)V",
        l,
    )?));
    c.extend([Else, LocalGet(cipher), I32Const(2), LocalGet(1)]);
    field(id, ALG_PARAMS, 0, c);
    c.push(Call(virtual_call(
        CIPHER_API,
        "init",
        "(ILjava/security/Key;Ljava/security/AlgorithmParameters;)V",
        l,
    )?));
    c.extend([End, LocalGet(cipher)]);
    field(id, ENC_DATA, 0, c);
    c.extend([
        Call(virtual_call(CIPHER_API, "doFinal", "([B)[B", l)?),
        LocalSet(plain),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(InvalidParameters)),
        )),
        LocalGet(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(IllegalBlockSize)),
        )),
        I32Or,
        LocalGet(err),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Crypto(BadPadding)))),
        I32Or,
        If(E),
        LocalGet(err),
        Call(get_msg),
        LocalSet(plain),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::Crypto(InvalidKey)),
        LocalGet(plain),
        c,
    );
    c.extend([End, LocalGet(err), Throw(exceptions::TAG), End]);

    emit_check_pkcs8(bytes, plain, None, i, Builtin::Crypto(InvalidKey), l, c);
    let (spec_ty, spec_init) = constructor(id, Builtin::Crypto(Pkcs8KeySpec), "([B)V", l)?;
    c.extend([
        StructNewDefault(spec_ty),
        LocalTee(err),
        LocalGet(plain),
        Call(spec_init),
        LocalGet(err),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn encrypt_password_default<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // static params: 0=key, 1=password; local 2=alg
    c.extend([
        literal("jdk.epkcs8.defaultAlgorithm", l),
        Call(static_call(
            id,
            SECURITY,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        LocalTee(2),
        RefIsNull,
        If(E),
        literal("PBEWithHmacSHA256AndAES_128", l),
        LocalSet(2),
        End,
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        NULL,
        NULL,
        Call(static_call(id, EPKI_API, "encryptKey", EPKI_ENCRYPT_PW, l)?),
    ]);
    Ok(vec![PAYLOAD])
}

fn encrypt_password<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // static params: 0=key, 1=password, 2=algorithm, 3=params, 4=provider
    // locals: 5=alg, 6=skf/spec, 7=secret, 8=err
    let (alg, tmp, secret, err) = (5, 6, 7, 8);
    let (pbe_ty, pbe_init) = constructor(id, Builtin::Crypto(PbeKeySpec), "([C)V", l)?;
    nonnull(0, l, c);
    nonnull(1, l, c);
    c.extend([
        LocalGet(2),
        LocalTee(alg),
        RefIsNull,
        If(E),
        literal("PBEWithHmacSHA256AndAES_128", l),
        LocalSet(alg),
        End,
        Block(BlockType::Result(PAYLOAD)),
    ]);
    exceptions::open_catch(c);
    c.extend([
        LocalGet(4),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        LocalGet(alg),
        Call(static_call(
            id,
            SKF_API,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/crypto/SecretKeyFactory;",
            l,
        )?),
        Else,
        LocalGet(alg),
        LocalGet(4),
        Call(static_call(
            id,
            SKF_API,
            "getInstance",
            "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/SecretKeyFactory;",
            l,
        )?),
        End,
        LocalSet(tmp),
        StructNewDefault(pbe_ty),
        LocalTee(secret),
        LocalGet(1),
        Call(pbe_init),
        LocalGet(tmp),
        LocalGet(secret),
        Call(virtual_call(
            SKF_API,
            "generateSecret",
            "(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;",
            l,
        )?),
        LocalSet(tmp),
        LocalGet(secret),
        Call(virtual_call(Builtin::Crypto(PbeKeySpec), "clearPassword", "()V", l)?),
        LocalGet(0),
        LocalGet(tmp),
        LocalGet(alg),
        LocalGet(3),
        LocalGet(4),
        NULL,
        Call(static_call(id, EPKI_API, "encryptKey", EPKI_ENCRYPT_KEY, l)?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(SecurityException)),
        )),
        If(E),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        LocalGet(err),
        literal("Failed to encrypt private key", l),
        true,
    ));
    c.extend([Throw(exceptions::TAG), End, LocalGet(err), Throw(exceptions::TAG), End]);
    Ok(vec![PAYLOAD; 4])
}

fn encrypt_key<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // static params: 0=key, 1=encryptKey, 2=algorithm, 3=params, 4=provider, 5=random
    // locals: 6=alg, 7=cipher/keyBytes, 8=enc, 9=algParams, 10=epki, 11=err
    let (alg, tmp, enc, alg_params, epki, err) = (6, 7, 8, 9, 10, 11);
    let (epki_ty, epki_by_name) = constructor(id, EPKI_API, "(Ljava/lang/String;[B)V", l)?;
    nonnull(0, l, c);
    nonnull(1, l, c);
    c.extend([
        LocalGet(2),
        LocalTee(alg),
        RefIsNull,
        If(E),
        LocalGet(1),
        Call(virtual_call(Builtin::Crypto(Key), "getAlgorithm", STRING, l)?),
        LocalSet(alg),
        End,
    ]);
    nonnull(alg, l, c);
    c.push(Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(c);
    c.extend([
        LocalGet(0),
        Call(virtual_call(Builtin::Crypto(Key), "getEncoded", "()[B", l)?),
        LocalSet(enc),
    ]);
    nonnull_with(enc, Builtin::IllegalArgumentException, l, c);
    c.extend([
        LocalGet(4),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        LocalGet(alg),
        Call(static_call(
            id,
            CIPHER_API,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
            l,
        )?),
        Else,
        LocalGet(alg),
        LocalGet(4),
        Call(static_call(
            id,
            CIPHER_API,
            "getInstance",
            "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/Cipher;",
            l,
        )?),
        End,
        LocalTee(tmp),
        I32Const(1),
        LocalGet(1),
        LocalGet(3),
        LocalGet(5),
        Call(virtual_call(
            CIPHER_API,
            "init",
            "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V",
            l,
        )?),
        LocalGet(tmp),
        LocalGet(enc),
        Call(virtual_call(CIPHER_API, "doFinal", "([B)[B", l)?),
        LocalSet(enc),
        LocalGet(tmp),
        Call(virtual_call(
            CIPHER_API,
            "getParameters",
            "()Ljava/security/AlgorithmParameters;",
            l,
        )?),
        LocalSet(alg_params),
        StructNewDefault(epki_ty),
        LocalTee(epki),
        LocalGet(alg),
        LocalGet(enc),
        Call(epki_by_name),
        LocalGet(alg_params),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(epki),
        cast(epki_ty),
        LocalGet(alg_params),
        StructSet {
            struct_type_index: epki_ty,
            field_index: ALG_PARAMS,
        },
        End,
        LocalGet(epki),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(err),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(SecurityException)),
        )),
        If(E),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        LocalGet(err),
        literal("Failed to encrypt private key", l),
        true,
    ));
    c.extend([Throw(exceptions::TAG), End, LocalGet(err), Throw(exceptions::TAG), End]);
    Ok(vec![PAYLOAD; 6])
}

fn get_key_password<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=password
    // locals: 2=skf, 3=spec, 4=secret
    let (pbe_ty, pbe_init) = constructor(id, Builtin::Crypto(PbeKeySpec), "([C)V", l)?;
    nonnull(1, l, c);
    field(id, ALG_NAME, 0, c);
    c.extend([
        Call(static_call(
            id,
            SKF_API,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/crypto/SecretKeyFactory;",
            l,
        )?),
        LocalSet(2),
        StructNewDefault(pbe_ty),
        LocalTee(3),
        LocalGet(1),
        Call(pbe_init),
        LocalGet(2),
        LocalGet(3),
        Call(virtual_call(
            SKF_API,
            "generateSecret",
            "(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;",
            l,
        )?),
        LocalSet(4),
        LocalGet(3),
        Call(virtual_call(Builtin::Crypto(PbeKeySpec), "clearPassword", "()V", l)?),
        LocalGet(0),
        LocalGet(4),
        NULL,
        Call(virtual_call(
            EPKI_API,
            "getKey",
            "(Ljava/security/Key;Ljava/security/Provider;)Ljava/security/PrivateKey;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn get_key<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=decryptKey, 2=provider
    // locals: 3=spec, 4=encoded, 5=oid, 6=keyAlg, 7..13 = 7 I32s
    let bytes = l.classes.load("[B")?;
    let (spec, encoded, oid, key_alg) = (3, 4, 5, 6);
    let i = [7, 8, 9, 10, 11, 12, 13];
    nonnull(1, l, c);
    c.extend([
        LocalGet(2),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        LocalGet(0),
        LocalGet(1),
        Call(virtual_call(
            EPKI_API,
            "getKeySpec",
            "(Ljava/security/Key;)Ljava/security/spec/PKCS8EncodedKeySpec;",
            l,
        )?),
        Else,
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        Call(virtual_call(
            EPKI_API,
            "getKeySpec",
            "(Ljava/security/Key;Ljava/security/Provider;)Ljava/security/spec/PKCS8EncodedKeySpec;",
            l,
        )?),
        End,
        LocalTee(spec),
        Call(virtual_call(
            Builtin::Crypto(EncodedKeySpec),
            "getEncoded",
            "()[B",
            l,
        )?),
        LocalSet(encoded),
    ]);
    emit_check_pkcs8(
        bytes,
        encoded,
        Some(oid),
        i,
        Builtin::Crypto(InvalidKeySpec),
        l,
        c,
    );
    c.extend([NULL, LocalSet(key_alg)]);
    for &(name, raw_oid) in PRIVATE_KEY_OIDS {
        c.extend([LocalGet(key_alg), RefIsNull, If(E)]);
        emit_bytes_eq(bytes, oid, raw_oid, c);
        c.extend([If(E), literal(name, l), LocalSet(key_alg), End, End]);
    }
    nonnull_with(key_alg, Builtin::Crypto(NoAlgorithm), l, c);
    c.extend([
        LocalGet(key_alg),
        Call(static_call(
            id,
            KF_API,
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/KeyFactory;",
            l,
        )?),
        LocalGet(spec),
        Call(virtual_call(
            KF_API,
            "generatePrivate",
            "(Ljava/security/spec/KeySpec;)Ljava/security/PrivateKey;",
            l,
        )?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}
