//! Cipher and parameter specification methods for compiled Java archives.

mod parameters;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, crypto::cipher as jce},
};

use super::{
    Builtin, Class, Class::*, EXTERN, Layout, Linker, PAYLOAD, array_length, cast, clone_array,
    copy, fail_if, field, instance, native, nonnull, nonnull_with, set_field, throw, virtual_call,
};
use crate::wasm::bytecode::nio::{LIMIT, POSITION};

const NULL: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const ARGUMENT: Builtin = Builtin::IllegalArgumentException;
const STATE: Builtin = Builtin::IllegalStateException;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Arrays {
    Whole,
    Range,
    Into,
    OffsetInto,
    NoInput,
    OnlyOutput,
}

impl Arrays {
    fn locals_start(self) -> u32 {
        match self {
            Self::Whole => 2,
            Self::Range => 4,
            Self::Into => 5,
            Self::OffsetInto => 6,
            Self::NoInput => 1,
            Self::OnlyOutput => 3,
        }
    }

    fn output(self) -> Option<(u32, Option<u32>)> {
        match self {
            Self::Into => Some((4, None)),
            Self::OffsetInto => Some((4, Some(5))),
            Self::OnlyOutput => Some((1, Some(2))),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Open(bool),
    Algorithm,
    Size(bool),
    Iv(bool),
    Init {
        parameters: ParameterInput,
        random: bool,
    },
    Array(i32, Arrays),
    Buffer(i32),
    Wrap,
    Unwrap,
    SpecInit(bool),
    SpecIv,
    TagLength,
    RandomInit,
    RandomBytes,
    Parameters(parameters::Op),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ParameterInput {
    None,
    Spec,
    Object,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (Cipher, "getInstance", "(Ljava/lang/String;)Ljavax/crypto/Cipher;") => Self::Open(false),
        (Cipher, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/Cipher;") => Self::Open(true),
        (Cipher, "getAlgorithm", "()Ljava/lang/String;") => Self::Algorithm,
        (Cipher, "getBlockSize", "()I") => Self::Size(false),
        (Cipher, "getOutputSize", "(I)I") => Self::Size(true),
        (Cipher, "getIV", "()[B") => Self::Iv(false),
        (Cipher, "getParameters", "()Ljava/security/AlgorithmParameters;") => Self::Iv(true),
        (Cipher, "init", "(ILjava/security/Key;)V") => Self::Init { parameters: ParameterInput::None, random: false },
        (Cipher, "init", "(ILjava/security/Key;Ljava/security/SecureRandom;)V") => Self::Init { parameters: ParameterInput::None, random: true },
        (Cipher, "init", "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Init { parameters: ParameterInput::Spec, random: false },
        (Cipher, "init", "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V") => Self::Init { parameters: ParameterInput::Spec, random: true },
        (Cipher, "init", "(ILjava/security/Key;Ljava/security/AlgorithmParameters;)V") => Self::Init { parameters: ParameterInput::Object, random: false },
        (Cipher, "init", "(ILjava/security/Key;Ljava/security/AlgorithmParameters;Ljava/security/SecureRandom;)V") => Self::Init { parameters: ParameterInput::Object, random: true },
        (Cipher, "update", "([B)[B") => Self::Array(jce::UPDATE, Arrays::Whole),
        (Cipher, "update", "([BII)[B") => Self::Array(jce::UPDATE, Arrays::Range),
        (Cipher, "update", "([BII[B)I") => Self::Array(jce::UPDATE, Arrays::Into),
        (Cipher, "update", "([BII[BI)I") => Self::Array(jce::UPDATE, Arrays::OffsetInto),
        (Cipher, "update", "(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)I") => Self::Buffer(jce::UPDATE),
        (Cipher, "doFinal", "()[B") => Self::Array(jce::FINAL, Arrays::NoInput),
        (Cipher, "doFinal", "([BI)I") => Self::Array(jce::FINAL, Arrays::OnlyOutput),
        (Cipher, "doFinal", "([B)[B") => Self::Array(jce::FINAL, Arrays::Whole),
        (Cipher, "doFinal", "([BII)[B") => Self::Array(jce::FINAL, Arrays::Range),
        (Cipher, "doFinal", "([BII[B)I") => Self::Array(jce::FINAL, Arrays::Into),
        (Cipher, "doFinal", "([BII[BI)I") => Self::Array(jce::FINAL, Arrays::OffsetInto),
        (Cipher, "doFinal", "(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)I") => Self::Buffer(jce::FINAL),
        (Cipher, "updateAAD", "([B)V") => Self::Array(jce::AAD, Arrays::Whole),
        (Cipher, "updateAAD", "([BII)V") => Self::Array(jce::AAD, Arrays::Range),
        (Cipher, "updateAAD", "(Ljava/nio/ByteBuffer;)V") => Self::Buffer(jce::AAD),
        (Cipher, "wrap", "(Ljava/security/Key;)[B") => Self::Wrap,
        (Cipher, "unwrap", "([BLjava/lang/String;I)Ljava/security/Key;") => Self::Unwrap,
        (IvParameterSpec, "<init>", "([B)V") => Self::SpecInit(false),
        (IvParameterSpec, "<init>", "([BII)V") => Self::SpecInit(true),
        (GcmParameterSpec, "<init>", "(I[B)V") => Self::SpecInit(false),
        (GcmParameterSpec, "<init>", "(I[BII)V") => Self::SpecInit(true),
        (IvParameterSpec, "getIV", "()[B") => Self::SpecIv,
        (GcmParameterSpec, "getIV", "()[B") => Self::SpecIv,
        (GcmParameterSpec, "getTLen", "()I") => Self::TagLength,
        (SecureRandom, "<init>", "()V") => Self::RandomInit,
        (SecureRandom, "nextBytes", "([B)V") => Self::RandomBytes,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| parameters::Op::find(class, name, descriptor).map(Self::Parameters))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(parameters::Op::operation_signatures(class))
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Open(_) => STATIC,
                Self::Parameters(op) => op.flags(),
                Self::RandomInit
                | Self::RandomBytes
                | Self::SpecInit(_)
                | Self::SpecIv
                | Self::TagLength => 0,
                _ => FINAL,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Open(provider) => {
                let status = if provider { 2 } else { 1 };
                let handle = status + 1;
                if provider {
                    nonnull_with(1, ARGUMENT, linker, code);
                    chars(1, linker, code)?;
                    code.push(W::ArrayLen);
                    code.push(W::I32Eqz);
                    fail_if(ARGUMENT, linker, code);
                }
                nonnull_with(0, Builtin::Crypto(NoAlgorithm), linker, code);
                chars(0, linker, code)?;
                if provider {
                    chars(1, linker, code)?;
                } else {
                    code.push(NULL);
                }
                code.extend([
                    W::Call(linker.import(Import::CipherOpen)),
                    W::LocalSet(handle),
                ]);
                checked(
                    status,
                    &[
                        (jce::ALGORITHM, Builtin::Crypto(NoAlgorithm)),
                        (jce::PADDING, Builtin::Crypto(NoPadding)),
                        (jce::NO_PROVIDER, Builtin::Crypto(NoProvider)),
                    ],
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(handle),
                    W::LocalGet(0),
                    W::StructNew(instance(Cipher, linker)),
                ]);
                Ok(vec![ValType::I32, EXTERN])
            }
            Self::Algorithm => {
                field(class, 1, 0, code);
                Ok(vec![])
            }
            Self::Size(output) => {
                let value = if output { 2 } else { 1 };
                if output {
                    require_mode(class, None, value, linker, code);
                    code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                    fail_if(ARGUMENT, linker, code);
                }
                let input = if output {
                    W::LocalGet(1)
                } else {
                    W::I32Const(jce::BLOCK_SIZE)
                };
                size(class, input, value, linker, code);
                code.push(W::LocalGet(value));
                Ok(vec![ValType::I32])
            }
            Self::Iv(parameters) => {
                native(class, code);
                code.push(W::I32Const(i32::from(parameters)));
                template(linker.classes.load("[B")?, code);
                code.extend([
                    W::Call(linker.import(Import::CipherIv)),
                    W::LocalSet(1),
                    W::LocalSet(2),
                ]);
                fail_if(Builtin::Crypto(ProviderException), linker, code);
                if parameters {
                    parameters::from_cipher(1, 2, linker, code);
                } else {
                    code.push(W::LocalGet(1));
                }
                Ok(vec![PAYLOAD, ValType::I32])
            }
            Self::Parameters(op) => op.emit(class, linker, code),
            Self::Init { parameters, random } => {
                initialize(class, parameters, random, linker, code)
            }
            Self::Array(action, shape) => arrays(class, action, shape, linker, code),
            Self::Buffer(action) => buffers(class, action, linker, code),
            Self::Wrap => key_transfer(class, jce::WRAP, linker, code),
            Self::Unwrap => key_transfer(class, jce::UNWRAP, linker, code),
            Self::SpecInit(range) => {
                specification(class, owner == GcmParameterSpec, range, linker, code)
            }
            Self::SpecIv => {
                let bytes = linker.classes.load("[B")?;
                field(class, 0, 0, code);
                code.push(W::LocalSet(1));
                clone_array(bytes, 1, 2, 3, false, code);
                code.push(W::LocalGet(2));
                Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
            }
            Self::TagLength => {
                field(class, 1, 0, code);
                Ok(vec![])
            }
            Self::RandomInit => Ok(vec![]),
            Self::RandomBytes => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    cast(linker.classes.load("[B")?),
                    W::Call(linker.import(Import::CryptoRandomBytes)),
                ]);
                fail_if(Builtin::Crypto(ProviderException), linker, code);
                Ok(vec![])
            }
        }
    }
}

fn chars<R: Read + Seek>(
    object: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(linker.runtime_string(), 0, object, code);
    code.push(cast(linker.classes.load("[C")?));
    Ok(())
}

fn template(bytes: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Const(0), W::ArrayNewDefault(bytes)]);
}

fn checked<R: Read + Seek>(
    local: u32,
    errors: &[(i32, Builtin)],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalSet(local),
        W::LocalGet(local),
        W::If(BlockType::Empty),
    ]);
    for &(status, class) in errors {
        code.extend([W::LocalGet(local), W::I32Const(status), W::I32Eq]);
        fail_if(class, linker, code);
    }
    throw(Builtin::Crypto(ProviderException), linker, code);
    code.push(W::End);
}

fn size<R: Read + Seek>(
    class: u32,
    input: W<'static>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native(class, code);
    code.extend([
        input,
        W::Call(linker.import(Import::CipherSize)),
        W::LocalSet(result),
    ]);
    fail_if(STATE, linker, code);
}

fn require_mode<R: Read + Seek>(
    class: u32,
    action: Option<i32>,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    size(class, W::I32Const(jce::READY), local, linker, code);
    let Some(action) = action else { return };
    code.push(W::LocalGet(local));
    match action {
        jce::WRAP => code.extend([W::I32Const(3), W::I32Ne]),
        jce::UNWRAP => code.extend([W::I32Const(4), W::I32Ne]),
        _ => code.extend([W::I32Const(2), W::I32GtU]),
    }
    fail_if(STATE, linker, code);
}

fn initialize<R: Read + Seek>(
    class: u32,
    parameters: ParameterInput,
    random: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let random_local = if parameters == ParameterInput::None {
        3
    } else {
        4
    };
    let key = random_local + u32::from(random);
    let algorithm = key + 1;
    let iv = key + 2;
    let spec = key + 3;
    let tag = key + 4;
    let status = key + 5;
    let bytes = linker.classes.load("[B")?;
    size(class, W::I32Const(jce::CLEAR), status, linker, code);
    code.extend([
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(3),
        W::I32GtU,
    ]);
    fail_if(Builtin::Crypto(InvalidParameter), linker, code);
    nonnull_with(2, Builtin::Crypto(InvalidKey), linker, code);
    key_bytes(2, key, linker, code)?;
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Crypto(Key),
            "getAlgorithm",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(algorithm),
    ]);
    nonnull_with(algorithm, Builtin::Crypto(InvalidKey), linker, code);
    code.extend([W::I32Const(128), W::LocalSet(tag)]);
    if parameters != ParameterInput::None {
        code.extend([W::I32Const(jce::SPEC_NULL), W::LocalSet(spec)]);
        code.extend([
            W::LocalGet(3),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if parameters == ParameterInput::Object {
            parameters::for_cipher(3, iv, spec, tag, linker, code);
        } else {
            let gcm = linker
                .classes
                .load_builtin(Builtin::Crypto(GcmParameterSpec));
            let basic = linker
                .classes
                .load_builtin(Builtin::Crypto(IvParameterSpec));
            code.push(W::LocalGet(3));
            linker.type_test(gcm, code);
            code.push(W::If(BlockType::Empty));
            spec_iv(3, GcmParameterSpec, iv, linker, code)?;
            code.extend([
                W::LocalGet(3),
                W::Call(virtual_call(
                    Builtin::Crypto(GcmParameterSpec),
                    "getTLen",
                    "()I",
                    linker,
                )?),
            ]);
            code.extend([
                W::LocalSet(tag),
                W::I32Const(jce::SPEC_GCM),
                W::LocalSet(spec),
                W::Else,
            ]);
            code.push(W::LocalGet(3));
            linker.type_test(basic, code);
            code.push(W::I32Eqz);
            fail_if(Builtin::Crypto(InvalidParameters), linker, code);
            spec_iv(3, IvParameterSpec, iv, linker, code)?;
            code.extend([W::I32Const(jce::SPEC_IV), W::LocalSet(spec), W::End]);
        }
        code.push(W::End);
    }
    if random {
        code.extend([
            W::LocalGet(iv),
            W::RefIsNull,
            W::LocalGet(random_local),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::LocalGet(1),
            W::I32Const(1),
            W::I32And,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        size(
            class,
            W::I32Const(jce::DEFAULT_IV_SIZE),
            status,
            linker,
            code,
        );
        code.extend([W::LocalGet(status), W::If(BlockType::Empty)]);
        code.extend([
            W::LocalGet(random_local),
            W::LocalGet(status),
            W::ArrayNewDefault(bytes),
            W::LocalTee(iv),
            W::Call(virtual_call(
                Builtin::Crypto(SecureRandom),
                "nextBytes",
                "([B)V",
                linker,
            )?),
            W::End,
            W::End,
        ]);
    }
    native(class, code);
    code.push(W::LocalGet(1));
    chars(algorithm, linker, code)?;
    code.extend([
        W::LocalGet(key),
        cast(bytes),
        W::LocalGet(iv),
        W::RefCastNullable(HeapType::Concrete(bytes)),
        W::LocalGet(spec),
        W::LocalGet(tag),
        W::Call(linker.import(Import::CipherInit)),
    ]);
    checked(
        status,
        &[
            (jce::KEY, Builtin::Crypto(InvalidKey)),
            (
                jce::PARAMETERS,
                Builtin::Crypto(if parameters != ParameterInput::None {
                    InvalidParameters
                } else {
                    InvalidKey
                }),
            ),
            (jce::STATE, Builtin::Crypto(InvalidParameter)),
        ],
        linker,
        code,
    );
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn spec_iv<R: Read + Seek>(
    object: u32,
    class: Class,
    iv: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(object),
        W::Call(virtual_call(
            Builtin::Crypto(class),
            "getIV",
            "()[B",
            linker,
        )?),
        W::LocalSet(iv),
    ]);
    nonnull_with(iv, Builtin::Crypto(InvalidParameters), linker, code);
    Ok(())
}

fn key_bytes<R: Read + Seek>(
    object: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(object),
        W::Call(virtual_call(
            Builtin::Crypto(Key),
            "getEncoded",
            "()[B",
            linker,
        )?),
        W::LocalSet(bytes),
    ]);
    nonnull_with(bytes, Builtin::Crypto(InvalidKey), linker, code);
    Ok(())
}

fn range<R: Read + Seek>(
    bytes: u32,
    input: u32,
    start: u32,
    len: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    array_length(input, bytes, code);
    code.extend([W::LocalGet(start), W::I32LtU]);
    fail_if(ARGUMENT, linker, code);
    array_length(input, bytes, code);
    code.extend([W::LocalGet(start), W::I32Sub, W::LocalGet(len), W::I32LtU]);
    fail_if(ARGUMENT, linker, code);
}

fn specification<R: Read + Seek>(
    class: u32,
    gcm: bool,
    subrange: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let input = if gcm { 2 } else { 1 };
    let start = input + 1;
    let len = input + 2;
    let output = input + 3;
    if gcm {
        code.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
        fail_if(ARGUMENT, linker, code);
        set_field(class, 1, [W::LocalGet(1)], code);
    }
    nonnull_with(
        input,
        if gcm || subrange {
            ARGUMENT
        } else {
            Builtin::NullPointerException
        },
        linker,
        code,
    );
    if subrange {
        range(bytes, input, start, len, linker, code);
    } else {
        array_length(input, bytes, code);
        code.push(W::LocalSet(len));
    }
    code.extend([
        W::LocalGet(len),
        W::ArrayNewDefault(bytes),
        W::LocalTee(output),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(input),
        cast(bytes),
        W::LocalGet(start),
        W::LocalGet(len),
        copy(bytes),
    ]);
    set_field(class, 0, [W::LocalGet(output)], code);
    Ok(if subrange {
        vec![PAYLOAD]
    } else {
        vec![ValType::I32, ValType::I32, PAYLOAD]
    })
}

fn finish_transfer<R: Read + Seek>(
    bytes: u32,
    status: u32,
    result: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    template(bytes, code);
    code.extend([
        W::Call(linker.import(Import::CipherTransfer)),
        W::LocalSet(result),
        W::LocalSet(count),
    ]);
    let errors = [
        (jce::STATE, STATE),
        (jce::KEY, Builtin::Crypto(InvalidKey)),
        (jce::BUFFER, Builtin::Crypto(ShortBuffer)),
        (jce::BLOCK, Builtin::Crypto(IllegalBlockSize)),
        (jce::BAD_PADDING, Builtin::Crypto(BadPadding)),
        (jce::BAD_TAG, Builtin::Crypto(BadTag)),
        (jce::ALGORITHM, Builtin::UnsupportedOperationException),
    ];
    checked(status, &errors, linker, code);
}

fn arrays<R: Read + Seek>(
    class: u32,
    action: i32,
    shape: Arrays,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let len = shape.locals_start();
    let capacity = len + 1;
    let status = len + 2;
    let count = len + 3;
    let result = len + 4;
    let bytes = linker.classes.load("[B")?;
    if action == jce::AAD && shape == Arrays::Whole {
        nonnull_with(1, ARGUMENT, linker, code);
    }
    require_mode(class, Some(action), status, linker, code);
    let input = !matches!(shape, Arrays::OnlyOutput | Arrays::NoInput);
    let sliced = input && shape != Arrays::Whole;
    if input {
        nonnull_with(1, ARGUMENT, linker, code);
        if sliced {
            range(bytes, 1, 2, 3, linker, code);
            code.push(W::LocalGet(3));
        } else {
            array_length(1, bytes, code);
        }
        code.push(W::LocalSet(len));
    }
    let output = shape.output();
    if let Some((_, Some(offset))) = output {
        code.extend([W::LocalGet(offset), W::I32Const(0), W::I32LtS]);
        fail_if(ARGUMENT, linker, code);
    }
    if action == jce::UPDATE || action == jce::AAD {
        code.extend([W::LocalGet(len), W::I32Eqz, W::If(BlockType::Empty)]);
        if output.is_some() {
            code.push(W::I32Const(0));
        } else if action == jce::UPDATE {
            code.push(NULL);
        }
        code.extend([W::Return, W::End]);
    }
    if let Some((out, offset)) = output {
        nonnull_with(
            out,
            if shape == Arrays::OnlyOutput {
                ARGUMENT
            } else {
                Builtin::Crypto(ShortBuffer)
            },
            linker,
            code,
        );
        array_length(out, bytes, code);
        if let Some(offset) = offset {
            code.extend([
                W::LocalGet(offset),
                W::I32Sub,
                W::LocalTee(capacity),
                W::I32Const(0),
                W::I32LtS,
            ]);
            fail_if(Builtin::Crypto(ShortBuffer), linker, code);
        } else {
            code.push(W::LocalSet(capacity));
        }
    }
    native(class, code);
    code.push(W::I32Const(action));
    if input {
        code.extend([W::LocalGet(1), cast(bytes)]);
    } else {
        code.push(NULL);
    }
    code.extend([
        if sliced {
            W::LocalGet(2)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(len),
    ]);
    if let Some((out, _)) = output {
        code.extend([W::LocalGet(out), cast(bytes)]);
    } else {
        code.push(NULL);
    }
    code.extend([
        output
            .and_then(|(_, offset)| offset)
            .map_or(W::I32Const(0), W::LocalGet),
        W::LocalGet(capacity),
        W::I32Const(0),
    ]);
    finish_transfer(bytes, status, result, count, linker, code);
    if output.is_some() {
        code.push(W::LocalGet(count));
    } else if action != jce::AAD {
        code.push(W::LocalGet(result));
    }
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn buffers<R: Read + Seek>(
    class: u32,
    action: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let aad = action == jce::AAD;
    let status = if aad { 2 } else { 3 };
    let count = status + 1;
    let result = status + 2;
    let layout = Layout::load(linker)?;
    require_mode(class, Some(action), status, linker, code);
    nonnull_with(1, ARGUMENT, linker, code);
    if !aad {
        nonnull_with(2, ARGUMENT, linker, code);
        code.extend([W::LocalGet(1), W::LocalGet(2), W::RefEq]);
        fail_if(ARGUMENT, linker, code);
        layout.require_writable(2, linker, code);
    }
    if action != jce::FINAL {
        layout.remaining(1, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        if !aad {
            code.push(W::I32Const(0));
        }
        code.extend([W::Return, W::End]);
    }
    native(class, code);
    code.push(W::I32Const(action));
    layout.positioned_contents(1, code);
    layout.remaining(1, code);
    if aad {
        code.extend([NULL, W::I32Const(0), W::I32Const(0)]);
    } else {
        layout.positioned_contents(2, code);
        layout.remaining(2, code);
    }
    code.push(W::I32Const(1));
    finish_transfer(layout.array, status, result, count, linker, code);
    layout.set(1, POSITION, code, |code| layout.get(1, LIMIT, code));
    if !aad {
        layout.set(2, POSITION, code, |code| {
            layout.get(2, POSITION, code);
            code.extend([W::LocalGet(count), W::I32Add]);
        });
        code.push(W::LocalGet(count));
    }
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn key_transfer<R: Read + Seek>(
    class: u32,
    action: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let wrap = action == jce::WRAP;
    let status = if wrap { 2 } else { 4 };
    let count = status + 1;
    let result = status + 2;
    let input = if wrap { result } else { 1 };
    let bytes = linker.classes.load("[B")?;
    require_mode(class, Some(action), status, linker, code);
    if wrap {
        nonnull(1, linker, code);
        key_bytes(1, result, linker, code)?;
        array_length(input, bytes, code);
        code.push(W::I32Eqz);
        fail_if(Builtin::Crypto(InvalidKey), linker, code);
    } else {
        code.extend([
            W::LocalGet(3),
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(2),
            W::I32GtU,
        ]);
        fail_if(Builtin::Crypto(InvalidParameter), linker, code);
        code.extend([W::LocalGet(3), W::I32Const(3), W::I32Ne]);
        fail_if(Builtin::Crypto(NoAlgorithm), linker, code);
        nonnull_with(1, Builtin::Crypto(InvalidKey), linker, code);
        nonnull_with(2, ARGUMENT, linker, code);
    }
    native(class, code);
    code.extend([
        W::I32Const(action),
        W::LocalGet(input),
        cast(bytes),
        W::I32Const(0),
    ]);
    array_length(input, bytes, code);
    code.extend([NULL, W::I32Const(0), W::I32Const(0), W::I32Const(0)]);
    finish_transfer(bytes, status, result, count, linker, code);
    if wrap {
        code.push(W::LocalGet(result));
    } else {
        array_length(result, bytes, code);
        code.push(W::I32Eqz);
        fail_if(ARGUMENT, linker, code);
        code.extend([
            W::LocalGet(result),
            W::LocalGet(2),
            W::StructNew(instance(SecretKeySpec, linker)),
        ]);
    }
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}
