//! Indexed metadata for the members of linked classes.

mod erased;
pub(in crate::wasm::bytecode) use erased::Erased;

use std::{
    collections::{BTreeSet, HashMap},
    io::{Read, Seek},
};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::super::{Value, body::FunctionTarget, link::Linker};
use super::{Layout, Member, Operation, PAYLOAD, member::Flags};

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::wasm::bytecode) enum Column {
    Name,
    Owner,
    ReturnType,
    ParameterTypes,
    Count,
    Hash,
    SpecialAdapter,
    Access,
}

impl Column {
    pub(in crate::wasm::bytecode) fn for_operation(operation: Operation) -> Option<Self> {
        Some(match operation {
            Operation::Name => Self::Name,
            Operation::Owner => Self::Owner,
            Operation::ReturnType => Self::ReturnType,
            Operation::ParameterTypes => Self::ParameterTypes,
            Operation::Count => Self::Count,
            Operation::Hash => Self::Hash,
            Operation::Modifiers
            | Operation::TestModifier(_)
            | Operation::MemberAccessFlags(Some(_)) => Self::Access,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub(in crate::wasm::bytecode) struct Functions {
    indices: HashMap<u32, u32>,
    targets: Vec<u32>,
}

impl Functions {
    fn insert(&mut self, target: FunctionTarget) -> u32 {
        *self.indices.entry(target.index).or_insert_with(|| {
            let slot = self.targets.len() as u32;
            self.targets.push(target.index);
            slot
        })
    }

    pub(in crate::wasm::bytecode) fn order(&self) -> &[u32] {
        &self.targets
    }
}

pub(in crate::wasm::bytecode) struct Packed {
    words: Vec<u32>,
    starts: [i32; Column::Access as usize + 1],
    compact_names: bool,
    names_type: u32,
    mirrors_type: u32,
    has_parameters: bool,
}

impl Packed {
    pub(in crate::wasm::bytecode) fn new(
        columns: &BTreeSet<Column>,
        members: &[Member],
        targets: &[FunctionTarget],
        types: &mut super::super::function_types::FunctionTypes,
        functions: &mut Functions,
    ) -> Self {
        let mut packed = Self {
            words: Vec::new(),
            starts: [0; Column::Access as usize + 1],
            // Name is the first column. Even if every member adds a new
            // target, reserve a full byte for the u8 literal selector.
            compact_names: functions.order().len().saturating_add(members.len()) <= 1 << 24,
            names_type: 0,
            mirrors_type: 0,
            has_parameters: columns.contains(&Column::ParameterTypes)
                && members.iter().any(|member| !member.params.is_empty()),
        };
        for &column in columns {
            // These call_indirect sites precede the definitions in emission
            // order. Intern their ABI now, independently of function indices.
            match column {
                Column::Name => packed.names_type = types.intern([ValType::I32], [PAYLOAD]),
                Column::Owner | Column::ReturnType => packed.mirrors_type = types.intern([], [PAYLOAD]),
                Column::ParameterTypes if packed.has_parameters => {
                    packed.mirrors_type = types.intern([], [PAYLOAD]);
                }
                _ => {}
            }
            let start = packed.words.len();
            packed.starts[column as usize] = start as i32;
            for member in members {
                let word = match column {
                    Column::Name => {
                        let target = targets[member.name as usize];
                        let arm = u32::from(target.arm.expect("grouped string literal"));
                        let slot = functions.insert(target);
                        if packed.compact_names {
                            (slot << 8) | arm
                        } else {
                            packed.words.push(arm);
                            slot
                        }
                    }
                    Column::Owner | Column::ReturnType => {
                        let mirror = if column == Column::Owner {
                            member.owner_mirror
                        } else {
                            member.result_mirror
                        };
                        let target = targets[mirror as usize];
                        functions.insert(target)
                    }
                    Column::ParameterTypes => 0,
                    Column::SpecialAdapter => member.special_adapter,
                    Column::Count => member.params.len() as u32,
                    Column::Hash => member.hash_code() as u32,
                    Column::Access => {
                        u32::from(member.access) | (u32::from(member.owner_major) << 16)
                    }
                };
                packed.words.push(word);
            }
            if column == Column::ParameterTypes {
                // Intern immutable ranges by mirror identity, not by binary name:
                // two loaders can define distinct types with the same name.
                // getParameterTypes still allocates a fresh array for every call.
                let mut ranges = HashMap::new();
                for (id, member) in members.iter().enumerate() {
                    let mirrors = member.param_mirrors.as_slice();
                    let offset = ranges.entry(mirrors).or_insert_with(|| {
                        let offset = packed.words.len() as u32;
                        packed.words.push(mirrors.len() as u32);
                        for &mirror in mirrors {
                            let target = targets[mirror as usize];
                            packed.words.push(functions.insert(target));
                        }
                        offset
                    });
                    packed.words[start + id] = *offset;
                }
            }
        }
        packed
    }
}

pub(in crate::wasm::bytecode) struct Table {
    array: u32,
    global: u32,
    segment: u32,
    words: i32,
    starts: [i32; Column::Access as usize + 1],
    compact_names: bool,
    names_type: u32,
    mirrors_type: u32,
    has_parameters: bool,
}

impl Table {
    pub(in crate::wasm::bytecode) fn prepare<R: Read + Seek>(
        packed: Packed,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let array = linker
            .classes
            .loaded("[I")
            .context("reflection metadata array")?;
        let words = i32::try_from(packed.words.len()).context("oversized reflection metadata")?;
        let global = linker.global(Value::Ref(array));
        let segment = linker.passive_data(
            packed
                .words
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        );
        Ok(Self {
            array,
            global,
            segment,
            words,
            starts: packed.starts,
            compact_names: packed.compact_names,
            names_type: packed.names_type,
            mirrors_type: packed.mirrors_type,
            has_parameters: packed.has_parameters,
        })
    }

    fn word(&self, index: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(2),
            W::RefCastNonNull(HeapType::Concrete(self.array)),
        ]);
        code.extend(index);
        code.push(W::ArrayGet(self.array));
    }

    fn load(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(self.global),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::I32Const(self.words),
            W::ArrayNewData {
                array_type_index: self.array,
                array_data_index: self.segment,
            },
            W::GlobalSet(self.global),
            W::End,
            W::GlobalGet(self.global),
            W::LocalSet(2),
        ]);
    }

    // The caller has already resolved the declaration and checked access.
    // One entry per reflected member, independent of its inheriting classes.
    pub(in crate::wasm::bytecode) fn special_adapter(&self) -> super::super::Body {
        let mut code = Vec::new();
        self.load(&mut code);
        let start = self.starts[Column::SpecialAdapter as usize];
        self.word([W::I32Const(start), W::LocalGet(0), W::I32Add], &mut code);
        code.push(W::End);
        super::super::Body::new([ValType::I32, PAYLOAD], code)
    }

    // Same locals as the other metadata queries: 1 is the member ID and
    // 2 holds the shared table. Read each mirror without a temporary Class[].
    pub(super) fn parameter_range(&self, start: u32, hash: u32, code: &mut Vec<W<'static>>) {
        self.load(code);
        for (column, local) in [(Column::Hash, hash), (Column::ParameterTypes, start)] {
            let base = self.starts[column as usize];
            self.word([W::I32Const(base), W::LocalGet(1), W::I32Add], code);
            code.push(W::LocalSet(local));
        }
        self.word([W::LocalGet(start)], code);
    }

    pub(super) fn parameter_mirror(&self, start: u32, index: u32, code: &mut Vec<W<'static>>) {
        self.word(
            [
                W::LocalGet(start),
                W::I32Const(1),
                W::I32Add,
                W::LocalGet(index),
                W::I32Add,
            ],
            code,
        );
        code.push(call(self.mirrors_type));
    }

    pub(super) fn emit(
        &self,
        operation: Operation,
        layout: Layout,
        flags: Option<Flags>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let column = Column::for_operation(operation).expect("member metadata column");
        let start = self.starts[column as usize];
        self.load(code);
        if column == Column::Name && !self.compact_names {
            code.extend([W::LocalGet(1), W::I32Const(2), W::I32Mul, W::LocalSet(1)]);
            self.word([W::I32Const(start), W::LocalGet(1), W::I32Add], code);
            self.word([W::I32Const(start + 1), W::LocalGet(1), W::I32Add], code);
        } else {
            self.word([W::I32Const(start), W::LocalGet(1), W::I32Add], code);
        }
        let mut locals = vec![ValType::I32, PAYLOAD];
        match operation {
            Operation::Name => {
                if self.compact_names {
                    // call_indirect takes its table index after the argument.
                    code.extend([
                        W::LocalTee(1),
                        W::I32Const(0xff),
                        W::I32And,
                        W::LocalGet(1),
                        W::I32Const(8),
                        W::I32ShrU,
                    ]);
                }
                code.push(call(self.names_type));
            }
            Operation::Owner | Operation::ReturnType => code.push(call(self.mirrors_type)),
            Operation::ParameterTypes => {
                self.parameters(layout.classes, &[], code);
                if self.has_parameters {
                    locals.extend([ValType::I32, ValType::I32, ValType::I32, PAYLOAD]);
                }
            }
            Operation::Count | Operation::Hash => {}
            Operation::Modifiers => code.extend([W::I32Const(0xffff), W::I32And]),
            Operation::TestModifier(flag) => code.extend([
                W::I32Const(i32::from(flag)),
                W::I32And,
                W::I32Eqz,
                W::I32Eqz,
            ]),
            Operation::MemberAccessFlags(Some(location)) => {
                code.extend([W::LocalTee(1), W::I32Const(0xffff), W::I32And]);
                flags.expect("linked reflection flags").select(
                    location,
                    [W::LocalGet(1), W::I32Const(16), W::I32ShrU],
                    code,
                );
            }
            _ => unreachable!("method metadata operation"),
        }
        locals
    }

    fn parameters(&self, array: u32, wrap: &[W<'static>], code: &mut Vec<W<'static>>) {
        if !self.has_parameters {
            code.extend([W::Drop, W::I32Const(0), W::ArrayNewDefault(array)]);
            return;
        }
        let (start, length, index, result) = (3, 4, 5, 6);
        code.push(W::LocalSet(start));
        self.word([W::LocalGet(start)], code);
        code.extend([
            W::LocalTee(length),
            W::ArrayNewDefault(array),
            W::LocalSet(result),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(length),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(result),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(index),
        ]);
        self.parameter_mirror(start, index, code);
        code.extend_from_slice(wrap);
        code.extend([
            W::ArraySet(array),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(result),
            W::RefCastNonNull(HeapType::Concrete(array)),
        ]);
    }
}

fn call(type_index: u32) -> W<'static> {
    W::CallIndirect {
        type_index,
        table_index: 0,
    }
}
