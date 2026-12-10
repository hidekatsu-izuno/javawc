//! Whole-tree spliterators split at existing nodes. Submaps reuse bounded cursors.

use crate::wasm::bytecode::sam::CONSUMER;

use super::*;

const SPLIT: &str = "()Ljava/util/Spliterator;";
const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const DISTINCT_ORDERED: i32 = 0x1 | 0x10;
const SORTED: i32 = 0x4;
const SIZED: i32 = 0x40;

const OWNER: u32 = 0;
const CURRENT: u32 = 1;
const FENCE: u32 = 2;
const SIDE: u32 = 3;
const ESTIMATE: u32 = 4;
const EXPECTED: u32 = 5;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Estimate,
    Split(bool),
    Characteristics(bool, bool),
    Comparator,
    RangeComparator,
    UnsortedComparator,
    Consume { descending: bool, each: bool },
    RangeConsume(bool),
    RangeEstimate,
    RangeSplit,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (TreeSet, "spliterator", SPLIT) => Self::Create,
        (TreeSetSpliterator | TreeSetDescendingSpliterator, "estimateSize", "()J") => Self::Estimate,
        (TreeSetSpliterator | TreeSetDescendingSpliterator, "trySplit", SPLIT) => Self::Split(class == TreeSetDescendingSpliterator),
        (TreeSetSpliterator | TreeSetDescendingSpliterator, "characteristics", "()I") => Self::Characteristics(class == TreeSetSpliterator, true),
        (TreeSetSpliterator | TreeSetDescendingSpliterator, "tryAdvance", ADVANCE)
            => Self::Consume { descending: class == TreeSetDescendingSpliterator, each: false },
        (TreeSetSpliterator | TreeSetDescendingSpliterator, "forEachRemaining", EACH)
            => Self::Consume { descending: class == TreeSetDescendingSpliterator, each: true },
        (TreeSetRangeIterator | TreeSetDescendingRangeIterator, "estimateSize", "()J") => Self::RangeEstimate,
        (TreeSetRangeIterator | TreeSetDescendingRangeIterator, "trySplit", SPLIT) => Self::RangeSplit,
        (TreeSetRangeIterator | TreeSetDescendingRangeIterator, "characteristics", "()I") => Self::Characteristics(class == TreeSetRangeIterator, false),
        (TreeSetRangeIterator | TreeSetDescendingRangeIterator, "tryAdvance", ADVANCE) => Self::RangeConsume(false),
        (TreeSetRangeIterator | TreeSetDescendingRangeIterator, "forEachRemaining", EACH) => Self::RangeConsume(true),
        (TreeSetSpliterator, "getComparator", COMPARATOR) => Self::Comparator,
        (TreeSetRangeIterator, "getComparator", COMPARATOR) => Self::RangeComparator,
        (TreeSetDescendingSpliterator | TreeSetDescendingRangeIterator, "getComparator", COMPARATOR) => Self::UnsortedComparator,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let cursor = Cursor { layout, class };
        Ok(match self {
            Self::Create => create(layout, linker, code),
            Self::Estimate => {
                cursor.bind(linker, code);
                code.extend(get(class, ESTIMATE, 0));
                code.push(W::I64ExtendI32S);
                Vec::new()
            }
            Self::Split(descending) => cursor.split(descending, linker, code),
            Self::Characteristics(sorted, full) => {
                code.push(W::I32Const(
                    DISTINCT_ORDERED | if sorted { SORTED } else { 0 },
                ));
                if full {
                    code.extend(get(class, SIDE, 0));
                    code.extend([W::I32Eqz, W::I32Const(SIZED), W::I32Mul, W::I32Or]);
                }
                Vec::new()
            }
            Self::Comparator => {
                cursor.owner_field(ORDERING, code);
                Vec::new()
            }
            Self::RangeComparator => {
                super::cursor::range_comparator(class, code);
                Vec::new()
            }
            Self::UnsortedComparator => {
                throw(Builtin::IllegalStateException, linker, code);
                Vec::new()
            }
            Self::Consume { descending, each } => cursor.consume(descending, each, linker, code)?,
            Self::RangeConsume(each) => range_consume(class, each, linker, code)?,
            Self::RangeEstimate => {
                code.push(W::I64Const(i64::MAX));
                Vec::new()
            }
            Self::RangeSplit => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
        })
    }
}

fn create<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend(get(layout.set, WHOLE_TREE, 0));
    code.push(W::If(BlockType::Result(PAYLOAD)));
    code.extend(get(layout.set, DESCENDING, 0));
    code.push(W::If(BlockType::Result(PAYLOAD)));
    for (class, estimate, branch) in [
        (TreeSetDescendingSpliterator, -2, W::Else),
        (TreeSetSpliterator, -1, W::End),
    ] {
        code.extend(get(layout.set, STATE, 0));
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::I32Const(estimate),
            W::I32Const(0),
            W::StructNew(linker.builtin_instance(Builtin::Collections(class))),
            branch,
        ]);
    }
    code.push(W::Else);
    let locals = super::cursor::create(layout, false, linker, code);
    code.push(W::End);
    locals
}

#[derive(Clone, Copy)]
struct Cursor {
    class: u32,
    layout: Layout,
}

impl Cursor {
    fn receiver(self, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(0), cast(self.class)]);
    }

    fn owner_field(self, field: u32, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, OWNER, 0));
        code.extend([
            cast(self.layout.state),
            W::StructGet {
                struct_type_index: self.layout.state,
                field_index: field,
            },
        ]);
    }

    fn bind<R: Read + Seek>(self, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, ESTIMATE, 0));
        code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
        self.receiver(code);
        self.owner_field(ROOT, code);
        code.extend(get(self.class, ESTIMATE, 0));
        code.extend([
            W::I32Const(-2),
            W::I32Eq,
            W::Call(linker.tree_set_helper(Helper::Extreme)),
            set(self.class, CURRENT),
        ]);
        for (target, source) in [(EXPECTED, VERSION), (ESTIMATE, SIZE)] {
            self.receiver(code);
            self.owner_field(source, code);
            code.push(set(self.class, target));
        }
        code.push(W::End);
    }

    fn finished(self, current: u32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(current), W::RefIsNull, W::LocalGet(current)]);
        code.extend(get(self.class, FENCE, 0));
        code.extend([W::RefEq, W::I32Or]);
    }

    fn check_version<R: Read + Seek>(self, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
        self.owner_field(VERSION, code);
        code.extend(get(self.class, EXPECTED, 0));
        code.extend([W::I32Ne, W::If(BlockType::Empty)]);
        throw(Builtin::ConcurrentModificationException, linker, code);
        code.push(W::End);
    }

    fn split<R: Read + Seek>(
        self,
        descending: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        const NODE: u32 = 1;
        const END: u32 = 2;
        const PIVOT: u32 = 3;
        const HALF: u32 = 4;
        self.bind(linker, code);
        code.extend(get(self.class, CURRENT, 0));
        code.push(W::LocalSet(NODE));
        self.finished(NODE, code);
        return_null_if(code);

        // Find a partition node by following links within the current interval.
        code.extend(get(self.class, SIDE, 0));
        code.extend([W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
        self.owner_field(ROOT, code);
        code.push(W::Else);
        code.extend(get(self.class, SIDE, 0));
        code.extend([
            W::I32Const(0),
            if descending { W::I32LtS } else { W::I32GtS },
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        code.extend(get(
            self.layout.node,
            if descending { LEFT } else { RIGHT },
            NODE,
        ));
        code.push(W::Else);
        code.extend(get(self.class, FENCE, 0));
        code.extend([
            W::LocalTee(END),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
        ]);
        code.extend(get(
            self.layout.node,
            if descending { RIGHT } else { LEFT },
            END,
        ));
        code.extend([
            W::End,
            W::End,
            W::End,
            W::LocalTee(PIVOT),
            W::RefIsNull,
            W::LocalGet(PIVOT),
            W::LocalGet(NODE),
            W::RefEq,
            W::I32Or,
        ]);
        code.extend(get(self.class, FENCE, 0));
        code.extend([W::LocalGet(PIVOT), W::RefEq, W::I32Or]);
        return_null_if(code);

        self.owner_field(ORDERING, code);
        code.extend(get(self.layout.node, KEY, NODE));
        code.extend(get(self.layout.node, KEY, PIVOT));
        code.extend([
            W::Call(linker.tree_set_helper(Helper::Compare)),
            W::I32Const(0),
            if descending { W::I32LeS } else { W::I32GeS },
        ]);
        return_null_if(code);

        write(self.class, CURRENT, 0, W::LocalGet(PIVOT), code);
        write(self.class, SIDE, 0, W::I32Const(1), code);
        self.receiver(code);
        code.extend(get(self.class, ESTIMATE, 0));
        code.extend([
            W::I32Const(1),
            W::I32ShrU,
            W::LocalTee(HALF),
            set(self.class, ESTIMATE),
        ]);
        code.extend(get(self.class, OWNER, 0));
        code.extend([
            W::LocalGet(NODE),
            W::LocalGet(PIVOT),
            W::I32Const(-1),
            W::LocalGet(HALF),
        ]);
        code.extend(get(self.class, EXPECTED, 0));
        code.push(W::StructNew(self.class));
        vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
    }

    fn consume<R: Read + Seek>(
        self,
        descending: bool,
        each: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const NODE: u32 = 2;
        let step = linker.tree_set_helper(Helper::Step(descending));
        let consumer = virtual_call(
            Builtin::Sam(CONSUMER),
            CONSUMER.method,
            CONSUMER.descriptor,
            linker,
        )?;
        nonnull(1, linker, code);
        self.bind(linker, code);
        code.extend(get(self.class, CURRENT, 0));
        code.push(W::LocalSet(NODE));
        self.finished(NODE, code);
        code.push(W::If(BlockType::Empty));
        if !each {
            code.push(W::I32Const(0));
        }
        code.extend([W::Return, W::End]);

        self.receiver(code);
        if each {
            code.extend(get(self.class, FENCE, 0));
        } else {
            code.extend([W::LocalGet(NODE), W::Call(step)]);
        }
        code.push(set(self.class, CURRENT));
        if each {
            code.push(W::Loop(BlockType::Empty));
        }
        code.push(W::LocalGet(1));
        code.extend(get(self.layout.node, KEY, NODE));
        code.push(W::Call(consumer));
        if each {
            code.extend([W::LocalGet(NODE), W::Call(step), W::LocalSet(NODE)]);
            self.finished(NODE, code);
            code.extend([W::I32Eqz, W::BrIf(0), W::End]);
        }
        self.check_version(linker, code);
        if !each {
            code.push(W::I32Const(1));
        }
        Ok(vec![PAYLOAD])
    }
}

fn return_null_if(code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
}

fn range_consume<R: Read + Seek>(
    class: u32,
    each: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let next = invoke(Iterator, "next", NEXT, linker)?;
    let consumer = virtual_call(
        Builtin::Sam(CONSUMER),
        CONSUMER.method,
        CONSUMER.descriptor,
        linker,
    )?;
    if each {
        code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
        super::cursor::has_next(class, code);
        code.extend([W::I32Eqz, W::BrIf(1)]);
    } else {
        super::cursor::has_next(class, code);
        code.extend([W::If(BlockType::Empty)]);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(next),
        W::Call(consumer),
    ]);
    if each {
        code.extend([W::Br(0), W::End, W::End]);
    } else {
        code.extend([W::I32Const(1), W::Return, W::End, W::I32Const(0)]);
    }
    Ok(Vec::new())
}
