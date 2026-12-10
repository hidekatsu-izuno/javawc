//! Sequential JAR entries and leading manifest handling over ZipInputStream.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PRIVATE, PROTECTED, PUBLIC};

use super::super::{
    concat::word,
    documents::{self, field, virtual_call},
    exceptions::{self, PAYLOAD},
    link::NULL_REF,
    resource::filter::IN,
};
use super::{Builtin, Class, Linker, input, jar, set};

mod verification;

const JAR: Builtin = Builtin::ZipReader(Class::JarInput);
const JAR_ENTRY: Builtin = Builtin::ZipReader(Class::JarEntry);
const ZIP: Builtin = Builtin::ZipReader(Class::Input);
const ZIP_ENTRY: Builtin = Builtin::ZipReader(Class::Entry);
const MANIFEST: Builtin = Builtin::ZipReader(Class::Manifest);
const BYTES_OUT: Builtin = Builtin::Document(documents::Class::ByteArrayOutput);
const INIT: &str = "(Ljava/io/InputStream;)V";
const INIT_VERIFY: &str = "(Ljava/io/InputStream;Z)V";
const NEXT: &str = "()Ljava/util/zip/ZipEntry;";
const NEXT_JAR: &str = "()Ljava/util/jar/JarEntry;";
const CREATE: &str = "(Ljava/lang/String;)Ljava/util/zip/ZipEntry;";
const RANGE: &str = "([BII)I";
const GET_MANIFEST: &str = "()Ljava/util/jar/Manifest;";
const CHECK_MANIFEST: &str = "(Ljava/util/jar/JarEntry;)Ljava/util/jar/JarEntry;";
const MANIFEST_PATH: &str = "META-INF/MANIFEST.MF";
const META_INF: &str = "META-INF/";

const MANIFEST_SLOT: u32 =
    IN + 1 + super::inflating::FIELDS.len() as u32 + input::FIELDS.len() as u32;
const FIRST: u32 = MANIFEST_SLOT + 1;
const TRY_MANIFEST: u32 = MANIFEST_SLOT + 2;
const VERIFY: u32 = MANIFEST_SLOT + 3;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    verification::EXTERN,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Manifest,
    CheckManifest,
    Next,
    NextJar,
    Read,
    Create,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::JarInput, "<init>", INIT | INIT_VERIFY) => Self::Init(descriptor == INIT_VERIFY),
        (Class::JarInput, "getManifest", GET_MANIFEST) => Self::Manifest,
        (Class::JarInput, "checkManifest", CHECK_MANIFEST) => Self::CheckManifest,
        (Class::JarInput, "getNextEntry", NEXT) => Self::Next,
        (Class::JarInput, "getNextJarEntry", NEXT_JAR) => Self::NextJar,
        (Class::JarInput, "read", RANGE) => Self::Read,
        (Class::JarInput, "createZipEntry", CREATE) => Self::Create,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Create => PROTECTED,
            Self::CheckManifest => PRIVATE,
            _ => PUBLIC,
        }
    }

    pub(super) fn throws_io(self) -> bool {
        !matches!(self, Self::Manifest | Self::Create)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(explicit) => initialize(class, explicit, linker, code),
            Self::Manifest => {
                field(class, MANIFEST_SLOT, 0, code);
                Ok(vec![])
            }
            Self::CheckManifest => check_manifest(class, linker, code),
            Self::Next => next(class, linker, code),
            Self::NextJar => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(JAR, "getNextEntry", NEXT, linker)?),
                ]);
                let entry = linker.classes.load_builtin(JAR_ENTRY);
                linker.checked_cast(entry, 1, code);
                Ok(vec![PAYLOAD])
            }
            Self::Read => verification::read(class, linker, code),
            Self::Create => create(class, linker, code),
        }
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !explicit {
        let init = construct(class, JAR, INIT_VERIFY, class, linker)?.1;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::I32Const(1),
            W::Call(init),
        ]);
        return Ok(vec![]);
    }
    let init = construct(class, ZIP, INIT, class, linker)?.1;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(init)]);
    set(class, 0, VERIFY, [W::LocalGet(2)], code);

    const ENTRY: u32 = 3;
    base_next(class, ENTRY, linker, code)?;
    code.extend([
        W::LocalSet(ENTRY),
        W::Block(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    let name = virtual_call(ZIP_ENTRY, "getName", "()Ljava/lang/String;", linker)?;
    code.extend([W::LocalGet(ENTRY), W::Call(name)]);
    equal_name(META_INF, linker, code)?;
    code.extend([W::I32Eqz, W::BrIf(0)]);
    base_next(class, ENTRY, linker, code)?;
    code.extend([W::LocalSet(ENTRY), W::End]);
    let check = special(class, JAR, "checkManifest", CHECK_MANIFEST, linker)?;
    set(
        class,
        0,
        FIRST,
        [W::LocalGet(0), W::LocalGet(ENTRY), W::Call(check)],
        code,
    );
    Ok(vec![PAYLOAD])
}

fn check_manifest<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 1;
    const NEW_MANIFEST: u32 = 2;
    const DATA: u32 = 3;
    const COUNT: u32 = 4;
    let name = virtual_call(ZIP_ENTRY, "getName", "()Ljava/lang/String;", linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(ENTRY),
        W::Call(name),
    ]);
    equal_name(MANIFEST_PATH, linker, code)?;
    code.extend([W::I32Eqz, W::BrIf(0)]);

    let (manifest, init) = allocate(class, MANIFEST, "()V", linker)?;
    code.extend([
        W::StructNewDefault(manifest),
        W::LocalTee(NEW_MANIFEST),
        W::Call(init),
    ]);
    set(class, 0, MANIFEST_SLOT, [W::LocalGet(NEW_MANIFEST)], code);

    let modern = linker.classes.target_release() >= 9;
    if modern {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::InputStream,
                "readAllBytes",
                "()[B",
                linker,
            )?),
        ]);
    } else {
        // Java 8 has no public InputStream.readAllBytes.
        let (output, init) = allocate(class, BYTES_OUT, "()V", linker)?;
        let bytes = linker.classes.load("[B")?;
        let write = virtual_call(BYTES_OUT, "write", "([BII)V", linker)?;
        let read = virtual_call(JAR, "read", RANGE, linker)?;
        let finish = virtual_call(BYTES_OUT, "toByteArray", "()[B", linker)?;
        code.extend([
            W::StructNewDefault(output),
            W::LocalTee(NEW_MANIFEST),
            W::Call(init),
            W::I32Const(8192),
            W::ArrayNewDefault(bytes),
            W::LocalSet(DATA),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(DATA),
            W::I32Const(0),
            W::I32Const(8192),
            W::Call(read),
            W::LocalTee(COUNT),
            W::I32Const(-1),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(NEW_MANIFEST),
            W::LocalGet(DATA),
            W::I32Const(0),
            W::LocalGet(COUNT),
            W::Call(write),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(NEW_MANIFEST),
            W::Call(finish),
        ]);
    }
    code.push(W::LocalSet(DATA));
    verification::initialize(class, DATA, linker, code)?;
    let (input, init) = allocate(class, Builtin::ByteArrayInputStream, "([B)V", linker)?;
    code.extend([
        W::StructNewDefault(input),
        W::LocalTee(NEW_MANIFEST),
        W::LocalGet(DATA),
        W::Call(init),
    ]);
    field(class, MANIFEST_SLOT, 0, code);
    code.extend([
        W::LocalGet(NEW_MANIFEST),
        W::Call(virtual_call(MANIFEST, "read", INIT, linker)?),
        W::LocalGet(0),
        W::Call(virtual_call(ZIP, "closeEntry", "()V", linker)?),
    ]);
    base_next(class, ENTRY, linker, code)?;
    code.push(W::LocalSet(ENTRY));
    if linker.classes.target_release() >= 25 {
        code.extend([
            W::LocalGet(ENTRY),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(ENTRY),
            W::Call(name),
        ]);
        equal_name(MANIFEST_PATH, linker, code)?;
        code.extend([W::I32Eqz, W::BrIf(0)]);
        set(class, 0, VERIFY, [W::I32Const(0)], code);
    }
    code.extend([W::End, W::LocalGet(ENTRY)]);
    Ok(if modern {
        vec![PAYLOAD; 2]
    } else {
        vec![PAYLOAD, PAYLOAD, ValType::I32]
    })
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 1;
    field(class, FIRST, 0, code);
    code.extend([W::LocalTee(ENTRY), W::RefIsNull, W::If(BlockType::Empty)]);
    base_next(class, ENTRY, linker, code)?;
    code.push(W::LocalSet(ENTRY));
    field(class, TRY_MANIFEST, 0, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(ENTRY),
        W::Call(special(
            class,
            JAR,
            "checkManifest",
            CHECK_MANIFEST,
            linker,
        )?),
        W::LocalSet(ENTRY),
    ]);
    set(class, 0, TRY_MANIFEST, [W::I32Const(0)], code);
    code.extend([
        W::End,
        W::Else,
        W::LocalGet(ENTRY),
        W::Call(virtual_call(
            ZIP_ENTRY,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
    ]);
    equal_name("META-INF/INDEX.LIST", linker, code)?;
    code.push(W::If(BlockType::Empty));
    set(class, 0, TRY_MANIFEST, [W::I32Const(1)], code);
    code.push(W::End);
    set(class, 0, FIRST, [W::RefNull(NULL_REF)], code);
    code.push(W::End);
    verification::begin(class, ENTRY, linker, code)?;
    code.push(W::LocalGet(ENTRY));
    Ok(vec![PAYLOAD, verification::EXTERN, ValType::I32])
}

fn create<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (entry, init) = allocate(class, JAR_ENTRY, "(Ljava/lang/String;)V", linker)?;
    code.extend([
        W::StructNewDefault(entry),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(init),
    ]);
    field(class, MANIFEST_SLOT, 0, code);
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let section = virtual_call(
        MANIFEST,
        "getAttributes",
        "(Ljava/lang/String;)Ljava/util/jar/Attributes;",
        linker,
    )?;
    set(
        entry,
        2,
        jar::ENTRY_OWNER,
        [W::LocalGet(3), W::LocalGet(1), W::Call(section)],
        code,
    );
    code.extend([W::End, W::LocalGet(2)]);
    Ok(vec![PAYLOAD; 2])
}

// Name comparisons receive the actual entry name on the operand stack.
fn equal_name<R: Read + Seek>(
    expected: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(word(expected, linker)),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
    ]);
    Ok(())
}

fn base_next<R: Read + Seek>(
    class: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(special(class, ZIP, "getNextEntry", NEXT, linker)?),
    ]);
    let entry = linker.classes.load_builtin(JAR_ENTRY);
    linker.checked_cast(entry, scratch, code);
    Ok(())
}

fn special<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .special_call(
            caller,
            &MethodRef {
                class: owner.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}

fn allocate<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(builtin);
    construct(caller, builtin, descriptor, class, linker)
}

fn construct<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    receiver: u32,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let owner = linker.classes.load_builtin(builtin);
    let target = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let init = linker
        .construct(caller, &target, owner, receiver)?
        .context("JAR input constructor")?;
    Ok((owner, init))
}
