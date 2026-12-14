//! java.lang.reflect.Member declarations and access flag selection.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::Instruction as W;

use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        classes::OBJECT,
        exceptions::Builtin,
        language::{self, access_flags},
        link::Linker,
    },
};

pub(super) const ACCESSORS: [(&str, &str); 4] = [
    ("getDeclaringClass", "()Ljava/lang/Class;"),
    ("getName", "()Ljava/lang/String;"),
    ("getModifiers", "()I"),
    ("isSynthetic", "()Z"),
];
pub(super) const ACCESS_FLAGS: (&str, &str) = ("accessFlags", "()Ljava/util/Set;");

pub(in crate::wasm::bytecode) fn abstract_declaration(
    owner: Builtin,
    name: &str,
    descriptor: &str,
) -> bool {
    (owner == Builtin::ReflectMember || owner == Builtin::Executable && name != "isSynthetic")
        && ACCESSORS.contains(&(name, descriptor))
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Location {
    Field,
    Method,
    Class,
    InnerClass,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Flags {
    initialize: u32,
    locations: [u32; 4],
    select: u32,
    format: Option<u32>,
    pub(in crate::wasm::bytecode) major: u16,
}

impl Flags {
    pub(in crate::wasm::bytecode) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let release = linker.classes.target_release();
        let location = builtin(access_flags::Class::Location);
        let location_id = linker.classes.load_builtin(location);
        let initialize = linker.initialize(location_id);
        let locations = ["FIELD", "METHOD", "CLASS", "INNER_CLASS"]
            .map(|name| linker.object_constant(location, name).index);
        let format = if release >= 25 {
            Some(static_call(
                builtin(access_flags::Class::Format),
                "fromMajor",
                "(I)Ljava/lang/reflect/ClassFileFormatVersion;",
                linker,
            )?)
        } else {
            None
        };
        let descriptor = if format.is_some() {
            "(ILjava/lang/reflect/AccessFlag$Location;Ljava/lang/reflect/ClassFileFormatVersion;)Ljava/util/Set;"
        } else {
            "(ILjava/lang/reflect/AccessFlag$Location;)Ljava/util/Set;"
        };
        let select = static_call(
            builtin(access_flags::Class::Flag),
            "maskToAccessFlags",
            descriptor,
            linker,
        )?;
        Ok(Self {
            initialize,
            locations,
            select,
            format,
            major: release + 44,
        })
    }

    pub(in crate::wasm::bytecode) fn select(
        self,
        location: Location,
        major: impl IntoIterator<Item = W<'static>>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::Call(self.initialize),
            W::GlobalGet(self.locations[location as usize]),
        ]);
        if let Some(format) = self.format {
            code.extend(major);
            code.push(W::Call(format));
        }
        code.push(W::Call(self.select));
    }
}

fn builtin(class: access_flags::Class) -> Builtin {
    Builtin::Language(language::Class::Access(class))
}

fn static_call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        OBJECT,
        &MethodRef {
            class: owner.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
