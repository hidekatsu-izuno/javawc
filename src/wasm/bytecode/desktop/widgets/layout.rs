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
            W::I32Const(0),
            W::I32Const(0),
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

pub(super) fn name<R: Read + Seek>(
    class: u32,
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(literal("fixed", l));
    for (kind, name) in [
        (FlowLayout, "flow"),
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
    c.push(literal("\t", l));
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

pub(super) fn register<R: Read + Seek>(
    add: bool,
    child: u32,
    manager: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    field(l.classes.load_builtin(COMPONENT), LAYOUT, 0, c);
    c.push(LocalSet(manager));
    for kind in [BorderLayout, GridBagLayout, CardLayout] {
        let owner = Builtin::Desktop(kind);
        c.extend([
            LocalGet(manager),
            RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(owner))),
            If(BlockType::Empty),
            LocalGet(manager),
            LocalGet(child),
        ]);
        if add {
            c.extend([
                LocalGet(2),
                Call(virtual_call(
                    owner,
                    "addLayoutComponent",
                    "(Ljava/awt/Component;Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
        } else {
            c.push(Call(virtual_call(
                owner,
                "removeLayoutComponent",
                "(Ljava/awt/Component;)V",
                l,
            )?));
        }
        c.push(End);
    }
    Ok(())
}

pub(super) fn describe<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    c.extend([
        LocalGet(0),
        Call(l.object_class_function()),
        Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
    ]);
    if class == l.classes.load_builtin(bag::MANAGER) {
        return Ok(());
    }
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        l,
    )?;
    let grid = class == l.classes.load_builtin(Builtin::Desktop(GridLayout));
    let mut count = 2;
    for (slot, label) in ["[hgap=", ",vgap=", ",rows=", ",cols="]
        .iter()
        .take(if grid { 4 } else { 2 })
        .enumerate()
    {
        c.push(literal(label, l));
        field(class, slot as u32, 0, c);
        c.push(Call(number));
        count += 2;
    }
    if class == l.classes.load_builtin(Builtin::Desktop(FlowLayout)) {
        c.push(literal("", l));
        // FlowLayout.toString uses the pre-orientation alignment field.
        for (i, label) in [
            ",align=left",
            ",align=center",
            ",align=right",
            ",align=left",
            ",align=right",
        ]
        .iter()
        .enumerate()
        {
            c.push(literal(label, l));
            field(class, ALIGN, 0, c);
            c.extend([I32Const(i as i32), I32Ne, TypedSelect(PAYLOAD)]);
        }
        count += 1;
    }
    c.extend([literal("]", l), Call(l.concatenate_strings(count))]);
    Ok(())
}
