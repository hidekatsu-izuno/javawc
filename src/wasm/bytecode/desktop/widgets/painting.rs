//! AWT component rendering into a caller-supplied Graphics. The display's
//! normal HTML controls stay independent of these explicit paint/print calls.
use super::*;
use W::*;

const G: Builtin = Builtin::Desktop(Graphics);
const G2: Builtin = Builtin::Desktop(Graphics2D);
const DRAW: &str = "(Ljava/awt/Graphics;)V";
pub(super) const SUPPRESS_CHILDREN: u32 = 87;
const E: BlockType = BlockType::Empty;
const CHILD: u32 = 4;
const COPY: u32 = 5;
const BOUNDS: u32 = 6;
const CLIP_SHAPE: u32 = 7;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Update(Class),
    Clear,
    Print,
    All(bool),
    Children(bool, bool),
    Heavy(bool),
}

fn invoke<R: Read + Seek>(
    node: u32,
    gc: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        LocalGet(node),
        LocalGet(gc),
        Call(virtual_call_from(
            l.classes.load_builtin(COMPONENT),
            COMPONENT,
            name,
            DRAW,
            l,
        )?),
    ]);
    Ok(())
}

fn clear<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([LocalGet(1), I32Const(0), I32Const(0)]);
    for axis in [WIDTH, HEIGHT] {
        geometry::value(0, axis, l, c);
    }
    c.push(Call(virtual_call(G, "clearRect", "(IIII)V", l)?));
    Ok(())
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = l.classes.load_builtin(COMPONENT);
        if !matches!(
            self,
            Self::Clear | Self::Print | Self::Update(Component | Canvas)
        ) {
            c.extend([
                LocalGet(0),
                Call(virtual_call(COMPONENT, "isShowing", "()Z", l)?),
                I32Eqz,
                If(E),
                Return,
                End,
            ]);
        }
        match self {
            Self::Clear => clear(l, c)?,
            Self::Update(kind) => {
                if kind == Container {
                    c.extend([
                        LocalGet(0),
                        Call(virtual_call(COMPONENT, "isLightweight", "()Z", l)?),
                        I32Eqz,
                        If(E),
                    ]);
                    clear(l, c)?;
                    c.push(End);
                } else if kind == Canvas {
                    clear(l, c)?;
                }
                invoke(0, 1, "paint", l, c)?;
            }
            Self::Print => invoke(0, 1, "paint", l, c)?,
            Self::All(_) | Self::Children(..) | Self::Heavy(_) => {
                if let Self::Children(print, false) = self {
                    field(class, SUPPRESS_CHILDREN, 0, c);
                    if print {
                        // Call the container's own paint override, suppressing
                        // super.paint's child pass until print runs below.
                        c.push(LocalSet(8));
                        put(class, 0, SUPPRESS_CHILDREN, I32Const(1), c);
                        c.push(Block(E));
                        exceptions::open_catch(c);
                        invoke(0, 1, "paint", l, c)?;
                        c.push(Br(2));
                        exceptions::close_catch(c);
                        put(class, 0, SUPPRESS_CHILDREN, LocalGet(8), c);
                        c.extend([Throw(exceptions::TAG), End]);
                        put(class, 0, SUPPRESS_CHILDREN, LocalGet(8), c);
                    } else {
                        c.extend([If(E), Return, End]);
                    }
                }
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(G, "getClip", "()Ljava/awt/Shape;", l)?),
                    LocalSet(CLIP_SHAPE),
                ]);
                if matches!(self, Self::All(_)) {
                    c.extend([LocalGet(0), LocalSet(CHILD), Block(E)]);
                    self.one(None, l, c)?;
                    c.push(End);
                } else {
                    let array = hierarchy::snapshot(2, l, c)?;
                    let passes: &[Option<bool>] = match self {
                        Self::Children(_, true) => &[Some(true), Some(false)],
                        Self::Heavy(_) => &[None],
                        _ => &[Some(true)],
                    };
                    // Index zero is frontmost. Paint lightweights first and
                    // keep the same child snapshot for both passes.
                    for &light in passes {
                        c.extend([
                            LocalGet(2),
                            cast(array),
                            ArrayLen,
                            LocalSet(3),
                            Loop(E),
                            LocalGet(2),
                            cast(array),
                            LocalGet(3),
                            I32Const(1),
                            I32Sub,
                            LocalTee(3),
                            ArrayGet(array),
                            LocalSet(CHILD),
                            Block(E),
                        ]);
                        self.one(light, l, c)?;
                        c.extend([End, LocalGet(3), BrIf(0), End]);
                    }
                    c.push(End);
                }
                return Ok(vec![
                    PAYLOAD,
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                ]);
            }
        }
        Ok(vec![])
    }

    fn one<R: Read + Seek>(
        self,
        light: Option<bool>,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let rect = l.classes.load_builtin(rectangle::OWNER);
        for check in ["isDisplayable", "isVisible"] {
            c.extend([
                LocalGet(CHILD),
                Call(virtual_call(COMPONENT, check, "()Z", l)?),
                I32Eqz,
                BrIf(0),
            ]);
        }
        let weight = virtual_call(COMPONENT, "isLightweight", "()Z", l)?;
        if let Some(light) = light {
            c.extend([
                LocalGet(CHILD),
                Call(weight),
                I32Const(i32::from(light)),
                I32Ne,
                BrIf(0),
            ]);
        }
        if matches!(self, Self::All(_)) {
            c.extend([I32Const(0), I32Const(0)]);
            for axis in [WIDTH, HEIGHT] {
                geometry::value(0, axis, l, c);
            }
            c.push(StructNew(l.builtin_instance(rectangle::OWNER)));
        } else {
            c.extend([
                LocalGet(CHILD),
                Call(virtual_call(
                    COMPONENT,
                    "getBounds",
                    "()Ljava/awt/Rectangle;",
                    l,
                )?),
            ]);
        }
        c.extend([
            LocalSet(BOUNDS),
            LocalGet(CLIP_SHAPE),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(CLIP_SHAPE),
            LocalGet(BOUNDS),
            Call(virtual_call(
                Builtin::Desktop(Shape),
                "intersects",
                "(Ljava/awt/geom/Rectangle2D;)Z",
                l,
            )?),
            I32Eqz,
            BrIf(1),
            End,
            LocalGet(1),
        ]);
        for i in 0..4 {
            field(rect, i, BOUNDS, c);
        }
        c.extend([
            Call(virtual_call(G, "create", "(IIII)Ljava/awt/Graphics;", l)?),
            LocalSet(COPY),
            Block(E),
        ]);
        exceptions::open_catch(c);
        for (get, set, ty) in [
            ("getFont", "setFont", "Font"),
            ("getForeground", "setColor", "Color"),
            ("getBackground", "setBackground", "Color"),
        ] {
            let background = get == "getBackground";
            if background {
                c.extend([
                    LocalGet(COPY),
                    RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(G2))),
                    If(E),
                ]);
            }
            c.extend([
                LocalGet(COPY),
                LocalGet(CHILD),
                Call(virtual_call(
                    COMPONENT,
                    get,
                    &format!("()Ljava/awt/{ty};"),
                    l,
                )?),
                Call(virtual_call(
                    if background { G2 } else { G },
                    set,
                    &format!("(Ljava/awt/{ty};)V"),
                    l,
                )?),
            ]);
            if background {
                c.push(End);
            }
        }
        let print = matches!(
            self,
            Self::All(true) | Self::Children(true, _) | Self::Heavy(true)
        );
        let callback = if print { "print" } else { "paint" };
        let all = if print { "printAll" } else { "paintAll" };
        let heavy = if print {
            "printHeavyweightComponents"
        } else {
            "paintHeavyweightComponents"
        };
        match self {
            Self::All(_) => {
                c.extend([
                    LocalGet(CHILD),
                    Call(virtual_call(COMPONENT, "validate", "()V", l)?),
                ]);
                invoke(CHILD, COPY, callback, l, c)?;
                invoke(CHILD, COPY, heavy, l, c)?;
            }
            Self::Heavy(_) => {
                c.extend([LocalGet(CHILD), Call(weight), If(E)]);
                invoke(CHILD, COPY, heavy, l, c)?;
                c.push(Else);
                invoke(CHILD, COPY, all, l, c)?;
                c.push(End);
            }
            Self::Children(_, full) => {
                invoke(CHILD, COPY, if full { all } else { callback }, l, c)?
            }
            _ => unreachable!(),
        }
        let dispose = virtual_call(G, "dispose", "()V", l)?;
        c.push(Br(2));
        exceptions::close_catch(c);
        c.extend([
            LocalGet(COPY),
            Call(dispose),
            Throw(exceptions::TAG),
            End,
            LocalGet(COPY),
            Call(dispose),
        ]);
        Ok(())
    }
}
