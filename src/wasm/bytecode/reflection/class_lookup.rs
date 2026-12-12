//! Packed lookup and enumeration tables for linked class members.

use std::{
    collections::HashMap,
    io::{Read, Seek},
};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::super::{Value, link::Linker, standard};
use super::{
    Classes, Kind, Layout, Operation, PAYLOAD, Registry, method_object_with_id, preferred,
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Query {
    kind: Kind,
    public: bool,
    search: bool,
    declared: bool,
}

impl Query {
    pub(in crate::wasm::bytecode) fn for_operation(operation: Operation) -> Option<Self> {
        Some(match operation {
            Operation::Lookup { kind, public } => Self {
                kind,
                public,
                search: true,
                declared: !public,
            },
            Operation::Enumerate { kind, public } => Self {
                kind,
                public,
                search: false,
                declared: !public,
            },
            Operation::DeclaredPublicMethods | Operation::DeclaredPublicFields => Self {
                kind: if matches!(operation, Operation::DeclaredPublicFields) {
                    Kind::Field
                } else {
                    Kind::Method
                },
                public: true,
                search: false,
                declared: true,
            },
            _ => return None,
        })
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Table {
    array: u32,
    global: u32,
    segment: u32,
    words: i32,
    owners: i32,
}

impl Table {
    pub(in crate::wasm::bytecode) fn prepare<R: Read + Seek>(
        words: Vec<u32>,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let array = linker
            .classes
            .loaded("[I")
            .context("reflection index array")?;
        let owners = linker.classes.count();
        let length =
            i32::try_from(words.len()).context("reflection table exceeds Wasm array size")?;
        let bytes = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let data = linker.passive_data(bytes);
        Ok(Self {
            array,
            global: linker.global(Value::Ref(array)),
            segment: data,
            words: length,
            owners: owners as i32,
        })
    }

    // A row points to its class's range of candidates. Search ranges contain
    // offsets to shared member records. Enumeration ranges hold the IDs in
    // Java's existing member order, including covariant and bridge methods.
    pub(in crate::wasm::bytecode) fn open_row(
        self,
        owner: u32,
        row: &Row,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalGet(owner),
            W::I32Const(self.owners),
            W::I32LtU,
            W::If(BlockType::Empty),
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
            W::LocalSet(row.table),
        ]);
        self.word(row.table, [W::LocalGet(owner)], code);
        code.push(W::LocalSet(row.start));
        self.word(
            row.table,
            [W::LocalGet(owner), W::I32Const(1), W::I32Add],
            code,
        );
        code.push(W::LocalSet(row.end));
    }

    pub(in crate::wasm::bytecode) fn word(
        self,
        table: u32,
        index: impl IntoIterator<Item = W<'static>>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalGet(table),
            W::RefCastNonNull(HeapType::Concrete(self.array)),
        ]);
        code.extend(index);
        code.push(W::ArrayGet(self.array));
    }

    pub(super) fn match_text(self, table: u32, start: u32, text: Text, code: &mut Vec<W<'static>>) {
        let Text {
            array,
            value,
            offset,
        } = text;
        let heap = HeapType::Concrete(array);
        self.word(table, [W::LocalGet(start)], code);
        let length = [W::LocalGet(value), W::RefCastNonNull(heap), W::ArrayLen];
        code.extend(length.clone());
        code.extend([W::I32Ne, W::BrIf(0)]);
        open_match(offset, length, code);
        code.extend([
            W::LocalGet(value),
            W::RefCastNonNull(heap),
            W::LocalGet(offset),
            W::ArrayGetU(array),
        ]);
        self.word(
            table,
            [
                W::LocalGet(start),
                W::I32Const(1),
                W::I32Add,
                W::LocalGet(offset),
                W::I32Const(1),
                W::I32ShrU,
                W::I32Add,
            ],
            code,
        );
        code.extend([
            W::LocalGet(offset),
            W::I32Const(1),
            W::I32And,
            W::I32Const(4),
            W::I32Shl,
            W::I32ShrU,
            W::I32Const(0xffff),
            W::I32And,
        ]);
        close_match(offset, code);
    }

    pub(super) fn search<R: Read + Seek>(
        self,
        layout: Layout,
        kind: Kind,
        classes: &Classes<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let requested = if kind == Kind::Method { 3 } else { 2 };
        let (length, actual) = (requested + 1, requested + 2);
        let row = Row {
            table: requested + 3,
            start: requested + 4,
            end: requested + 5,
        };
        let (record, offset, name, name_start) =
            (requested + 6, requested + 7, requested + 8, requested + 9);
        let (member_class, _) = layout.member_types[kind as usize];
        let text = (kind != Kind::Constructor).then(|| {
            let string = classes
                .loaded("java/lang/String")
                .expect("reflection lookup string");
            let chars = classes.loaded("[C").expect("reflection lookup char array");
            code.extend(standard::text(1, string, chars));
            code.push(W::LocalSet(name));
            chars
        });
        self.open_row(requested, &row, code);
        row.open_loop(code);
        self.word(row.table, [W::LocalGet(row.start)], code);
        code.extend([W::LocalSet(record), W::Block(BlockType::Empty)]);
        if kind != Kind::Field {
            self.word(
                row.table,
                [W::LocalGet(record), W::I32Const(1), W::I32Add],
                code,
            );
            code.extend([W::LocalGet(length), W::I32Ne, W::BrIf(0)]);
            open_match(offset, [W::LocalGet(length)], code);
            let parameters = if kind == Kind::Constructor { 1 } else { 2 };
            code.extend([
                W::LocalGet(parameters),
                W::RefCastNonNull(HeapType::Concrete(layout.reference_array)),
                W::LocalGet(offset),
                W::ArrayGet(layout.reference_array),
                W::LocalTee(actual),
                W::RefIsNull,
                W::BrIf(2),
            ]);
            layout.class_index(actual, code);
            self.word(
                row.table,
                [
                    W::LocalGet(record),
                    W::I32Const(2),
                    W::I32Add,
                    W::LocalGet(offset),
                    W::I32Add,
                ],
                code,
            );
            close_match(offset, code);
        }
        if let Some(chars) = text {
            self.word(
                row.table,
                [
                    W::LocalGet(record),
                    W::I32Const(2),
                    W::I32Add,
                    W::LocalGet(length),
                    W::I32Add,
                ],
                code,
            );
            code.push(W::LocalSet(name_start));
            self.match_text(
                row.table,
                name_start,
                Text {
                    array: chars,
                    value: name,
                    offset,
                },
                code,
            );
        }
        self.word(row.table, [W::LocalGet(record)], code);
        code.push(W::LocalSet(record));
        method_object_with_id(
            kind,
            member_class,
            W::LocalGet(record),
            layout.member_factories[kind as usize],
            code,
        );
        code.extend([W::Return, W::End]);
        row.close_loop(code);
        code.push(W::End);
    }

    pub(super) fn enumerate(self, layout: Layout, kind: Kind, code: &mut Vec<W<'static>>) {
        let (owner, result, index, id) = (1, 2, 6, 7);
        let row = Row {
            table: 3,
            start: 4,
            end: 5,
        };
        let (member_class, array) = layout.member_types[kind as usize];
        layout.class_index(0, code);
        code.push(W::LocalSet(owner));
        self.open_row(owner, &row, code);
        code.extend([
            W::LocalGet(row.end),
            W::LocalGet(row.start),
            W::I32Sub,
            W::ArrayNewDefault(array),
            W::LocalSet(result),
        ]);
        row.open_loop(code);
        self.word(row.table, [W::LocalGet(row.start)], code);
        code.push(W::LocalSet(id));
        code.extend([
            W::LocalGet(result),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(index),
        ]);
        method_object_with_id(
            kind,
            member_class,
            W::LocalGet(id),
            layout.member_factories[kind as usize],
            code,
        );
        code.push(W::ArraySet(array));
        increment(index, code);
        row.close_loop(code);
        code.extend([
            W::LocalGet(result),
            W::Return,
            W::End,
            W::I32Const(0),
            W::ArrayNewDefault(array),
        ]);
    }
}

pub(super) const SEARCH_LOCALS: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
];

pub(super) const ENUMERATION_LOCALS: &[ValType] = &[
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

pub(in crate::wasm::bytecode) struct Row {
    pub table: u32,
    pub start: u32,
    pub end: u32,
}

pub(super) struct Text {
    pub array: u32,
    pub value: u32,
    pub offset: u32,
}

impl Row {
    pub(in crate::wasm::bytecode) fn open_loop(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(self.start),
            W::LocalGet(self.end),
            W::I32GeU,
            W::BrIf(1),
        ]);
    }

    pub(in crate::wasm::bytecode) fn close_loop(&self, code: &mut Vec<W<'static>>) {
        increment(self.start, code);
        code.extend([W::Br(0), W::End, W::End]);
    }
}

pub(in crate::wasm::bytecode) fn pack<R>(
    query: Query,
    registry: &Registry,
    classes: &Classes<R>,
) -> Vec<u32> {
    let owners = classes.count();
    let mut words = owner_rows(owners, |owner| {
        let ids = registry.ids(owner, query.kind, query.public, query.declared, classes);
        if query.search && query.kind == Kind::Method {
            preferred(&ids, &registry.members, classes)
        } else {
            ids
        }
    });
    if query.search {
        let mut names = HashMap::new();
        append_records(&mut words, owners, registry.members.len(), |id, words| {
            let member = &registry.members[id as usize];
            words.push(member.params.len() as u32);
            words.extend(member.params.iter().map(|parameter| parameter.id() as u32));
            if query.kind != Kind::Constructor {
                let slot = words.len();
                words.push(0);
                words[slot] = text_offset(words, &mut names, &member.reference.name);
            }
        });
    }
    words
}

pub(in crate::wasm::bytecode) fn owner_rows(
    owners: u32,
    mut entries: impl FnMut(u32) -> Vec<u32>,
) -> Vec<u32> {
    let mut words = vec![0; owners as usize + 1];
    for owner in 0..owners {
        words[owner as usize] = words.len() as u32;
        words.extend(entries(owner));
    }
    words[owners as usize] = words.len() as u32;
    words
}

pub(super) fn append_records(
    words: &mut Vec<u32>,
    owners: u32,
    members: usize,
    mut record: impl FnMut(u32, &mut Vec<u32>),
) {
    let mut offsets = vec![0; members];
    for index in owners as usize + 1..words.len() {
        let id = words[index];
        let offset = &mut offsets[id as usize];
        if *offset == 0 {
            *offset = words.len() as u32;
            words.push(id);
            record(id, words);
        }
        words[index] = *offset;
    }
}

pub(super) fn text_offset<'a>(
    words: &mut Vec<u32>,
    offsets: &mut HashMap<&'a str, u32>,
    text: &'a str,
) -> u32 {
    *offsets.entry(text).or_insert_with(|| {
        let offset = words.len() as u32;
        let mut units = text.encode_utf16();
        words.push(units.clone().count() as u32);
        while let Some(first) = units.next() {
            let second = units.next().unwrap_or_default();
            words.push(u32::from(first) | (u32::from(second) << 16));
        }
        offset
    })
}

fn open_match<'a>(offset: u32, limit: impl IntoIterator<Item = W<'a>>, code: &mut Vec<W<'a>>) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(offset),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(offset),
    ]);
    code.extend(limit);
    code.extend([W::I32GeU, W::BrIf(1)]);
}

fn close_match(offset: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Ne, W::BrIf(2)]);
    increment(offset, code);
    code.extend([W::Br(0), W::End, W::End]);
}

fn increment(offset: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(offset),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(offset),
    ]);
}
