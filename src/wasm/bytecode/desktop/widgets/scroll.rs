//! The pane and its two adjustable objects share a single scroll position.
use super::*;
pub(super) const H: u32 = FIELDS.len() as u32;
pub(super) const V: u32 = H + 1;
pub(super) const POLICY: u32 = H + 2;
pub(super) const NO_WHEEL: u32 = H + 3;
const PANE: Builtin = Builtin::Desktop(ScrollPane);
const AXIS: Builtin = Builtin::Desktop(ScrollPaneAdjustable);
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init(bool),
    Position,
    Move(bool),
    Value,
}

fn position(pane: u32, axis: u32, node: u32, slot: u32, c: &mut Vec<W<'static>>) {
    field(pane, slot, node, c);
    c.extend([
        cast(axis),
        W::StructGet {
            struct_type_index: axis,
            field_index: 2,
        },
    ]);
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let pane = l.classes.load_builtin(PANE);
        let axis = l.classes.load_builtin(AXIS);
        match self {
            Self::Init(arg) => {
                Method::Init(false, false).emit(pane, l, c)?;
                if arg {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(2),
                        W::I32GtU,
                        W::If(BlockType::Empty),
                    ]);
                    c.extend(exceptions::throw_new(
                        l.exception(Builtin::IllegalArgumentException),
                    ));
                    c.push(W::End);
                    put(pane, 0, POLICY, W::LocalGet(1), c);
                }
                for i in 0..2 {
                    c.extend([
                        W::LocalGet(0),
                        cast(pane),
                        W::LocalGet(0),
                        W::I32Const(i),
                        W::I32Const(0),
                        NIL,
                        W::I32Const(1),
                        W::I32Const(10),
                        W::StructNew(l.builtin_instance(AXIS)),
                        store(pane, H + i as u32),
                    ]);
                }
            }
            Self::Position => {
                for slot in [H, V] {
                    position(pane, axis, 0, slot, c);
                }
                c.push(W::StructNew(l.builtin_instance(point::OWNER)));
            }
            Self::Move(point_arg) => {
                if point_arg {
                    null_check(l, c);
                }
                for i in 0..2 {
                    field(pane, H + i, 0, c);
                    if point_arg {
                        field(l.classes.load_builtin(point::OWNER), i, 1, c);
                    } else {
                        c.push(W::LocalGet(1 + i));
                    }
                    c.push(W::Call(virtual_call(AXIS, "setValue", "(I)V", l)?));
                }
            }
            Self::Value => {
                // Ignore duplicate reports from scrollTo, including callback-driven changes.
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::LocalSet(1),
                    W::End,
                ]);
                field(axis, 2, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                put(axis, 0, 2, W::LocalGet(1), c);
                field(axis, 3, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::I32Const(601),
                    W::LocalGet(1),
                    W::I32Const(5), // AdjustmentEvent.TRACK
                    W::I32Const(0),
                    W::StructNew(l.builtin_instance(Builtin::Desktop(AdjustmentEvent))),
                    W::LocalSet(3),
                    W::Loop(BlockType::Empty),
                ]);
                let link = l.classes.load_builtin(LINK);
                field(link, 0, 2, c);
                field(link, 1, 2, c);
                c.extend([
                    W::LocalSet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        Builtin::Desktop(AdjustmentListener),
                        "adjustmentValueChanged",
                        "(Ljava/awt/event/AdjustmentEvent;)V",
                        l,
                    )?),
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn render<R: Read + Seek>(
    node: u32,
    number: u32,
    to_chars: u32,
    exchange: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let pane = l.classes.load_builtin(PANE);
    let axis = l.classes.load_builtin(AXIS);
    c.extend([
        W::LocalGet(node),
        W::RefTestNonNull(HeapType::Concrete(pane)),
        W::If(BlockType::Empty),
        literal("scroll\t", l),
    ]);
    field(pane, ID, node, c);
    c.extend([W::Call(number), literal("\t", l)]);
    field(pane, POLICY, node, c);
    c.extend([
        W::Call(number),
        literal("\tfalse\ttrue", l),
        literal("\ttrue\ttrue", l),
    ]);
    field(pane, NO_WHEEL, node, c);
    c.push(W::TypedSelect(PAYLOAD));
    for slot in [H, V] {
        c.push(literal("\t", l));
        position(pane, axis, node, slot, c);
        c.push(W::Call(number));
    }
    for slot in [H, V] {
        for index in [4, 5] {
            c.push(literal("\t", l));
            field(pane, slot, node, c);
            c.extend([
                cast(axis),
                W::StructGet {
                    struct_type_index: axis,
                    field_index: index,
                },
                W::Call(number),
            ]);
        }
    }
    c.push(W::Call(l.concatenate_strings(17)));
    display::send(to_chars, exchange, c);
    c.push(W::End);
}
