//! The validated browser reports contain little-endian 16-bit words.
//! Save each grid report intact and return fresh Java arrays on each query.
use super::*;
pub(super) const REPORT: u32 = 5;
const HEADER: i32 = 9;
const STRIDE: i32 = 6;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Query {
    Origin,
    Axes(bool),
    Location,
}

fn word(chars: u32, buf: u32, base: Option<u32>, offset: i32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(buf), cast(chars), W::I32Const(offset)]);
    if let Some(i) = base {
        c.extend([W::LocalGet(i), W::I32Add]);
    }
    c.push(W::ArrayGetU(chars));
}
pub(super) fn integer(
    chars: u32,
    buf: u32,
    base: Option<u32>,
    offset: i32,
    c: &mut Vec<W<'static>>,
) {
    word(chars, buf, base, offset, c);
    word(chars, buf, base, offset + 1, c);
    c.extend([W::I32Const(16), W::I32Shl, W::I32Or]);
}

pub(super) struct Input {
    pub node: u32,
    pub op: u32,
    pub id: u32,
    pub buffer: u32,
    pub length: u32,
    pub index: u32,
    pub tmp: u32,
    pub pending: u32,
}
impl Input {
    pub(super) fn emit<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let Self {
            node,
            op,
            id,
            buffer,
            length,
            index,
            tmp,
            pending,
        } = *self;
        let chars = l.classes.load("[C")?;
        let class = l.classes.load_builtin(COMPONENT);
        let layout = l.classes.load_builtin(bag::MANAGER);
        c.extend([
            W::LocalGet(op),
            W::I32Const(12),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(class, PARENT, node, c);
        c.extend([
            W::LocalTee(tmp),
            W::RefIsNull,
            W::I32Eqz,
            W::LocalGet(node),
            W::RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Desktop(Window)),
            )),
            W::I32Or,
            W::If(BlockType::Empty),
            W::I32Const(2),
            W::LocalSet(index),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(length),
            W::I32GeU,
            W::BrIf(1),
        ]);
        field(class, ID, node, c);
        word(chars, buffer, Some(index), 0, c);
        c.push(W::I32Eq);
        c.extend([
            W::LocalGet(tmp),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
        ]);
        field(class, ID, tmp, c);
        c.push(W::End);
        word(chars, buffer, Some(index), 1, c);
        c.extend([W::I32Eq, W::I32And, W::If(BlockType::Empty)]);
        // A fixed-position application layout needs another pass only
        // when its available space actually changes.
        field(class, LAYOUT_VALID, node, c);
        c.push(W::If(BlockType::Empty));
        events::changed(node, WIDTH, 2, |i, c| {
            integer(chars, buffer, Some(index), 6 + i as i32 * 2, c)
        }, l, c);
        c.push(W::If(BlockType::Empty));
        put(class, node, LAYOUT_VALID, W::I32Const(0), c);
        c.extend([W::I32Const(1), W::LocalSet(pending), W::End, W::End]);
        routing::enabled(class, node, events::COMPONENTS, l, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(node),
            cast(class),
        ]);
        field(class, events::PENDING, node, c);
        events::changed(
            node,
            X,
            4,
            |i, c| integer(chars, buffer, Some(index), 2 + i as i32 * 2, c),
            l,
            c,
        );
        c.extend([
            W::I32Or,
            store(class, events::PENDING),
            W::LocalGet(pending),
        ]);
        field(class, events::PENDING, node, c);
        c.extend([
            W::I32Or,
            W::LocalSet(pending),
            W::End,
            W::LocalGet(node),
            cast(class),
        ]);
        for i in 0..4 {
            integer(chars, buffer, Some(index), 2 + i * 2, c);
        }
        c.extend([
            W::StructNew(l.builtin_instance(rectangle::OWNER)),
            store(class, MEASURED),
        ]);
        word(chars, buffer, None, 1, c);
        c.extend([W::I32Const(31), W::I32Eq, W::If(BlockType::Empty)]);
        for axis in 0..2 {
            c.extend([W::LocalGet(node), cast(class)]);
            integer(chars, buffer, Some(index), 10 + axis * 2, c);
            c.push(store(class, SCREEN_OFFSET + axis as u32));
        }
        c.extend([
            W::End,
            W::Br(2),
            W::End,
            W::LocalGet(index),
            W::I32Const(14),
            W::I32Const(10),
        ]);
        word(chars, buffer, None, 1, c);
        c.extend([
            W::I32Const(31),
            W::I32Eq,
            W::Select,
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::End,
            W::End,
        ]);
        field(class, ID, node, c);
        c.extend([
            W::LocalGet(id),
            W::I32Eq,
            W::LocalGet(op),
            W::I32Const(11),
            W::I32Eq,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        field(class, LAYOUT, node, c);
        c.extend([
            W::LocalTee(tmp),
            W::RefTestNonNull(HeapType::Concrete(layout)),
            W::If(BlockType::Empty),
            W::LocalGet(tmp),
            cast(layout),
            W::LocalGet(length),
            W::ArrayNewDefault(chars),
            W::LocalTee(tmp),
            store(layout, REPORT),
            W::LocalGet(tmp),
            cast(chars),
            W::I32Const(0),
            W::LocalGet(buffer),
            cast(chars),
            W::I32Const(0),
            W::LocalGet(length),
            W::ArrayCopy {
                array_type_index_dst: chars,
                array_type_index_src: chars,
            },
            W::End,
            W::End,
        ]);
        Ok(())
    }
}

impl Query {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let chars = l.classes.load("[C")?;
        let layout = l.classes.load_builtin(bag::MANAGER);
        let point = l.builtin_instance(point::OWNER);
        let buf = if matches!(self, Self::Location) { 3 } else { 1 };
        let count = buf + 1;
        let i = buf + 2;
        let cursor = buf + 3;
        let result = buf + 4;
        let row = buf + 5;
        field(layout, REPORT, 0, c);
        c.extend([
            W::LocalTee(buf),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(HEADER),
            W::ArrayNewDefault(chars),
            W::LocalSet(buf),
            W::End,
        ]);
        if matches!(self, Self::Origin) {
            integer(chars, buf, None, 2, c);
            integer(chars, buf, None, 4, c);
            c.push(W::StructNew(point));
            return Ok(vec![PAYLOAD]);
        }
        let axes = if let Self::Axes(weights) = self {
            let outer = l.classes.load(if weights { "[[D" } else { "[[I" })?;
            let inner = l.classes.load(if weights { "[D" } else { "[I" })?;
            c.extend([
                W::I32Const(2),
                W::ArrayNewDefault(outer),
                W::LocalSet(result),
            ]);
            Some((outer, inner, weights))
        } else {
            None
        };
        c.extend([W::I32Const(HEADER), W::LocalSet(cursor)]);
        for axis in 0..2 {
            word(chars, buf, None, 7 + axis, c);
            c.extend([W::LocalSet(count), W::I32Const(0), W::LocalSet(i)]);
            if let Some((outer, inner, _)) = axes {
                c.extend([
                    W::LocalGet(result),
                    cast(outer),
                    W::I32Const(axis),
                    W::LocalGet(count),
                    W::ArrayNewDefault(inner),
                    W::LocalTee(row),
                    W::ArraySet(outer),
                ]);
            } else {
                let coord = axis as u32 + 1;
                c.push(W::LocalGet(coord));
                integer(chars, buf, None, 2 + axis * 2, c);
                c.extend([W::I32Sub, W::LocalSet(coord)]);
                if axis == 0 {
                    word(chars, buf, None, 6, c);
                    c.extend([
                        W::If(BlockType::Empty),
                        W::LocalGet(count),
                        W::I32Const(1),
                        W::I32Sub,
                        W::LocalSet(i),
                        W::End,
                    ]);
                }
            }
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(i),
                W::LocalGet(count),
                W::I32GeU,
                W::BrIf(1),
            ]);
            if let Some((_, inner, weights)) = axes {
                c.extend([W::LocalGet(row), cast(inner), W::LocalGet(i)]);
                if weights {
                    integer(chars, buf, Some(cursor), 2, c);
                    c.push(W::I64ExtendI32U);
                    integer(chars, buf, Some(cursor), 4, c);
                    c.extend([
                        W::I64ExtendI32U,
                        W::I64Const(32),
                        W::I64Shl,
                        W::I64Or,
                        W::F64ReinterpretI64,
                    ]);
                } else {
                    integer(chars, buf, Some(cursor), 0, c);
                }
                c.extend([
                    W::ArraySet(inner),
                    W::LocalGet(cursor),
                    W::I32Const(STRIDE),
                    W::I32Add,
                    W::LocalSet(cursor),
                ]);
            } else {
                let coord = axis as u32 + 1;
                c.extend([
                    W::LocalGet(coord),
                    W::LocalGet(i),
                    W::I32Const(STRIDE),
                    W::I32Mul,
                    W::I32Const(HEADER),
                    W::I32Add,
                ]);
                if axis == 1 {
                    word(chars, buf, None, 7, c);
                    c.extend([W::I32Const(STRIDE), W::I32Mul, W::I32Add]);
                }
                c.push(W::LocalSet(cursor));
                integer(chars, buf, Some(cursor), 0, c);
                c.extend([
                    W::I32Sub,
                    W::LocalTee(coord),
                    W::I32Const(0),
                    W::I32LtS,
                    W::BrIf(1),
                ]);
            }
            c.push(W::LocalGet(i));
            if axes.is_none() && axis == 0 {
                c.extend([W::I32Const(-1), W::I32Const(1)]);
                word(chars, buf, None, 6, c);
                c.push(W::Select);
            } else {
                c.push(W::I32Const(1));
            }
            c.extend([W::I32Add, W::LocalSet(i), W::Br(0), W::End, W::End]);
            if axes.is_none() {
                c.push(W::LocalGet(i));
            }
        }
        c.push(if axes.is_some() {
            W::LocalGet(result)
        } else {
            W::StructNew(point)
        });
        Ok(vec![
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
        ])
    }
}
