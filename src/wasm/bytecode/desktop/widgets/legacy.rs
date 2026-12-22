//! AWT 1.0 events are mutable and travel up the same component tree.
//! Components switch permanently to the newer model on listener registration.
use super::*;
use W::*;

pub(in crate::wasm::bytecode) const OWNER: Builtin = Builtin::Desktop(OldEvent);
pub(in crate::wasm::bytecode) const FIELDS: &[(u16, &str, &str)] = &[
    (PUBLIC, "target", "Ljava/lang/Object;"),
    (PUBLIC, "when", "J"),
    (PUBLIC, "id", "I"),
    (PUBLIC, "x", "I"),
    (PUBLIC, "y", "I"),
    (PUBLIC, "key", "I"),
    (PUBLIC, "modifiers", "I"),
    (PUBLIC, "clickCount", "I"),
    (PUBLIC, "arg", "Ljava/lang/Object;"),
    (PUBLIC, "evt", "Ljava/awt/Event;"),
];
const E: BlockType = BlockType::Empty;
const POST: &str = "(Ljava/awt/Event;)Z";
const DELIVER: &str = "(Ljava/awt/Event;)V";
const AWT: Builtin = Builtin::Desktop(AWTEvent);
const CONSUMED: u32 = 10;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(u32),
    Translate,
    Modifier(i32),
    Describe(bool),
    Modern,
    Convert,
    Handle,
    Post(Class),
    Deliver(bool),
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let old = l.classes.load_builtin(OWNER);
        match self {
            Self::Init(n) => {
                if n == 3 {
                    for (slot, arg) in [(0, 1), (2, 2), (8, 3)] {
                        put(class, 0, slot, LocalGet(arg), c);
                    }
                } else {
                    for slot in 0..7 {
                        put(class, 0, slot, LocalGet(slot + 1), c);
                    }
                    if n == 8 {
                        put(class, 0, 8, LocalGet(8), c);
                    }
                }
            }
            Self::Modern => {
                c.push(LocalGet(1));
                c.push(RefIsNull);
                c.push(If(E));
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::NullPointerException),
                ));
                c.push(End);
                field(old, 0, 1, c);
                c.extend([RefIsNull, If(E)]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalArgumentException),
                ));
                c.push(End);
                for (slot, from) in [(0, 0), (1, 2)] {
                    c.extend([LocalGet(0), cast(class)]);
                    field(old, from, 1, c);
                    c.push(store(class, slot));
                }
            }
            Self::Translate => {
                for i in 0..2 {
                    c.extend([LocalGet(0), cast(old)]);
                    field(old, 3 + i, 0, c);
                    c.extend([LocalGet(1 + i), I32Add, store(old, 3 + i)]);
                }
            }
            Self::Modifier(mask) => {
                field(old, 6, 0, c);
                c.extend([I32Const(mask), I32And, I32Eqz, I32Eqz]);
            }
            Self::Handle => {
                for (id, method) in [
                    (504, "mouseEnter"),
                    (505, "mouseExit"),
                    (503, "mouseMove"),
                    (501, "mouseDown"),
                    (506, "mouseDrag"),
                    (502, "mouseUp"),
                    (401, "keyDown"),
                    (403, "keyDown"),
                    (402, "keyUp"),
                    (404, "keyUp"),
                    (1001, "action"),
                    (1004, "gotFocus"),
                    (1005, "lostFocus"),
                ] {
                    field(old, 2, 1, c);
                    c.extend([I32Const(id), I32Eq, If(E), LocalGet(0), LocalGet(1)]);
                    let desc = match id {
                        500..=506 => {
                            field(old, 3, 1, c);
                            field(old, 4, 1, c);
                            "(Ljava/awt/Event;II)Z"
                        }
                        401..=404 => {
                            field(old, 5, 1, c);
                            "(Ljava/awt/Event;I)Z"
                        }
                        _ => {
                            field(old, 8, 1, c);
                            "(Ljava/awt/Event;Ljava/lang/Object;)Z"
                        }
                    };
                    c.extend([Call(virtual_call(COMPONENT, method, desc, l)?), Return, End]);
                }
                c.push(I32Const(0));
            }
            Self::Deliver(container) => {
                if container {
                    c.push(LocalGet(0));
                    field(old, 3, 1, c);
                    field(old, 4, 1, c);
                    c.extend([
                        Call(virtual_call(
                            COMPONENT,
                            "getComponentAt",
                            "(II)Ljava/awt/Component;",
                            l,
                        )?),
                        LocalTee(2),
                        RefIsNull,
                        I32Eqz,
                        LocalGet(2),
                        LocalGet(0),
                        RefEq,
                        I32Eqz,
                        I32And,
                        If(E),
                        LocalGet(1),
                    ]);
                    for axis in [X, Y] {
                        c.push(I32Const(0));
                        geometry::value(2, axis, l, c);
                        c.push(I32Sub);
                    }
                    c.extend([
                        Call(virtual_call(OWNER, "translate", "(II)V", l)?),
                        LocalGet(2),
                        LocalGet(1),
                        Call(virtual_call(COMPONENT, "deliverEvent", DELIVER, l)?),
                        Return,
                        End,
                    ]);
                }
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(COMPONENT, "postEvent", POST, l)?),
                    Drop,
                ]);
                if container {
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Post(MenuComponent) => {
                field(class, PARENT, 0, c);
                c.extend([
                    LocalTee(2),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(2),
                    LocalGet(1),
                    Call(virtual_call(
                        Builtin::Desktop(MenuContainer),
                        "postEvent",
                        POST,
                        l,
                    )?),
                    Drop,
                    End,
                    I32Const(0),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Post(kind) => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(COMPONENT, "handleEvent", POST, l)?),
                    If(E),
                ]);
                handled(old, c);
                c.push(End);
                if kind != Window {
                    field(class, PARENT, 0, c);
                    c.extend([LocalTee(2), RefIsNull, I32Eqz, If(E)]);
                    for i in 3..=4 {
                        field(old, i, 1, c);
                        c.push(LocalSet(i));
                    }
                    c.push(LocalGet(1));
                    for axis in [X, Y] {
                        geometry::value(0, axis, l, c);
                    }
                    c.extend([
                        Call(virtual_call(OWNER, "translate", "(II)V", l)?),
                        LocalGet(2),
                        LocalGet(1),
                        Call(virtual_call(COMPONENT, "postEvent", POST, l)?),
                        If(E),
                    ]);
                    handled(old, c);
                    c.push(End);
                    for i in 3..=4 {
                        put(old, 1, i, LocalGet(i), c);
                    }
                    c.extend([End, I32Const(0)]);
                    return Ok(vec![PAYLOAD, ValType::I32, ValType::I32]);
                }
                c.push(I32Const(0));
            }
            Self::Describe(full) => describe(old, full, l, c)?,
            Self::Convert => return convert(class, old, l, c),
        }
        Ok(vec![])
    }
}

fn handled(old: u32, c: &mut Vec<W<'static>>) {
    field(old, 2, 1, c);
    c.extend([I32Const(401), I32Sub, I32Const(3), I32LeU, If(E)]);
    put(old, 1, CONSUMED, I32Const(1), c);
    c.extend([End, I32Const(1), Return]);
}

fn describe<R: Read + Seek>(
    old: u32,
    full: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if full {
        c.extend([
            LocalGet(0),
            Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
            literal("[", l),
            LocalGet(0),
            Call(virtual_call_from(old, OWNER, "paramString", STRING, l)?),
            literal("]", l),
            Call(l.concatenate_strings(4)),
        ]);
        return Ok(());
    }
    let number = static_call(old, Builtin::String, "valueOf", "(I)Ljava/lang/String;", l)?;
    let object = static_call(
        old,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    for (slot, label) in [(2, "id="), (3, ",x="), (4, ",y=")] {
        c.push(literal(label, l));
        field(old, slot, 0, c);
        c.push(Call(number));
    }
    let result = BlockType::Result(PAYLOAD);
    field(old, 5, 0, c);
    c.extend([If(result), literal(",key=", l)]);
    field(old, 5, 0, c);
    c.extend([
        Call(number),
        Call(l.concatenate_strings(2)),
        Else,
        literal("", l),
        End,
    ]);
    for (method, label) in [
        ("shiftDown", ",shift"),
        ("controlDown", ",control"),
        ("metaDown", ",meta"),
    ] {
        c.extend([
            LocalGet(0),
            Call(virtual_call(OWNER, method, "()Z", l)?),
            If(result),
            literal(label, l),
            Else,
            literal("", l),
            End,
        ]);
    }
    for (slot, label) in [(0, ",target="), (8, ",arg=")] {
        field(old, slot, 0, c);
        c.extend([
            RefIsNull,
            If(result),
            literal("", l),
            Else,
            literal(label, l),
        ]);
        field(old, slot, 0, c);
        c.extend([Call(object), Call(l.concatenate_strings(2)), End]);
    }
    c.push(Call(l.concatenate_strings(12)));
    Ok(())
}

// Conversion uses the original source, including when a menu posts to its
// owning frame. Legacy actions use the displayed label on buttons and menus.
fn convert<R: Read + Seek>(
    class: u32,
    old: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, 1, 0, c);
    c.push(LocalSet(1));
    field(class, 0, 0, c);
    c.push(LocalSet(2));
    for (kind, ids) in [
        (MouseEvent, &[501, 502, 503, 504, 505, 506][..]),
        (KeyEvent, &[401, 402][..]),
        (FocusEvent, &[1004, 1005][..]),
        (WindowEvent, &[201, 203, 204][..]),
        (ComponentEvent, &[100][..]),
        (ActionEvent, &[1001][..]),
        (ItemEvent, &[701][..]),
        (AdjustmentEvent, &[601][..]),
    ] {
        let ty = l.classes.load_builtin(Builtin::Desktop(kind));
        c.extend([
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(ty)),
            I32Const(0),
        ]);
        for &id in ids {
            c.extend([LocalGet(1), I32Const(id), I32Eq, I32Or]);
        }
        c.extend([
            I32And,
            If(E),
            StructNewDefault(l.builtin_instance(OWNER)),
            LocalSet(3),
        ]);
        put(old, 3, 0, LocalGet(2), c);
        put(old, 3, 2, LocalGet(1), c);
        let copy = |src, dst, c: &mut Vec<W<'static>>| {
            c.extend([LocalGet(3), cast(old)]);
            field(ty, src, 0, c);
            c.push(store(old, dst));
        };
        match kind {
            MouseEvent | KeyEvent => {
                copy(3, 1, c);
                c.extend([
                    LocalGet(3),
                    cast(old),
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Desktop(InputEvent),
                        "getModifiers",
                        "()I",
                        l,
                    )?),
                    I32Const(!16),
                    I32And,
                    store(old, 6),
                ]);
                if kind == MouseEvent {
                    copy(5, 3, c);
                    copy(6, 4, c);
                    copy(9, 7, c);
                } else {
                    field(ty, 5, 0, c);
                    c.extend([
                        LocalTee(4),
                        I32Const(16),
                        I32Sub,
                        I32Const(2),
                        I32LeU,
                        If(E),
                        NIL,
                        Return,
                        End,
                    ]);
                    copy(6, 5, c);
                    for (i, key) in [
                        36, 35, 33, 34, 38, 40, 37, 39, 112, 113, 114, 115, 116, 117, 118, 119,
                        120, 121, 122, 123, 154, 145, 20, 144, 19, 155,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        c.extend([LocalGet(4), I32Const(key), I32Eq, If(E)]);
                        put(old, 3, 5, I32Const(1000 + i as i32), c);
                        c.extend([
                            LocalGet(3),
                            cast(old),
                            LocalGet(1),
                            I32Const(2),
                            I32Add,
                            store(old, 2),
                            End,
                        ]);
                    }
                }
            }
            ComponentEvent => {
                c.push(I32Const(0));
                for kind in [Frame, Dialog] {
                    let win = l.classes.load_builtin(Builtin::Desktop(kind));
                    c.extend([LocalGet(2), RefTestNonNull(HeapType::Concrete(win)), I32Or]);
                }
                c.extend([I32Eqz, If(E), NIL, Return, End]);
                put(old, 3, 2, I32Const(205), c);
                for axis in 0..2 {
                    c.extend([LocalGet(3), cast(old)]);
                    geometry::value(2, X + axis, l, c);
                    c.push(store(old, 3 + axis));
                }
            }
            ActionEvent => {
                copy(4, 6, c);
                copy(2, 8, c);
                for kind in [Button, MenuItem] {
                    let receiver = Builtin::Desktop(kind);
                    let widget = l.classes.load_builtin(receiver);
                    c.extend([
                        LocalGet(2),
                        RefTestNonNull(HeapType::Concrete(widget)),
                        If(E),
                        LocalGet(3),
                        cast(old),
                        LocalGet(2),
                        Call(virtual_call(receiver, "getLabel", STRING, l)?),
                        store(old, 8),
                        End,
                    ]);
                }
            }
            ItemEvent => {
                let list = l.classes.load_builtin(Builtin::Desktop(AwtList));
                let choice = l.classes.load_builtin(Builtin::Desktop(Choice));
                field(ty, 3, 0, c);
                c.extend([
                    I32Const(1),
                    I32Eq,
                    LocalSet(4),
                    LocalGet(2),
                    RefTestNonNull(HeapType::Concrete(list)),
                    If(E),
                    LocalGet(3),
                    cast(old),
                    I32Const(701),
                    I32Const(702),
                    LocalGet(4),
                    Select,
                    store(old, 2),
                ]);
                copy(2, 8, c);
                c.push(Else);
                put(old, 3, 2, I32Const(1001), c);
                c.extend([
                    LocalGet(2),
                    RefTestNonNull(HeapType::Concrete(choice)),
                    If(E),
                ]);
                copy(2, 8, c);
                c.extend([
                    Else,
                    LocalGet(3),
                    cast(old),
                    LocalGet(4),
                    Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Boolean),
                        "valueOf",
                        "(Z)Ljava/lang/Boolean;",
                        l,
                    )?),
                    store(old, 8),
                    End,
                    End,
                ]);
            }
            AdjustmentEvent => {
                field(ty, 3, 0, c);
                c.extend([
                    LocalTee(4),
                    I32Const(1),
                    I32Sub,
                    I32Const(4),
                    I32GtU,
                    If(E),
                    NIL,
                    Return,
                    End,
                ]);
                for (mode, id) in [(1, 602), (2, 601), (3, 604), (4, 603)] {
                    c.extend([LocalGet(4), I32Const(mode), I32Eq, If(E)]);
                    put(old, 3, 2, I32Const(id), c);
                    c.push(End);
                }
                c.extend([
                    LocalGet(4),
                    I32Const(5),
                    I32Eq,
                    If(E),
                    LocalGet(3),
                    cast(old),
                    I32Const(605),
                    I32Const(607),
                ]);
                field(ty, 4, 0, c);
                c.extend([Select, store(old, 2), End, LocalGet(3), cast(old)]);
                field(ty, 2, 0, c);
                c.extend([
                    Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Int),
                        "valueOf",
                        "(I)Ljava/lang/Integer;",
                        l,
                    )?),
                    store(old, 8),
                ]);
            }
            _ => {}
        }
        c.extend([LocalGet(3), Return, End]);
    }
    c.push(NIL);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}

// Dispatch methods reserve local 2 for the event ID or menu parent.
pub(super) fn fallback<R: Read + Seek>(
    menu: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let awt = l.classes.load_builtin(AWT);
    let old = l.classes.load_builtin(OWNER);
    let receiver = if menu { MENU } else { COMPONENT };
    if !menu {
        let mouse = l.classes.load_builtin(Builtin::Desktop(MouseEvent));
        c.extend([
            LocalGet(1),
            RefTestNonNull(HeapType::Concrete(mouse)),
            If(E),
        ]);
        for kind in [Container, Canvas] {
            let ty = l.classes.load_builtin(Builtin::Desktop(kind));
            c.extend([LocalGet(0), RefTestNonNull(HeapType::Concrete(ty))]);
        }
        c.extend([I32Or, I32Eqz, If(E), Return, End, End]);
    }
    c.extend([
        LocalGet(1),
        Call(virtual_call_from(
            awt,
            AWT,
            "convertToOld",
            "()Ljava/awt/Event;",
            l,
        )?),
        LocalTee(3),
        RefIsNull,
        If(E),
        Return,
        End,
    ]);
    if !menu {
        for slot in 5..=6 {
            field(old, slot, 3, c);
            c.push(LocalSet(slot - 1));
        }
    }
    c.extend([
        LocalGet(0),
        LocalGet(3),
        Call(virtual_call(receiver, "postEvent", POST, l)?),
        Drop,
    ]);
    if !menu {
        let key = l.classes.load_builtin(Builtin::Desktop(KeyEvent));
        c.extend([LocalGet(1), RefTestNonNull(HeapType::Concrete(key)), If(E)]);
        field(old, CONSUMED, 3, c);
        c.push(If(E));
        put(key, 1, 4, I32Const(1), c);
        c.push(End);
        for (slot, dst) in [(5, 6), (6, 2)] {
            field(old, slot, 3, c);
            c.extend([LocalGet(slot - 1), I32Ne, If(E), LocalGet(1), cast(key)]);
            field(old, slot, 3, c);
            if slot == 5 {
                c.extend([
                    LocalSet(4),
                    I32Const(65535),
                    LocalGet(4),
                    I32Const(65535),
                    I32And,
                    LocalGet(4),
                    I32Const(1000),
                    I32Sub,
                    I32Const(25),
                    I32LeU,
                    Select,
                ]);
            }
            c.extend([store(key, dst), End]);
        }
        c.push(End);
    }
    c.push(Return);
    Ok(())
}

// Request browser input only for Java subclasses implementing legacy hooks.
// Otherwise plain panels would intercept clicks intended for HTML controls.
pub(super) fn subscriptions<R: Read + Seek>(
    node: u32,
    mask: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let component = l.classes.load_builtin(COMPONENT);
    field(component, routing::NEW_EVENTS, node, c);
    c.extend([I32Eqz, If(E)]);
    for class in l.classes.java_types() {
        if !l.classes.is_subclass(class, component) {
            continue;
        }
        let Some(file) = l.classes.file(class) else {
            continue;
        };
        let mut bits = 0;
        for method in &file.methods {
            if method.access & (PUBLIC | STATIC) != PUBLIC
                || !method.descriptor.starts_with("(Ljava/awt/Event;")
            {
                continue;
            }
            bits |= match method.name.as_str() {
                "postEvent" | "handleEvent" => 1 | 2 | 4 | 64,
                "mouseMove" | "mouseDrag" => 2,
                "mouseDown" | "mouseUp" | "mouseEnter" | "mouseExit" => 1,
                "keyUp" | "keyDown" => 4,
                "gotFocus" | "lostFocus" => 64,
                _ => 0,
            };
        }
        if bits != 0 {
            c.extend([
                LocalGet(node),
                RefTestNonNull(HeapType::Concrete(class)),
                If(E),
                LocalGet(mask),
                I32Const(bits | 2048),
                I32Or,
                LocalSet(mask),
                End,
            ]);
        }
    }
    c.push(End);
}
