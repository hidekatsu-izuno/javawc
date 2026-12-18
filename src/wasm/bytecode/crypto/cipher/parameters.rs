//! Java AlgorithmParameters objects shared with the Cipher API.

pub(in crate::wasm::bytecode::crypto) mod tls;
use super::*;
use crate::wasm::bytecode::crypto::literal;

const ALGORITHM: u32 = 0;
const KIND: u32 = 1;
const IV: u32 = 2;
const TAG_BITS: u32 = 3;
const SPEC_ERROR: Builtin = Builtin::Crypto(InvalidParameterSpec);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Op {
    Open(bool),
    Algorithm,
    InitSpec,
    Decode(bool),
    Encode(bool),
    GetSpec,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (AlgorithmParameters, "getInstance", "(Ljava/lang/String;)Ljava/security/AlgorithmParameters;") => Self::Open(false),
        (AlgorithmParameters, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/AlgorithmParameters;") => Self::Open(true),
        (AlgorithmParameters, "getAlgorithm", "()Ljava/lang/String;") => Self::Algorithm,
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
        if matches!(self, Self::Open(_)) {
            STATIC
        } else {
            FINAL
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Algorithm => {
                field(class, ALGORITHM, 0, code);
                Ok(vec![])
            }
            Self::Open(provider) => {
                let kind = if provider { 2 } else { 1 };
                let status = kind + 1;
                nonnull(0, linker, code);
                if provider {
                    nonnull_with(1, ARGUMENT, linker, code);
                    chars(1, linker, code)?;
                    code.extend([W::ArrayLen, W::I32Eqz]);
                    fail_if(ARGUMENT, linker, code);
                }
                chars(0, linker, code)?;
                if provider {
                    chars(1, linker, code)?;
                } else {
                    code.push(NULL);
                }
                code.extend([
                    W::Call(linker.import(Import::CipherParametersName)),
                    W::LocalSet(kind),
                ]);
                checked(
                    status,
                    &[
                        (jce::ALGORITHM, Builtin::Crypto(NoAlgorithm)),
                        (jce::NO_PROVIDER, Builtin::Crypto(NoProvider)),
                    ],
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(kind),
                    NULL,
                    W::I32Const(0),
                    W::StructNew(instance(AlgorithmParameters, linker)),
                ]);
                Ok(vec![ValType::I32, ValType::I32])
            }
            Self::InitSpec => init_spec(class, linker, code),
            Self::Decode(format) => decode(class, format, linker, code),
            Self::Encode(format) => {
                let bytes = linker.classes.load("[B")?;
                let output = if format { 2 } else { 1 };
                field(class, IV, 0, code);
                code.extend([W::LocalTee(output), W::RefIsNull]);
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
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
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
    code.extend([W::I32Const(jce::PARAM_GCM), W::I32GtS]);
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
