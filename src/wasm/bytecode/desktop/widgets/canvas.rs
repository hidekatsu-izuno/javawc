//! Custom painting uses the same packed ARGB BufferedImage as headless Java2D.
//! A detached canvas must send a full frame when it becomes visible again.
use super::*;
use crate::wasm::bytecode::arrays::ARRAY_HEAP;
const CANVAS: Builtin = Builtin::Desktop(Canvas);
const IMAGE: Builtin = Builtin::Desktop(BufferedImage);
const G: Builtin = Builtin::Desktop(Graphics);
const OLD: u32 = FONT + 1;
const LAST_FRAME: u32 = OLD + 1;
const WIDE: u32 = OLD + 2;
const HIGH: u32 = OLD + 3;
const DIRTY: u32 = OLD + 4;
const CLIP: u32 = OLD + 5;
const DUE: u32 = CLIP + 4;

pub(super) fn now<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(1),
        W::Call(l.import(crate::wasm::archive_runtime::Import::SystemTime)),
        W::I64Const(1_000_000),
        W::I64DivU,
    ]);
}

// Native HTML panels need no bitmap. A type test also covers descendants
// that inherit an application-defined paint method.
pub(in crate::wasm::bytecode) fn paintable<R: Read + Seek>(
    l: &mut Linker<R>,
) -> crate::wasm::bytecode::Body {
    let panel = l.classes.load_builtin(Builtin::Beans(beans::Class::Panel));
    let canvas = l.classes.load_builtin(CANVAS);
    let mut code = vec![
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(canvas)),
    ];
    for class in l.classes.java_types() {
        if l.classes.is_subclass(class, panel)
            && let Some(file) = l.classes.file(class)
            && file.methods.iter().any(|m| {
                m.name == "paint"
                    && m.descriptor == "(Ljava/awt/Graphics;)V"
                    && m.access & (PUBLIC | STATIC) == PUBLIC
            })
        {
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::I32Or,
            ]);
        }
    }
    code.push(W::End);
    crate::wasm::bytecode::Body::new([], code)
}

pub(super) fn repaint<R: Read + Seek>(
    arg: u32,
    timed: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let class = l.classes.load_builtin(COMPONENT);
    if arg != 0 {
        for dim in [arg + 2, arg + 3] {
            c.extend([
                W::LocalGet(dim),
                W::I32Const(0),
                W::I32LeS,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
            ]);
        }
    }
    if timed {
        // Local 1 is the long delay. Reserve i64::MAX for an idle display.
        c.extend([
            W::LocalGet(1),
            W::I64Const(0),
            W::I64GtS,
            W::If(BlockType::Result(ValType::I64)),
        ]);
        now(l, c);
        c.extend([
            W::LocalGet(1),
            W::I64Add,
            W::LocalTee(1),
            W::I64Const(i64::MAX - 1),
            W::I64GtU,
            W::If(BlockType::Result(ValType::I64)),
            W::I64Const(i64::MAX - 1),
            W::Else,
            W::LocalGet(1),
            W::End,
            W::Else,
            W::I64Const(0),
            W::End,
            W::LocalSet(1),
        ]);
        field(class, DIRTY, 0, c);
        c.extend([W::I32Eqz, W::LocalGet(1)]);
        field(class, DUE, 0, c);
        c.extend([W::I64LtS, W::I32Or, W::If(BlockType::Empty)]);
        put(class, 0, DUE, W::LocalGet(1), c);
        c.push(W::End);
    } else {
        put(class, 0, DUE, W::I64Const(0), c);
    }
    if arg != 0 {
        // Coalesce multiple invalidations into a full paint.
        field(class, DIRTY, 0, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        for i in 0..4 {
            put(class, 0, CLIP + i, W::LocalGet(arg + i), c);
        }
        put(class, 0, DIRTY, W::I32Const(2), c);
        c.push(W::Else);
    }
    put(class, 0, DIRTY, W::I32Const(1), c);
    if arg != 0 {
        c.push(W::End);
    }
}

pub(super) struct Paint {
    pub node: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: u32,
    pub graphics: u32,
    pub frame: u32,
    pub deadline: u32,
    pub number: u32,
    pub to_chars: u32,
    pub exchange: u32,
}
impl Paint {
    pub(super) fn emit<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let Self {
            node,
            width,
            height,
            pixels,
            graphics,
            frame,
            deadline,
            number,
            to_chars,
            exchange,
        } = *self;
        let class = l.classes.load_builtin(COMPONENT);
        let ints = l.classes.load("[I")?;
        focus::render(node, width, graphics, number, to_chars, exchange, l, c)?;
        c.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(node),
            W::Call(l.browser_paintable()),
            W::I32Eqz,
            W::BrIf(0),
            literal("surface\t", l),
        ]);
        field(class, ID, node, c);
        c.extend([W::Call(number), W::Call(l.concatenate_strings(2))]);
        display::send(to_chars, exchange, c);
        for (slot, local) in [(WIDTH, width), (HEIGHT, height)] {
            field(class, MEASURED, node, c);
            c.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
            geometry::requested(class, node, slot, l, c);
            c.push(W::Else);
            geometry::value(node, slot, l, c);
            c.extend([
                W::End,
                W::LocalTee(local),
                W::I32Const(0),
                W::I32LeS,
                W::BrIf(0),
                W::LocalGet(local),
                W::I32Const(4096),
                W::I32GtS,
                W::If(BlockType::Empty),
                W::I32Const(4096),
                W::LocalSet(local),
                W::End,
            ]);
        }
        field(class, LAST_FRAME, node, c);
        c.extend([W::I32Const(1), W::I32Add, W::GlobalGet(frame), W::I32Ne]);
        for (slot, local) in [(WIDE, width), (HIGH, height)] {
            field(class, slot, node, c);
            c.extend([W::LocalGet(local), W::I32Ne, W::I32Or]);
        }
        field(class, OLD, node, c);
        c.extend([W::RefIsNull, W::I32Or, W::If(BlockType::Empty)]);
        put(class, node, OLD, NIL, c);
        put(class, node, DUE, W::I64Const(0), c);
        put(class, node, DIRTY, W::I32Const(1), c);
        c.push(W::End);
        put(class, node, LAST_FRAME, W::GlobalGet(frame), c);
        field(class, DIRTY, node, c);
        c.extend([W::I32Eqz, W::BrIf(0)]);
        c.push(W::Block(BlockType::Empty));
        field(class, DUE, node, c);
        now(l, c);
        c.extend([W::I64GtS, W::BrIf(0)]);
        put(class, node, WIDE, W::LocalGet(width), c);
        put(class, node, HIGH, W::LocalGet(height), c);
        field(class, DIRTY, node, c);
        c.extend([W::I32Const(1), W::I32Eq, W::If(BlockType::Empty)]);
        for i in 0..2 {
            put(class, node, CLIP + i, W::I32Const(0), c);
            put(class, node, CLIP + i + 2, W::LocalGet(width + i), c);
        }
        c.push(W::End);
        put(class, node, DIRTY, W::I32Const(0), c);
        // A fresh transparent surface allows a repaint to erase a previous pixel.
        c.extend([
            W::LocalGet(width),
            W::LocalGet(height),
            W::I32Mul,
            W::ArrayNewDefault(ints),
            W::LocalSet(pixels),
        ]);
        let surface = l.builtin_instance(IMAGE);
        super::super::image::canvas_surface(
            l,
            surface,
            graphics,
            width,
            height,
            pixels,
            c,
        );
        c.extend([
            W::Call(virtual_call(
                IMAGE,
                "createGraphics",
                "()Ljava/awt/Graphics2D;",
                l,
            )?),
            W::LocalTee(graphics),
        ]);
        for i in 0..4 {
            field(class, CLIP + i, node, c);
        }
        c.push(W::Call(virtual_call(G, "setClip", "(IIII)V", l)?));
        c.extend([W::LocalGet(node), W::Call(virtual_call(COMPONENT, "getFont", "()Ljava/awt/Font;", l)?)]);
        c.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(graphics),
        ]);
        c.extend([W::LocalGet(node), W::Call(virtual_call(COMPONENT, "getFont", "()Ljava/awt/Font;", l)?)]);
        c.extend([
            W::Call(virtual_call(G, "setFont", "(Ljava/awt/Font;)V", l)?),
            W::End,
            W::LocalGet(node),
            W::Call(virtual_call(COMPONENT, "getForeground", "()Ljava/awt/Color;", l)?),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(graphics),
            W::LocalGet(node),
            W::Call(virtual_call(COMPONENT, "getForeground", "()Ljava/awt/Color;", l)?),
            W::Call(virtual_call(G, "setColor", "(Ljava/awt/Color;)V", l)?),
            W::End,
            // Capture the current clip before paint can request a different one.
            literal("argb\t", l),
        ]);
        field(class, ID, node, c);
        c.push(W::Call(number));
        for slot in [WIDE, HIGH, CLIP, CLIP + 1, CLIP + 2, CLIP + 3] {
            c.push(literal("\t", l));
            field(class, slot, node, c);
            c.push(W::Call(number));
        }
        c.extend([
            W::Call(l.concatenate_strings(14)),
            W::Call(to_chars),
            W::RefCastNonNull(ARRAY_HEAP),
            W::LocalGet(node),
            W::LocalGet(graphics),
            W::Call(virtual_call(
                COMPONENT,
                "paint",
                "(Ljava/awt/Graphics;)V",
                l,
            )?),
            W::LocalGet(graphics),
            W::Call(virtual_call(G, "dispose", "()V", l)?),
        ]);
        c.extend([W::LocalGet(pixels), W::RefCastNonNull(ARRAY_HEAP)]);
        field(class, OLD, node, c);
        c.extend([W::RefCastNullable(ARRAY_HEAP), W::Call(exchange), W::Drop]);
        field(class, OLD, node, c);
        c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        put(class, node, OLD, W::LocalGet(pixels), c);
        c.extend([W::End, W::End]);
        // Also pick up a new request made inside paint itself.
        field(class, DIRTY, node, c);
        c.extend([W::I32Eqz, W::BrIf(0)]);
        field(class, DUE, node, c);
        c.extend([W::LocalGet(deadline), W::I64LtS, W::If(BlockType::Empty)]);
        field(class, DUE, node, c);
        c.extend([W::LocalSet(deadline), W::End, W::End]);
        Ok(())
    }
}

pub(super) fn wheel<R: Read + Seek>(
    node: u32,
    op: u32,
    buffer: u32,
    length: u32,
    listener: u32,
    event: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let component = l.classes.load_builtin(COMPONENT);
    let link = l.classes.load_builtin(LINK);
    let chars = l.classes.load("[C")?;
    let read = |offset: i32, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(buffer),
            cast(chars),
            W::I32Const(offset),
            W::ArrayGetU(chars),
        ]);
        if matches!(offset, 4 | 5 | 8 | 9) {
            c.extend([W::I32Const(16384), W::I32Sub]);
        }
    };
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(op),
        W::I32Const(6),
        W::I32Ne,
        W::BrIf(0),
        W::LocalGet(length),
        W::I32Const(9),
        W::I32LtU,
        W::BrIf(0),
    ]);
    read(2, c);
    c.extend([W::I32Const(507), W::I32Ne, W::BrIf(0)]);
    field(component, WHEEL, node, c);
    c.extend([
        W::LocalTee(listener),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(node),
        W::I32Const(507),
    ]);
    read(3, c);
    c.push(W::Call(static_call(component, Builtin::System, "currentTimeMillis", "()J", l)?));
    c.push(W::I32Const(0));
    read(4, c);
    read(5, c);
    for offset in [10, 11] {
        c.extend([W::LocalGet(length), W::I32Const(12), W::I32GeU, W::If(BlockType::Result(ValType::I32))]);
        read(offset, c);
        c.extend([W::I32Const(16384), W::I32Sub, W::Else, W::I32Const(0), W::End]);
    }
    c.extend([W::I32Const(0), W::I32Const(0), W::I32Const(0)]);
    for offset in 6..=8 {
        read(offset, c);
    }
    // The optional correction carries the fractional turns accumulated by
    // the browser. Combine integer ten-thousandths before converting to f64.
    read(8, c);
    c.extend([
        W::I32Const(10000),
        W::I32Mul,
        W::LocalGet(length),
        W::I32Const(10),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(9, c);
    c.extend([
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Add,
        W::F64ConvertI32S,
        W::F64Const(10000f64.into()),
        W::F64Div,
        W::StructNew(l.builtin_instance(Builtin::Desktop(MouseWheelEvent))),
        W::LocalSet(event),
        W::Loop(BlockType::Empty),
    ]);
    field(link, 0, listener, c);
    field(link, 1, listener, c);
    c.extend([
        W::LocalSet(listener),
        W::LocalGet(event),
        W::Call(virtual_call(
            Builtin::Desktop(MouseWheelListener),
            "mouseWheelMoved",
            "(Ljava/awt/event/MouseWheelEvent;)V",
            l,
        )?),
        W::LocalGet(listener),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
