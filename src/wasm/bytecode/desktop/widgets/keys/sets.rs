//! Store immutable snapshots. A null component slot inherits the nearest
//! ancestor's bindings, while an empty set explicitly disables the direction.
use super::*;
const MANAGER: Builtin = Builtin::Desktop(KeyboardFocusManager);
const SET: Builtin = Builtin::Collections(C::Set);
const HASH: Builtin = Builtin::Collections(C::HashSet);
const ITER: Builtin = Builtin::Collections(C::Iterator);
const GET: &str = "(I)Ljava/util/Set;";
const ELEMENT: &str = "(Ljava/lang/Object;)Z";
const FIRST_SET: u32 = 53;
const DEFAULTS: [&str; 4] = ["9,0,0,0 9,128,0,0 ", "9,64,0,1 9,192,0,1 ", "", ""];

fn load(class: u32, base: u32, node: u32, c: &mut Vec<W<'static>>) {
    c.push(Block(BlockType::Result(PAYLOAD)));
    for i in 0..3 {
        c.extend([LocalGet(1), I32Const(i), I32Eq, If(E)]);
        field(class, base + i as u32, node, c);
        c.extend([Br(1), End]);
    }
    field(class, base + 3, node, c);
    c.push(End);
}
fn assign(class: u32, base: u32, value: u32, c: &mut Vec<W<'static>>) {
    for i in 0..4 {
        c.extend([LocalGet(1), I32Const(i), I32Eq, If(E)]);
        put(class, 0, base + i as u32, LocalGet(value), c);
        c.push(End);
    }
}
pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let manager = matches!(op, Op::Get(true) | Op::Set(true));
    let base = if manager { 1 } else { FIRST_SET };
    let container = l.classes.load_builtin(Builtin::Desktop(Container));
    c.push(LocalGet(1));
    if manager {
        c.push(I32Const(4));
    } else {
        c.extend([
            I32Const(3),
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(container)),
            I32Add,
        ]);
    }
    c.push(I32GeU);
    reject(l, c);
    if matches!(op, Op::IsSet) {
        load(class, base, 0, c);
        c.extend([RefIsNull, I32Eqz]);
        return Ok(vec![]);
    }
    if matches!(op, Op::Get(false)) {
        c.extend([LocalGet(0), LocalSet(2), Loop(E)]);
        load(class, base, 2, c);
        c.extend([
            LocalTee(3),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(3),
            Return,
            End,
        ]);
        field(class, PARENT, 2, c);
        c.extend([
            LocalTee(2),
            RefIsNull,
            I32Eqz,
            BrIf(0),
            End,
            Call(static_call(
                class,
                MANAGER,
                "getCurrentKeyboardFocusManager",
                "()Ljava/awt/KeyboardFocusManager;",
                l,
            )?),
            LocalGet(1),
            Call(virtual_call(
                MANAGER,
                "getDefaultFocusTraversalKeys",
                GET,
                l,
            )?),
        ]);
        return Ok(vec![PAYLOAD; 2]);
    }
    let (ty, new) = collections::constructor(class, HASH, "()V", l)?;
    let freeze = static_call(
        class,
        Builtin::Collections(C::Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        l,
    )?;
    let add = virtual_call(HASH, "add", ELEMENT, l)?;
    if matches!(op, Op::Get(true)) {
        load(class, base, 0, c);
        c.extend([
            LocalTee(2),
            RefIsNull,
            If(E),
            StructNewDefault(ty),
            LocalTee(2),
            Call(new),
            LocalGet(1),
            I32Const(2),
            I32LtU,
            If(E),
        ]);
        let factory = static_call(
            class,
            KS,
            "getAWTKeyStroke",
            "(II)Ljava/awt/AWTKeyStroke;",
            l,
        )?;
        for ctrl in [0, 128] {
            c.extend([
                LocalGet(2),
                I32Const(9),
                LocalGet(1),
                I32Const(6),
                I32Shl,
                I32Const(ctrl),
                I32Or,
                Call(factory),
                Call(add),
                Drop,
            ]);
        }
        c.extend([End, LocalGet(2), Call(freeze), LocalSet(2)]);
        assign(class, base, 2, c);
        c.extend([End, LocalGet(2)]);
        return Ok(vec![PAYLOAD]);
    }
    let (copy, it, key, wire, old) = (3, 4, 5, 6, 7);
    let (owner, getter) = if manager {
        (MANAGER, "getDefaultFocusTraversalKeys")
    } else {
        (COMPONENT, "getFocusTraversalKeys")
    };
    let get = virtual_call(owner, getter, GET, l)?;
    // Component notifications report the local setting, including null
    // for inheritance. Manager defaults are initialized on first access.
    if manager {
        c.extend([LocalGet(0), LocalGet(1), Call(get)]);
    } else {
        load(class, base, 0, c);
    }
    c.extend([LocalSet(old), Block(E), LocalGet(2), RefIsNull]);
    if manager {
        reject(l, c);
    } else {
        c.push(If(E));
        assign(class, base, 2, c);
        assign(class, base + 4, 2, c);
        c.extend([Br(1), End]);
    }
    c.extend([
        StructNewDefault(ty),
        LocalTee(copy),
        Call(new),
        literal("", l),
        LocalSet(wire),
        LocalGet(2),
        Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
        LocalSet(it),
        Block(E),
        Loop(E),
        LocalGet(it),
        Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(it),
        Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        LocalTee(key),
        RefIsNull,
    ]);
    reject(l, c);
    let stroke = l.classes.load_builtin(KS);
    field(stroke, 1, key, c);
    c.push(I32Eqz);
    reject(l, c);
    for direction in 0..4 {
        c.extend([LocalGet(1), I32Const(direction), I32Ne]);
        if direction == 3 && !manager {
            c.extend([
                LocalGet(0),
                RefTestNonNull(HeapType::Concrete(container)),
                I32And,
            ]);
        }
        c.extend([
            If(E),
            LocalGet(0),
            I32Const(direction),
            Call(get),
            LocalGet(key),
            Call(virtual_call(SET, "contains", ELEMENT, l)?),
        ]);
        reject(l, c);
        c.push(End);
    }
    c.extend([LocalGet(copy), LocalGet(key), Call(add), Drop]);
    if l.browser.is_some() {
        let number = static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?;
        c.push(LocalGet(wire));
        for i in 1..=3 {
            field(stroke, i, key, c);
            if i == 2 {
                c.extend([I32Const(!63), I32And]);
            }
            c.extend([Call(number), literal(",", l)]);
        }
        c.extend([
            LocalGet(1),
            Call(number),
            literal(" ", l),
            Call(l.concatenate_strings(9)),
            LocalSet(wire),
        ]);
    }
    c.extend([
        Br(0),
        End,
        End,
        LocalGet(copy),
        Call(freeze),
        LocalSet(copy),
    ]);
    assign(class, base, copy, c);
    if let Some(d) = l.browser {
        assign(class, base + 4, wire, c);
        c.extend([
            I32Const(1),
            GlobalSet(d.track_focus),
            I32Const(1),
            GlobalSet(d.custom_keys),
        ]);
    }
    c.extend([End, LocalGet(0), Block(BlockType::Result(PAYLOAD))]);
    let suffix = if manager {
        "DefaultFocusTraversalKeys"
    } else {
        "FocusTraversalKeys"
    };
    for (id, direction) in ["forward", "backward", "upCycle", "downCycle"]
        .iter()
        .enumerate()
    {
        if id < 3 {
            c.extend([LocalGet(1), I32Const(id as i32), I32Eq, If(E)]);
        }
        c.push(literal(&format!("{direction}{suffix}"), l));
        if id < 3 {
            c.extend([Br(1), End]);
        }
    }
    // The event carries the caller's set. The stored copy remains immutable.
    c.extend([
        End,
        LocalGet(old),
        LocalGet(2),
        Call(virtual_call_from(
            class,
            owner,
            "firePropertyChange",
            property::OBJECT,
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD; 5])
}

// Cache wire strings only for explicit sets. Resolve inheritance at render
// time so moves and changes to the manager affect existing controls.
pub(in crate::wasm::bytecode::desktop::widgets) fn bindings<R: Read + Seek>(
    node: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let component = l.classes.load_builtin(COMPONENT);
    let manager = l.classes.load_builtin(MANAGER);
    let get = static_call(
        component,
        MANAGER,
        "getCurrentKeyboardFocusManager",
        "()Ljava/awt/KeyboardFocusManager;",
        l,
    )?;
    let container = l.classes.load_builtin(Builtin::Desktop(Container));
    let window = l.classes.load_builtin(Builtin::Desktop(Window));
    for (i, default) in DEFAULTS.iter().enumerate() {
        // A down-cycle key is consumed only by a focused cycle root.
        if i == 3 {
            c.extend([
                LocalGet(node),
                RefTestNonNull(HeapType::Concrete(container)),
            ]);
            focus::root(component, node, window, c);
            c.extend([I32And, If(BlockType::Result(PAYLOAD))]);
        }
        c.extend([
            LocalGet(node),
            LocalSet(scratch),
            Block(BlockType::Result(PAYLOAD)),
            Loop(E),
        ]);
        field(component, FIRST_SET + 4 + i as u32, scratch, c);
        c.extend([RefIsNull, I32Eqz, If(E)]);
        field(component, FIRST_SET + 4 + i as u32, scratch, c);
        c.extend([Br(2), End]);
        field(component, PARENT, scratch, c);
        c.extend([
            LocalTee(scratch),
            RefIsNull,
            I32Eqz,
            BrIf(0),
            End,
            Call(get),
            LocalSet(scratch),
        ]);
        field(manager, 5 + i as u32, scratch, c);
        c.extend([
            LocalTee(scratch),
            RefIsNull,
            If(BlockType::Result(PAYLOAD)),
            literal(default, l),
            Else,
            LocalGet(scratch),
            End,
            End,
        ]);
        if i == 3 {
            c.extend([Else, literal("", l), End]);
        }
    }
    c.extend([
        Call(l.concatenate_strings(4)),
        Call(virtual_call(
            Builtin::String,
            "trim",
            "()Ljava/lang/String;",
            l,
        )?),
    ]);
    Ok(())
}
