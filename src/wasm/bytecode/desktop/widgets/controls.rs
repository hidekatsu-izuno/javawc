//! State for native HTML radio groups, multiline editors and range controls.
use super::*;
const BAR_CLASS: Builtin = Builtin::Desktop(Scrollbar);
const CHECK: Builtin = Builtin::Desktop(Checkbox);
const GROUP: Builtin = Builtin::Desktop(CheckboxGroup);
const VALUE: u32 = BASE + 1;
const EXTENT: u32 = BASE + 2;
const MIN: u32 = BASE + 3;
const MAX: u32 = BASE + 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Radio(u32),
    Check,
    SelectRadio,
    Area(bool, u32),
    Append,
    Bar(u32),
    Increment(u32),
    Values,
    Value,
    Adjusting,
}

fn at_least_one(local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(local),
        W::End,
    ]);
}
fn set_value(class: u32, arg: u32, c: &mut Vec<W<'static>>) {
    c.push(W::LocalGet(arg));
    field(class, MIN, 0, c);
    c.extend([W::I32LtS, W::If(BlockType::Empty)]);
    field(class, MIN, 0, c);
    c.extend([W::LocalSet(arg), W::End, W::LocalGet(0), cast(class)]);
    field(class, MAX, 0, c);
    field(class, EXTENT, 0, c);
    c.extend([W::I32Sub, W::LocalGet(arg), W::LocalGet(arg)]);
    field(class, MAX, 0, c);
    field(class, EXTENT, 0, c);
    c.extend([W::I32Sub, W::I32GtS, W::Select, store(class, VALUE)]);
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Bar(n) => {
                Method::Init(false, false).emit(class, l, c)?;
                if n != 0 {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(1),
                        W::I32GtU,
                        W::If(BlockType::Empty),
                    ]);
                    c.extend(exceptions::throw_new(
                        l.exception(Builtin::IllegalArgumentException),
                    ));
                    c.push(W::End);
                }
                put(
                    class,
                    0,
                    BASE,
                    if n == 0 {
                        W::I32Const(1)
                    } else {
                        W::LocalGet(1)
                    },
                    c,
                );
                put(class, 0, BASE + 5, W::I32Const(1), c);
                put(class, 0, BASE + 6, W::I32Const(10), c);
                if n == 5 {
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::LocalGet(4),
                        W::LocalGet(5),
                        W::Call(virtual_call(BAR_CLASS, "setValues", "(IIII)V", l)?),
                    ]);
                } else {
                    put(class, 0, EXTENT, W::I32Const(10), c);
                    put(class, 0, MAX, W::I32Const(100), c);
                }
            }
            Self::Values => {
                // The positive span must fit a signed Java int even at the endpoints.
                c.extend([
                    W::LocalGet(3),
                    W::I32Const(i32::MAX),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(i32::MAX - 1),
                    W::LocalSet(3),
                    W::End,
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::I32LeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::End,
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::I32Sub,
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::I32Const(i32::MAX),
                    W::I32Add,
                    W::LocalSet(4),
                    W::End,
                ]);
                at_least_one(2, c);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::I32Sub,
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::I32Sub,
                    W::LocalSet(2),
                    W::End,
                ]);
                for i in 2..=4 {
                    put(class, 0, BASE + i, W::LocalGet(i), c);
                }
                field(class, VALUE, 0, c);
                c.push(W::LocalSet(5));
                set_value(class, 1, c);
                access::actions::property(class, 0, VALUE, 5, None, l, c)?;
                return Ok(vec![ValType::I32]);
            }
            Self::Value | Self::Adjusting => {
                let (slot, key) = if matches!(self, Self::Value) {
                    (VALUE, None)
                } else {
                    (BASE + 7, Some("BUSY"))
                };
                field(class, slot, 0, c);
                c.push(W::LocalSet(2));
                if slot == VALUE {
                    set_value(class, 1, c);
                } else {
                    put(class, 0, slot, W::LocalGet(1), c);
                }
                access::actions::property(class, 0, slot, 2, key, l, c)?;
                return Ok(vec![ValType::I32]);
            }
            Self::Increment(slot) => {
                at_least_one(1, c);
                put(class, 0, slot, W::LocalGet(1), c);
            }
            Self::Area(text, n) => {
                Method::Init(false, text).emit(class, l, c)?;
                if n > 0 {
                    for i in 0..2 {
                        let arg = 1 + text as u32 + i;
                        c.extend([
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(arg),
                            W::I32Const(0),
                            W::LocalGet(arg),
                            W::I32Const(0),
                            W::I32GtS,
                            W::Select,
                            store(class, [editor::ROWS, COLUMNS][i as usize]),
                        ]);
                    }
                }
                if n == 3 {
                    c.extend([
                        W::LocalGet(4),
                        W::I32Const(3),
                        W::I32LeU,
                        W::If(BlockType::Empty),
                    ]);
                    put(class, 0, editor::BARS, W::LocalGet(4), c);
                    c.push(W::End);
                }
            }
            Self::Append => {
                c.extend([W::LocalGet(0), cast(class)]);
                field(class, TEXT, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(l.concatenate_strings(2)),
                    store(class, TEXT),
                ]);
            }
            Self::Radio(group) => {
                Method::Init(false, true).emit(class, l, c)?;
                let ty = l.classes.load_builtin(GROUP);
                put(class, 0, BASE, W::LocalGet(group), c);
                if let Some(display) = l.browser {
                    c.extend([
                        W::LocalGet(group),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    field(ty, 1, group, c);
                    c.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::GlobalGet(display.group_id),
                        W::I32Const(1),
                        W::I32Add,
                        W::GlobalSet(display.group_id),
                    ]);
                    put(ty, group, 1, W::GlobalGet(display.group_id), c);
                    c.extend([W::End, W::LocalGet(0), cast(class)]);
                    field(ty, 1, group, c);
                    c.extend([store(class, COLUMNS), W::End]);
                }
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(5 - group),
                    W::Call(virtual_call(CHECK, "setState", "(Z)V", l)?),
                ]);
            }
            Self::Check => {
                let group = l.classes.load_builtin(GROUP);
                field(class, BASE, 0, c);
                c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
                field(class, CHECKED, 0, c);
                c.push(W::LocalSet(3));
                put(class, 0, CHECKED, W::LocalGet(1), c);
                access::actions::property(class, 0, CHECKED, 3, Some("CHECKED"), l, c)?;
                c.extend([
                    W::Else,
                    W::LocalGet(1),
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        GROUP,
                        "setSelectedCheckbox",
                        "(Ljava/awt/Checkbox;)V",
                        l,
                    )?),
                    W::Else,
                ]);
                field(group, 0, 2, c);
                c.extend([W::LocalGet(0), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
                put(class, 0, CHECKED, W::I32Const(0), c);
                c.extend([W::End, W::End, W::End]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::SelectRadio => {
                let check = l.classes.load_builtin(CHECK);
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(check, BASE, 1, c);
                c.extend([
                    W::LocalGet(0),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                field(check, CHECKED, 2, c);
                c.push(W::LocalSet(3));
                put(check, 2, CHECKED, W::I32Const(0), c);
                access::actions::property(check, 2, CHECKED, 3, Some("CHECKED"), l, c)?;
                c.push(W::End);
                put(class, 0, 0, W::LocalGet(1), c);
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(check, CHECKED, 1, c);
                c.push(W::LocalSet(3));
                put(check, 1, CHECKED, W::I32Const(1), c);
                access::actions::property(check, 1, CHECKED, 3, Some("CHECKED"), l, c)?;
                c.push(W::End);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn dispatch<R: Read + Seek>(
    node: u32,
    listener: u32,
    event: u32,
    invoke: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let class = l.classes.load_builtin(COMPONENT);
    let link = l.classes.load_builtin(LINK);
    c.push(W::LocalSet(event));
    field(class, ITEMS, node, c);
    c.extend([
        W::LocalTee(listener),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    field(link, 0, listener, c);
    field(link, 1, listener, c);
    c.extend([
        W::LocalSet(listener),
        W::LocalGet(event),
        W::Call(invoke),
        W::LocalGet(listener),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
}

pub(super) fn text_event<R: Read + Seek>(
    node: u32,
    listener: u32,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(node),
        W::I32Const(900),
        W::StructNew(l.builtin_instance(Builtin::Desktop(TextEvent))),
    ]);
    let call = virtual_call(
        Builtin::Desktop(TextListener),
        "textValueChanged",
        "(Ljava/awt/event/TextEvent;)V",
        l,
    )?;
    dispatch(node, listener, event, call, l, c);
    Ok(())
}

pub(super) fn input<R: Read + Seek>(
    node: u32,
    op: u32,
    buffer: u32,
    listener: u32,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let bar = l.classes.load_builtin(BAR_CLASS);
    c.extend([
        W::LocalGet(op),
        W::I32Const(5),
        W::I32Eq,
        W::LocalGet(node),
        W::RefTestNonNull(HeapType::Concrete(bar)),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(node),
    ]);
    measurement::integer(l.classes.load("[C")?, buffer, None, 2, c);
    c.extend([
        W::Call(virtual_call(BAR_CLASS, "setValue", "(I)V", l)?),
        W::LocalGet(node),
        W::I32Const(601),
    ]);
    field(bar, VALUE, node, c);
    c.push(W::I32Const(5)); // AdjustmentEvent.TRACK
    field(bar, BASE + 7, node, c);
    c.push(W::StructNew(
        l.builtin_instance(Builtin::Desktop(AdjustmentEvent)),
    ));
    let call = virtual_call(
        Builtin::Desktop(AdjustmentListener),
        "adjustmentValueChanged",
        "(Ljava/awt/event/AdjustmentEvent;)V",
        l,
    )?;
    dispatch(node, listener, event, call, l, c);
    c.push(W::End);
    Ok(())
}

pub(super) fn render<R: Read + Seek>(
    node: u32,
    number: u32,
    to_chars: u32,
    exchange: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    editor::render(node, number, to_chars, exchange, l, c);
    let class = l.classes.load_builtin(BAR_CLASS);
    c.extend([
        W::LocalGet(node),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
        literal("range\t", l),
    ]);
    field(class, ID, node, c);
    c.push(W::Call(number));
    for slot in [BASE, MIN, MAX, VALUE, BASE + 5, BASE + 6] {
        c.push(literal("\t", l));
        field(class, slot, node, c);
        if slot == MAX {
            field(class, EXTENT, node, c);
            c.push(W::I32Sub);
        }
        c.push(W::Call(number));
    }
    c.push(W::Call(l.concatenate_strings(14)));
    display::send(to_chars, exchange, c);
    c.push(W::End);
}
