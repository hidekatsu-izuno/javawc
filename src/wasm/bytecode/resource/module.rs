//! Module-scoped access to rows in the embedded resource table.

use std::{
    collections::HashMap,
    io::{Read, Seek},
};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{
    ENTRY_ACCESS, ENTRY_MODULE, Lookup, RECORD_MATCHES, RECORD_TOTAL_COUNT, SYSTEM, Table,
    UNRESTRICTED, indexed_url, loader, lookup,
};
use crate::java::classfile::{MethodRef, ModuleDescriptor};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::Classes,
    documents::{field, nonnull},
    exceptions::{Builtin, PAYLOAD},
    language,
    link::{Linker, NULL_REF},
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Access {
    Class(Lookup),
    Module,
}

impl Access {
    pub fn method(reference: &MethodRef) -> Option<Self> {
        match (
            reference.class.as_str(),
            reference.name.as_str(),
            reference.descriptor.as_str(),
        ) {
            ("java/lang/Class", "getResource", "(Ljava/lang/String;)Ljava/net/URL;") => {
                Some(Self::Class(Lookup::Url))
            }
            (
                "java/lang/Class",
                "getResourceAsStream",
                "(Ljava/lang/String;)Ljava/io/InputStream;",
            ) => Some(Self::Class(Lookup::Stream)),
            (
                "java/lang/Module",
                "getResourceAsStream",
                "(Ljava/lang/String;)Ljava/io/InputStream;",
            ) => Some(Self::Module),
            _ => None,
        }
    }

    fn lookup(self) -> Lookup {
        match self {
            Self::Class(lookup) => lookup,
            Self::Module => Lookup::Stream,
        }
    }

    pub fn signature<R: Read + Seek>(self, linker: &mut Linker<R>) -> Signature {
        let owner = match self {
            Self::Class(_) => Builtin::Class,
            Self::Module => Builtin::Language(language::Class::Module),
        };
        Signature {
            params: vec![
                Value::Ref(linker.classes.load_builtin(owner)),
                Value::Ref(linker.runtime_string()),
            ],
            result: Some(Value::Ref(
                linker.classes.load_builtin(self.lookup().result()),
            )),
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        caller: i32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        const OWNER: u32 = 2;
        const ENTRY: u32 = 3;
        const START: u32 = 4;
        const MODULE: u32 = 5;

        nonnull(0, linker, &mut code);
        nonnull(1, linker, &mut code);
        let module = linker
            .classes
            .load_builtin(Builtin::Language(language::Class::Module));
        let mirror = linker.classes.load_builtin(Builtin::Class);
        match self {
            Self::Class(_) => field(mirror, lookup::MODULE, 0, &mut code),
            Self::Module => code.push(W::LocalGet(0)),
        }
        code.extend([
            W::LocalTee(MODULE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(module, language::module::ID, MODULE, &mut code);
        code.extend([
            W::LocalSet(OWNER),
            W::End,
            W::LocalGet(OWNER),
            W::If(BlockType::Empty),
            W::LocalGet(OWNER),
            W::LocalGet(1),
        ]);
        self.prefix(mirror, &mut code);
        code.extend([
            W::I32Const(1),
            W::Call(linker.module_resource_entry()),
            W::LocalTee(ENTRY),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        if self != Self::Module || caller != linker.classes.module_id("java.base") {
            code.extend([
                W::LocalGet(ENTRY),
                W::I32Const(caller),
                W::Call(linker.module_resource_allowed()),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
        }
        let access = self.lookup();
        if access == Lookup::Stream {
            linker
                .resource_table()?
                .open_stream(ENTRY, START, false, &mut code);
        } else {
            code.push(W::LocalGet(ENTRY));
            indexed_url(linker, &mut code);
        }
        code.extend([W::Return, W::End]);

        match self {
            Self::Class(lookup) => {
                loader::class_resource(lookup, mirror, MODULE, linker, &mut code)?
            }
            Self::Module => loader::unnamed_module_resource(module, MODULE, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new(
            [ValType::I32; 3].into_iter().chain([PAYLOAD]),
            code,
        ))
    }

    fn prefix(self, mirror: u32, code: &mut Vec<W<'static>>) {
        match self {
            Self::Class(_) => field(mirror, lookup::PACKAGE_PREFIX, 0, code),
            Self::Module => code.push(W::RefNull(NULL_REF)),
        }
    }
}

#[derive(Default)]
pub(super) struct Permissions {
    offsets: HashMap<(i32, String), i32>,
    pub callers: Vec<i32>,
}

impl Permissions {
    pub fn for_entry<R: Read + Seek>(
        &mut self,
        descriptor: Option<&ModuleDescriptor>,
        module_id: i32,
        package: Option<&str>,
        classes: &Classes<R>,
    ) -> Result<i32> {
        let Some((descriptor, package)) = descriptor.zip(package) else {
            return Ok(UNRESTRICTED);
        };
        let module = &descriptor.name;
        if !descriptor.packages.contains(package) || descriptor.opens_at_runtime(package, "") {
            return Ok(UNRESTRICTED);
        }
        let key = (module_id, package.to_owned());
        if let Some(&offset) = self.offsets.get(&key) {
            return Ok(offset);
        }
        let offset = i32::try_from(self.callers.len())?;
        let mut allowed = Vec::new();
        if classes.module_package_access(module, package, None, true) {
            allowed.push(0);
        }
        allowed.extend(
            classes
                .boot_module_names()
                .filter(|name| classes.module_package_access(module, package, Some(name), true))
                .map(|name| classes.module_id(name)),
        );
        self.callers.push(i32::try_from(allowed.len())?);
        self.callers.extend(allowed);
        self.offsets.insert(key, offset);
        Ok(offset)
    }
}

pub(super) fn resource_package(name: &[u16]) -> Option<String> {
    const CLASS_SUFFIX: &[u16] = &[
        b'.' as u16,
        b'c' as u16,
        b'l' as u16,
        b'a' as u16,
        b's' as u16,
        b's' as u16,
    ];
    let last_slash = name
        .iter()
        .rposition(|&code_unit| code_unit == u16::from(b'/'))?;
    if last_slash == 0 || last_slash + 1 == name.len() || name.ends_with(CLASS_SUFFIX) {
        return None;
    }
    Some(
        String::from_utf16(&name[..last_slash])
            .ok()?
            .replace('/', "."),
    )
}

impl Table {
    pub fn module_entry(self, search: u32) -> (Signature, Body) {
        const MODULE: u32 = 0;
        const NAME: u32 = 1;
        const PREFIX: u32 = 2;
        const NORMALIZE: u32 = 3;
        const ROW: u32 = 4;
        const END: u32 = 5;
        const MATCH: u32 = 6;
        const ENTRY: u32 = 7;

        let mut code = vec![
            W::LocalGet(NAME),
            W::LocalGet(PREFIX),
            W::I32Const(i32::from(SYSTEM)),
            W::LocalGet(NORMALIZE),
            W::Call(search),
            W::LocalTee(ROW),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ];
        self.int(self.records, ROW, RECORD_MATCHES, &mut code);
        code.push(W::LocalTee(MATCH));
        self.int(self.records, ROW, RECORD_TOTAL_COUNT, &mut code);
        code.extend([W::I32Add, W::LocalSet(END)]);
        self.entries.init(self.ints, &mut code);
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(MATCH),
            W::LocalGet(END),
            W::I32GeU,
            W::BrIf(1),
        ]);
        self.int(self.records, MATCH, 0, &mut code);
        code.push(W::LocalSet(ENTRY));
        self.int(self.entries, ENTRY, ENTRY_MODULE, &mut code);
        code.extend([
            W::LocalGet(MODULE),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(ENTRY),
            W::Return,
            W::End,
            W::LocalGet(MATCH),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(MATCH),
            W::Br(0),
            W::End,
            W::End,
            W::I32Const(-1),
            W::End,
        ]);
        (
            Signature {
                params: vec![
                    Value::Int,
                    Value::Ref(self.string),
                    Value::Ref(self.string),
                    Value::Int,
                ],
                result: Some(Value::Int),
            },
            Body::new([ValType::I32; 4], code),
        )
    }

    pub fn module_resource_allowed(self) -> (Signature, Body) {
        const ENTRY: u32 = 0;
        const CALLER: u32 = 1;
        const ACCESS: u32 = 2;
        const END: u32 = 3;

        let mut code = Vec::new();
        self.entries.init(self.ints, &mut code);
        self.int(self.entries, ENTRY, ENTRY_ACCESS, &mut code);
        code.extend([
            W::LocalTee(ACCESS),
            W::I32Const(UNRESTRICTED),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::LocalGet(ACCESS),
            W::I32Const(self.module_permissions),
            W::I32Add,
            W::LocalTee(ACCESS),
        ]);
        self.int(self.entries, ACCESS, 0, &mut code);
        code.extend([
            W::I32Add,
            W::LocalSet(END),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(ACCESS),
            W::LocalGet(END),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ACCESS),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(ACCESS),
        ]);
        self.int(self.entries, ACCESS, 0, &mut code);
        code.extend([
            W::LocalGet(CALLER),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::Br(0),
            W::End,
            W::End,
            W::I32Const(0),
            W::End,
        ]);
        (
            Signature {
                params: vec![Value::Int; 2],
                result: Some(Value::Int),
            },
            Body::new([ValType::I32; 2], code),
        )
    }

    pub fn module_names<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        const MODULE: u32 = 0;
        const RANGE: u32 = 1;
        const START: u32 = 2;
        const COUNT: u32 = 3;
        const INDEX: u32 = 4;
        const ROW: u32 = 5;
        const ARRAY: u32 = 6;

        linker.classes.load("[Ljava/lang/String;")?;
        let array = linker
            .classes
            .reference_array()
            .expect("String array was loaded");
        let mut code = Vec::new();
        self.records.init(self.ints, &mut code);
        code.extend([
            W::I32Const(self.module_index),
            W::LocalGet(MODULE),
            W::I32Const(2),
            W::I32Mul,
            W::I32Add,
            W::LocalSet(RANGE),
        ]);
        self.int(self.records, RANGE, 0, &mut code);
        code.push(W::LocalSet(START));
        self.int(self.records, RANGE, 1, &mut code);
        code.extend([
            W::LocalTee(COUNT),
            W::ArrayNewDefault(array),
            W::LocalSet(ARRAY),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(COUNT),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(START),
            W::LocalGet(INDEX),
            W::I32Add,
            W::LocalSet(RANGE),
        ]);
        self.int(self.records, RANGE, 0, &mut code);
        code.extend([
            W::LocalSet(ROW),
            W::LocalGet(ARRAY),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
        ]);
        self.int(self.records, ROW, 0, &mut code);
        code.extend([W::I32Const(2), W::I32Mul]);
        self.int(self.records, ROW, 1, &mut code);
        code.extend([
            W::ArrayNewData {
                array_type_index: self.chars,
                array_data_index: self.names.id,
            },
            W::StructNew(self.string),
            W::ArraySet(array),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(ARRAY),
            W::End,
        ]);
        Ok((
            Signature {
                params: vec![Value::Int],
                result: Some(Value::Ref(array)),
            },
            Body::new([ValType::I32; 5].into_iter().chain([PAYLOAD]), code),
        ))
    }
}
