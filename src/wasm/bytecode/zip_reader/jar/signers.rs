//! Preserve JarEntry signer metadata after the verified stream reaches EOF.

use wasm_encoder::{HeapType, RefType};

use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections, crypto, instant::static_call, security_domain::Class as Security,
        streams::Class as Streams,
    },
};

const CERTIFICATES: &str = "[Ljava/security/cert/Certificate;";
const CHAINS: &str = "[[Ljava/security/cert/Certificate;";
const SIGNERS: &str = "[Ljava/security/CodeSigner;";
const OWNER: u32 = 1;
const HANDLE: u32 = 2;
const DATA: u32 = 3;
const INDEX: u32 = 4;
const RESULT: u32 = 5;

const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);

fn load<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<(u32, u32)> {
    let jar = linker.classes.load_builtin(JAR);
    let string = linker.classes.load_builtin(Builtin::String);
    let entry = linker.classes.load_builtin(ZIP_ENTRY);
    let chars = linker.classes.load("[C")?;
    let outer = linker.classes.load(CHAINS)?;
    let inner = linker.classes.load(CERTIFICATES)?;
    let native = linker.builtin_instance(Builtin::Crypto(crypto::Class::CertificateImpl));
    field(class, SIGNER_CHAINS, 0, code);
    code.extend([W::LocalTee(DATA), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, ENTRY_OWNER, 0, code);
    code.extend([
        W::LocalTee(OWNER),
        W::RefTestNonNull(HeapType::Concrete(jar)),
        W::I32Eqz,
    ]);
    return_absent(code);
    field(jar, SIGNING_HANDLE, OWNER, code);
    code.extend([W::LocalTee(HANDLE), W::RefIsNull, W::If(BlockType::Empty)]);
    signing_info(class, linker, code)?;
    code.extend([W::Return, W::End]);
    code.extend([W::LocalGet(HANDLE), W::RefAsNonNull]);
    field(entry, entry::NAME, 0, code);
    code.extend([
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
        W::I32Const(0),
        W::ArrayNewDefault(outer),
        W::I32Const(0),
        W::ArrayNewDefault(inner),
        W::StructNewDefault(native),
        W::Call(linker.import(Import::JarFileSignerChains)),
        W::LocalTee(DATA),
        W::RefIsNull,
    ]);
    return_absent(code);
    set(class, 0, SIGNER_CHAINS, [W::LocalGet(DATA)], code);
    code.push(W::End);
    Ok((outer, inner))
}

fn return_absent(code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
}

const OFFSET: u32 = 6;
const CHAIN: u32 = 7;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    signers: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (outer, inner) = load(class, linker, code)?;
    if signers {
        field(class, CODE_SIGNERS, 0, code);
        code.extend([W::LocalTee(RESULT), W::RefIsNull, W::If(BlockType::Empty)]);
        code_signers(class, outer, linker, code)?;
        set(class, 0, CODE_SIGNERS, [W::LocalGet(RESULT)], code);
        code.push(W::End);
        let array = linker.classes.load(SIGNERS)?;
        crypto::clone_array(array, RESULT, OWNER, OFFSET, false, code);
        code.push(W::LocalGet(OWNER));
    } else {
        flatten(outer, inner, code);
        code.push(W::LocalGet(RESULT));
    }
    Ok(vec![
        PAYLOAD,
        EXTERN,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn each(outer: u32, code: &mut Vec<W<'static>>, body: impl FnOnce(&mut Vec<W<'static>>)) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(DATA),
        cast(outer),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(DATA),
        cast(outer),
        W::LocalGet(INDEX),
        W::ArrayGet(outer),
        W::LocalSet(CHAIN),
    ]);
    body(code);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn flatten(outer: u32, inner: u32, code: &mut Vec<W<'static>>) {
    each(outer, code, |code| {
        code.extend([
            W::LocalGet(OFFSET),
            W::LocalGet(CHAIN),
            cast(inner),
            W::ArrayLen,
            W::I32Add,
            W::LocalSet(OFFSET),
        ]);
    });
    code.extend([
        W::LocalGet(OFFSET),
        W::ArrayNewDefault(inner),
        W::LocalSet(RESULT),
        W::I32Const(0),
        W::LocalSet(OFFSET),
    ]);
    each(outer, code, |code| {
        code.extend([
            W::LocalGet(RESULT),
            cast(inner),
            W::LocalGet(OFFSET),
            W::LocalGet(CHAIN),
            cast(inner),
            W::I32Const(0),
            W::LocalGet(CHAIN),
            cast(inner),
            W::ArrayLen,
            W::ArrayCopy {
                array_type_index_dst: inner,
                array_type_index_src: inner,
            },
            W::LocalGet(OFFSET),
            W::LocalGet(CHAIN),
            cast(inner),
            W::ArrayLen,
            W::I32Add,
            W::LocalSet(OFFSET),
        ]);
    });
}

fn code_signers<R: Read + Seek>(
    caller: u32,
    outer: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const FACTORY: Builtin = Builtin::Crypto(crypto::Class::CertificateFactory);
    const SIGNER: Builtin = Builtin::SecurityDomain(Security::CodeSigner);
    let (signer, init) = collections::constructor(
        caller,
        SIGNER,
        "(Ljava/security/cert/CertPath;Ljava/security/Timestamp;)V",
        linker,
    )?;
    let list = static_call(
        caller,
        Builtin::Streams(Streams::Arrays),
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let factory = static_call(
        caller,
        FACTORY,
        "getInstance",
        "(Ljava/lang/String;)Ljava/security/cert/CertificateFactory;",
        linker,
    )?;
    let path = virtual_call(
        FACTORY,
        "generateCertPath",
        "(Ljava/util/List;)Ljava/security/cert/CertPath;",
        linker,
    )?;
    let array = linker.classes.load(SIGNERS)?;
    code.extend([
        W::Call(crate::wasm::bytecode::concat::word("X.509", linker)),
        W::Call(factory),
        W::LocalSet(OWNER),
        W::LocalGet(DATA),
        cast(outer),
        W::ArrayLen,
        W::ArrayNewDefault(array),
        W::LocalSet(RESULT),
    ]);
    each(outer, code, |code| {
        code.extend([
            W::LocalGet(RESULT),
            cast(array),
            W::LocalGet(INDEX),
            W::StructNewDefault(signer),
            W::LocalTee(8),
            W::LocalGet(OWNER),
            W::LocalGet(CHAIN),
            W::Call(list),
            W::Call(path),
            W::RefNull(NULL_REF),
            W::Call(init),
            W::LocalGet(8),
            W::ArraySet(array),
        ]);
    });
    Ok(())
}
