//! Module attributes and their ordered directive lists.
pub(super) mod builder;
use super::*;
use crate::wasm::bytecode::{Code, memberentry::Class as Pool};
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Read(i32, u32),
    Version,
    Attribute,
    Row(bool),
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Read(..) | Self::Version => 0,
            Self::Row(true) => STATIC | crate::java::classfile::VARARGS,
            _ => STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Read(kind, slot) => {
                cached(id, slot, c, |c| {
                    if kind == abi::MODULE_INFO {
                        entry(id, kind, false, l, c)
                    } else {
                        rows(id, kind, false, l, c)
                    }
                })?;
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                ]);
            }
            Self::Version => {
                cached(id, 5, c, |c| version(id, abi::MODULE_INFO, l, c))?;
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                ]);
            }
            Self::Attribute => {
                nonnull(0, l, c);
                c.push(Call(word("Module", l)));
                c.extend(unbound_utf8(l));
                c.extend([
                    RefNull(HeapType::EXTERN),
                    I32Const(0),
                    I32Const(0),
                    LocalGet(0),
                    LocalGet(2),
                ]);
                optional(id, l, c)?;
                for slot in 3..8 {
                    nonnull(slot, l, c);
                    attributes::immutable_list(id, slot, false, l, c)?;
                }
                c.extend([
                    LocalGet(1),
                    StructNew(l.builtin_instance(Bound(Kind::Module).builtin())),
                ]);
            }
            Self::Row(array) => {
                let implementation = match owner {
                    ModuleRequireInfo => ParsedRequire,
                    ModuleExportInfo => ParsedExport,
                    ModuleOpenInfo => ParsedOpen,
                    ModuleProvideInfo => ParsedProvide,
                    _ => unreachable!(),
                };
                nonnull(0, l, c);
                let list_slot = if owner == ModuleProvideInfo {
                    1
                } else {
                    c.push(LocalGet(1));
                    2
                };
                c.push(LocalGet(0));
                if owner == ModuleRequireInfo {
                    c.push(LocalGet(2));
                    optional(id, l, c)?;
                } else {
                    nonnull(list_slot, l, c);
                    attributes::immutable_list(id, list_slot, array, l, c)?;
                }
                c.push(StructNew(l.builtin_instance(implementation.builtin())));
            }
        }
        Ok(vec![])
    }
}

const ROW: u32 = 3;
const TARGET: u32 = 6;
const TEMP: u32 = 8;

fn query(id: u32, kind: i32, property: i32, nested: bool, c: &mut Code) {
    field(id, 1, 0, c);
    c.extend([
        RefAsNonNull,
        I32Const(kind),
        I32Const(property),
        LocalGet(ROW),
    ]);
    if nested {
        c.extend([I32Const(16), I32Shl, LocalGet(TARGET), I32Or]);
    }
}

fn entry<R: Read + Seek>(
    id: u32,
    kind: i32,
    nested: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    attributes::bound_pool(id, l, c)?;
    let property = if nested { abi::TARGET_INDEX } else { abi::POOL_INDEX };
    query(id, kind, property, nested, c);
    c.push(Call(l.import(Import::ClassFileNumber)));

    c.push(Call(virtual_call(
        ParsedPool.builtin(),
        "entryByIndex",
        "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
        l,
    )?));
    Ok(())
}

fn version<R: Read + Seek>(id: u32, kind: i32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    query(id, kind, abi::VERSION_INDEX, false, c);
    c.push(Call(l.import(Import::ClassFileNumber)));
    attributes::optional_entry(id, TEMP, l, c)
}

fn rows<R: Read + Seek>(
    id: u32,
    kind: i32,
    nested: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (array, index, count) = if nested { (5, TARGET, 7) } else { (2, ROW, 4) };
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    collections::snapshot_list(l, c, |l, c| {
        query(
            id,
            kind,
            if nested {
                abi::TARGET_COUNT
            } else {
                abi::COUNT
            },
            false,
            c,
        );
        c.extend([
            Call(l.import(Import::ClassFileNumber)),
            LocalTee(count),
            ArrayNewDefault(objects),
            LocalSet(array),
            I32Const(0),
            LocalSet(index),
            Block(BlockType::Empty),
            Loop(BlockType::Empty),
            LocalGet(index),
            LocalGet(count),
            I32GeU,
            BrIf(1),
            LocalGet(array),
            cast(objects),
            LocalGet(index),
        ]);
        if !nested && matches!(kind, abi::REQUIRES | abi::EXPORTS | abi::OPENS) {
            query(id, kind, abi::FLAGS, false, c);
            c.push(Call(l.import(Import::ClassFileNumber)));
        }
        entry(id, kind, nested, l, c)?;
        if !nested {
            let row = match kind {
                abi::MODULE_HASHES => Some(ParsedModuleHash),
                abi::REQUIRES => Some(ParsedRequire),
                abi::EXPORTS => Some(ParsedExport),
                abi::OPENS => Some(ParsedOpen),
                abi::PROVIDES => Some(ParsedProvide),
                _ => None,
            };
            if let Some(row) = row {
                if kind == abi::MODULE_HASHES {
                    query(id, abi::HASH_BYTES, abi::NAME, false, c);
                    c.extend([
                        I32Const(0),
                        ArrayNewDefault(l.classes.load("[B")?),
                        Call(l.import(Import::ClassFileText)),
                        RefAsNonNull,
                    ]);
                } else if kind == abi::REQUIRES {
                    version(id, kind, l, c)?;
                } else {
                    rows(id, kind, true, l, c)?;
                }
                c.push(StructNew(l.builtin_instance(row.builtin())));
            }
        }
        c.extend([
            ArraySet(objects),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
            Br(0),
            End,
            End,
            LocalGet(array),
            cast(objects),
        ]);
        Ok(())
    })
}
