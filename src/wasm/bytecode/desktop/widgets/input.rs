//! Mouse and keyboard events use the same listener snapshots for direct
//! dispatchEvent calls and input received from the display.
use super::*;
use W::*;
pub(super) const MOUSE: u32 = 50;
pub(super) const MOTION: u32 = 51;
pub(super) const KEYS: u32 = 52;
const E: BlockType = BlockType::Empty;
const MASKS: [(i32, i32); 6] = [
    (1, 64),
    (2, 128),
    (4, 256),
    (8, 512),
    (16, 1024),
    (32, 8192),
];
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Mouse(u32),
    Wheel(u32),
    Key(bool),
    Consume,
    Mask,
    Modifiers,
    Legacy,
    Down(i32),
    Point(u32),
    Translate,
}
fn invalid<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(End);
}
impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Mouse(_) | Self::Wheel(_) | Self::Key(_) => {
                c.extend([LocalGet(1), RefIsNull]);
                invalid(l, c);
                for (i, j) in [(0, 1), (1, 2), (2, 4), (3, 3), (5, 5), (6, 6)] {
                    put(class, 0, i, LocalGet(j), c);
                }
                // Promote legacy flags when no extended flag was supplied.
                c.extend([LocalGet(4), I32Const(!63), I32And, I32Eqz, If(E)]);
                for (old, new) in MASKS {
                    c.extend([
                        LocalGet(4),
                        I32Const(old),
                        I32And,
                        If(E),
                        LocalGet(0),
                        cast(class),
                    ]);
                    field(class, 2, 0, c);
                    c.extend([I32Const(new), I32Or, store(class, 2), End]);
                }
                c.push(End);
                if let Self::Mouse(n) | Self::Wheel(n) = self {
                    let wheel = matches!(self, Self::Wheel(_));
                    let absolute = if wheel { n >= 13 } else { n == 11 };
                    let click = if absolute { 9 } else { 7 };
                    if absolute {
                        for i in 7..=8 {
                            put(class, 0, i, LocalGet(i), c);
                        }
                    }
                    put(class, 0, 9, LocalGet(click), c);
                    put(class, 0, 10, LocalGet(click + 1), c);
                    if wheel {
                        for i in 0..3 {
                            put(class, 0, 12 + i, LocalGet(click + 2 + i), c);
                        }
                        c.extend([LocalGet(0), cast(class)]);
                        if n == 14 {
                            c.push(LocalGet(14));
                        } else {
                            c.extend([LocalGet(n), F64ConvertI32S]);
                        }
                        c.push(store(class, 15));
                        return Ok(vec![]);
                    }
                    if n != 8 {
                        c.extend([LocalGet(n), I32Const(3), I32GtU]);
                        invalid(l, c);
                        put(class, 0, 11, LocalGet(n), c);
                    }
                    if !absolute {
                        // A detached source leaves absolute coordinates at zero.
                        let point = l.classes.load_builtin(point::OWNER);
                        c.extend([
                            LocalGet(1),
                            Call(virtual_call(COMPONENT, "isShowing", "()Z", l)?),
                            If(E),
                            LocalGet(1),
                            Call(virtual_call(COMPONENT, "getLocationOnScreen", "()Ljava/awt/Point;", l)?),
                            LocalSet(n + 1),
                        ]);
                        for axis in 0..2 {
                            c.extend([LocalGet(0), cast(class), LocalGet(5 + axis)]);
                            field(point, axis, n + 1, c);
                            c.extend([I32Add, store(class, 7 + axis)]);
                        }
                        c.push(End);
                        return Ok(vec![PAYLOAD]);
                    }
                } else {
                    if matches!(self, Self::Key(true)) {
                        c.extend([LocalGet(7), I32Const(4), I32GtU]);
                        invalid(l, c);
                        put(class, 0, 7, LocalGet(7), c);
                    }
                    c.extend([
                        LocalGet(2),
                        I32Const(400),
                        I32Eq,
                        If(E),
                        LocalGet(5),
                        LocalGet(6),
                        I32Const(65535),
                        I32Eq,
                        I32Or,
                    ]);
                    field(class, 7, 0, c);
                    c.push(I32Or);
                    invalid(l, c);
                    c.push(End);
                }
            }
            Self::Mask => {
                c.extend([LocalGet(0), I32Const(1), I32Sub, I32Const(20), I32GeU]);
                invalid(l, c);
                c.extend([
                    I32Const(512),
                    LocalGet(0),
                    LocalGet(0),
                    I32Const(3),
                    I32GtU,
                    I32Add,
                    I32Shl,
                ]);
            }
            Self::Modifiers => {
                field(class, 2, 0, c);
                c.extend([I32Const(!63), I32And]);
            }
            Self::Legacy => {
                field(class, 2, 0, c);
                c.extend([I32Const(63), I32And]);
                for (old, new) in MASKS {
                    field(class, 2, 0, c);
                    c.extend([
                        I32Const(new),
                        I32And,
                        I32Eqz,
                        I32Eqz,
                        I32Const(old),
                        I32Mul,
                        I32Or,
                    ]);
                }
            }
            Self::Down(bit) => {
                field(class, 2, 0, c);
                c.extend([I32Const(bit), I32And, I32Eqz, I32Eqz]);
            }
            Self::Consume => put(class, 0, 4, I32Const(1), c),
            Self::Translate => {
                for i in 1..=2 {
                    c.extend([LocalGet(0), cast(class)]);
                    field(class, 4 + i, 0, c);
                    c.extend([LocalGet(i), I32Add, store(class, 4 + i)]);
                }
            }
            Self::Point(slot) => {
                field(class, slot, 0, c);
                field(class, slot + 1, 0, c);
                c.push(StructNew(l.builtin_instance(point::OWNER)));
            }
        }
        Ok(vec![])
    }
}
pub(super) fn receive<R: Read + Seek>(
    node: u32,
    op: u32,
    buffer: u32,
    length: u32,
    code: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    let class = l.classes.load_builtin(COMPONENT);
    let clock = static_call(class, Builtin::System, "currentTimeMillis", "()J", l)?;
    let send = virtual_call(COMPONENT, "dispatchEvent", "(Ljava/awt/AWTEvent;)V", l)?;
    let word = |n| [LocalGet(buffer), cast(chars), I32Const(n), ArrayGetU(chars)];
    c.extend([
        Block(E),
        LocalGet(op),
        I32Const(6),
        I32Ne,
        BrIf(0),
        LocalGet(length),
        I32Const(6),
        I32LtU,
        BrIf(0),
    ]);
    c.extend(word(2));
    c.push(LocalSet(code));
    for (kind, min, max, len) in [(MouseEvent, 500, 506, 8), (KeyEvent, 400, 402, 6)] {
        c.extend([
            LocalGet(code),
            I32Const(min),
            I32Sub,
            I32Const(max - min),
            I32LeU,
            LocalGet(length),
            I32Const(len),
            I32GeU,
            I32And,
            If(E),
            LocalGet(node),
            LocalGet(node),
            LocalGet(code),
        ]);
        c.extend(word(3));
        c.extend([Call(clock), I32Const(0)]);
        if min == 500 {
            for i in [4, 5, 8, 9] {
                if i >= 8 {
                    c.extend([
                        LocalGet(length),
                        I32Const(10),
                        I32GeU,
                        If(BlockType::Result(ValType::I32)),
                    ]);
                }
                c.extend(word(i));
                c.extend([I32Const(16384), I32Sub]);
                if i >= 8 {
                    c.extend([Else, I32Const(0), End]);
                }
            }
            c.extend(word(6));
            c.extend(word(7));
            c.extend([
                I32Const(3),
                I32Eq,
                LocalGet(code),
                I32Const(502),
                I32Eq,
                I32And,
            ]);
            c.extend(word(7));
        } else {
            c.extend(word(4));
            c.extend(word(5));
            c.extend([
                LocalGet(length),
                I32Const(7),
                I32GeU,
                If(BlockType::Result(ValType::I32)),
            ]);
            c.extend(word(6));
            c.extend([Else, I32Const(0), End]);
        }
        c.extend([
            StructNew(l.builtin_instance(Builtin::Desktop(kind))),
            Call(send),
            End,
        ]);
    }
    c.push(End);
    Ok(())
}
