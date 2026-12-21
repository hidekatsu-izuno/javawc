//! Each layout owns snapshots of constraints, including a private Insets copy.
//! The final two slots of a stored snapshot link the component and next record.
use super::*;

pub(in crate::wasm::bytecode) const MANAGER: Builtin = Builtin::Desktop(GridBagLayout);
pub(in crate::wasm::bytecode) const CELL: Builtin = Builtin::Desktop(GridBagConstraints);
type Declaration = (u16, &'static str, &'static str);
pub(in crate::wasm::bytecode) const TRACKS: &[Declaration] = &[
    (PUBLIC, "columnWidths", "[I"),
    (PUBLIC, "rowHeights", "[I"),
    (PUBLIC, "columnWeights", "[D"),
    (PUBLIC, "rowWeights", "[D"),
];
pub(in crate::wasm::bytecode) const FIELDS: &[Declaration] = &[
    (PUBLIC, "gridx", "I"),
    (PUBLIC, "gridy", "I"),
    (PUBLIC, "gridwidth", "I"),
    (PUBLIC, "gridheight", "I"),
    (PUBLIC, "weightx", "D"),
    (PUBLIC, "weighty", "D"),
    (PUBLIC, "anchor", "I"),
    (PUBLIC, "fill", "I"),
    (PUBLIC, "insets", "Ljava/awt/Insets;"),
    (PUBLIC, "ipadx", "I"),
    (PUBLIC, "ipady", "I"),
];
const HEAD: u32 = 4;
const CHILD: u32 = 11;
const LINK_NEXT: u32 = 12;
const MARGIN: u32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init,
    Clone,
    Set,
    Get,
}

fn init<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let cell = l.classes.load_builtin(CELL);
    for (idx, v) in [(0, -1), (1, -1), (2, 1), (3, 1), (6, 10)] {
        put(cell, local, idx, W::I32Const(v), c);
    }
    put(
        cell,
        local,
        MARGIN,
        W::StructNewDefault(l.builtin_instance(point::INSETS)),
        c,
    );
}

fn lookup<R: Read + Seek>(
    manager: u32,
    child: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let layout = l.classes.load_builtin(MANAGER);
    let cell = l.classes.load_builtin(CELL);
    field(layout, HEAD, manager, c);
    c.extend([
        W::LocalSet(tmp),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(tmp),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(cell, CHILD, tmp, c);
    c.extend([W::LocalGet(child), W::RefEq, W::BrIf(1)]);
    field(cell, LINK_NEXT, tmp, c);
    c.extend([
        W::LocalSet(tmp),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(tmp),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(l.builtin_instance(CELL)),
        W::LocalSet(tmp),
    ]);
    init(tmp, l, c);
    put(cell, tmp, CHILD, W::LocalGet(child), c);
    c.extend([W::LocalGet(tmp), cast(cell)]);
    field(layout, HEAD, manager, c);
    c.push(store(cell, LINK_NEXT));
    put(layout, manager, HEAD, W::LocalGet(tmp), c);
    c.push(W::End);
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let cell = l.classes.load_builtin(CELL);
        let (src, dest) = match self {
            Self::Init => {
                init(0, l, c);
                return Ok(vec![]);
            }
            Self::Clone => {
                c.extend([
                    W::StructNewDefault(l.builtin_instance(CELL)),
                    W::LocalSet(1),
                ]);
                (0, 1)
            }
            Self::Set => {
                c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::NullPointerException),
                ));
                c.push(W::End);
                lookup(0, 1, 3, l, c);
                (2, 3)
            }
            Self::Get => {
                lookup(0, 1, 2, l, c);
                c.extend([
                    W::StructNewDefault(l.builtin_instance(CELL)),
                    W::LocalSet(3),
                ]);
                (2, 3)
            }
        };
        for i in 0..FIELDS.len() as u32 {
            c.extend([W::LocalGet(dest), cast(cell)]);
            field(cell, i, src, c);
            if i == MARGIN {
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    NIL,
                    W::Else,
                ]);
                field(cell, i, src, c);
                c.extend([
                    W::Call(virtual_call(
                        point::INSETS,
                        "clone",
                        "()Ljava/lang/Object;",
                        l,
                    )?),
                    W::End,
                ]);
            }
            c.push(store(cell, i));
        }
        if !matches!(self, Self::Set) {
            c.push(W::LocalGet(dest));
        }
        Ok(vec![PAYLOAD; if matches!(self, Self::Get) { 2 } else { 1 }])
    }
}

pub(super) fn add<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, LAYOUT, 0, c);
    c.extend([
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(MANAGER))),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(CELL))),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
    field(class, LAYOUT, 0, c);
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            MANAGER,
            "setConstraints",
            "(Ljava/awt/Component;Ljava/awt/GridBagConstraints;)V",
            l,
        )?),
        W::End,
    ]);
    Ok(())
}

// An absent or short override array contributes zero for that track.
fn track(layout: u32, manager: u32, slot: u32, array: u32, index: u32, c: &mut Vec<W<'static>>) {
    field(layout, slot, manager, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    field(layout, slot, manager, c);
    c.extend([
        cast(array),
        W::ArrayLen,
        W::LocalGet(index),
        W::I32GtU,
        W::End,
    ]);
}

pub(super) struct Render {
    pub node: u32,
    pub manager: u32,
    pub record: u32,
    pub scratch: u32,
    pub index: u32,
    pub number: u32,
    pub to_chars: u32,
    pub exchange: u32,
}

impl Render {
    pub(super) fn emit<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let Self {
            node,
            manager,
            record,
            scratch,
            index,
            number,
            to_chars,
            exchange,
        } = *self;
        let class = l.classes.load_builtin(COMPONENT);
        let layout = l.classes.load_builtin(MANAGER);
        let cell = l.classes.load_builtin(CELL);
        let double = static_call(
            class,
            Builtin::String,
            "valueOf",
            "(D)Ljava/lang/String;",
            l,
        )?;
        let arrays = [l.classes.load("[I")?, l.classes.load("[D")?];
        field(class, LAYOUT, node, c);
        c.extend([
            W::LocalTee(manager),
            W::RefTestNonNull(HeapType::Concrete(layout)),
            W::If(BlockType::Empty),
            literal("bag\t", l),
        ]);
        field(class, ID, node, c);
        c.extend([
            W::Call(number),
            literal("\ttrue", l),
            W::Call(l.concatenate_strings(3)),
        ]);
        display::send(to_chars, exchange, c);
        for axis in 0..2 {
            c.extend([
                W::I32Const(0),
                W::LocalSet(index),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(index),
                W::I32Const(4096),
                W::I32GeU,
                W::BrIf(1),
            ]);
            track(layout, manager, axis, arrays[0], index, c);
            track(layout, manager, axis + 2, arrays[1], index, c);
            c.extend([W::I32Or, W::I32Eqz, W::BrIf(1), literal("bagtrack\t", l)]);
            field(class, ID, node, c);
            c.extend([
                W::Call(number),
                literal(if axis == 0 { "\t0\t" } else { "\t1\t" }, l),
                W::LocalGet(index),
                W::Call(number),
            ]);
            for (offset, array) in arrays.into_iter().enumerate() {
                let slot = axis + 2 * offset as u32;
                c.push(literal("\t", l));
                track(layout, manager, slot, array, index, c);
                c.push(W::If(BlockType::Result(PAYLOAD)));
                field(layout, slot, manager, c);
                c.extend([
                    cast(array),
                    W::LocalGet(index),
                    W::ArrayGet(array),
                    W::Call(if offset == 0 { number } else { double }),
                    W::Else,
                    literal("0", l),
                    W::End,
                ]);
            }
            c.push(W::Call(l.concatenate_strings(8)));
            display::send(to_chars, exchange, c);
            c.extend([
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(index),
                W::Br(0),
                W::End,
                W::End,
            ]);
        }
        c.extend([W::End, W::Block(BlockType::Empty)]);
        field(class, PARENT, node, c);
        c.extend([W::LocalTee(scratch), W::RefIsNull, W::BrIf(0)]);
        field(class, LAYOUT, scratch, c);
        c.extend([
            W::LocalTee(manager),
            W::RefTestNonNull(HeapType::Concrete(layout)),
            W::I32Eqz,
            W::BrIf(0),
        ]);
        lookup(manager, node, record, l, c);
        c.push(literal("bagcell\t", l));
        field(class, ID, scratch, c);
        c.extend([W::Call(number), literal("\t", l)]);
        field(class, ID, node, c);
        c.push(W::Call(number));
        for i in 0..8 {
            c.push(literal("\t", l));
            field(cell, i, record, c);
            c.push(W::Call(if i == 4 || i == 5 { double } else { number }));
        }
        field(cell, MARGIN, record, c);
        c.push(W::LocalSet(scratch));
        for i in 0..4 {
            c.extend([
                literal("\t", l),
                W::LocalGet(scratch),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(0),
                W::Else,
            ]);
            field(l.classes.load_builtin(point::INSETS), i, scratch, c);
            c.extend([W::End, W::Call(number)]);
        }
        for i in [9, 10] {
            c.push(literal("\t", l));
            field(cell, i, record, c);
            c.push(W::Call(number));
        }
        field(class, MINIMUM, node, c);
        c.push(W::LocalSet(scratch));
        for i in 0..2 {
            c.extend([
                literal("\t", l),
                W::LocalGet(scratch),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(-1),
                W::Else,
            ]);
            field(l.classes.load_builtin(point::DIMENSION), i, scratch, c);
            c.extend([W::End, W::Call(number)]);
        }
        c.extend([literal("\t", l), W::LocalGet(node)]);
        for i in 0..2 {
            geometry::requested(class, node, WIDTH + i, l, c);
        }
        c.extend([
            W::Call(virtual_call(COMPONENT, "getBaseline", "(II)I", l)?),
            W::Call(number),
            W::Call(l.concatenate_strings(38)),
        ]);
        display::send(to_chars, exchange, c);
        c.push(W::End);
        Ok(())
    }
}
