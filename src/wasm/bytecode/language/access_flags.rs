//! Java enums for interpreting classfile access flags.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::{
        access_flags::{FLAG_NAMES, FORMATS, LOCATIONS, Query},
        classfile::STATIC,
    },
    wasm::{
        archive_runtime::Import,
        bytecode::{
            collections,
            documents::{field, nonnull, virtual_call},
            enums,
            exceptions::{self, Builtin},
            link::{Linker, NULL_REF},
        },
    },
};

use super::layer::factory;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Flag,
    Location,
    Format,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Self::Flag => "java/lang/reflect/AccessFlag",
            Self::Location => "java/lang/reflect/AccessFlag$Location",
            Self::Format => "java/lang/reflect/ClassFileFormatVersion",
        }
    }

    fn builtin(self) -> Builtin {
        Builtin::Language(super::Class::Access(self))
    }

    pub fn names(self, release: u16) -> &'static [&'static str] {
        match self {
            Self::Flag => FLAG_NAMES,
            Self::Location => LOCATIONS,
            Self::Format => &FORMATS[..=usize::from(release)],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Values(Class, bool),
    Mask,
    Source,
    Locations(bool),
    Select(bool),
    LocationFlags { mask_only: bool, version: bool },
    Major,
    Latest,
    FromMajor,
    FromRuntime,
    RuntimeVersion,
}

use Class::{Flag, Format, Location};

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Flag, "values", "()[Ljava/lang/reflect/AccessFlag;") => Self::Values(Flag, false),
        (Flag, "valueOf", "(Ljava/lang/String;)Ljava/lang/reflect/AccessFlag;") => Self::Values(Flag, true),
        (Location, "values", "()[Ljava/lang/reflect/AccessFlag$Location;") => Self::Values(Location, false),
        (Location, "valueOf", "(Ljava/lang/String;)Ljava/lang/reflect/AccessFlag$Location;") => Self::Values(Location, true),
        (Format, "values", "()[Ljava/lang/reflect/ClassFileFormatVersion;") => Self::Values(Format, false),
        (Format, "valueOf", "(Ljava/lang/String;)Ljava/lang/reflect/ClassFileFormatVersion;") => Self::Values(Format, true),
        (Flag, "mask", "()I") => Self::Mask,
        (Flag, "sourceModifier", "()Z") => Self::Source,
        (Flag, "locations", "()Ljava/util/Set;") => Self::Locations(false),
        (Flag, "locations", "(Ljava/lang/reflect/ClassFileFormatVersion;)Ljava/util/Set;") => Self::Locations(true),
        (Flag, "maskToAccessFlags", "(ILjava/lang/reflect/AccessFlag$Location;)Ljava/util/Set;") => Self::Select(false),
        (Flag, "maskToAccessFlags", "(ILjava/lang/reflect/AccessFlag$Location;Ljava/lang/reflect/ClassFileFormatVersion;)Ljava/util/Set;") => Self::Select(true),
        (Location, "flagsMask", "()I") => Self::LocationFlags { mask_only: true, version: false },
        (Location, "flagsMask", "(Ljava/lang/reflect/ClassFileFormatVersion;)I") => Self::LocationFlags { mask_only: true, version: true },
        (Location, "flags", "()Ljava/util/Set;") => Self::LocationFlags { mask_only: false, version: false },
        (Location, "flags", "(Ljava/lang/reflect/ClassFileFormatVersion;)Ljava/util/Set;") => Self::LocationFlags { mask_only: false, version: true },
        (Format, "major", "()I") => Self::Major,
        (Format, "latest", "()Ljava/lang/reflect/ClassFileFormatVersion;") => Self::Latest,
        (Format, "fromMajor", "(I)Ljava/lang/reflect/ClassFileFormatVersion;") => Self::FromMajor,
        (Format, "valueOf", "(Ljava/lang/Runtime$Version;)Ljava/lang/reflect/ClassFileFormatVersion;") => Self::FromRuntime,
        (Format, "runtimeVersion", "()Ljava/lang/Runtime$Version;") => Self::RuntimeVersion,
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::LocationFlags { .. } | Self::Select(true)) {
            25
        } else {
            20
        }
    }

    pub fn flags(self) -> u16 {
        if matches!(
            self,
            Self::Values(..) | Self::Select(_) | Self::Latest | Self::FromMajor | Self::FromRuntime
        ) {
            STATIC
        } else {
            0
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let release = linker.classes.target_release();
        match self {
            Self::Values(kind, by_name) => {
                if by_name {
                    enums::value_of(kind.builtin(), linker, code);
                } else {
                    enums::values(kind.builtin(), linker, code)?;
                }
            }
            Self::Mask | Self::Source | Self::Locations(_) => {
                let version = matches!(self, Self::Locations(true));
                nonnull(0, linker, code);
                if version {
                    nonnull(1, linker, code);
                }
                let operation = match self {
                    Self::Mask => Query::Mask,
                    Self::Source => Query::SourceModifier,
                    _ => Query::Locations,
                };
                start(operation, linker, code);
                field(class, 1, 0, code);
                format(version.then_some(1), linker, code);
                finish(W::I32Const(0), linker, code);
                if matches!(self, Self::Locations(_)) {
                    return set_from_bits(1 + u32::from(version), Location, linker, code);
                }
            }
            Self::Select(version) => {
                nonnull(1, linker, code);
                if version {
                    nonnull(2, linker, code);
                }
                let location = linker.classes.load_builtin(Location.builtin());
                for operation in [Query::Unmatched, Query::Flags] {
                    start(operation, linker, code);
                    field(location, 1, 1, code);
                    format(version.then_some(2), linker, code);
                    finish(W::LocalGet(0), linker, code);
                    if matches!(operation, Query::Unmatched) {
                        invalid_if(linker, code);
                    }
                }
                return set_from_bits(2 + u32::from(version), Flag, linker, code);
            }
            Self::LocationFlags { mask_only, version } => {
                nonnull(0, linker, code);
                if version {
                    nonnull(1, linker, code);
                }
                start(
                    if mask_only {
                        Query::LocationMask
                    } else {
                        Query::Flags
                    },
                    linker,
                    code,
                );
                field(class, 1, 0, code);
                format(version.then_some(1), linker, code);
                finish(W::I32Const(-1), linker, code);
                if !mask_only {
                    return set_from_bits(1 + u32::from(version), Flag, linker, code);
                }
            }
            Self::Major => {
                nonnull(0, linker, code);
                code.push(W::I32Const(45));
                field(class, 1, 0, code);
                code.extend([W::I32Const(44), W::I32Add]);
                field(class, 1, 0, code);
                code.extend([W::I32Eqz, W::Select]);
            }
            Self::Latest => {
                let id = linker.classes.load_builtin(Format.builtin());
                code.push(W::Call(linker.initialize(id)));
                code.push(W::GlobalGet(
                    linker
                        .object_constant(Format.builtin(), FORMATS[usize::from(release)])
                        .index,
                ));
            }
            Self::FromMajor | Self::FromRuntime => {
                code.push(W::LocalGet(0));
                if matches!(self, Self::FromMajor) {
                    code.extend([W::I32Const(44), W::I32Sub]);
                } else {
                    let runtime = Builtin::Language(super::Class::RuntimeVersion);
                    code.push(W::Call(virtual_call(runtime, "feature", "()I", linker)?));
                }
                code.extend([
                    W::LocalTee(1),
                    W::I32Const(1),
                    W::I32LtS,
                    W::LocalGet(1),
                    W::I32Const(i32::from(release)),
                    W::I32GtS,
                    W::I32Or,
                ]);
                invalid_if(linker, code);
                enums::values(Format.builtin(), linker, code)?;
                let array = linker.classes.reference_array().expect("format enum array");
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(array)),
                    W::LocalGet(1),
                    W::ArrayGet(array),
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::RuntimeVersion => {
                nonnull(0, linker, code);
                field(class, 1, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::I32Const(6),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                let to_string =
                    factory(Builtin::String, "valueOf", "(I)Ljava/lang/String;", linker)?;
                let parse = factory(
                    Builtin::Language(super::Class::RuntimeVersion),
                    "parse",
                    "(Ljava/lang/String;)Ljava/lang/Runtime$Version;",
                    linker,
                )?;
                code.extend([W::Call(to_string), W::Call(parse)]);
                return Ok(vec![ValType::I32]);
            }
        }
        Ok(Vec::new())
    }
}

fn start<R: Read + Seek>(operation: Query, linker: &Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(operation as i32),
        W::I32Const(i32::from(linker.classes.target_release())),
    ]);
}

fn format<R: Read + Seek>(local: Option<u32>, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    if let Some(local) = local {
        field(
            linker.classes.load_builtin(Format.builtin()),
            1,
            local,
            code,
        );
    } else {
        code.push(W::I32Const(i32::from(linker.classes.target_release())));
    }
}

fn finish<R: Read + Seek>(filter: W<'static>, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([filter, W::Call(linker.import(Import::AccessFlagQuery))]);
}

fn invalid_if<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.push(W::End);
}

fn set_from_bits<R: Read + Seek>(
    temp: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.push(W::LocalSet(temp));
    collections::from_ordinal_bits(kind.builtin(), temp, linker, code)?;
    let immutable = factory(
        Builtin::Collections(collections::Class::Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    code.push(W::Call(immutable));
    Ok(vec![ValType::I32])
}

/// Interpret the flags already stored in a real JVM structure.
pub(in crate::wasm::bytecode) fn from_field<R: Read + Seek>(
    owner: u32,
    field_index: u32,
    location: i32,
    module_open_mask: Option<i32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    start(Query::Flags, linker, code);
    code.push(W::I32Const(location));
    format(None, linker, code);
    field(owner, field_index, 0, code);
    if let Some(open) = module_open_mask {
        code.extend([W::I32Const(0x9000), W::I32And]);
        field(owner, field_index, 0, code);
        code.extend([
            W::I32Const(open),
            W::I32And,
            W::I32Eqz,
            W::I32Eqz,
            W::I32Const(5),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    code.push(W::Call(linker.import(Import::AccessFlagQuery)));
    set_from_bits(1, Flag, linker, code)
}
