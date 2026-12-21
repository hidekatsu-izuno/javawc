//! Layout manager state belongs to the Java object, so mutating a shared
//! manager affects every container on the next display pass.
use super::*;

// Gap-based layouts share the first two slots.
pub(super) const HGAP: u32 = 0;
pub(super) const VGAP: u32 = 1;
pub(super) const ALIGN: u32 = 2;
pub(super) const ROWS: u32 = 2;
pub(super) const COLS: u32 = 3;

pub(in crate::wasm::bytecode) fn init_panel<R: Read + Seek>(
    explicit: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let class = l.classes.load_builtin(COMPONENT);
    c.extend([W::LocalGet(0), cast(class)]);
    if explicit {
        c.push(W::LocalGet(1));
    } else {
        c.extend([
            W::I32Const(5),
            W::I32Const(5),
            W::I32Const(1),
            W::StructNew(l.builtin_instance(Builtin::Desktop(FlowLayout))),
        ]);
    }
    c.push(store(class, LAYOUT));
}

pub(super) fn flow(class: u32, args: u32, c: &mut Vec<W<'static>>) {
    put(
        class,
        0,
        ALIGN,
        if args == 0 {
            W::I32Const(1)
        } else {
            W::LocalGet(1)
        },
        c,
    );
    for index in [HGAP, VGAP] {
        put(
            class,
            0,
            index,
            if args == 3 {
                W::LocalGet(2 + index)
            } else {
                W::I32Const(5)
            },
            c,
        );
    }
}

fn reject_zero_axes<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
}

pub(super) fn grid<R: Read + Seek>(
    class: u32,
    args: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if args == 0 {
        put(class, 0, ROWS, W::I32Const(1), c);
        return;
    }
    c.extend([W::LocalGet(1), W::LocalGet(2)]);
    reject_zero_axes(l, c);
    put(class, 0, ROWS, W::LocalGet(1), c);
    put(class, 0, COLS, W::LocalGet(2), c);
    if args == 4 {
        put(class, 0, HGAP, W::LocalGet(3), c);
        put(class, 0, VGAP, W::LocalGet(4), c);
    }
}

pub(super) fn axis<R: Read + Seek>(
    class: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, if index == ROWS { COLS } else { ROWS }, 0, c);
    c.push(W::LocalGet(1));
    reject_zero_axes(l, c);
    put(class, 0, index, W::LocalGet(1), c);
}

// Map relative constraints for the current left-to-right orientation. Never
// forward arbitrary constraint text into the tab-delimited display protocol.
pub(super) fn constraint<R: Read + Seek>(
    class: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let border = l.classes.load_builtin(Builtin::Desktop(BorderLayout));
    field(class, LAYOUT, 0, c);
    c.extend([
        W::RefTestNonNull(HeapType::Concrete(border)),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        NIL,
        W::LocalSet(scratch),
    ]);
    let equals = l.string_equals();
    for (name, relative) in [
        ("North", "First"),
        ("South", "Last"),
        ("West", "Before"),
        ("East", "After"),
        ("Center", "Center"),
    ] {
        c.extend([literal(name, l), W::LocalGet(2), W::Call(equals)]);
        if relative != name {
            c.extend([
                literal(relative, l),
                W::LocalGet(2),
                W::Call(equals),
                W::I32Or,
            ]);
        }
        c.extend([
            W::If(BlockType::Empty),
            literal(name, l),
            W::LocalSet(scratch),
            W::End,
        ]);
    }
    c.extend([W::LocalGet(scratch), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
    put(class, 1, REGION, W::LocalGet(scratch), c);
    c.push(W::End);
}

pub(super) fn name<R: Read + Seek>(
    class: u32,
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([literal("fixed", l), literal("flow", l)]);
    field(class, LAYOUT, node, c);
    c.extend([W::RefIsNull, W::TypedSelect(PAYLOAD)]);
    for (kind, name) in [
        (GridLayout, "grid"),
        (BorderLayout, "border"),
        (CardLayout, "card"),
        (GridBagLayout, "gridbag"),
    ] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.push(literal(name, l));
        field(class, LAYOUT, node, c);
        c.extend([
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::I32Eqz,
            W::TypedSelect(PAYLOAD),
        ]);
    }
    c.extend([literal("\t", l), literal("", l)]);
    field(class, REGION, node, c);
    field(class, REGION, node, c);
    c.extend([W::RefIsNull, W::TypedSelect(PAYLOAD), literal("\t", l)]);
}

// GridLayout gives a nonzero row count priority over the requested column
// count. Compute ceil(children / rows) without overflowing on large rows.
fn columns(class: u32, node: u32, grid: u32, manager: u32, c: &mut Vec<W<'static>>) {
    field(grid, ROWS, manager, c);
    c.extend([
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    field(class, COUNT, node, c);
    field(grid, ROWS, manager, c);
    c.extend([W::I32Add, W::I32Const(1), W::I32Sub]);
    field(grid, ROWS, manager, c);
    c.extend([W::I32DivU, W::Else]);
    field(grid, COLS, manager, c);
    c.push(W::End);
}

pub(super) fn settings<R: Read + Seek>(
    class: u32,
    node: u32,
    manager: u32,
    number: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, LAYOUT, node, c);
    c.push(W::LocalSet(manager));
    for (kind, prefix) in [
        (FlowLayout, "flow\t"),
        (GridLayout, "grid\t"),
        (BorderLayout, "border\t"),
        (CardLayout, "cardgap\t"),
    ] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.extend([
            W::LocalGet(manager),
            W::RefTestNonNull(HeapType::Concrete(ty)),
            W::If(BlockType::Result(PAYLOAD)),
            literal(prefix, l),
        ]);
        field(class, ID, node, c);
        c.push(W::Call(number));
        if kind != CardLayout {
            c.push(literal("\t", l));
            match kind {
                FlowLayout => field(ty, ALIGN, manager, c),
                GridLayout => columns(class, node, ty, manager, c),
                _ => c.push(W::I32Const(0)),
            }
            c.push(W::Call(number));
        }
        for index in [HGAP, VGAP] {
            c.push(literal("\t", l));
            field(ty, index, manager, c);
            c.push(W::Call(number));
        }
        let count = if kind == GridLayout {
            c.push(literal("\t", l));
            field(ty, ROWS, manager, c);
            c.push(W::Call(number));
            10
        } else if kind == CardLayout {
            6
        } else {
            8
        };
        c.extend([W::Call(l.concatenate_strings(count)), W::Else]);
    }
    c.extend([NIL, W::End, W::End, W::End, W::End]);
}

pub(super) fn add_card<R: Read + Seek>(
    class: u32,
    named: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, LAYOUT, 0, c);
    c.extend([
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Desktop(CardLayout)),
        )),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(class),
    ]);
    field(class, FIRST, 0, c);
    c.extend([W::RefIsNull, W::I32Eqz, store(class, HIDDEN)]);
    if named {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::String))),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalArgumentException),
        ));
        c.push(W::End);
    }
    c.extend([W::LocalGet(1), cast(class), literal("", l)]);
    if named {
        c.extend([
            W::LocalGet(2),
            W::LocalGet(2),
            W::RefIsNull,
            W::TypedSelect(PAYLOAD),
        ]);
    }
    c.extend([store(class, CARD_NAME), W::End]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Card {
    First,
    Last,
    Next,
    Previous,
    Show,
}
impl Card {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = l.classes.load_builtin(COMPONENT);
        let child = if matches!(self, Self::Show) { 3 } else { 2 };
        let selected = child + 1;
        null_check(l, c);
        field(class, LAYOUT, 1, c);
        c.extend([W::LocalGet(0), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalArgumentException),
        ));
        c.push(W::End);
        field(class, FIRST, 1, c);
        c.extend([
            W::LocalTee(child),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        field(
            class,
            if matches!(self, Self::Previous | Self::Last) {
                LAST
            } else {
                FIRST
            },
            1,
            c,
        );
        c.push(W::LocalSet(selected));
        if !matches!(self, Self::First | Self::Last) {
            c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
            if matches!(self, Self::Show) {
                c.push(W::LocalGet(child));
                c.push(W::LocalSet(selected));
                field(class, CARD_NAME, child, c);
                c.extend([W::LocalGet(2), W::Call(l.string_equals()), W::BrIf(1)]);
            } else {
                field(class, HIDDEN, child, c);
                c.extend([W::I32Eqz, W::BrIf(1)]);
                if matches!(self, Self::Previous) {
                    c.extend([W::LocalGet(child), W::LocalSet(selected)]);
                }
            }
            field(class, NEXT, child, c);
            c.extend([
                W::LocalTee(child),
                W::RefIsNull,
                W::I32Eqz,
                W::BrIf(0),
                W::Return,
                W::End,
                W::End,
            ]);
            if matches!(self, Self::Next) {
                field(class, NEXT, child, c);
                c.extend([
                    W::LocalTee(child),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(child),
                    W::LocalSet(selected),
                    W::End,
                ]);
            }
        }
        field(class, FIRST, 1, c);
        c.extend([
            W::LocalSet(child),
            W::Loop(BlockType::Empty),
            W::LocalGet(child),
            cast(class),
            W::LocalGet(child),
            W::LocalGet(selected),
            W::RefEq,
            W::I32Eqz,
            store(class, HIDDEN),
        ]);
        field(class, NEXT, child, c);
        c.extend([
            W::LocalTee(child),
            W::RefIsNull,
            W::I32Eqz,
            W::BrIf(0),
            W::End,
        ]);
        Ok(vec![PAYLOAD; 2])
    }
}
