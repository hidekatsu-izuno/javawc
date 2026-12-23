//! Direct drawing shares a writable raster across Graphics instances. OLD
//! remains a distinct snapshot so the browser can compare and crop changes.
use super::*;
use W::*;

pub(super) const LIVE: u32 = 88;
const E: BlockType = BlockType::Empty;
const GC: u32 = 1;
const PIXELS: u32 = 2;
const PIXEL_WIDTH: u32 = 3;
const PIXEL_HEIGHT: u32 = 4;

pub(in crate::wasm::bytecode::desktop::widgets) fn detach(
    class: u32,
    node: u32,
    c: &mut Vec<W<'static>>,
) {
    put(class, node, LIVE, NIL, c);
    put(class, node, OLD, NIL, c);
}

fn resize(class: u32, node: u32, width: u32, height: u32, c: &mut Vec<W<'static>>) {
    field(class, WIDE, node, c);
    c.extend([LocalGet(width), I32Ne]);
    field(class, HIGH, node, c);
    c.extend([LocalGet(height), I32Ne, I32Or, If(E)]);
    detach(class, node, c);
    c.push(End);
}

fn copy(class: u32, node: u32, ints: u32, dst: u32, src: u32, c: &mut Vec<W<'static>>) {
    for slot in [dst, src] {
        field(class, slot, node, c);
        c.extend([cast(ints), I32Const(0)]);
    }
    field(class, src, node, c);
    c.extend([
        cast(ints),
        ArrayLen,
        ArrayCopy {
            array_type_index_dst: ints,
            array_type_index_src: ints,
        },
    ]);
}

pub(super) fn sync(class: u32, node: u32, ints: u32, c: &mut Vec<W<'static>>) {
    field(class, LIVE, node, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    copy(class, node, ints, LIVE, OLD, c);
    c.push(End);
}

pub(in crate::wasm::bytecode::desktop::widgets) fn graphics<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = l.classes.load_builtin(COMPONENT);
    let ints = l.classes.load("[I")?;
    field(class, hierarchy::PEER, 0, c);
    c.extend([
        I32Eqz,
        If(E),
        NIL,
        Return,
        End,
        LocalGet(0),
        Call(virtual_call(COMPONENT, "isLightweight", "()Z", l)?),
        If(E),
    ]);
    // Lightweight components inherit the parent's graphics, including
    // custom overrides that supply an offscreen surface in headless mode.
    field(class, PARENT, 0, c);
    c.extend([
        LocalTee(GC),
        RefIsNull,
        If(E),
        NIL,
        Return,
        End,
        LocalGet(GC),
        Call(virtual_call(
            COMPONENT,
            "getGraphics",
            "()Ljava/awt/Graphics;",
            l,
        )?),
        LocalTee(GC),
        RefIsNull,
        If(E),
        NIL,
        Return,
        End,
        LocalGet(GC),
    ]);
    for axis in [X, Y] {
        geometry::value(0, axis, l, c);
    }
    c.extend([
        Call(virtual_call(G, "translate", "(II)V", l)?),
        LocalGet(GC),
        I32Const(0),
        I32Const(0),
    ]);
    for axis in [WIDTH, HEIGHT] {
        geometry::value(0, axis, l, c);
    }
    c.extend([
        Call(virtual_call(G, "clipRect", "(IIII)V", l)?),
        Else,
        Call(static_call(class, ENVIRONMENT, "isHeadless", "()Z", l)?),
        If(E),
        NIL,
        Return,
        End,
    ]);
    for (slot, local) in [(WIDTH, PIXEL_WIDTH), (HEIGHT, PIXEL_HEIGHT)] {
        geometry::value(0, slot, l, c);
        c.extend([
            LocalTee(local),
            I32Const(0),
            I32LeS,
            If(E),
            NIL,
            Return,
            End,
            LocalGet(local),
            I32Const(4096),
            I32GtS,
            If(E),
            I32Const(4096),
            LocalSet(local),
            End,
        ]);
    }
    resize(class, 0, PIXEL_WIDTH, PIXEL_HEIGHT, c);
    field(class, LIVE, 0, c);
    c.extend([
        LocalTee(PIXELS),
        RefIsNull,
        If(E),
        LocalGet(PIXEL_WIDTH),
        LocalGet(PIXEL_HEIGHT),
        I32Mul,
        ArrayNewDefault(ints),
        LocalSet(PIXELS),
    ]);
    put(class, 0, LIVE, LocalGet(PIXELS), c);
    put(class, 0, WIDE, LocalGet(PIXEL_WIDTH), c);
    put(class, 0, HIGH, LocalGet(PIXEL_HEIGHT), c);
    field(class, OLD, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    copy(class, 0, ints, LIVE, OLD, c);
    c.extend([End, End]);
    let image = l.builtin_instance(IMAGE);
    super::super::super::image::canvas_surface(l, image, GC, PIXEL_WIDTH, PIXEL_HEIGHT, PIXELS, c);
    c.extend([
        Call(virtual_call(
            IMAGE,
            "createGraphics",
            "()Ljava/awt/Graphics2D;",
            l,
        )?),
        LocalSet(GC),
    ]);
    for (getter, setter, kind) in [
        ("getForeground", "setColor", G),
        (
            "getBackground",
            "setBackground",
            Builtin::Desktop(Graphics2D),
        ),
    ] {
        c.extend([
            LocalGet(0),
            Call(virtual_call(COMPONENT, getter, "()Ljava/awt/Color;", l)?),
            LocalTee(PIXELS),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(GC),
            LocalGet(PIXELS),
            Call(virtual_call(kind, setter, "(Ljava/awt/Color;)V", l)?),
            End,
        ]);
    }
    c.extend([
        End,
        LocalGet(GC),
        LocalGet(0),
        Call(virtual_call(COMPONENT, "getFont", "()Ljava/awt/Font;", l)?),
        Call(virtual_call(G, "setFont", "(Ljava/awt/Font;)V", l)?),
        LocalGet(GC),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

// Flush before a scheduled paint. Its dirty rectangle can be disjoint from
// direct writes, and its deadline must not delay an immediate drawing.
pub(super) fn flush<R: Read + Seek>(
    p: &Paint,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    let ints = l.classes.load("[I")?;
    let node = p.node;
    resize(class, node, p.width, p.height, c);
    // A newly attached surface needs a full PNG, even if the pixels match.
    field(class, LAST_FRAME, node, c);
    c.extend([I32Const(1), I32Add, GlobalGet(p.frame), I32Ne, If(E)]);
    put(class, node, OLD, NIL, c);
    c.push(End);
    field(class, LIVE, node, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    c.push(literal("argb\t", l));
    field(class, ID, node, c);
    c.push(Call(p.number));
    for slot in [WIDE, HIGH, 0, 0, WIDE, HIGH] {
        c.push(literal("\t", l));
        if slot == 0 {
            c.push(I32Const(0));
        } else {
            field(class, slot, node, c);
        }
        c.push(Call(p.number));
    }
    c.extend([
        Call(l.concatenate_strings(14)),
        Call(p.to_chars),
        RefCastNonNull(ARRAY_HEAP),
    ]);
    field(class, LIVE, node, c);
    c.push(RefCastNonNull(ARRAY_HEAP));
    field(class, OLD, node, c);
    c.extend([RefCastNullable(ARRAY_HEAP), Call(p.exchange), Drop]);
    field(class, OLD, node, c);
    c.extend([
        RefIsNull,
        If(E),
        LocalGet(p.width),
        LocalGet(p.height),
        I32Mul,
        ArrayNewDefault(ints),
        LocalSet(p.pixels),
    ]);
    put(class, node, OLD, LocalGet(p.pixels), c);
    copy(class, node, ints, OLD, LIVE, c);
    c.extend([End, End]);
    Ok(())
}
