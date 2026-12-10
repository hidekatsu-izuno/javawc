//! Enum sets indexed by Java ordinal.

pub(in crate::wasm::bytecode) mod wire;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{BRIDGE, MethodRef, PUBLIC, STATIC, SYNTHETIC};
use crate::wasm::bytecode::{
    Body,
    documents::{nonnull, nonnull_with, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

use super::{Class, HAS_NEXT, ITERATOR, NEXT, list, set};

const UNIVERSE: u32 = 0;
const WORDS: u32 = 1;
const SIZE: u32 = 2;
const OWNER: u32 = 0;
const CURSOR: u32 = 1;
const LAST: u32 = 2;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const ITERATOR_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32];

const BY_CLASS: &str = "(Ljava/lang/Class;)Ljava/util/EnumSet;";
const BY_SET: &str = "(Ljava/util/EnumSet;)Ljava/util/EnumSet;";
const ADD: &str = "(Ljava/lang/Enum;)Z";
const ELEMENT: &str = "(Ljava/lang/Object;)Z";
const BULK: &str = "(Ljava/util/Collection;)Z";
const CLONE: &str = "()Ljava/util/EnumSet;";

/// Construct an enum set whose universe has at most 32 constants.
pub(in crate::wasm::bytecode) fn from_ordinal_bits<R: Read + Seek>(
    builtin: Builtin,
    bits: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let words = linker.classes.load("[J")?;
    let set = instance(Class::EnumSet, linker);
    crate::wasm::bytecode::enums::values(builtin, linker, code)?;
    code.extend([
        W::LocalGet(bits),
        W::I64ExtendI32U,
        W::ArrayNewFixed {
            array_type_index: words,
            array_size: 1,
        },
        W::LocalGet(bits),
        W::I32Popcnt,
        W::StructNew(set),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ByClass(bool),
    Of(u32),
    Varargs,
    Range,
    Copy(bool),
    CopyCollection,
    Clone(bool),
    Membership(Change),
    Size(bool),
    Clear,
    Iterator,
    Scan(bool),
    RemoveLast,
    Filter(bool),
    WriteReplace,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Change {
    Add(bool),
    Remove,
    Contains,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Class::EnumSet, "noneOf", BY_CLASS) => Self::ByClass(false),
        (Class::EnumSet, "allOf", BY_CLASS) => Self::ByClass(true),
        (Class::EnumSet, "of", "(Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Of(1),
        (Class::EnumSet, "of", "(Ljava/lang/Enum;Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Of(2),
        (Class::EnumSet, "of", "(Ljava/lang/Enum;Ljava/lang/Enum;Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Of(3),
        (Class::EnumSet, "of", "(Ljava/lang/Enum;Ljava/lang/Enum;Ljava/lang/Enum;Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Of(4),
        (Class::EnumSet, "of", "(Ljava/lang/Enum;Ljava/lang/Enum;Ljava/lang/Enum;Ljava/lang/Enum;Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Of(5),
        (Class::EnumSet, "of", "(Ljava/lang/Enum;[Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Varargs,
        (Class::EnumSet, "range", "(Ljava/lang/Enum;Ljava/lang/Enum;)Ljava/util/EnumSet;") => Self::Range,
        (Class::EnumSet, "copyOf", BY_SET) => Self::Copy(false),
        (Class::EnumSet, "complementOf", BY_SET) => Self::Copy(true),
        (Class::EnumSet, "copyOf", "(Ljava/util/Collection;)Ljava/util/EnumSet;") => Self::CopyCollection,
        (Class::EnumSet, "clone", CLONE) => Self::Clone(false),
        (Class::EnumSet, "clone", NEXT) => Self::Clone(true),
        (Class::EnumSet, "add", ADD) => Self::Membership(Change::Add(false)),
        (Class::EnumSet, "add", ELEMENT) => Self::Membership(Change::Add(true)),
        (Class::EnumSet, "contains", ELEMENT) => Self::Membership(Change::Contains),
        (Class::EnumSet, "remove", ELEMENT) => Self::Membership(Change::Remove),
        (Class::EnumSet, "size", "()I") => Self::Size(false),
        (Class::EnumSet, "isEmpty", "()Z") => Self::Size(true),
        (Class::EnumSet, "clear", "()V") => Self::Clear,
        (Class::EnumSet, "removeAll", BULK) => Self::Filter(false),
        (Class::EnumSet, "retainAll", BULK) => Self::Filter(true),
        (Class::EnumSet, "iterator", ITERATOR) => Self::Iterator,
        (Class::EnumSetIterator, "hasNext", HAS_NEXT) => Self::Scan(false),
        (Class::EnumSetIterator, "next", NEXT) => Self::Scan(true),
        (Class::EnumSetIterator, "remove", "()V") => Self::RemoveLast,
        (Class::EnumSet, "writeReplace", NEXT) => Self::WriteReplace,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::WriteReplace) {
            return 0;
        }
        let flags = match self {
            Self::ByClass(_)
            | Self::Of(_)
            | Self::Varargs
            | Self::Range
            | Self::Copy(_)
            | Self::CopyCollection => STATIC,
            Self::Membership(Change::Add(true)) | Self::Clone(true) => BRIDGE | SYNTHETIC,
            _ => 0,
        };
        PUBLIC | flags
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::new(linker)?;
        let locals = match self {
            Self::WriteReplace => wire::replace(&layout, linker, &mut code)?,
            Self::ByClass(all) => {
                let constants = virtual_call(
                    Builtin::Class,
                    "getEnumConstants",
                    "()[Ljava/lang/Object;",
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(constants), W::LocalSet(1)]);
                nonnull_with(1, Builtin::ClassCastException, linker, &mut code);
                layout.allocate(1, 2, all, &mut code);
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::Membership(change) => layout.membership(change, linker, &mut code),
            Self::Size(empty) => {
                code.extend(list::get(class, SIZE, 0));
                if empty {
                    code.push(W::I32Eqz);
                }
                Vec::new()
            }
            Self::Clear => {
                layout.words(0, &mut code);
                code.extend([
                    W::LocalTee(1),
                    cast(layout.words),
                    W::I32Const(0),
                    W::I64Const(0),
                    W::LocalGet(1),
                    cast(layout.words),
                    W::ArrayLen,
                    W::ArrayFill(layout.words),
                ]);
                write(class, SIZE, 0, [W::I32Const(0)], &mut code);
                vec![PAYLOAD]
            }
            Self::Iterator => {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32Const(-1),
                    W::StructNew(instance(Class::EnumSetIterator, linker)),
                ]);
                Vec::new()
            }
            Self::Scan(next) => layout.scan(class, next, linker, &mut code),
            Self::RemoveLast => layout.remove_last(class, linker, &mut code)?,
            Self::Copy(complement) => {
                nonnull(0, linker, &mut code);
                layout.copy(complement, &mut code);
                copy_locals()
            }
            Self::Clone(_) => {
                layout.copy(false, &mut code);
                copy_locals()
            }
            Self::Of(arity) => {
                factory(0, arity, linker, &mut code)?;
                for element in 0..arity {
                    emit_add(arity, [W::LocalGet(element)], linker, &mut code)?;
                }
                code.push(W::LocalGet(arity));
                vec![PAYLOAD]
            }
            Self::Varargs => {
                factory(0, 2, linker, &mut code)?;
                emit_add(2, [W::LocalGet(0)], linker, &mut code)?;
                nonnull(1, linker, &mut code);
                code.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                ]);
                layout.length(1, &mut code);
                code.extend([W::I32GeU, W::BrIf(1)]);
                emit_add(2, layout.element(1, 3), linker, &mut code)?;
                increment(3, &mut code);
                code.extend([W::Br(0), W::End, W::End, W::LocalGet(2)]);
                vec![PAYLOAD, ValType::I32]
            }
            Self::Range => layout.range(linker, &mut code)?,
            Self::CopyCollection => copy_collection(layout, linker, &mut code)?,
            Self::Filter(retain) => filter(retain, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

struct Layout {
    set: u32,
    regular: u32,
    jumbo: u32,
    universe: u32,
    words: u32,
    enum_class: u32,
}

impl Layout {
    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        linker.classes.load("[Ljava/lang/Enum;")?;
        Ok(Self {
            set: linker
                .classes
                .load_builtin(Builtin::Collections(Class::EnumSet)),
            regular: instance(Class::RegularEnumSet, linker),
            jumbo: instance(Class::JumboEnumSet, linker),
            universe: linker
                .classes
                .reference_array()
                .expect("enum array storage"),
            words: linker.classes.load("[J")?,
            enum_class: linker.classes.load_builtin(Builtin::Enum),
        })
    }

    fn words(&self, receiver: u32, code: &mut Vec<W<'static>>) {
        code.extend(list::get(self.set, WORDS, receiver));
        code.push(cast(self.words));
    }

    fn length(&self, universe: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(universe), cast(self.universe), W::ArrayLen]);
    }

    fn element(&self, universe: u32, index: u32) -> [W<'static>; 4] {
        [
            W::LocalGet(universe),
            cast(self.universe),
            W::LocalGet(index),
            W::ArrayGet(self.universe),
        ]
    }

    fn ordinal(&self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend(list::get(self.enum_class, 1, local));
    }

    fn new_set(&self, universe: u32, words: u32, size: Option<u32>, code: &mut Vec<W<'static>>) {
        self.length(universe, code);
        code.extend([
            W::I32Const(64),
            W::I32LeU,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        for class in [self.regular, self.jumbo] {
            if class == self.jumbo {
                code.push(W::Else);
            }
            code.extend([
                W::LocalGet(universe),
                W::LocalGet(words),
                size.map_or(W::I32Const(0), W::LocalGet),
                W::StructNew(class),
            ]);
        }
        code.push(W::End);
    }

    fn allocate(&self, universe: u32, words: u32, all: bool, code: &mut Vec<W<'static>>) {
        self.length(universe, code);
        code.extend([
            W::I32Const(63),
            W::I32Add,
            W::I32Const(6),
            W::I32ShrU,
            W::ArrayNewDefault(self.words),
            W::LocalSet(words),
        ]);
        if all {
            code.extend([
                W::LocalGet(words),
                cast(self.words),
                W::I32Const(0),
                W::I64Const(-1),
                W::LocalGet(words),
                cast(self.words),
                W::ArrayLen,
                W::ArrayFill(self.words),
            ]);
            self.mask_last(universe, words, code);
            self.length(universe, code);
            code.push(W::LocalSet(3));
        }
        self.new_set(universe, words, all.then_some(3), code);
    }

    fn mask_last(&self, universe: u32, words: u32, code: &mut Vec<W<'static>>) {
        self.length(universe, code);
        code.extend([W::I32Const(63), W::I32And, W::If(BlockType::Empty)]);
        for _ in 0..2 {
            code.extend([
                W::LocalGet(words),
                cast(self.words),
                W::LocalGet(words),
                cast(self.words),
                W::ArrayLen,
                W::I32Const(1),
                W::I32Sub,
            ]);
        }
        code.extend([W::ArrayGet(self.words), W::I64Const(1)]);
        self.length(universe, code);
        code.extend([
            W::I64ExtendI32U,
            W::I64Shl,
            W::I64Const(1),
            W::I64Sub,
            W::I64And,
            W::ArraySet(self.words),
            W::End,
        ]);
    }

    fn membership<R: Read + Seek>(
        &self,
        change: Change,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        let add = matches!(change, Change::Add(_));
        const UNIVERSE_LOCAL: u32 = 2;
        const INDEX: u32 = 3;
        const WORD: u32 = 4;
        const MASK: u32 = 5;
        const PREVIOUS: u32 = 6;
        if add {
            nonnull(1, linker, code);
        }
        let unmatched = |code: &mut Vec<W<'static>>, linker: &mut Linker<R>| {
            if add {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::ClassCastException),
                ));
            } else {
                code.extend([W::I32Const(0), W::Return]);
            }
            code.push(W::End);
        };
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(self.enum_class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        unmatched(code, linker);
        code.extend(list::get(self.set, UNIVERSE, 0));
        code.push(W::LocalSet(UNIVERSE_LOCAL));
        self.ordinal(1, code);
        code.push(W::LocalTee(INDEX));
        self.length(UNIVERSE_LOCAL, code);
        code.extend([W::I32GeU, W::If(BlockType::Empty)]);
        unmatched(code, linker);
        code.extend(self.element(UNIVERSE_LOCAL, INDEX));
        code.extend([W::LocalGet(1), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
        unmatched(code, linker);
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(6),
            W::I32ShrU,
            W::LocalSet(WORD),
        ]);
        mask(INDEX, code);
        code.push(W::LocalSet(MASK));
        self.words(0, code);
        code.extend([
            W::LocalGet(WORD),
            W::ArrayGet(self.words),
            W::LocalTee(PREVIOUS),
            W::LocalGet(MASK),
            W::I64And,
            W::I64Eqz,
        ]);
        if !add {
            code.push(W::I32Eqz);
        }
        if !matches!(change, Change::Contains) {
            code.push(W::If(BlockType::Result(ValType::I32)));
            self.words(0, code);
            code.extend([
                W::LocalGet(WORD),
                W::LocalGet(PREVIOUS),
                W::LocalGet(MASK),
                W::I64Xor,
                W::ArraySet(self.words),
            ]);
            code.extend([W::LocalGet(0), cast(self.set)]);
            code.extend(list::get(self.set, SIZE, 0));
            code.extend([
                W::I32Const(if add { 1 } else { -1 }),
                W::I32Add,
                list::set(self.set, SIZE),
                W::I32Const(1),
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        vec![
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I64,
            ValType::I64,
        ]
    }

    fn scan<R: Read + Seek>(
        &self,
        iterator: u32,
        next: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        const SET: u32 = 1;
        const ELEMENTS: u32 = 2;
        const INDEX: u32 = 3;
        code.extend(list::get(iterator, OWNER, 0));
        code.push(W::LocalSet(SET));
        code.extend(list::get(self.set, UNIVERSE, SET));
        code.push(W::LocalSet(ELEMENTS));
        code.extend(list::get(iterator, CURSOR, 0));
        code.extend([
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
        ]);
        self.length(ELEMENTS, code);
        code.extend([W::I32GeU, W::BrIf(1)]);
        self.words(SET, code);
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(6),
            W::I32ShrU,
            W::ArrayGet(self.words),
        ]);
        mask(INDEX, code);
        code.extend([W::I64And, W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
        if next {
            write(iterator, LAST, 0, [W::LocalGet(INDEX)], code);
            write(
                iterator,
                CURSOR,
                0,
                [W::LocalGet(INDEX), W::I32Const(1), W::I32Add],
                code,
            );
            code.extend(self.element(ELEMENTS, INDEX));
        } else {
            write(iterator, CURSOR, 0, [W::LocalGet(INDEX)], code);
            code.push(W::I32Const(1));
        }
        code.extend([W::Return, W::End]);
        increment(INDEX, code);
        code.extend([W::Br(0), W::End, W::End]);
        if next {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::NoSuchElementException),
            ));
        } else {
            code.push(W::I32Const(0));
        }
        vec![PAYLOAD, PAYLOAD, ValType::I32]
    }

    fn remove_last<R: Read + Seek>(
        &self,
        iterator: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        code.extend(list::get(iterator, LAST, 0));
        code.extend([
            W::LocalTee(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalStateException),
        ));
        code.push(W::End);
        code.extend(list::get(iterator, OWNER, 0));
        code.push(W::LocalTee(2));
        code.extend(list::get(self.set, UNIVERSE, 2));
        code.extend([
            cast(self.universe),
            W::LocalGet(1),
            W::ArrayGet(self.universe),
            W::Call(set_call(Class::EnumSet, "remove", ELEMENT, linker)?),
            W::Drop,
        ]);
        write(iterator, LAST, 0, [W::I32Const(-1)], code);
        Ok(vec![ValType::I32, PAYLOAD])
    }

    fn range<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let compare = virtual_call(Builtin::Enum, "compareTo", "(Ljava/lang/Enum;)I", linker)?;
        nonnull(0, linker, code);
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(compare),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.push(W::End);
        factory(0, 2, linker, code)?;
        code.extend(list::get(self.set, UNIVERSE, 2));
        code.push(W::LocalSet(3));
        self.ordinal(0, code);
        code.push(W::LocalSet(4));
        self.ordinal(1, code);
        code.extend([
            W::LocalSet(5),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(4),
            W::LocalGet(5),
            W::I32GtU,
            W::BrIf(1),
        ]);
        emit_add(2, self.element(3, 4), linker, code)?;
        increment(4, code);
        code.extend([W::Br(0), W::End, W::End, W::LocalGet(2)]);
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
    }

    fn copy(&self, complement: bool, code: &mut Vec<W<'static>>) {
        code.extend(list::get(self.set, UNIVERSE, 0));
        code.push(W::LocalSet(1));
        self.words(0, code);
        code.extend([
            W::LocalTee(2),
            cast(self.words),
            W::ArrayLen,
            W::LocalTee(4),
            W::ArrayNewDefault(self.words),
            W::LocalSet(3),
        ]);
        code.extend(list::get(self.set, SIZE, 0));
        if complement {
            code.push(W::LocalSet(5));
            self.length(1, code);
            code.extend([
                W::LocalGet(5),
                W::I32Sub,
                W::LocalSet(5),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(6),
                W::LocalGet(4),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(3),
                cast(self.words),
                W::LocalGet(6),
                W::LocalGet(2),
                cast(self.words),
                W::LocalGet(6),
                W::ArrayGet(self.words),
                W::I64Const(-1),
                W::I64Xor,
                W::ArraySet(self.words),
            ]);
            increment(6, code);
            code.extend([W::Br(0), W::End, W::End]);
            self.mask_last(1, 3, code);
        } else {
            code.extend([
                W::LocalSet(5),
                W::LocalGet(3),
                cast(self.words),
                W::I32Const(0),
                W::LocalGet(2),
                cast(self.words),
                W::I32Const(0),
                W::LocalGet(4),
                W::ArrayCopy {
                    array_type_index_dst: self.words,
                    array_type_index_src: self.words,
                },
            ]);
        }
        self.new_set(1, 3, Some(5), code);
    }
}

fn copy_locals() -> Vec<ValType> {
    vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ]
}

fn copy_collection<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let clone = set_call(Class::EnumSet, "clone", CLONE, linker)?;
    let iterator = set_call(Class::Collection, "iterator", ITERATOR, linker)?;
    let more = set_call(Class::Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = set_call(Class::Iterator, "next", NEXT, linker)?;
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(layout.set)),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(clone),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(iterator),
        W::LocalTee(1),
        W::Call(more),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.extend([W::End, W::LocalGet(1), W::Call(next), W::LocalSet(2)]);
    factory(2, 3, linker, code)?;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    emit_add(3, [W::LocalGet(2)], linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::Call(next),
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn filter<R: Read + Seek>(
    retain: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let iterator = set_call(Class::EnumSet, "iterator", ITERATOR, linker)?;
    let more = set_call(Class::Iterator, "hasNext", HAS_NEXT, linker)?;
    let next = set_call(Class::Iterator, "next", NEXT, linker)?;
    let remove = set_call(Class::Iterator, "remove", "()V", linker)?;
    let contains = set_call(Class::Collection, "contains", ELEMENT, linker)?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(iterator),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(next),
        W::Call(contains),
    ]);
    if retain {
        code.push(W::I32Eqz);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(remove),
        W::I32Const(1),
        W::LocalSet(3),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn factory<R: Read + Seek>(
    element: u32,
    set: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let declaring = virtual_call(
        Builtin::Enum,
        "getDeclaringClass",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let none = linker.call(
        0,
        &MethodRef {
            class: Class::EnumSet.name().into(),
            name: "noneOf".into(),
            descriptor: BY_CLASS.into(),
        },
        false,
    )?;
    let class = linker.classes.load_builtin(Builtin::Enum);
    nonnull(element, linker, code);
    code.push(W::LocalGet(element));
    linker.checked_cast(class, element, code);
    code.extend([W::Call(declaring), W::Call(none), W::LocalSet(set)]);
    Ok(())
}

fn emit_add<R: Read + Seek>(
    set: u32,
    value: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(set));
    code.extend(value);
    code.extend([
        W::Call(set_call(Class::EnumSet, "add", ADD, linker)?),
        W::Drop,
    ]);
    Ok(())
}

fn mask(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I64Const(1),
        W::LocalGet(index),
        W::I64ExtendI32U,
        W::I64Shl,
    ]);
}

fn increment(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
}

fn write(
    class: u32,
    field: u32,
    receiver: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(receiver), cast(class)]);
    code.extend(value);
    code.push(list::set(class, field));
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn instance<R: Read + Seek>(class: Class, linker: &mut Linker<R>) -> u32 {
    linker.builtin_instance(Builtin::Collections(class))
}

fn set_call<R: Read + Seek>(
    class: Class,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    set::call(linker, class, name, descriptor)
}
