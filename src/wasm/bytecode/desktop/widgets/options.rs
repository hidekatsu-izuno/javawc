//! Choice and List own parallel arrays for labels and selection state.
//! Neither the options nor their DOM indexes are component IDs.
use super::*;
const LABELS: u32 = BASE;
const FLAGS: u32 = BASE + 1;
const MULTIPLE: u32 = BASE + 2;
const STRINGS: &str = "[Ljava/lang/String;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init(u32),
    Objects(Class),
    Add,
    Item,
    Index,
    Selected,
    Select(bool),
    Items,
    Indexes,
    IsSelected,
    Clear,
}

fn array(class: u32, node: u32, slot: u32, ty: u32, c: &mut Vec<W<'static>>) {
    field(class, slot, node, c);
    c.push(cast(ty));
}
fn begin(class: u32, node: u32, i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(i),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(i),
    ]);
    field(class, COUNT, node, c);
    c.extend([W::I32GeU, W::BrIf(1)]);
}
fn end(i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let strings = l.classes.load(STRINGS)?;
        let flags = l.classes.load("[I")?;
        let choice = class == l.classes.load_builtin(Builtin::Desktop(Choice));
        match self {
            Self::Objects(kind) => {
                let receiver = Builtin::Desktop(kind);
                if kind == AwtList {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            receiver,
                            "getSelectedItems",
                            "()[Ljava/lang/String;",
                            l,
                        )?),
                    ]);
                    return Ok(vec![]);
                }
                if kind == Choice {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(receiver, "getSelectedIndex", "()I", l)?),
                        W::I32Const(0),
                        W::I32GeS,
                    ]);
                } else {
                    field(class, CHECKED, 0, c);
                }
                c.push(W::If(BlockType::Result(PAYLOAD)));
                if kind == Choice {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(receiver, "getSelectedItem", STRING, l)?),
                    ]);
                } else {
                    field(class, TEXT, 0, c);
                }
                c.extend([
                    W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                        array_size: 1,
                    },
                    W::Else,
                    NIL,
                    W::End,
                ]);
            }
            Self::Init(n) => {
                Method::Init(false, false).emit(class, l, c)?;
                put(
                    class,
                    0,
                    COLUMNS,
                    if choice {
                        W::I32Const(1)
                    } else if n == 0 {
                        W::I32Const(4)
                    } else {
                        W::LocalGet(1)
                    },
                    c,
                );
                if n == 2 {
                    put(class, 0, MULTIPLE, W::LocalGet(2), c);
                }
                Self::Clear.emit(class, l, c)?;
            }
            Self::Clear => {
                for (slot, ty) in [(LABELS, strings), (FLAGS, flags)] {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::I32Const(4),
                        W::ArrayNewDefault(ty),
                        store(class, slot),
                    ]);
                }
                put(class, 0, COUNT, W::I32Const(0), c);
            }
            Self::Add => {
                null_check(l, c);
                field(class, COUNT, 0, c);
                c.push(W::LocalTee(2));
                array(class, 0, LABELS, strings, c);
                c.extend([W::ArrayLen, W::I32Eq, W::If(BlockType::Empty)]);
                for (slot, ty) in [(LABELS, strings), (FLAGS, flags)] {
                    c.extend([
                        W::LocalGet(2),
                        W::I32Const(2),
                        W::I32Mul,
                        W::ArrayNewDefault(ty),
                        W::LocalTee(3),
                        cast(ty),
                        W::I32Const(0),
                    ]);
                    array(class, 0, slot, ty, c);
                    c.extend([
                        W::I32Const(0),
                        W::LocalGet(2),
                        W::ArrayCopy {
                            array_type_index_dst: ty,
                            array_type_index_src: ty,
                        },
                    ]);
                    put(class, 0, slot, W::LocalGet(3), c);
                }
                c.push(W::End);
                array(class, 0, LABELS, strings, c);
                c.extend([W::LocalGet(2), W::LocalGet(1), W::ArraySet(strings)]);
                if choice {
                    array(class, 0, FLAGS, flags, c);
                    c.extend([
                        W::LocalGet(2),
                        W::LocalGet(2),
                        W::I32Eqz,
                        W::ArraySet(flags),
                    ]);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    store(class, COUNT),
                ]);
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::Item | Self::Select(_) => {
                c.push(W::LocalGet(1));
                field(class, COUNT, 0, c);
                c.extend([W::I32GeU, W::If(BlockType::Empty)]);
                if matches!(self, Self::Item) {
                    c.extend(exceptions::throw_new(
                        l.exception(Builtin::ArrayIndexOutOfBoundsException),
                    ));
                } else if choice {
                    c.extend(exceptions::throw_new(
                        l.exception(Builtin::IllegalArgumentException),
                    ));
                } else {
                    c.push(W::Return);
                }
                c.push(W::End);
                if let Self::Select(on) = self {
                    if on {
                        field(class, MULTIPLE, 0, c);
                        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                        array(class, 0, FLAGS, flags, c);
                        c.extend([W::I32Const(0), W::I32Const(0)]);
                        field(class, COUNT, 0, c);
                        c.extend([W::ArrayFill(flags), W::End]);
                    }
                    array(class, 0, FLAGS, flags, c);
                    c.extend([W::LocalGet(1), W::I32Const(on as i32), W::ArraySet(flags)]);
                } else {
                    array(class, 0, LABELS, strings, c);
                    c.extend([W::LocalGet(1), W::ArrayGet(strings)]);
                }
            }
            Self::IsSelected => {
                c.push(W::LocalGet(1));
                field(class, COUNT, 0, c);
                c.extend([
                    W::I32GeU,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                array(class, 0, FLAGS, flags, c);
                c.extend([W::LocalGet(1), W::ArrayGet(flags)]);
            }
            Self::Index | Self::Selected | Self::Items | Self::Indexes => {
                c.extend([W::I32Const(-1), W::LocalSet(2)]);
                begin(class, 0, 1, c);
                array(class, 0, FLAGS, flags, c);
                c.extend([
                    W::LocalGet(1),
                    W::ArrayGet(flags),
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalSet(2),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(3),
                    W::End,
                ]);
                end(1, c);
                if matches!(self, Self::Items | Self::Indexes) {
                    let result = if matches!(self, Self::Indexes) {
                        flags
                    } else {
                        strings
                    };
                    c.extend([
                        W::LocalGet(3),
                        W::ArrayNewDefault(result),
                        W::LocalSet(4),
                        W::I32Const(0),
                        W::LocalSet(3),
                    ]);
                    begin(class, 0, 1, c);
                    array(class, 0, FLAGS, flags, c);
                    c.extend([
                        W::LocalGet(1),
                        W::ArrayGet(flags),
                        W::If(BlockType::Empty),
                        W::LocalGet(4),
                        cast(result),
                        W::LocalGet(3),
                    ]);
                    if matches!(self, Self::Indexes) {
                        c.push(W::LocalGet(1));
                    } else {
                        array(class, 0, LABELS, strings, c);
                        c.extend([W::LocalGet(1), W::ArrayGet(strings)]);
                    }
                    c.extend([
                        W::ArraySet(result),
                        W::LocalGet(3),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(3),
                        W::End,
                    ]);
                    end(1, c);
                    c.push(W::LocalGet(4));
                } else {
                    c.extend([
                        W::LocalGet(3),
                        W::I32Const(1),
                        W::I32Ne,
                        W::If(BlockType::Empty),
                        if matches!(self, Self::Index) {
                            W::I32Const(-1)
                        } else {
                            NIL
                        },
                        W::Return,
                        W::End,
                    ]);
                    if matches!(self, Self::Selected) {
                        array(class, 0, LABELS, strings, c);
                        c.extend([W::LocalGet(2), W::ArrayGet(strings)]);
                    } else {
                        c.push(W::LocalGet(2));
                    }
                }
                return Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

pub(super) fn render<R: Read + Seek>(
    node: u32,
    i: u32,
    number: u32,
    to_chars: u32,
    exchange: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let strings = l.classes.load(STRINGS)?;
    let flags = l.classes.load("[I")?;
    for kind in [Choice, AwtList] {
        let class = l.classes.load_builtin(Builtin::Desktop(kind));
        c.extend([
            W::LocalGet(node),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
            literal("options\t", l),
        ]);
        field(class, ID, node, c);
        c.extend([W::Call(number), literal("\t", l)]);
        field(class, COLUMNS, node, c);
        c.extend([
            W::Call(number),
            literal("\ttrue\t", l),
            literal("\tfalse\t", l),
        ]);
        field(class, MULTIPLE, node, c);
        c.push(W::TypedSelect(PAYLOAD));
        field(class, COUNT, node, c);
        c.extend([W::Call(number), W::Call(l.concatenate_strings(6))]);
        display::send(to_chars, exchange, c);
        begin(class, node, i, c);
        c.push(literal("option\t", l));
        field(class, ID, node, c);
        c.extend([
            W::Call(number),
            literal("\t", l),
            W::LocalGet(i),
            W::Call(number),
            literal("\ttrue\t", l),
            literal("\tfalse\t", l),
        ]);
        array(class, node, FLAGS, flags, c);
        c.extend([W::LocalGet(i), W::ArrayGet(flags), W::TypedSelect(PAYLOAD)]);
        array(class, node, LABELS, strings, c);
        c.extend([
            W::LocalGet(i),
            W::ArrayGet(strings),
            W::Call(l.concatenate_strings(6)),
        ]);
        display::send(to_chars, exchange, c);
        end(i, c);
        c.push(W::End);
    }
    Ok(())
}

pub(super) fn input<R: Read + Seek>(
    node: u32,
    op: u32,
    buffer: u32,
    i: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let strings = l.classes.load(STRINGS)?;
    let chars = l.classes.load("[C")?;
    let flags = l.classes.load("[I")?;
    for kind in [Choice, AwtList] {
        let ty = Builtin::Desktop(kind);
        let class = l.classes.load_builtin(ty);
        c.extend([
            W::LocalGet(op),
            W::I32Const(4),
            W::I32Eq,
            W::LocalGet(node),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32And,
            W::If(BlockType::Empty),
            W::Block(BlockType::Empty),
        ]);
        measurement::integer(chars, buffer, None, 2, c);
        c.push(W::LocalTee(i));
        field(class, COUNT, node, c);
        c.extend([W::I32GeU, W::BrIf(0)]);
        array(class, node, FLAGS, flags, c);
        c.extend([
            W::LocalGet(i),
            W::ArrayGet(flags),
            W::LocalGet(buffer),
            cast(chars),
            W::I32Const(4),
            W::ArrayGetU(chars),
            W::I32Eq,
            W::BrIf(0),
        ]);
        c.extend([
            W::LocalGet(buffer),
            cast(chars),
            W::I32Const(4),
            W::ArrayGetU(chars),
            W::If(BlockType::Empty),
            W::LocalGet(node),
            W::LocalGet(i),
            W::Call(virtual_call(ty, "select", "(I)V", l)?),
            W::Else,
        ]);
        if kind == Choice {
            c.push(W::Br(1));
        } else {
            c.extend([
                W::LocalGet(node),
                W::LocalGet(i),
                W::Call(virtual_call(ty, "deselect", "(I)V", l)?),
            ]);
        }
        c.extend([
            W::End,
            W::LocalGet(node),
            W::LocalGet(node),
            W::I32Const(701),
        ]);
        if kind == Choice {
            array(class, node, LABELS, strings, c);
            c.extend([W::LocalGet(i), W::ArrayGet(strings)]);
        } else {
            c.extend([
                W::LocalGet(i),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    l,
                )?),
            ]);
        }
        c.extend([W::I32Const(1), W::I32Const(2)]);
        array(class, node, FLAGS, flags, c);
        c.extend([
            W::LocalGet(i),
            W::ArrayGet(flags),
            W::Select,
            W::StructNew(l.builtin_instance(Builtin::Desktop(ItemEvent))),
        ]);
        c.push(W::Call(routing::send(l)?));
        c.extend([W::End, W::End]);
    }
    Ok(())
}
