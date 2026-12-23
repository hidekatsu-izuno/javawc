//! The pane and its two adjustable objects share a single scroll position.
use super::*;
mod layout;
use W::*;
const E: BlockType = BlockType::Empty;
const INT: ValType = ValType::I32;
pub(in crate::wasm::bytecode::desktop) const PANE_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, INT, INT, INT, INT, INT, INT, INT];
pub(in crate::wasm::bytecode::desktop) const AXIS_FIELDS: &[ValType] =
    &[PAYLOAD, INT, INT, PAYLOAD, INT, INT, INT, INT, INT];
const LEFT: u32 = H + 4;
const BOTTOM: u32 = H + 5;
const RIGHT: u32 = H + 6;
pub(super) const BAR_W: u32 = H + 7;
pub(super) const BAR_H: u32 = H + 8;
pub(super) const EXTENT: u32 = 6;
pub(super) const MAX: u32 = 7;
pub(super) const ADJUSTING: u32 = 8;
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
    Insets,
    Viewport,
    Print,
    Layout,
    LayoutError,
    SpanError,
    Adjusting,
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
        if matches!(self, Self::Position | Self::Move(false)) {
            field(pane, FIRST, 0, c);
            c.extend([RefIsNull, If(E)]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::NullPointerException),
            ));
            c.push(End);
        }
        match self {
            Self::Print => return layout::print(l, c),
            Self::Layout => return layout::arrange(l, c),
            Self::LayoutError | Self::SpanError => {
                let message = if matches!(self, Self::LayoutError) {
                    "ScrollPane controls layout"
                } else {
                    "Can be set by scrollpane only"
                };
                exceptions::throw_new_with_message(l.exception(AWT_ERROR), literal(message, l), c);
            }
            Self::Insets => {
                c.push(I32Const(0));
                for slot in [LEFT, BOTTOM, RIGHT] {
                    field(pane, slot, 0, c);
                }
                c.push(StructNew(l.builtin_instance(point::INSETS)));
            }
            Self::Viewport => {
                let insets = l.classes.load_builtin(point::INSETS);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(PANE, "getInsets", "()Ljava/awt/Insets;", l)?),
                    LocalSet(1),
                ]);
                for (size, offsets) in [(WIDTH, [1, 3]), (HEIGHT, [0, 2])] {
                    geometry::value(0, size, l, c);
                    for offset in offsets {
                        field(insets, offset, 1, c);
                        c.push(I32Sub);
                    }
                }
                c.push(StructNew(l.builtin_instance(point::DIMENSION)));
                return Ok(vec![PAYLOAD]);
            }
            Self::Init(arg) => {
                Method::Init(false, false).emit(pane, l, c)?;
                for size in [WIDTH, HEIGHT] {
                    put(pane, 0, size, I32Const(100), c);
                }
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
                        I32Const(0),
                        I32Const(0),
                        I32Const(0),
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
            Self::Move(true) => {
                null_check(l, c);
                c.push(LocalGet(0));
                for i in 0..2 {
                    field(l.classes.load_builtin(point::OWNER), i, 1, c);
                }
                c.push(Call(virtual_call(PANE, "setScrollPosition", "(II)V", l)?));
            }
            Self::Move(false) => {
                for i in 0..2 {
                    field(pane, H + i, 0, c);
                    c.extend([
                        LocalGet(1 + i),
                        Call(virtual_call(AXIS, "setValue", "(I)V", l)?),
                    ]);
                }
            }
            Self::Value | Self::Adjusting => {
                let slot = if matches!(self, Self::Adjusting) {
                    ADJUSTING
                } else {
                    2
                };
                if slot == 2 {
                    c.extend([
                        LocalGet(1),
                        I32Const(0),
                        I32LtS,
                        If(E),
                        I32Const(0),
                        LocalSet(1),
                        End,
                    ]);
                    // Until the first browser report, let the viewport clip a queued request.
                    field(axis, MAX, 0, c);
                    c.push(If(E));
                    field(axis, MAX, 0, c);
                    field(axis, EXTENT, 0, c);
                    c.extend([I32Sub, LocalGet(1), I32LtS, If(E)]);
                    field(axis, MAX, 0, c);
                    field(axis, EXTENT, 0, c);
                    c.extend([I32Sub, LocalSet(1), End, End]);
                }
                field(axis, slot, 0, c);
                c.extend([LocalGet(1), I32Eq, If(E), Return, End]);
                put(axis, 0, slot, LocalGet(1), c);
                if slot == 2 {
                    layout::move_child(l, c)?;
                }
                field(axis, 3, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::I32Const(601),
                ]);
                field(axis, 2, 0, c);
                c.push(I32Const(5)); // AdjustmentEvent.TRACK
                field(axis, ADJUSTING, 0, c);
                c.extend([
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
    c.push(literal("viewport\t", l));
    field(pane, ID, node, c);
    c.extend([Call(number), Call(l.concatenate_strings(2))]);
    display::send(to_chars, exchange, c);
    c.push(W::End);
}

pub(super) fn report<R: Read + Seek>(
    node: u32,
    chars: u32,
    buffer: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let pane = l.classes.load_builtin(PANE);
    let axis = l.classes.load_builtin(AXIS);
    c.extend([
        LocalGet(node),
        RefTestNonNull(HeapType::Concrete(pane)),
        If(E),
    ]);
    for (i, slot) in [LEFT, BOTTOM, RIGHT, BAR_W, BAR_H].into_iter().enumerate() {
        c.extend([LocalGet(node), cast(pane)]);
        measurement::integer(chars, buffer, None, 2 + 2 * i as i32, c);
        c.push(store(pane, slot));
    }
    for (i, slot) in [H, V].into_iter().enumerate() {
        for (key, offset) in [(EXTENT, 12), (MAX, 16)] {
            field(pane, slot, node, c);
            c.push(cast(axis));
            measurement::integer(chars, buffer, None, offset + 2 * i as i32, c);
            c.push(store(axis, key));
        }
    }
    c.push(End);
}
