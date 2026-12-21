//! Parameter specifications for RSASSA-PSS.

use super::*;
use crate::wasm::bytecode::crypto::{literal, set_field};

const DIGEST: u32 = 0;
const MASK: u32 = 1;
const MASK_PARAMS: u32 = 2;
const SALT: u32 = 3;
const TRAILER: u32 = 4;

pub(in crate::wasm::bytecode) const MGF_CONSTANTS: &[&str] = &[
    "SHA1",
    "SHA224",
    "SHA256",
    "SHA384",
    "SHA512",
    "SHA512_224",
    "SHA512_256",
    "SHA3_224",
    "SHA3_256",
    "SHA3_384",
    "SHA3_512",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Op {
    Mgf,
    Pss(bool),
    Get(u32),
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (MgfParameterSpec, "<init>", "(Ljava/lang/String;)V") => Self::Mgf,
        (MgfParameterSpec, "getDigestAlgorithm", "()Ljava/lang/String;") => Self::Get(DIGEST),
        (PssParameterSpec, "<init>", "(I)V") => Self::Pss(false),
        (PssParameterSpec, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/security/spec/AlgorithmParameterSpec;II)V") => Self::Pss(true),
        (PssParameterSpec, "getDigestAlgorithm", "()Ljava/lang/String;") => Self::Get(DIGEST),
        (PssParameterSpec, "getMGFAlgorithm", "()Ljava/lang/String;") => Self::Get(MASK),
        (PssParameterSpec, "getMGFParameters", "()Ljava/security/spec/AlgorithmParameterSpec;") => Self::Get(MASK_PARAMS),
        (PssParameterSpec, "getSaltLength", "()I") => Self::Get(SALT),
        (PssParameterSpec, "getTrailerField", "()I") => Self::Get(TRAILER),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Mgf => {
                nonnull(1, linker, code);
                set_field(class, DIGEST, [W::LocalGet(1)], code);
            }
            Self::Get(index) => field(class, index, 0, code),
            Self::Pss(full) => {
                let salt = if full { 4 } else { 1 };
                if full {
                    nonnull(1, linker, code);
                    nonnull(2, linker, code);
                    code.extend([W::LocalGet(5), W::I32Const(0), W::I32LtS]);
                    fail_if(ARGUMENT, linker, code);
                }
                code.extend([W::LocalGet(salt), W::I32Const(0), W::I32LtS]);
                fail_if(ARGUMENT, linker, code);
                if full {
                    for index in 0..5 {
                        set_field(class, index, [W::LocalGet(index + 1)], code);
                    }
                } else {
                    set_field(class, DIGEST, [literal("SHA-1", linker)], code);
                    set_field(class, MASK, [literal("MGF1", linker)], code);
                    set_field(class, MASK_PARAMS, default_mask(linker), code);
                    set_field(class, SALT, [W::LocalGet(salt)], code);
                    set_field(class, TRAILER, [W::I32Const(1)], code);
                }
            }
        }
        Ok(vec![])
    }
}

fn default_mask<R: Read + Seek>(linker: &mut Linker<R>) -> [W<'static>; 2] {
    let mask = linker.object_constant(Builtin::Crypto(MgfParameterSpec), "SHA1");
    [
        W::Call(linker.initialize(mask.owner)),
        W::GlobalGet(mask.index),
    ]
}

pub(in crate::wasm::bytecode) fn emit_constant<R: Read + Seek>(
    kind: Class,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if kind == MgfParameterSpec {
        let digest = if let Some(size) = name.strip_prefix("SHA3_") {
            format!("SHA3-{size}")
        } else {
            format!("SHA-{}", name[3..].replace('_', "/"))
        };
        code.push(literal(&digest, linker));
    } else if kind == PSpecified {
        let bytes = linker.classes.load("[B").expect("byte array");
        code.extend([literal("PSpecified", linker), W::I32Const(0), W::ArrayNewDefault(bytes)]);
    } else if kind == OaepSpec {
        code.extend([literal("SHA-1", linker), literal("MGF1", linker)]);
        code.extend(default_mask(linker));
        let source = linker.object_constant(Builtin::Crypto(PSpecified), "DEFAULT");
        code.extend([W::Call(linker.initialize(source.owner)), W::GlobalGet(source.index)]);
    } else if kind == PssParameterSpec {
        code.extend([literal("SHA-1", linker), literal("MGF1", linker)]);
        code.extend(default_mask(linker));
        code.extend([W::I32Const(20), W::I32Const(1)]);
    } else {
        let name = match name {
            "ED25519" => "Ed25519",
            "ED448" => "Ed448",
            _ if name.starts_with("ML_") => return code.extend([literal(&name.replace('_', "-"), linker), W::StructNew(instance(kind, linker))]),
            _ => name,
        };
        code.push(literal(name, linker));
    }
    code.push(W::StructNew(instance(kind, linker)));
}

pub(super) fn set<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let error = Builtin::Crypto(InvalidParameters);
    let pss = instance(PssParameterSpec, linker);
    let mgf = instance(MgfParameterSpec, linker);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(pss)),
        W::I32Eqz,
    ]);
    fail_if(error, linker, code);
    field(pss, MASK_PARAMS, 1, code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(mgf)),
        W::I32Eqz,
    ]);
    fail_if(error, linker, code);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    native(class, code);
    for index in [DIGEST, MASK] {
        field(pss, index, 1, code);
        code.extend(standard::backing(string, chars));
    }
    field(mgf, DIGEST, 2, code);
    code.extend(standard::backing(string, chars));
    field(pss, SALT, 1, code);
    field(pss, TRAILER, 1, code);
    code.extend([
        W::Call(linker.import(Import::SignatureParams)),
        W::LocalTee(3),
        W::I32Const(sig::ALGORITHM),
        W::I32Eq,
    ]);
    fail_if(Builtin::UnsupportedOperationException, linker, code);
    code.extend([W::LocalGet(3), W::I32Const(sig::STATE), W::I32Eq]);
    fail_if(PROVIDER_ERROR, linker, code);
    code.push(W::LocalGet(3));
    fail_if(error, linker, code);
    Ok(vec![PAYLOAD, ValType::I32])
}
