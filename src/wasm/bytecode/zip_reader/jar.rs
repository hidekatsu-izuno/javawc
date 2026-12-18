//! JarFile manifests and JarEntry metadata on top of the ZIP runtime.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        documents::{cast, field, virtual_call},
        exceptions::{self, PAYLOAD},
        link::NULL_REF,
    },
};

use super::{Builtin, Class, Linker, entry, file, jar_version, set};

mod signers;

const ZIP_ENTRY: Builtin = Builtin::ZipReader(Class::Entry);
const JAR: Builtin = Builtin::ZipReader(Class::JarFile);
const MANIFEST: Builtin = Builtin::ZipReader(Class::Manifest);
const ATTRIBUTES_TYPE: Builtin = Builtin::ZipReader(Class::Attributes);
const INPUT: &str = "(Ljava/io/InputStream;)V";
const GET_MANIFEST: &str = "()Ljava/util/jar/Manifest;";
const ATTRIBUTES: &str = "()Ljava/util/jar/Attributes;";
const SECTION: &str = "(Ljava/lang/String;)Ljava/util/jar/Attributes;";

pub(super) const CACHED_MANIFEST: u32 = file::FILE_FIELDS.len() as u32;
pub(super) const ENTRY_OWNER: u32 = entry::FIELDS.len() as u32;
pub(super) const LOGICAL_NAME: u32 = ENTRY_OWNER + 1;
pub(super) const SIGNER_CHAINS: u32 = ENTRY_OWNER + 2;
const CODE_SIGNERS: u32 = ENTRY_OWNER + 3;
pub(super) const PHYSICAL_INDEX: u32 = ENTRY_OWNER + 4;
pub(super) const SIGNING_HANDLE: u32 = CACHED_MANIFEST + 4;
pub(in crate::wasm::bytecode) const URL_FILE: u32 = SIGNING_HANDLE + 1;
pub(super) const FILE_FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::Ref(wasm_encoder::RefType::EXTERNREF),
    ValType::I32,
];
pub(super) const ENTRY_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Manifest,
    CopyEntry(bool),
    Attributes,
    SigningInfo(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::JarFile, "getManifest", GET_MANIFEST) => Self::Manifest,
        (Class::JarEntry, "<init>", "(Ljava/util/zip/ZipEntry;)V" | "(Ljava/util/jar/JarEntry;)V") =>
            Self::CopyEntry(descriptor == "(Ljava/util/jar/JarEntry;)V"),
        (Class::JarEntry, "getAttributes", ATTRIBUTES) => Self::Attributes,
        (Class::JarEntry, "getCertificates", "()[Ljava/security/cert/Certificate;") => Self::SigningInfo(false),
        (Class::JarEntry, "getCodeSigners", "()[Ljava/security/CodeSigner;") => Self::SigningInfo(true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Manifest => manifest(class, linker, code),
            Self::CopyEntry(from_jar) => {
                entry::copy(class, linker, code);
                if from_jar {
                    let source = linker
                        .classes
                        .load_builtin(Builtin::ZipReader(Class::JarEntry));
                    for slot in [SIGNER_CHAINS, CODE_SIGNERS] {
                        code.extend([W::LocalGet(0), cast(class)]);
                        field(source, slot, 1, code);
                        code.push(W::StructSet {
                            struct_type_index: class,
                            field_index: slot,
                        });
                    }
                    // Stream entries hold section attributes. File-backed entries compute them
                    // from their owner and do not transfer that owner to the copy.
                    let attrs = linker.classes.load_builtin(ATTRIBUTES_TYPE);
                    field(source, ENTRY_OWNER, 1, code);
                    code.push(W::LocalTee(2));
                    linker.type_test(attrs, code);
                    code.push(W::If(BlockType::Empty));
                    set(class, 0, ENTRY_OWNER, [W::LocalGet(2)], code);
                    code.push(W::End);
                }
                Ok(if from_jar { vec![PAYLOAD] } else { vec![] })
            }
            Self::Attributes => {
                field(class, ENTRY_OWNER, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                let attrs = linker.classes.load_builtin(ATTRIBUTES_TYPE);
                linker.type_test(attrs, code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Call(virtual_call(JAR, "getManifest", GET_MANIFEST, linker)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                field(class, entry::NAME, 0, code);
                code.push(W::Call(virtual_call(
                    MANIFEST,
                    "getAttributes",
                    SECTION,
                    linker,
                )?));
                Ok(vec![PAYLOAD])
            }
            Self::SigningInfo(signers) => signers::emit(class, signers, linker, code),
        }
    }
}

fn signing_info<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const OWNER: u32 = 1;
    const SIGNED: u32 = 4;
    const FAILURE: u32 = 3;
    let jar = linker.classes.load_builtin(JAR);
    code.push(W::Block(BlockType::Empty));
    field(class, ENTRY_OWNER, 0, code);
    code.push(W::LocalTee(OWNER));
    linker.type_test(jar, code);
    code.extend([W::I32Eqz, W::BrIf(0)]);
    field(jar, jar_version::VERIFY, OWNER, code);
    code.extend([W::I32Eqz, W::BrIf(0)]);
    field(jar, CACHED_MANIFEST, OWNER, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::BrIf(0)]);
    file::ensure_open(jar, OWNER, linker, code);
    jar_version::scan_signatures(jar, OWNER, SIGNED, linker, code);
    code.extend([W::I32Eqz, W::BrIf(0)]);

    // Matching JarFile's lazy metadata lookup preserves errors before any entry is decoded.
    let manifest = virtual_call(JAR, "getManifest", GET_MANIFEST, linker)?;
    exceptions::open_catch(code);
    code.extend([W::LocalGet(OWNER), W::Call(manifest), W::Drop, W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(FAILURE));
    let io = linker.exception(Builtin::IOException);
    linker.type_test(io, code);
    code.push(W::If(BlockType::Empty));
    let runtime = linker.exception(Builtin::RuntimeException);
    exceptions::wrap_cause(runtime, FAILURE, linker, code)?;
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(())
}

fn manifest<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 1;
    const STREAM_LOCAL: u32 = 2;
    const MANIFEST_LOCAL: u32 = 3;
    const FAILURE: u32 = 4;
    const INDEX: u32 = 5;
    file::ensure_open(class, 0, linker, code);
    field(class, CACHED_MANIFEST, 0, code);
    code.extend([
        W::LocalTee(MANIFEST_LOCAL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(MANIFEST_LOCAL),
        W::Return,
        W::End,
    ]);
    let boot = linker.classes.separate_application_loader();
    if boot {
        // Each directory inherits its containing ZIP's manifest. It is not
        // a physical entry of the directory or necessarily a system resource.
        field(class, URL_FILE, 0, code);
        code.extend([
            W::I32Const(7),
            W::I32And,
            W::I32Const(4),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        directory_manifest(class, 6, linker, code)?;
        code.extend([W::LocalSet(STREAM_LOCAL), W::Else]);
    }
    file::jar_info(class, 0, code, linker);
    code.extend([
        W::Drop,
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    let metadata = file::metadata(
        class,
        0,
        INDEX,
        6 + u32::from(boot),
        true,
        None,
        linker,
        code,
    )?;
    code.extend([
        W::LocalSet(ENTRY),
        W::LocalGet(0),
        W::LocalGet(ENTRY),
        W::Call(super::jar_version::raw_stream(class, linker)?),
        W::LocalSet(STREAM_LOCAL),
    ]);
    if boot {
        code.push(W::End);
    }
    let manifest = linker.builtin_instance(MANIFEST);
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: MANIFEST.name().into(),
                name: "<init>".into(),
                descriptor: INPUT.into(),
            },
            manifest,
            manifest,
        )?
        .context("missing Manifest input constructor")?;
    let close = virtual_call(Builtin::InputStream, "close", "()V", linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::StructNewDefault(manifest),
        W::LocalTee(MANIFEST_LOCAL),
        W::LocalGet(STREAM_LOCAL),
        W::Call(constructor),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(FAILURE),
        W::LocalGet(STREAM_LOCAL),
        W::Call(close),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(STREAM_LOCAL),
        W::Call(close),
    ]);
    set(
        class,
        0,
        CACHED_MANIFEST,
        [W::LocalGet(MANIFEST_LOCAL)],
        code,
    );
    code.push(W::LocalGet(MANIFEST_LOCAL));
    let mut locals = vec![PAYLOAD; 4];
    locals.push(ValType::I32);
    if boot {
        locals.push(ValType::I64);
    }
    locals.extend(metadata);
    Ok(locals)
}

fn directory_manifest<R: Read + Seek>(
    class: u32,
    range: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::standard;
    use crate::wasm::archive_runtime::{Import, resources::Payload};
    let mut payload = Payload::default();
    let mut offsets = std::collections::HashMap::new();
    let mut archives = Vec::new();
    for (path, bytes) in linker.classes.boot_directory_manifests()? {
        let span = if let Some(&span) = offsets.get(&bytes) {
            span
        } else {
            let start = i64::from(payload.offset());
            payload.bytes(&mut linker.resources, &bytes)?;
            let span = start | (i64::from(payload.offset()) << 32);
            offsets.insert(bytes, span);
            span
        };
        archives.push((Some(path), span));
    }
    let key = payload.finish(&mut linker.resources)?;
    let index = linker
        .resources
        .jar_urls(archives, true, &Default::default(), |_| false)?;
    let stream = linker.builtin_instance(Builtin::ArchiveInputStream);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.push(W::I64Const(index));
    field(class, 0, 0, code);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::Call(linker.import(Import::JarUrlLookup)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalTee(range),
        W::I32WrapI64,
        W::LocalGet(range),
        W::I32WrapI64,
        W::LocalGet(range),
        W::I64Const(32),
        W::I64ShrU,
        W::I32WrapI64,
        W::I32Const(0),
        W::I64Const(key),
        W::StructNew(stream),
    ]);
    Ok(())
}
