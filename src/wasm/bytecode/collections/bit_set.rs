//! Bit sets stored in little-endian order in WasmGC long arrays.

mod conversion;
pub(in crate::wasm::bytecode) mod wire;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{PUBLIC, STATIC},
    wasm::bytecode::{
        Body, Signature, Value, concat,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class, list};
use conversion::Input;

const BIT_SET: Builtin = Builtin::Collections(Class::BitSet);
const WORDS: u32 = 0;
const USED: u32 = 1;
const STICKY: u32 = 2;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Read,
    Slice,
    Change(Change, bool),
    SetIf(bool),
    Clear,
    Scan { reverse: bool, clear: bool },
    Length,
    Size,
    IsEmpty,
    Count,
    Stream,
    Logic(Logic),
    Equals,
    Intersects,
    Hash,
    Clone,
    ToString,
    From(Input),
    To(bool),
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Change {
    Set,
    Clear,
    Flip,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Logic {
    And,
    AndNot,
    Or,
    Xor,
}

use Class::BitSet;

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (BitSet, "<init>", "()V" | "(I)V") => Self::Init(descriptor == "(I)V"),
        (BitSet, "get", "(I)Z") => Self::Read,
        (BitSet, "get", "(II)Ljava/util/BitSet;") => Self::Slice,
        (BitSet, "set", "(I)V" | "(II)V") => Self::Change(Change::Set, descriptor == "(II)V"),
        (BitSet, "clear", "(I)V" | "(II)V") => Self::Change(Change::Clear, descriptor == "(II)V"),
        (BitSet, "flip", "(I)V" | "(II)V") => Self::Change(Change::Flip, descriptor == "(II)V"),
        (BitSet, "set", "(IZ)V" | "(IIZ)V") => Self::SetIf(descriptor == "(IIZ)V"),
        (BitSet, "clear", "()V") => Self::Clear,
        (BitSet, "nextSetBit" | "nextClearBit" | "previousSetBit" | "previousClearBit", "(I)I") =>
            Self::Scan { reverse: name.starts_with("previous"), clear: name.ends_with("ClearBit") },
        (BitSet, "length", "()I") => Self::Length,
        (BitSet, "size", "()I") => Self::Size,
        (BitSet, "isEmpty", "()Z") => Self::IsEmpty,
        (BitSet, "stream", "()Ljava/util/stream/IntStream;") => Self::Stream,
        (BitSet, "cardinality", "()I") => Self::Count,
        (BitSet, "and", "(Ljava/util/BitSet;)V") => Self::Logic(Logic::And),
        (BitSet, "andNot", "(Ljava/util/BitSet;)V") => Self::Logic(Logic::AndNot),
        (BitSet, "or", "(Ljava/util/BitSet;)V") => Self::Logic(Logic::Or),
        (BitSet, "xor", "(Ljava/util/BitSet;)V") => Self::Logic(Logic::Xor),
        (BitSet, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (BitSet, "intersects", "(Ljava/util/BitSet;)Z") => Self::Intersects,
        (BitSet, "hashCode", "()I") => Self::Hash,
        (BitSet, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (BitSet, "toString", "()Ljava/lang/String;") => Self::ToString,
        (BitSet, "valueOf", "([J)Ljava/util/BitSet;") => Self::From(Input::Longs),
        (BitSet, "valueOf", "([B)Ljava/util/BitSet;") => Self::From(Input::Bytes),
        (BitSet, "valueOf", "(Ljava/nio/LongBuffer;)Ljava/util/BitSet;") => Self::From(Input::LongBuffer),
        (BitSet, "valueOf", "(Ljava/nio/ByteBuffer;)Ljava/util/BitSet;") => Self::From(Input::Buffer),
        (BitSet, "toLongArray", "()[J") => Self::To(false),
        (BitSet, "toByteArray", "()[B") => Self::To(true),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::From(_)) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::load(linker)?;
        let locals = match self {
            Self::Init(sized) => {
                if sized {
                    negative(
                        1,
                        0,
                        "nbits < 0: ",
                        2,
                        Builtin::NegativeArraySizeException,
                        linker,
                        &mut code,
                    )?;
                }
                layout.receiver(0, &mut code);
                if sized {
                    code.extend([W::LocalGet(1), W::I32Const(63), W::I32Add]);
                    word_index(&mut code);
                } else {
                    code.push(W::I32Const(1));
                }
                code.extend([
                    W::ArrayNewDefault(layout.words),
                    list::set(layout.class, WORDS),
                ]);
                if sized {
                    layout.set(0, STICKY, W::I32Const(1), &mut code);
                }
                if sized { vec![PAYLOAD] } else { vec![] }
            }
            Self::Read => {
                bit_index(2, linker, &mut code)?;
                code.push(W::LocalGet(1));
                word_index(&mut code);
                code.push(W::LocalTee(3));
                layout.get(0, USED, &mut code);
                code.extend([
                    W::I32GeU,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                layout.word(0, 3, &mut code);
                code.extend([
                    W::I64Const(1),
                    W::LocalGet(1),
                    W::I64ExtendI32U,
                    W::I64Shl,
                    W::I64And,
                    W::I64Eqz,
                    W::I32Eqz,
                ]);
                vec![PAYLOAD, ValType::I32]
            }
            Self::Change(change, range) => {
                if range {
                    check_range(3, linker, &mut code)?;
                    code.extend([
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::Return,
                        W::End,
                    ]);
                } else {
                    bit_index(2, linker, &mut code)?;
                }
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if range {
                    code.extend([W::LocalGet(2), W::I32Const(1), W::I32Sub]);
                } else {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(linker.bit_set_helper(Helper::Change(change))));
                vec![PAYLOAD]
            }
            Self::SetIf(range) => {
                let descriptor = if range { "(II)V" } else { "(I)V" };
                code.extend([
                    W::LocalGet(if range { 3 } else { 2 }),
                    W::If(BlockType::Empty),
                ]);
                for method in ["set", "clear"] {
                    if method == "clear" {
                        code.push(W::Else);
                    }
                    code.extend([W::LocalGet(0), W::LocalGet(1)]);
                    if range {
                        code.push(W::LocalGet(2));
                    }
                    code.push(W::Call(virtual_call(BIT_SET, method, descriptor, linker)?));
                }
                code.push(W::End);
                vec![]
            }
            Self::Clear => {
                layout.storage(0, &mut code);
                code.extend([W::I32Const(0), W::I64Const(0)]);
                layout.get(0, USED, &mut code);
                code.push(W::ArrayFill(layout.words));
                layout.set(0, USED, W::I32Const(0), &mut code);
                vec![]
            }
            Self::Scan { reverse, clear } => scan(layout, reverse, clear, linker, &mut code)?,
            Self::Length => {
                layout.length(0, &mut code);
                vec![]
            }
            Self::Size => {
                layout.storage(0, &mut code);
                code.extend([W::ArrayLen, W::I32Const(6), W::I32Shl]);
                vec![]
            }
            Self::IsEmpty => {
                layout.get(0, USED, &mut code);
                code.push(W::I32Eqz);
                vec![]
            }
            Self::Stream => {
                use crate::wasm::bytecode::streams;
                streams::int_source(streams::Class::BitIndices, linker, &mut code)?;
                vec![]
            }
            Self::Count | Self::Hash => accumulate(layout, matches!(self, Self::Hash), &mut code),
            Self::Logic(operation) => logic(layout, operation, linker, &mut code),
            Self::Equals | Self::Intersects => {
                compare(layout, matches!(self, Self::Equals), linker, &mut code)
            }
            Self::Clone => conversion::clone_set(layout, linker, &mut code),
            Self::ToString => conversion::to_string(linker, &mut code)?,
            Self::Slice => conversion::slice(layout, linker, &mut code)?,
            Self::From(input) => conversion::from(layout, input, linker, &mut code)?,
            Self::To(bytes) => conversion::to_array(layout, bytes, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Helper {
    Expand,
    Trim,
    Change(Change),
}

impl Helper {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let layout = Layout::load(linker)?;
        let mut code = Vec::new();
        let mut params = vec![Value::Ref(layout.class)];
        let locals = match self {
            Self::Expand => {
                params.push(Value::Int);
                expand(layout, &mut code)
            }
            Self::Trim => trim(layout, &mut code),
            Self::Change(operation) => {
                params.extend([Value::Int, Value::Int]);
                change(layout, operation, linker, &mut code)?
            }
        };
        code.push(W::End);
        Ok((
            Signature {
                params,
                result: None,
            },
            Body::new(locals, code),
        ))
    }
}

#[derive(Clone, Copy)]
struct Layout {
    class: u32,
    words: u32,
}

impl Layout {
    fn load<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            class: linker.classes.load_builtin(BIT_SET),
            words: linker.classes.load("[J")?,
        })
    }

    fn receiver(self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(local), cast(self.class)]);
    }

    fn get(self, local: u32, index: u32, code: &mut Vec<W<'static>>) {
        code.extend(list::get(self.class, index, local));
    }

    fn set(self, local: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
        self.receiver(local, code);
        code.extend([value, list::set(self.class, index)]);
    }

    fn storage(self, local: u32, code: &mut Vec<W<'static>>) {
        self.get(local, WORDS, code);
        code.push(cast(self.words));
    }

    fn word(self, local: u32, index: u32, code: &mut Vec<W<'static>>) {
        self.storage(local, code);
        code.extend([W::LocalGet(index), W::ArrayGet(self.words)]);
    }

    fn length(self, local: u32, code: &mut Vec<W<'static>>) {
        self.get(local, USED, code);
        code.push(W::If(BlockType::Result(ValType::I32)));
        self.get(local, USED, code);
        code.extend([W::I32Const(6), W::I32Shl]);
        self.storage(local, code);
        self.get(local, USED, code);
        code.extend([
            W::I32Const(1),
            W::I32Sub,
            W::ArrayGet(self.words),
            W::I64Clz,
            W::I32WrapI64,
            W::I32Sub,
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
    }

    fn copy_words(
        self,
        source: u32,
        size: u32,
        count: u32,
        target: u32,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalGet(size),
            W::ArrayNewDefault(self.words),
            W::LocalTee(target),
            cast(self.words),
            W::I32Const(0),
        ]);
        self.storage(source, code);
        code.extend([W::I32Const(0), W::LocalGet(count), self.array_copy()]);
    }

    fn trim_capacity(
        self,
        owner: u32,
        capacity: u32,
        used: u32,
        replacement: u32,
        code: &mut Vec<W<'static>>,
    ) {
        self.storage(owner, code);
        code.extend([W::ArrayLen, W::LocalSet(capacity)]);
        self.get(owner, USED, code);
        code.push(W::LocalSet(used));
        self.get(owner, STICKY, code);
        code.extend([
            W::I32Eqz,
            W::LocalGet(capacity),
            W::LocalGet(used),
            W::I32Ne,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        self.copy_words(owner, used, used, replacement, code);
        self.set(owner, WORDS, W::LocalGet(replacement), code);
        code.extend([W::LocalGet(used), W::LocalSet(capacity), W::End]);
    }

    fn array_copy(self) -> W<'static> {
        W::ArrayCopy {
            array_type_index_dst: self.words,
            array_type_index_src: self.words,
        }
    }
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn bit_index<R: Read + Seek>(
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    negative(
        1,
        0,
        "bitIndex < 0: ",
        detail,
        Builtin::IndexOutOfBoundsException,
        linker,
        code,
    )
}

fn check_range<R: Read + Seek>(
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let error = Builtin::IndexOutOfBoundsException;
    negative(1, 0, "fromIndex < 0: ", detail, error, linker, code)?;
    negative(2, 0, "toIndex < 0: ", detail, error, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    code.push(W::Call(concat::word("fromIndex: ", linker)));
    list::decimal(1, linker, code)?;
    code.push(W::Call(concat::word(" > toIndex: ", linker)));
    list::decimal(2, linker, code)?;
    code.push(W::Call(linker.concatenate_strings(4)));
    list::throw_message(error, detail, linker, code);
    code.push(W::End);
    Ok(())
}

fn negative<R: Read + Seek>(
    local: u32,
    bound: i32,
    prefix: &str,
    detail: u32,
    exception: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::I32Const(bound),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.push(W::Call(concat::word(prefix, linker)));
    list::decimal(local, linker, code)?;
    code.push(W::Call(linker.concatenate_strings(2)));
    list::throw_message(exception, detail, linker, code);
    code.push(W::End);
    Ok(())
}

fn nonnull_argument<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() < 17 {
        nonnull(local, linker, code);
        return;
    }
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let detail = concat::word(message, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(detail),
        code,
    );
    code.push(W::End);
}

fn nonnull_set<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    nonnull_argument(
        1,
        "Cannot read field \"wordsInUse\" because \"set\" is null",
        linker,
        code,
    );
}

fn word_index(code: &mut Vec<W<'static>>) {
    code.extend([W::I32Const(6), W::I32ShrU]);
}

fn step(index: u32, delta: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(delta),
        W::I32Add,
        W::LocalSet(index),
    ]);
}

fn min(left: u32, right: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(left),
        W::LocalGet(right),
        W::LocalGet(left),
        W::LocalGet(right),
        W::I32LtU,
        W::Select,
    ]);
}

fn expand(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const REQUIRED: u32 = 1;
    const CAPACITY: u32 = 2;
    const USED_BEFORE: u32 = 3;
    const REPLACEMENT: u32 = 4;
    layout.get(0, USED, code);
    code.extend([
        W::LocalTee(USED_BEFORE),
        W::LocalGet(REQUIRED),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    layout.storage(0, code);
    code.extend([
        W::ArrayLen,
        W::LocalTee(CAPACITY),
        W::LocalGet(REQUIRED),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(CAPACITY),
        W::I32Const(1),
        W::I32Shl,
        W::LocalTee(CAPACITY),
        W::LocalGet(REQUIRED),
        W::LocalGet(CAPACITY),
        W::LocalGet(REQUIRED),
        W::I32GtU,
        W::Select,
        W::LocalSet(CAPACITY),
    ]);
    layout.copy_words(0, CAPACITY, USED_BEFORE, REPLACEMENT, code);
    layout.set(0, WORDS, W::LocalGet(REPLACEMENT), code);
    layout.set(0, STICKY, W::I32Const(0), code);
    code.push(W::End);
    layout.set(0, USED, W::LocalGet(REQUIRED), code);
    vec![ValType::I32, ValType::I32, PAYLOAD]
}

fn trim(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const USED_NOW: u32 = 1;
    layout.get(0, USED, code);
    code.extend([
        W::LocalSet(USED_NOW),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(USED_NOW),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    layout.storage(0, code);
    code.extend([
        W::LocalGet(USED_NOW),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(layout.words),
        W::I64Eqz,
        W::I32Eqz,
        W::BrIf(1),
    ]);
    step(USED_NOW, -1, code);
    code.extend([W::Br(0), W::End, W::End]);
    layout.set(0, USED, W::LocalGet(USED_NOW), code);
    vec![ValType::I32]
}

fn change<R: Read + Seek>(
    layout: Layout,
    operation: Change,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FIRST_BIT: u32 = 1;
    const LAST_BIT: u32 = 2;
    const FIRST_WORD: u32 = 3;
    const LAST_WORD: u32 = 4;
    const CURSOR: u32 = 5;
    const MASK: u32 = 6;
    // The final bit is inclusive so a single bit at Integer.MAX_VALUE is representable.
    for (bit, word) in [(FIRST_BIT, FIRST_WORD), (LAST_BIT, LAST_WORD)] {
        code.push(W::LocalGet(bit));
        word_index(code);
        code.push(W::LocalSet(word));
    }
    if operation == Change::Clear {
        layout.get(0, USED, code);
        code.extend([
            W::LocalGet(FIRST_WORD),
            W::I32LeU,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        code.push(W::LocalGet(LAST_WORD));
        layout.get(0, USED, code);
        code.extend([W::I32GeU, W::If(BlockType::Empty)]);
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(BIT_SET, "length", "()I", linker)?),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(LAST_BIT),
        ]);
        layout.get(0, USED, code);
        code.extend([W::I32Const(1), W::I32Sub, W::LocalSet(LAST_WORD), W::End]);
    } else {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(LAST_WORD),
            W::I32Const(1),
            W::I32Add,
            W::Call(linker.bit_set_helper(Helper::Expand)),
        ]);
    }
    code.extend([
        W::LocalGet(FIRST_WORD),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(LAST_WORD),
        W::I32GtU,
        W::BrIf(1),
        W::I64Const(-1),
        W::LocalGet(FIRST_BIT),
        W::I64ExtendI32U,
        W::I64Shl,
        W::I64Const(-1),
        W::LocalGet(CURSOR),
        W::LocalGet(FIRST_WORD),
        W::I32Eq,
        W::Select,
        W::LocalSet(MASK),
        W::I64Const(-1),
        W::I32Const(63),
        W::LocalGet(LAST_BIT),
        W::I32Sub,
        W::I64ExtendI32U,
        W::I64ShrU,
        W::I64Const(-1),
        W::LocalGet(CURSOR),
        W::LocalGet(LAST_WORD),
        W::I32Eq,
        W::Select,
        W::LocalGet(MASK),
        W::I64And,
        W::LocalSet(MASK),
    ]);
    layout.storage(0, code);
    code.push(W::LocalGet(CURSOR));
    layout.word(0, CURSOR, code);
    code.push(W::LocalGet(MASK));
    code.extend(match operation {
        Change::Set => vec![W::I64Or],
        Change::Clear => vec![W::I64Const(-1), W::I64Xor, W::I64And],
        Change::Flip => vec![W::I64Xor],
    });
    code.push(W::ArraySet(layout.words));
    step(CURSOR, 1, code);
    code.extend([W::Br(0), W::End, W::End]);
    if operation != Change::Set {
        code.extend([W::LocalGet(0), W::Call(linker.bit_set_helper(Helper::Trim))]);
    }
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, ValType::I64])
}

fn scan<R: Read + Seek>(
    layout: Layout,
    reverse: bool,
    clear: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const START: u32 = 1;
    const DETAIL: u32 = 2;
    const CURSOR: u32 = 3;
    const WORD: u32 = 4;
    const LIMIT: u32 = 5;
    let (bound, prefix) = if reverse {
        (-1, "fromIndex < -1: ")
    } else {
        (0, "fromIndex < 0: ")
    };
    negative(
        START,
        bound,
        prefix,
        DETAIL,
        Builtin::IndexOutOfBoundsException,
        linker,
        code,
    )?;
    if reverse {
        code.extend([
            W::LocalGet(START),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::LocalGet(START));
    word_index(code);
    code.push(W::LocalTee(CURSOR));
    layout.get(0, USED, code);
    code.extend([W::LocalTee(LIMIT), W::I32GeU, W::If(BlockType::Empty)]);
    if clear {
        code.push(W::LocalGet(START));
    } else if reverse {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(BIT_SET, "length", "()I", linker)?),
            W::I32Const(1),
            W::I32Sub,
        ]);
    } else {
        code.push(W::I32Const(-1));
    }
    code.extend([W::Return, W::End]);

    let read_word = |code: &mut Vec<W<'static>>| {
        layout.word(0, CURSOR, code);
        if clear {
            code.extend([W::I64Const(-1), W::I64Xor]);
        }
    };
    read_word(code);
    code.push(W::I64Const(-1));
    if reverse {
        code.extend([
            W::I32Const(63),
            W::LocalGet(START),
            W::I32Sub,
            W::I64ExtendI32U,
            W::I64ShrU,
        ]);
    } else {
        code.extend([W::LocalGet(START), W::I64ExtendI32U, W::I64Shl]);
    }
    code.extend([
        W::I64And,
        W::LocalSet(WORD),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(WORD),
        W::I64Eqz,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::I32Const(6),
        W::I32Shl,
    ]);
    if reverse {
        code.extend([
            W::I32Const(63),
            W::I32Add,
            W::LocalGet(WORD),
            W::I64Clz,
            W::I32WrapI64,
            W::I32Sub,
        ]);
    } else {
        code.extend([W::LocalGet(WORD), W::I64Ctz, W::I32WrapI64, W::I32Add]);
    }
    code.extend([W::Return, W::End]);
    step(CURSOR, if reverse { -1 } else { 1 }, code);
    code.push(W::LocalGet(CURSOR));
    if reverse {
        code.extend([W::I32Const(0), W::I32LtS]);
    } else {
        code.extend([W::LocalGet(LIMIT), W::I32GeU]);
    }
    code.push(W::BrIf(1));
    read_word(code);
    code.extend([W::LocalSet(WORD), W::Br(0), W::End, W::End]);
    if clear && !reverse {
        code.extend([W::LocalGet(LIMIT), W::I32Const(6), W::I32Shl]);
    } else {
        code.push(W::I32Const(-1));
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I64, ValType::I32])
}

fn accumulate(layout: Layout, hash: bool, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    const CURSOR: u32 = 1;
    const ACC: u32 = 2;
    if hash {
        code.extend([W::I64Const(1234), W::LocalSet(ACC)]);
    }
    layout.get(0, USED, code);
    code.extend([
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    step(CURSOR, -1, code);
    code.push(W::LocalGet(ACC));
    layout.word(0, CURSOR, code);
    if hash {
        code.extend([
            W::LocalGet(CURSOR),
            W::I32Const(1),
            W::I32Add,
            W::I64ExtendI32U,
            W::I64Mul,
            W::I64Xor,
        ]);
    } else {
        code.extend([W::I64Popcnt, W::I64Add]);
    }
    code.extend([W::LocalSet(ACC), W::Br(0), W::End, W::End, W::LocalGet(ACC)]);
    if hash {
        code.extend([W::LocalGet(ACC), W::I64Const(32), W::I64ShrU, W::I64Xor]);
    }
    code.push(W::I32WrapI64);
    vec![ValType::I32, ValType::I64]
}

fn compare<R: Read + Seek>(
    layout: Layout,
    equal: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const CURSOR: u32 = 4;
    if equal {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(layout.class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    } else {
        nonnull_set(linker, code);
    }
    layout.get(0, USED, code);
    code.push(W::LocalSet(LEFT));
    layout.get(1, USED, code);
    code.push(W::LocalSet(RIGHT));
    if equal {
        code.extend([
            W::LocalGet(LEFT),
            W::LocalGet(RIGHT),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::LocalGet(LEFT),
        ]);
    } else {
        min(LEFT, RIGHT, code);
    }
    code.extend([
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    step(CURSOR, -1, code);
    layout.word(0, CURSOR, code);
    layout.word(1, CURSOR, code);
    if equal {
        code.push(W::I64Ne);
    } else {
        code.extend([W::I64And, W::I64Eqz, W::I32Eqz]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(i32::from(!equal)),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(i32::from(equal)),
    ]);
    vec![ValType::I32; 3]
}

fn logic<R: Read + Seek>(
    layout: Layout,
    operation: Logic,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const COMMON: u32 = 4;
    const CURSOR: u32 = 5;
    nonnull_set(linker, code);
    if matches!(operation, Logic::And | Logic::Or) {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    layout.get(0, USED, code);
    code.push(W::LocalSet(LEFT));
    layout.get(1, USED, code);
    code.push(W::LocalSet(RIGHT));
    min(LEFT, RIGHT, code);
    code.push(W::LocalSet(COMMON));
    if matches!(operation, Logic::And) {
        layout.storage(0, code);
        code.extend([
            W::LocalGet(COMMON),
            W::I64Const(0),
            W::LocalGet(LEFT),
            W::LocalGet(COMMON),
            W::I32Sub,
            W::ArrayFill(layout.words),
        ]);
        layout.set(0, USED, W::LocalGet(COMMON), code);
    } else if matches!(operation, Logic::Or | Logic::Xor) {
        code.extend([
            W::LocalGet(RIGHT),
            W::LocalGet(LEFT),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(RIGHT),
            W::Call(linker.bit_set_helper(Helper::Expand)),
        ]);
        layout.storage(0, code);
        code.push(W::LocalGet(COMMON));
        layout.storage(1, code);
        code.extend([
            W::LocalGet(COMMON),
            W::LocalGet(RIGHT),
            W::LocalGet(COMMON),
            W::I32Sub,
            layout.array_copy(),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(COMMON),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    step(CURSOR, -1, code);
    layout.storage(0, code);
    code.push(W::LocalGet(CURSOR));
    layout.word(0, CURSOR, code);
    layout.word(1, CURSOR, code);
    if matches!(operation, Logic::AndNot) {
        code.extend([W::I64Const(-1), W::I64Xor]);
    }
    code.push(match operation {
        Logic::And | Logic::AndNot => W::I64And,
        Logic::Or => W::I64Or,
        Logic::Xor => W::I64Xor,
    });
    code.extend([W::ArraySet(layout.words), W::Br(0), W::End, W::End]);
    if !matches!(operation, Logic::Or) {
        code.extend([W::LocalGet(0), W::Call(linker.bit_set_helper(Helper::Trim))]);
    }
    vec![ValType::I32; 4]
}
