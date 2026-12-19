//! Guest-side immutable cipher parameters. Key material stays in guest arrays.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    instant::static_call,
    streams,
};
use W::*;
const E: BlockType = BlockType::Empty;
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const LIST: Builtin = Builtin::Collections(Collection::List);
const ARG: Builtin = Builtin::IllegalArgumentException;
const NULL: Builtin = Builtin::NullPointerException;
use crate::wasm::bytecode::Code;
#[derive(Clone, Copy)]
pub(super) enum Op {
    Read(u32),
    Bytes(u32),
    Source,
    Oaep,
    Nonce,
    Iv(u32),
    Equal,
    Hash,
    Builder,
    Add(u32, bool),
    Extract,
    Expand(bool),
    KeyEqual,
    KeyHash,
    DigestEqual,
}

impl Op {
    runtime_methods! {
     [pub(super) fn] class,name,descriptor=>Self;
     (PSource,"<init>","(Ljava/lang/String;)V")=>Self::Source,
     (PSource,"getAlgorithm",STRING)=>Self::Read(0),
     (PSpecified,"<init>","([B)V")=>Self::Nonce,
     (PSpecified,"getValue","()[B")=>Self::Bytes(1),
     (OaepSpec,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;Ljavax/crypto/spec/PSource;)V")=>Self::Oaep,
     (OaepSpec,"getDigestAlgorithm",STRING)=>Self::Read(0),
     (OaepSpec,"getMGFAlgorithm",STRING)=>Self::Read(1),
     (OaepSpec,"getMGFParameters","()Ljava/security/spec/AlgorithmParameterSpec;")=>Self::Read(2),
     (OaepSpec,"getPSource","()Ljavax/crypto/spec/PSource;")=>Self::Read(3),
     (ChaCha20Spec,"<init>","([BI)V")=>Self::Nonce,
     (ChaCha20Spec,"getNonce","()[B")=>Self::Bytes(0),
     (ChaCha20Spec,"getCounter","()I")=>Self::Read(1),
     (Rc2Spec,"<init>","(I)V")=>Self::Iv(0),
     (Rc2Spec,"<init>","(I[B)V")=>Self::Iv(1),
     (Rc2Spec,"<init>","(I[BI)V")=>Self::Iv(2),
     (Rc5Spec,"<init>","(III)V")=>Self::Iv(0),
     (Rc5Spec,"<init>","(III[B)V")=>Self::Iv(1),
     (Rc5Spec,"<init>","(III[BI)V")=>Self::Iv(2),
     (Rc2Spec,"getEffectiveKeyBits","()I")=>Self::Read(1),
     (Rc5Spec,"getVersion","()I")=>Self::Read(1),
     (Rc5Spec,"getRounds","()I")=>Self::Read(2),
     (Rc5Spec,"getWordSize","()I")=>Self::Read(3),
     (Rc2Spec|Rc5Spec,"getIV","()[B")=>Self::Bytes(0),
     (Rc2Spec|Rc5Spec,"equals","(Ljava/lang/Object;)Z")=>Self::Equal,
     (Rc2Spec|Rc5Spec,"hashCode","()I")=>Self::Hash,
     (MessageDigest,"isEqual","([B[B)Z")=>Self::DigestEqual,
     (SecretKeySpec,"equals","(Ljava/lang/Object;)Z")=>Self::KeyEqual,
     (SecretKeySpec,"hashCode","()I")=>Self::KeyHash,
     (HkdfSpec,"ofExtract","()Ljavax/crypto/spec/HKDFParameterSpec$Builder;")=>Self::Builder,
     (HkdfSpec,"expandOnly","(Ljavax/crypto/SecretKey;[BI)Ljavax/crypto/spec/HKDFParameterSpec$Expand;")=>Self::Expand(false),
     (HkdfBuilder,"addIKM"|"addSalt","(Ljavax/crypto/SecretKey;)Ljavax/crypto/spec/HKDFParameterSpec$Builder;"|"([B)Ljavax/crypto/spec/HKDFParameterSpec$Builder;")=>Self::Add(u32::from(name=="addSalt"),descriptor.starts_with("([B")),
     (HkdfBuilder,"extractOnly","()Ljavax/crypto/spec/HKDFParameterSpec$Extract;")=>Self::Extract,
     (HkdfBuilder,"thenExpand","([BI)Ljavax/crypto/spec/HKDFParameterSpec$ExtractThenExpand;")=>Self::Expand(true),
     (HkdfExtract|HkdfBoth,"ikms","()Ljava/util/List;")=>Self::Read(0),
     (HkdfExtract,"salts","()Ljava/util/List;")=>Self::Read(1),
     (HkdfBoth,"salts","()Ljava/util/List;")=>Self::Read(3),
     (HkdfExpand,"prk","()Ljavax/crypto/SecretKey;")=>Self::Read(0),
     (HkdfExpand|HkdfBoth,"info","()[B")=>Self::Bytes(1),
     (HkdfExpand|HkdfBoth,"length","()I")=>Self::Read(2),
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Source => crate::java::classfile::PROTECTED,
            Self::DigestEqual | Self::Builder | Self::Expand(false) => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let bytes = l.classes.load("[B")?;
        let n = if owner == Rc5Spec { 3 } else { 1 };
        match self {
            Self::Read(i) => field(id, i, 0, c),
            Self::Source => {
                required(1, "pSource algorithm is null", l, c);
                set_field(id, 0, [LocalGet(1)], c);
            }
            Self::Oaep => {
                for (j, msg) in [
                    (1, "digest algorithm is null"),
                    (2, "mask generation function algorithm is null"),
                    (4, "source of the encoding input is null"),
                ] {
                    required(j, msg, l, c);
                }
                for i in 0..4 {
                    set_field(id, i, [LocalGet(i + 1)], c);
                }
            }
            Self::Nonce => {
                let first = if owner == PSpecified {
                    nonnull(1, l, c);
                    set_field(id, 0, [literal("PSpecified", l)], c);
                    2
                } else {
                    required(1, "Nonce must be non-null", l, c);
                    array_length(1, bytes, c);
                    c.extend([I32Const(12), I32Ne]);
                    invalid(ARG, "Nonce must be 12-bytes in length", l, c);
                    set_field(id, 1, [LocalGet(2)], c);
                    3
                };
                clone_array(bytes, 1, first, first + 1, false, c);
                set_field(id, u32::from(owner == PSpecified), [LocalGet(first)], c);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Bytes(slot) => {
                field(id, slot, 0, c);
                c.push(LocalSet(1));
                if owner == PSpecified {
                    array_length(1, bytes, c);
                    c.extend([I32Eqz, If(E), LocalGet(1), Return, End]);
                }
                clone_array(bytes, 1, 2, 3, true, c);
                c.push(LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Iv(count) => {
                for i in 1..=n {
                    set_field(id, i, [LocalGet(i)], c);
                }
                if count > 0 {
                    let iv = n + 1;
                    let off = || {
                        if count == 2 {
                            LocalGet(iv + 1)
                        } else {
                            I32Const(0)
                        }
                    };
                    let len = iv + count;
                    c.extend([LocalGet(iv), RefIsNull]);
                    invalid(ARG, "IV missing", l, c);
                    c.extend([off(), I32Const(0), I32LtS]);
                    invalid(
                        Builtin::ArrayIndexOutOfBoundsException,
                        "offset is negative",
                        l,
                        c,
                    );
                    if owner == Rc5Spec {
                        c.extend([LocalGet(3), I32Const(8), I32DivS, I32Const(2), I32Mul]);
                    } else {
                        c.push(I32Const(8));
                    }
                    c.extend([LocalTee(len), I32Const(0), I32LtS]);
                    fail_if(Builtin::NegativeArraySizeException, l, c);
                    array_length(iv, bytes, c);
                    c.extend([off(), I32Sub, LocalGet(len), I32LtS]);
                    invalid(ARG, "IV too short", l, c);
                    set_field(id, 0, [LocalGet(len), ArrayNewDefault(bytes)], c);
                    field(id, 0, 0, c);
                    c.extend([
                        cast(bytes),
                        I32Const(0),
                        LocalGet(iv),
                        cast(bytes),
                        off(),
                        LocalGet(len),
                        copy(bytes),
                    ]);
                    return Ok(vec![ValType::I32]);
                }
            }
            Self::Equal => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(id)),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for i in 1..=n {
                    field(id, i, 0, c);
                    field(id, i, 1, c);
                    c.extend([I32Ne, If(E), I32Const(0), Return, End]);
                }
                field(id, 0, 0, c);
                field(id, 0, 1, c);
                c.push(Call(static_call(id, ARRAYS, "equals", "([B[B)Z", l)?));
            }
            Self::Hash | Self::KeyHash => {
                field(id, 0, 0, c);
                if l.classes.target_release() >= 25 {
                    c.push(Call(static_call(id, ARRAYS, "hashCode", "([B)I", l)?));
                } else {
                    c.extend([
                        LocalTee(1),
                        RefIsNull,
                        I32Eqz,
                        If(E),
                        I32Const(1),
                        LocalSet(2),
                        Block(E),
                        Loop(E),
                        LocalGet(2),
                    ]);
                    array_length(1, bytes, c);
                    c.extend([
                        I32GeU,
                        BrIf(1),
                        LocalGet(1),
                        cast(bytes),
                        LocalGet(2),
                        ArrayGetS(bytes),
                        LocalGet(2),
                        I32Mul,
                        LocalGet(3),
                        I32Add,
                        LocalSet(3),
                        LocalGet(2),
                        I32Const(1),
                        I32Add,
                        LocalSet(2),
                        Br(0),
                        End,
                        End,
                        End,
                        LocalGet(3),
                    ]);
                }
                if owner == SecretKeySpec {
                    field(id, 1, 0, c);
                    canonical(1, l, c)?;
                    c.extend([
                        Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                        I32Xor,
                    ]);
                } else {
                    for i in 1..=n {
                        field(id, i, 0, c);
                        c.push(I32Add);
                    }
                }
                return Ok(vec![PAYLOAD, ValType::I32, ValType::I32]);
            }
            Self::DigestEqual => {
                digest_equal(bytes, c);
                return Ok(vec![ValType::I32, ValType::I32]);
            }
            Self::KeyEqual => return key_equal(id, bytes, l, c),
            Self::Builder => {
                let (list, ctor) = collections::constructor(
                    id,
                    Builtin::Collections(Collection::ArrayList),
                    "()V",
                    l,
                )?;
                for _ in 0..2 {
                    c.extend([StructNewDefault(list), LocalTee(0), Call(ctor), LocalGet(0)]);
                }
                c.push(StructNew(instance(HkdfBuilder, l)));
                return Ok(vec![PAYLOAD]);
            }
            Self::Add(i, raw) => {
                required(
                    1,
                    if i == 0 {
                        "ikm must not be null"
                    } else {
                        "salt must not be null"
                    },
                    l,
                    c,
                );
                if raw {
                    array_length(1, bytes, c);
                    c.extend([I32Eqz, If(E), LocalGet(0), Return, End]);
                    let (key, ctor) = collections::constructor(
                        id,
                        Builtin::Crypto(SecretKeySpec),
                        "([BLjava/lang/String;)V",
                        l,
                    )?;
                    c.extend([
                        StructNewDefault(key),
                        LocalTee(2),
                        LocalGet(1),
                        literal("Generic", l),
                        Call(ctor),
                        LocalGet(2),
                        LocalSet(1),
                    ]);
                }
                field(id, i, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
                    Drop,
                    LocalGet(0),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Extract | Self::Expand(true) => {
                let snapshot = static_call(
                    id,
                    LIST,
                    "copyOf",
                    "(Ljava/util/Collection;)Ljava/util/List;",
                    l,
                )?;
                let both = matches!(self, Self::Expand(true));
                field(id, 0, 0, c);
                c.push(Call(snapshot));
                if both {
                    expand(id, bytes, l, c);
                }
                field(id, 1, 0, c);
                c.extend([
                    Call(snapshot),
                    StructNew(instance(if both { HkdfBoth } else { HkdfExtract }, l)),
                ]);
                if both {
                    return Ok(vec![PAYLOAD, ValType::I32]);
                }
            }
            Self::Expand(false) => {
                required(0, "prk must not be null", l, c);
                c.push(LocalGet(0));
                expand(id, bytes, l, c);
                c.push(StructNew(instance(HkdfExpand, l)));
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}

fn expand<R: Read + Seek>(_id: u32, bytes: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(2), I32Const(0), I32LeS]);
    invalid(ARG, "length must be > 0", l, c);
    clone_array(bytes, 1, 3, 4, true, c);
    c.extend([LocalGet(3), LocalGet(2)]);
}
fn required<R: Read + Seek>(i: u32, msg: &str, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(i), RefIsNull]);
    invalid(NULL, msg, l, c);
}
fn invalid<R: Read + Seek>(error: Builtin, msg: &str, l: &mut Linker<R>, c: &mut Code) {
    c.push(If(E));
    exceptions::throw_new_with_message(l.exception(error), literal(msg, l), c);
    c.push(End);
}

// Both spellings denote the same JCE key algorithm. Normalize using English
// rather than the guest default locale so hashCode is stable across locales.
fn canonical<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let locale = l.object_constant(Builtin::Collections(Collection::Locale), "ENGLISH");
    c.extend([
        Call(l.initialize(locale.owner)),
        GlobalGet(locale.index),
        Call(virtual_call(
            Builtin::String,
            "toLowerCase",
            "(Ljava/util/Locale;)Ljava/lang/String;",
            l,
        )?),
        LocalTee(local),
    ]);
    c.extend([
        literal("tripledes", l),
        Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        If(BlockType::Result(PAYLOAD)),
        literal("desede", l),
        Else,
        LocalGet(local),
        End,
    ]);
    Ok(())
}

fn key_equal<R: Read + Seek>(
    id: u32,
    bytes: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let key = Builtin::Crypto(Key);
    let secret = l.classes.load_builtin(Builtin::Crypto(SecretKey));
    c.extend([
        LocalGet(0),
        LocalGet(1),
        RefEq,
        If(E),
        I32Const(1),
        Return,
        End,
        LocalGet(1),
    ]);
    l.type_test(secret, c);
    c.extend([I32Eqz, If(E), I32Const(0), Return, End]);
    field(id, 1, 0, c);
    canonical(2, l, c)?;
    c.extend([
        LocalGet(1),
        Call(virtual_call(key, "getAlgorithm", STRING, l)?),
    ]);
    canonical(2, l, c)?;
    c.extend([
        Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
        If(E),
        I32Const(0),
        Return,
        End,
        LocalGet(1),
        Call(virtual_call(key, "getEncoded", "()[B", l)?),
        LocalSet(2),
    ]);
    field(id, 0, 0, c);
    c.extend([
        LocalGet(2),
        Call(static_call(
            id,
            Builtin::Crypto(MessageDigest),
            "isEqual",
            "([B[B)Z",
            l,
        )?),
    ]);
    if l.classes.target_release() >= 25 {
        c.extend([
            LocalGet(2),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(2),
            cast(bytes),
            I32Const(0),
            I32Const(0),
        ]);
        array_length(2, bytes, c);
        c.extend([ArrayFill(bytes), End]);
    }
    Ok(vec![PAYLOAD])
}

// Accumulate the XOR across every byte. No early exit on secret byte values.
fn digest_equal(bytes: u32, c: &mut Code) {
    c.extend([
        LocalGet(0),
        LocalGet(1),
        RefEq,
        If(E),
        I32Const(1),
        Return,
        End,
        LocalGet(0),
        RefIsNull,
        LocalGet(1),
        RefIsNull,
        I32Or,
        If(E),
        I32Const(0),
        Return,
        End,
    ]);
    array_length(0, bytes, c);
    array_length(1, bytes, c);
    c.extend([
        I32Ne,
        If(E),
        I32Const(0),
        Return,
        End,
        Block(E),
        Loop(E),
        LocalGet(2),
    ]);
    array_length(0, bytes, c);
    c.extend([
        I32GeU,
        BrIf(1),
        LocalGet(0),
        cast(bytes),
        LocalGet(2),
        ArrayGetU(bytes),
        LocalGet(1),
        cast(bytes),
        LocalGet(2),
        ArrayGetU(bytes),
        I32Xor,
        LocalGet(3),
        I32Or,
        LocalSet(3),
        LocalGet(2),
        I32Const(1),
        I32Add,
        LocalSet(2),
        Br(0),
        End,
        End,
        LocalGet(3),
        I32Eqz,
    ]);
}
