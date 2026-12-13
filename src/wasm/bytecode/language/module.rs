use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::archive_runtime::Import;
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat,
    documents::{field, nonnull},
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
    resource::lookup::NAME,
};

pub(in crate::wasm::bytecode) const LOADER: u32 = 1;
pub(in crate::wasm::bytecode) const ID: u32 = 2;
const UNNAMED_ID: i32 = 0;

pub(super) fn to_string<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let identity = linker.call(
        class,
        &MethodRef {
            class: Builtin::System.name().into(),
            name: "identityHashCode".into(),
            descriptor: "(Ljava/lang/Object;)I".into(),
        },
        false,
    )?;
    let hex = linker.call(
        class,
        &MethodRef {
            class: Primitive::Int.wrapper().into(),
            name: "toHexString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let concatenate = linker.concatenate_strings(2);
    field(class, 0, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("unnamed module @", linker)),
        W::LocalGet(0),
        W::Call(identity),
        W::Call(hex),
        W::Call(concatenate),
        W::Else,
        W::Call(concat::word("module ", linker)),
    ]);
    field(class, 0, 0, code);
    code.extend([W::Call(concatenate), W::End]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Query {
    Read,
    Use,
    Package { open: bool, qualified: bool },
}

impl Query {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        nonnull(0, linker, code);
        nonnull(1, linker, code);
        let from = if matches!(
            self,
            Self::Package {
                qualified: true,
                ..
            }
        ) {
            nonnull(2, linker, code);
            3
        } else {
            2
        };
        field(class, ID, 0, code);
        code.extend([
            W::LocalTee(from),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);
        let modules: Vec<_> = linker
            .classes
            .boot_module_names()
            .map(str::to_owned)
            .collect();
        let locals = match self {
            Self::Read => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ]);
                if linker.classes.shared_builtin_state() {
                    code.extend([
                        W::LocalGet(0),
                        W::RefCastNonNull(STRUCT),
                        W::LocalGet(1),
                        W::RefCastNonNull(STRUCT),
                        W::Call(linker.import(Import::ReadProxyModule)),
                        W::LocalTee(from + 1),
                        W::I32Const(0),
                        W::I32GeS,
                        W::If(BlockType::Empty),
                        W::LocalGet(from + 1),
                        W::Return,
                        W::End,
                    ]);
                }
                field(class, ID, 1, code);
                code.push(W::LocalSet(from + 1));
                for name in &modules {
                    let ids = targets(&modules, linker)
                        .filter(|(_, other)| linker.classes.module_can_read(name, *other))
                        .map(|(id, _)| id)
                        .collect::<Vec<_>>();
                    if ids.is_empty() {
                        continue;
                    }
                    when_module(from, linker.classes.module_id(name), code);
                    matching_ids(from + 1, &ids, code);
                    code.extend([W::Return, W::End]);
                }
                vec![ValType::I32; 2]
            }
            Self::Use => {
                let mirror = linker.classes.load_builtin(Builtin::Class);
                field(mirror, NAME, 1, code);
                code.push(W::LocalSet(from + 1));
                let equals = linker.string_equals();
                for name in &modules {
                    let descriptor = linker
                        .classes
                        .module_descriptor(name)
                        .expect("resolved module");
                    let automatic = descriptor.automatic;
                    let uses = descriptor.uses.clone();
                    if !automatic && uses.is_empty() {
                        continue;
                    }
                    when_module(from, linker.classes.module_id(name), code);
                    if automatic {
                        code.extend([W::I32Const(1), W::Return]);
                    } else {
                        for service in uses {
                            let service = concat::word(&service.replace('/', "."), linker);
                            code.extend([
                                W::LocalGet(from + 1),
                                W::Call(service),
                                W::Call(equals),
                                W::If(BlockType::Empty),
                                W::I32Const(1),
                                W::Return,
                                W::End,
                            ]);
                        }
                    }
                    code.push(W::End);
                }
                vec![ValType::I32, PAYLOAD]
            }
            Self::Package { open, qualified } => {
                crate::wasm::bytecode::resource::packages::remap_package(linker, code);
                let other = from + 1;
                let proxy_modules = linker.classes.shared_builtin_state();
                if proxy_modules {
                    code.extend([W::LocalGet(0), W::RefCastNonNull(STRUCT)]);
                    if qualified {
                        code.extend([W::LocalGet(2), W::RefCastNonNull(STRUCT)]);
                    } else {
                        code.push(W::RefNull(STRUCT));
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::RefCastNonNull(STRUCT),
                        W::I32Const(i32::from(open)),
                        W::Call(linker.import(Import::CheckProxyModulePackage)),
                        W::LocalTee(other),
                        W::I32Const(0),
                        W::I32GeS,
                        W::If(BlockType::Empty),
                        W::LocalGet(other),
                        W::Return,
                        W::End,
                    ]);
                }
                if qualified {
                    field(class, ID, 2, code);
                    code.push(W::LocalSet(other));
                }
                let equals = linker.string_equals();
                for name in &modules {
                    // An empty name here matches unqualified declarations without
                    // matching rules specific to unnamed modules.
                    let candidates = linker
                        .classes
                        .module_descriptor(name)
                        .expect("resolved module")
                        .packages
                        .iter()
                        .filter_map(|package| {
                            if linker
                                .classes
                                .module_package_access(name, package, Some(""), open)
                            {
                                Some((package.clone(), None))
                            } else if qualified {
                                let ids = targets(&modules, linker)
                                    .filter(|(_, target)| {
                                        linker
                                            .classes
                                            .module_package_access(name, package, *target, open)
                                    })
                                    .map(|(id, _)| id)
                                    .collect::<Vec<_>>();
                                (!ids.is_empty()).then(|| (package.clone(), Some(ids)))
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>();
                    if candidates.is_empty() {
                        continue;
                    }
                    when_module(from, linker.classes.module_id(name), code);
                    for (package, ids) in candidates {
                        let package = concat::word(&package, linker);
                        code.extend([
                            W::LocalGet(1),
                            W::Call(package),
                            W::Call(equals),
                            W::If(BlockType::Empty),
                        ]);
                        if let Some(ids) = ids {
                            matching_ids(other, &ids, code);
                        } else {
                            code.push(W::I32Const(1));
                        }
                        code.extend([W::Return, W::End]);
                    }
                    code.push(W::End);
                }
                vec![ValType::I32; 1 + usize::from(qualified || proxy_modules)]
            }
        };
        code.push(W::I32Const(0));
        locals
    }
}

const STRUCT: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Struct,
};

fn targets<'a, R: Read + Seek>(
    modules: &'a [String],
    linker: &'a Linker<R>,
) -> impl Iterator<Item = (i32, Option<&'a str>)> {
    std::iter::once((UNNAMED_ID, None)).chain(
        modules
            .iter()
            .map(|name| (linker.classes.module_id(name), Some(name.as_str()))),
    )
}

fn when_module(local: u32, id: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(id),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
}

fn matching_ids(local: u32, ids: &[i32], code: &mut Vec<W<'static>>) {
    code.push(W::I32Const(0));
    for &id in ids {
        code.extend([W::LocalGet(local), W::I32Const(id), W::I32Eq, W::I32Or]);
    }
}
