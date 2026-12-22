//! Resolve virtual child measurements in the guest, including application
//! overrides, then let the Rust runtime combine the resulting dimensions.
use super::*;
use crate::wasm::archive_runtime::{Import, awt_layout::*};
use W::*;
const E: BlockType = BlockType::Empty;
const CONTAINER: Builtin = Builtin::Desktop(Container);

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    preferred: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = [
        (FlowLayout, FLOW),
        (GridLayout, GRID),
        (CardLayout, CARD),
        (BorderLayout, BORDER),
        (GridBagLayout, BAG),
    ]
    .into_iter()
    .find(|(ty, _)| l.classes.load_builtin(Builtin::Desktop(*ty)) == class)
    .unwrap()
    .1;
    let component = l.classes.load_builtin(COMPONENT);
    let dim = l.builtin_instance(point::DIMENSION);
    let children = l.classes.load("[Ljava/awt/Component;")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let ints = l.classes.load("[I")?;
    let (list, sizes, tags, constraints, child, size, tmp) = (2, 3, 4, 5, 6, 7, 8);
    let (index, count, width, height) = (9, 10, 11, 12);
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            CONTAINER,
            "getComponents",
            "()[Ljava/awt/Component;",
            l,
        )?),
        LocalTee(list),
        cast(children),
        ArrayLen,
        LocalTee(count),
        ArrayNewDefault(objects),
        LocalSet(sizes),
        LocalGet(count),
        ArrayNewDefault(ints),
        LocalSet(tags),
        if kind == BAG {
            LocalGet(count)
        } else {
            I32Const(0)
        },
        ArrayNewDefault(objects),
        LocalSet(constraints),
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(count),
        I32GeU,
        BrIf(1),
        LocalGet(list),
        cast(children),
        LocalGet(index),
        ArrayGet(children),
        LocalSet(child),
        Block(E),
    ]);
    if kind == BORDER {
        field(component, REGION, child, c);
        c.extend([LocalTee(tmp), RefIsNull, I32Eqz, If(E)]);
        for (id, name) in [(1, "East"), (2, "West"), (3, "North"), (4, "South")] {
            c.extend([
                LocalGet(tmp),
                literal(name, l),
                Call(l.string_equals()),
                If(E),
                LocalGet(tags),
                cast(ints),
                LocalGet(index),
                I32Const(id),
                ArraySet(ints),
                End,
            ]);
        }
        c.push(End);
    }
    if !matches!(kind, GRID | CARD) {
        c.extend([
            LocalGet(child),
            Call(virtual_call(COMPONENT, "isVisible", "()Z", l)?),
            I32Eqz,
            BrIf(0),
        ]);
    }
    c.extend([
        LocalGet(sizes),
        cast(objects),
        LocalGet(index),
        LocalGet(child),
        Call(virtual_call(
            COMPONENT,
            if preferred {
                "getPreferredSize"
            } else {
                "getMinimumSize"
            },
            "()Ljava/awt/Dimension;",
            l,
        )?),
        LocalTee(size),
        ArraySet(objects),
    ]);
    if kind == FLOW {
        field(class, 3, 0, c);
        c.extend([
            If(E),
            LocalGet(tags),
            cast(ints),
            LocalGet(index),
            LocalGet(child),
        ]);
        field(dim, 0, size, c);
        field(dim, 1, size, c);
        c.extend([
            Call(virtual_call(COMPONENT, "getBaseline", "(II)I", l)?),
            ArraySet(ints),
            End,
        ]);
    }
    if kind == BAG {
        c.extend([
            LocalGet(constraints),
            cast(objects),
            LocalGet(index),
            LocalGet(0),
            LocalGet(child),
            Call(virtual_call(
                bag::MANAGER,
                "getConstraints",
                "(Ljava/awt/Component;)Ljava/awt/GridBagConstraints;",
                l,
            )?),
            ArraySet(objects),
        ]);
    }
    c.extend([
        End,
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
        I32Const(if kind == FLOW && !preferred {
            FLOW_MINIMUM
        } else {
            kind
        }),
        LocalGet(0),
        cast(class),
        LocalGet(sizes),
        cast(objects),
        LocalGet(tags),
        cast(ints),
        LocalGet(constraints),
        cast(objects),
        Call(l.import(Import::AwtLayoutSize)),
        LocalSet(height),
        LocalSet(width),
        LocalGet(1),
        Call(virtual_call(
            CONTAINER,
            "getInsets",
            "()Ljava/awt/Insets;",
            l,
        )?),
        LocalSet(tmp),
    ]);
    let insets = l.classes.load_builtin(point::INSETS);
    for (axis, first) in [(width, 1), (height, 0)] {
        c.push(LocalGet(axis));
        field(insets, first, tmp, c);
        field(insets, first + 2, tmp, c);
        c.extend([I32Add, I32Add]);
    }
    c.push(StructNew(dim));
    let mut locals = vec![PAYLOAD; 7];
    locals.extend([ValType::I32; 4]);
    Ok(locals)
}
