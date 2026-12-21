//! Java AlgorithmParameters objects shared with the Cipher API.

mod domain;
pub(in crate::wasm::bytecode::crypto) mod tls;
use super::*;
use crate::java::classfile::ABSTRACT;
use crate::wasm::bytecode::{
    collections::constructor, instant::static_call, security_domain::Class as Security,
};
const PROVIDER: u32 = 4;
const SPI: u32 = 5;
const TEXT: &str = "()Ljava/lang/String;";
const SIZE_RNG: &str = "(ILjava/security/SecureRandom;)V";
const PARAM_RNG: &str =
    "(Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V";
const GEN: &str = "()Ljava/security/AlgorithmParameters;";
use crate::wasm::bytecode::crypto::literal;

const ALGORITHM: u32 = 0;
const KIND: u32 = 1;
const IV: u32 = 2;
const TAG_BITS: u32 = 3;
const SPEC_ERROR: Builtin = Builtin::Crypto(InvalidParameterSpec);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Op {
    Open(Class, u8),
    SpiInit,
    Abstract,
    Construct(bool),
    Provider(bool),
    Describe,
    Generate(bool, bool),
    Parameters,
    Algorithm,
    InitSpec,
    Decode(bool),
    Encode(bool),
    GetSpec,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (AlgorithmParametersSpi | AlgorithmParameterGeneratorSpi,"<init>","()V")=>Self::SpiInit,
        (AlgorithmParametersSpi,"engineInit","(Ljava/security/spec/AlgorithmParameterSpec;)V"|"([B)V"|"([BLjava/lang/String;)V")=>Self::Abstract,
        (AlgorithmParametersSpi,"engineGetParameterSpec","(Ljava/lang/Class;)Ljava/security/spec/AlgorithmParameterSpec;")=>Self::Abstract,
        (AlgorithmParametersSpi,"engineGetEncoded","()[B"|"(Ljava/lang/String;)[B")=>Self::Abstract,
        (AlgorithmParametersSpi,"engineToString",TEXT)=>Self::Abstract,
        (AlgorithmParameterGeneratorSpi,"engineInit",SIZE_RNG|PARAM_RNG)=>Self::Abstract,
        (AlgorithmParameterGeneratorSpi,"engineGenerateParameters",GEN)=>Self::Abstract,
        (AlgorithmParameters,"<init>","(Ljava/security/AlgorithmParametersSpi;Ljava/security/Provider;Ljava/lang/String;)V")=>Self::Construct(false),
        (AlgorithmParameterGenerator,"<init>","(Ljava/security/AlgorithmParameterGeneratorSpi;Ljava/security/Provider;Ljava/lang/String;)V")=>Self::Construct(true),
        (AlgorithmParameters, "getInstance", "(Ljava/lang/String;)Ljava/security/AlgorithmParameters;") => Self::Open(class,0),
        (AlgorithmParameters, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/AlgorithmParameters;") => Self::Open(class,1),
        (AlgorithmParameters, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/AlgorithmParameters;") => Self::Open(class,2),
        (AlgorithmParameterGenerator, "getInstance", "(Ljava/lang/String;)Ljava/security/AlgorithmParameterGenerator;") => Self::Open(class,0),
        (AlgorithmParameterGenerator, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/AlgorithmParameterGenerator;") => Self::Open(class,1),
        (AlgorithmParameterGenerator, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/AlgorithmParameterGenerator;") => Self::Open(class,2),
        (AlgorithmParameterGenerator,"init","(I)V"|SIZE_RNG)=>Self::Generate(false, descriptor == SIZE_RNG),
        (AlgorithmParameterGenerator,"init","(Ljava/security/spec/AlgorithmParameterSpec;)V"|PARAM_RNG)=>Self::Generate(true,descriptor==PARAM_RNG),
        (AlgorithmParameterGenerator,"generateParameters",GEN)=>Self::Parameters,
        (AlgorithmParameters | AlgorithmParameterGenerator,"getProvider","()Ljava/security/Provider;")=>Self::Provider(class==AlgorithmParameterGenerator),
        (AlgorithmParameters | AlgorithmParameterGenerator, "getAlgorithm", TEXT) => Self::Algorithm,
        (AlgorithmParameters,"toString",TEXT)=>Self::Describe,
        (AlgorithmParameters, "init", "(Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::InitSpec,
        (AlgorithmParameters, "init", "([B)V") => Self::Decode(false),
        (AlgorithmParameters, "init", "([BLjava/lang/String;)V") => Self::Decode(true),
        (AlgorithmParameters, "getEncoded", "()[B") => Self::Encode(false),
        (AlgorithmParameters, "getEncoded", "(Ljava/lang/String;)[B") => Self::Encode(true),
        (AlgorithmParameters, "getParameterSpec", "(Ljava/lang/Class;)Ljava/security/spec/AlgorithmParameterSpec;") => Self::GetSpec,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Open(..) => PUBLIC | STATIC,
            Self::Abstract => PROTECTED | ABSTRACT,
            Self::Construct(_) => PROTECTED,
            Self::SpiInit => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use W::*;
        let engine = match self {
            Self::InitSpec => Some((
                "engineInit",
                "(Ljava/security/spec/AlgorithmParameterSpec;)V",
                1,
                true,
                SPEC_ERROR,
            )),
            Self::Decode(format) => Some((
                "engineInit",
                if format {
                    "([BLjava/lang/String;)V"
                } else {
                    "([B)V"
                },
                if format { 2 } else { 1 },
                true,
                Builtin::IOException,
            )),
            Self::GetSpec => Some((
                "engineGetParameterSpec",
                "(Ljava/lang/Class;)Ljava/security/spec/AlgorithmParameterSpec;",
                1,
                false,
                SPEC_ERROR,
            )),
            Self::Encode(format) => Some((
                "engineGetEncoded",
                if format {
                    "(Ljava/lang/String;)[B"
                } else {
                    "()[B"
                },
                u32::from(format),
                false,
                Builtin::IOException,
            )),
            Self::Describe => Some(("engineToString", TEXT, 0, false, SPEC_ERROR)),
            _ => None,
        };
        if let Some((name, desc, count, init, error)) = engine {
            field(class, IV, 0, code);
            code.push(RefIsNull);
            if matches!(self, Self::Describe) {
                code.extend([If(BlockType::Empty), NULL, Return, End]);
            } else {
                if init {
                    code.push(I32Eqz);
                }
                fail_if(error, linker, code);
            }
            field(class, SPI, 0, code);
            code.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
            field(class, SPI, 0, code);
            code.extend((1..=count).map(LocalGet));
            code.push(Call(virtual_call_from(
                class,
                Builtin::Crypto(AlgorithmParametersSpi),
                name,
                desc,
                linker,
            )?));
            if init {
                // The native payload slot also records successful SPI initialization.
                code.extend([LocalGet(0), cast(class)]);
                field(class, SPI, 0, code);
                code.push(StructSet {
                    struct_type_index: class,
                    field_index: IV,
                });
            }
            code.extend([Return, End]);
            for kind in [jce::PARAM_DH, jce::PARAM_DSA] {
                domain::dispatch(kind, self, class, linker, code)?;
            }
        }
        match self {
            Self::Abstract => {
                code.push(Unreachable);
                Ok(vec![])
            }
            Self::SpiInit => Ok(vec![]),
            Self::Construct(generator) => {
                set_field(class, ALGORITHM, [LocalGet(3)], code);
                set_field(
                    class,
                    if generator { 1 } else { PROVIDER },
                    [LocalGet(2)],
                    code,
                );
                set_field(class, if generator { 2 } else { SPI }, [LocalGet(1)], code);
                if !generator {
                    set_field(class, KIND, [I32Const(-1)], code);
                }
                Ok(vec![])
            }
            Self::Algorithm => {
                field(class, ALGORITHM, 0, code);
                Ok(vec![])
            }
            Self::Open(owner, mode) => crate::wasm::bytecode::crypto::jce::services::open_service(
                owner, mode, class, linker, code,
            ),
            Self::Provider(generator) => {
                if generator {
                    field(class, 1, 0, code);
                    return Ok(vec![]);
                }
                field(class, PROVIDER, 0, code);
                code.extend([RefIsNull, If(BlockType::Empty)]);
                for (name, provider) in [
                    ("EC", "SunEC"),
                    ("RSASSA-PSS", "SunRsaSign"),
                    ("", "SunJCE"),
                ] {
                    if !name.is_empty() {
                        field(class, ALGORITHM, 0, code);
                        code.extend([
                            literal(name, linker),
                            Call(linker.string_equals()),
                            If(BlockType::Empty),
                        ]);
                    }
                    code.extend([
                        literal(provider, linker),
                        Call(static_call(
                            class,
                            Builtin::SecurityDomain(Security::Security),
                            "getProvider",
                            "(Ljava/lang/String;)Ljava/security/Provider;",
                            linker,
                        )?),
                        Return,
                    ]);
                    if !name.is_empty() {
                        code.push(End);
                    }
                }
                code.push(End);
                field(class, PROVIDER, 0, code);
                Ok(vec![])
            }
            Self::Parameters | Self::Generate(..) => {
                let empty = matches!(self, Self::Parameters);
                let implicit = matches!(self, Self::Generate(_, false));
                for kind in [jce::PARAM_DH, jce::PARAM_DSA] {
                    domain::generator(kind, self, class, linker, code)?;
                }
                if implicit {
                    let (ty, init) =
                        constructor(class, Builtin::Crypto(SecureRandom), "()V", linker)?;
                    code.extend([StructNewDefault(ty), LocalTee(2), Call(init)]);
                }
                field(class, 2, 0, code);
                if !empty {
                    code.extend([LocalGet(1), LocalGet(2)]);
                }
                code.push(Call(virtual_call_from(
                    class,
                    Builtin::Crypto(AlgorithmParameterGeneratorSpi),
                    if empty {
                        "engineGenerateParameters"
                    } else {
                        "engineInit"
                    },
                    if empty {
                        GEN
                    } else if matches!(self, Self::Generate(true, _)) {
                        PARAM_RNG
                    } else {
                        SIZE_RNG
                    },
                    linker,
                )?));
                Ok(if empty {
                    vec![PAYLOAD, ValType::I32, PAYLOAD]
                } else if implicit {
                    vec![PAYLOAD, ValType::I32, ValType::I32]
                } else {
                    vec![ValType::I32, ValType::I32]
                })
            }
            Self::Describe => {
                field(class, KIND, 0, code);
                code.extend([I32Const(jce::PARAM_GCM), I32GtU, If(BlockType::Empty)]);
                field(class, IV, 0, code);
                code.extend([Call(linker.object_to_string()?), Return, End]);
                field(class, IV, 0, code);
                code.push(cast(linker.classes.load("[B")?));
                field(class, TAG_BITS, 0, code);
                code.extend([
                    I32Const(0),
                    ArrayNewDefault(linker.classes.load("[C")?),
                    Call(linker.import(Import::CipherParametersText)),
                    StructNew(linker.runtime_string()),
                ]);
                Ok(vec![])
            }
            Self::InitSpec => init_spec(class, linker, code),
            Self::Decode(format) => decode(class, format, linker, code),
            Self::Encode(format) => {
                let bytes = linker.classes.load("[B")?;
                let output = if format { 2 } else { 1 };
                field(class, IV, 0, code);
                code.extend([W::LocalTee(output), W::RefIsNull]);
                fail_if(Builtin::IOException, linker, code);
                field(class, KIND, 0, code);
                code.extend([W::I32Const(jce::PARAM_SIGNATURE_PSS), W::I32Eq]);
                fail_if(Builtin::IOException, linker, code);
                tls::encoded(class, bytes, code)?;
                field(class, KIND, 0, code);
                field(class, TAG_BITS, 0, code);
                code.extend([
                    W::I32Const(0),
                    W::LocalGet(output),
                    cast(bytes),
                    NULL,
                    W::Call(linker.import(Import::CipherParametersDer)),
                    W::LocalSet(output),
                    W::Drop,
                ]);
                fail_if(Builtin::IOException, linker, code);
                code.push(W::LocalGet(output));
                Ok(vec![PAYLOAD])
            }
            Self::GetSpec => {
                field(class, IV, 0, code);
                code.extend([W::LocalTee(2), W::RefIsNull]);
                fail_if(SPEC_ERROR, linker, code);
                nonnull(1, linker, code);
                tls::spec(class, linker, code)?;
                field(class, KIND, 0, code);
                code.push(W::If(BlockType::Result(PAYLOAD)));
                make_spec(class, GcmParameterSpec, linker, code);
                code.push(W::Else);
                make_spec(class, IvParameterSpec, linker, code);
                code.push(W::End);
                Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
            }
        }
    }
}

fn init_spec<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, IV, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    fail_if(SPEC_ERROR, linker, code);
    field(class, KIND, 0, code);
    code.push(W::If(BlockType::Empty));
    check_spec(GcmParameterSpec, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Crypto(GcmParameterSpec),
            "getTLen",
            "()I",
            linker,
        )?),
        W::I32Const(8),
        W::I32DivS,
        W::I32Const(8),
        W::I32Mul,
        W::LocalTee(3),
        W::I32Const(96),
        W::I32Sub,
        W::I32Const(32),
        W::I32GtU,
    ]);
    fail_if(SPEC_ERROR, linker, code);
    read_iv(GcmParameterSpec, linker, code)?;
    code.push(W::Else);
    check_spec(IvParameterSpec, linker, code);
    read_iv(IvParameterSpec, linker, code)?;
    let bytes = linker.classes.load("[B")?;
    array_length(2, bytes, code);
    code.extend([
        W::LocalTee(4),
        W::I32Const(4),
        W::I32Ne,
        W::LocalGet(4),
        W::I32Const(8),
        W::I32Ne,
        W::I32And,
        W::LocalGet(4),
        W::I32Const(16),
        W::I32Ne,
        W::I32And,
    ]);
    fail_if(SPEC_ERROR, linker, code);
    code.push(W::End);
    set_field(class, IV, [W::LocalGet(2)], code);
    set_field(class, TAG_BITS, [W::LocalGet(3)], code);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn check_spec<R: Read + Seek>(kind: Class, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let spec = linker.classes.load_builtin(Builtin::Crypto(kind));
    code.push(W::LocalGet(1));
    linker.type_test(spec, code);
    code.push(W::I32Eqz);
    fail_if(SPEC_ERROR, linker, code);
}

fn read_iv<R: Read + Seek>(
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Crypto(kind),
            "getIV",
            "()[B",
            linker,
        )?),
        W::LocalSet(2),
    ]);
    nonnull_with(2, SPEC_ERROR, linker, code);
    Ok(())
}

fn decode<R: Read + Seek>(
    class: u32,
    format: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let iv = if format { 3 } else { 2 };
    let tag = iv + 1;
    let status = iv + 2;
    field(class, IV, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz]);
    fail_if(Builtin::IOException, linker, code);
    nonnull(1, linker, code);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(1),
        W::LocalGet(1),
        cast(linker.classes.load("[B")?),
    ]);
    if format {
        let char_array = HeapType::Concrete(linker.classes.load("[C")?);
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(wasm_encoder::RefType {
                nullable: true,
                heap_type: char_array,
            }))),
            NULL,
            W::Else,
        ]);
        chars(2, linker, code)?;
        code.push(W::End);
    } else {
        code.push(NULL);
    }
    code.extend([
        W::Call(linker.import(Import::CipherParametersDer)),
        W::LocalSet(iv),
        W::LocalSet(tag),
    ]);
    checked(
        status,
        &[
            (jce::ALGORITHM, ARGUMENT),
            (jce::PARAMETERS, Builtin::IOException),
        ],
        linker,
        code,
    );
    set_field(class, IV, [W::LocalGet(iv)], code);
    set_field(class, TAG_BITS, [W::LocalGet(tag)], code);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

fn make_spec<R: Read + Seek>(
    class: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let spec = instance(kind, linker);
    let interface = linker
        .classes
        .load_builtin(Builtin::Crypto(AlgorithmParameterSpec));
    let object = linker.classes.load_builtin(Builtin::Object);
    for (index, accepted) in [spec, interface, object].into_iter().enumerate() {
        code.extend([
            W::LocalGet(1),
            W::Call(linker.class_mirror(accepted).1),
            W::RefEq,
        ]);
        if index > 0 {
            code.push(W::I32Or);
        }
    }
    code.push(W::I32Eqz);
    fail_if(SPEC_ERROR, linker, code);
    code.push(W::LocalGet(2));
    if kind == GcmParameterSpec {
        field(class, TAG_BITS, 0, code);
    }
    code.push(W::StructNew(spec));
}

pub(super) fn from_cipher<R: Read + Seek>(
    iv: u32,
    tag: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(iv),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
        W::LocalGet(tag),
        W::If(BlockType::Result(PAYLOAD)),
        literal("GCM", linker),
        W::Else,
        literal("AES", linker),
        W::End,
        W::I32Const(jce::PARAM_AES),
        W::I32Const(jce::PARAM_GCM),
        W::LocalGet(tag),
        W::I32Eqz,
        W::Select,
        W::LocalGet(iv),
        W::LocalGet(tag),
        NULL,
        NULL,
        W::StructNew(instance(AlgorithmParameters, linker)),
        W::End,
    ]);
}

pub(super) fn for_cipher<R: Read + Seek>(
    parameter: u32,
    iv: u32,
    spec: u32,
    tag: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = instance(AlgorithmParameters, linker);
    field(class, KIND, parameter, code);
    code.extend([W::I32Const(jce::PARAM_GCM), W::I32GtU]);
    fail_if(Builtin::Crypto(InvalidParameters), linker, code);
    field(class, IV, parameter, code);
    code.push(W::LocalSet(iv));
    nonnull_with(iv, Builtin::Crypto(InvalidParameters), linker, code);
    field(class, TAG_BITS, parameter, code);
    code.push(W::LocalSet(tag));
    code.extend([W::I32Const(jce::SPEC_GCM), W::I32Const(jce::SPEC_IV)]);
    field(class, KIND, parameter, code);
    code.extend([W::Select, W::LocalSet(spec)]);
}
