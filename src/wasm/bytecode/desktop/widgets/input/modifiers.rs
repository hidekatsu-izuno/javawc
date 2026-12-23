//! Convert the overlapping pre-1.4 keyboard and mouse masks. The WebSocket
//! supplies extended masks directly, so legacy reads also handle those events.
use super::*;

const BUTTONS: [(i32, i32); 3] = [(16, 1024), (8, 2048), (4, 4096)];
const LEGACY: i32 = 63 | i32::MIN;

fn add_flag(local: u32, from: i32, to: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(local),
        I32Const(from),
        I32And,
        If(E),
        LocalGet(local),
        I32Const(to),
        I32Or,
        LocalSet(local),
        End,
    ]);
}

// AWT treats clicks, presses and releases as changes of one specific button.
fn button_event(c: &mut Vec<W<'static>>) {
    c.extend([I32Const(500), I32Sub, I32Const(2), I32LeU]);
}

pub(super) fn promote(class: u32, arg: u32, mouse: bool, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(arg), I32Const(!63), I32And, I32Eqz, If(E)]);
    if mouse {
        for (old, new) in BUTTONS {
            add_flag(arg, old, new, c);
        }
        c.push(LocalGet(2));
        button_event(c);
        c.extend([If(E), Block(E)]);
        for (index, (old, new)) in BUTTONS.iter().copied().enumerate() {
            c.extend([LocalGet(arg), I32Const(old), I32And, If(E)]);
            put(class, 0, 11, I32Const(index as i32 + 1), c);
            // Preserve the changed button's old bit, including its Alt/Meta alias.
            c.extend([
                LocalGet(arg),
                I32Const(!(16 | 8 | 4) | old),
                I32And,
                LocalSet(arg),
                LocalGet(2),
                I32Const(501),
                I32Ne,
                If(E),
                LocalGet(arg),
                I32Const(!new),
                I32And,
                LocalSet(arg),
                End,
                Br(1),
                End,
            ]);
        }
        c.extend([End, End]);
    }
    for (old, new) in MASKS {
        if !mouse || old != 16 {
            add_flag(arg, old, new, c);
        }
    }
    c.push(End);
    put(class, 0, 2, LocalGet(arg), c);
}

pub(super) fn legacy<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let mouse = l.classes.load_builtin(Builtin::Desktop(MouseEvent));
    field(class, 2, 0, c);
    // Explicitly mixed masks must retain their original low bits.
    c.extend([
        LocalTee(1),
        I32Const(LEGACY),
        I32And,
        LocalTee(2),
        If(E),
        LocalGet(2),
        Return,
        End,
    ]);
    for (old, new) in MASKS {
        if old != 16 {
            add_flag(1, new, old, c);
        }
    }
    c.extend([
        LocalGet(0),
        RefTestNonNull(HeapType::Concrete(mouse)),
        If(E),
    ]);
    field(class, 1, 0, c);
    button_event(c);
    c.push(If(E));
    for (index, (old, _)) in BUTTONS.iter().enumerate() {
        field(mouse, 11, 0, c);
        c.extend([
            I32Const(index as i32 + 1),
            I32Eq,
            If(E),
            LocalGet(1),
            I32Const(*old),
            I32Or,
            LocalSet(1),
            End,
        ]);
    }
    c.push(Else);
    for (old, new) in BUTTONS {
        add_flag(1, new, old, c);
    }
    c.extend([End, Else]);
    add_flag(1, 1024, 16, c);
    c.extend([End, LocalGet(1), I32Const(63), I32And]);
    vec![ValType::I32; 2]
}

pub(super) fn text<R: Read + Seek>(kind: Class, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let mut count = 0;
    let mut preceding = 0;
    let mut part = |mask, label: &str, duplicate| {
        c.extend([LocalGet(0), I32Const(mask), I32And]);
        if duplicate != 0 {
            c.extend([
                I32Eqz,
                I32Eqz,
                LocalGet(0),
                I32Const(duplicate),
                I32And,
                I32Eqz,
                I32And,
            ]);
        }
        c.extend([
            If(BlockType::Result(PAYLOAD)),
            literal(&format!("+{label}"), l),
            literal(label, l),
            LocalGet(0),
            I32Const(preceding),
            I32And,
            TypedSelect(PAYLOAD),
            Else,
            literal("", l),
            End,
        ]);
        count += 1;
        preceding |= mask;
    };
    let keyboard = [
        (4, 256, "Meta"),
        (2, 128, "Ctrl"),
        (8, 512, "Alt"),
        (1, 64, "Shift"),
        (32, 8192, "Alt Graph"),
    ];
    for i in if kind == MouseEvent {
        [2, 0, 1, 3, 4]
    } else {
        [0, 1, 2, 3, 4]
    } {
        let (old, new, name) = keyboard[i];
        part(if kind == InputEvent { new } else { old }, name, 0);
    }
    match kind {
        KeyEvent => part(16, "Button1", 0),
        MouseEvent => {
            // Legacy buttons come first, then any additional extended buttons.
            for (i, (old, _)) in BUTTONS.iter().enumerate() {
                part(*old, &format!("Button{}", i + 1), 0);
            }
            for (i, (old, new)) in BUTTONS.iter().enumerate() {
                part(*new, &format!("Button{}", i + 1), *old);
            }
        }
        _ => {
            for i in 1..=20 {
                // Bit 13 is Alt Graph.
                part(512 << (i + i32::from(i > 3)), &format!("Button{i}"), 0);
            }
        }
    }
    c.push(Call(l.concatenate_strings(count)));
}
