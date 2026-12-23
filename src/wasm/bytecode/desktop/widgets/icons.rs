//! Keep the Java image list separate from the title bar's small ARGB surface.
use super::*;
use crate::wasm::bytecode::{arrays::ARRAY_HEAP, collections};
use W::*;

const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const WIN: Builtin = Builtin::Desktop(Window);
const E: BlockType = BlockType::Empty;
const IMAGES: u32 = window::PLATFORM + 1;
pub(super) const PIXELS: u32 = IMAGES + 1;
const SIZE: i32 = 16;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    First,
    Snapshot,
    Single,
    Replace,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::First) {
            field(class, IMAGES, 0, c);
            c.extend([
                LocalTee(1),
                RefIsNull,
                If(E),
                NIL,
                Return,
                End,
                LocalGet(1),
                Call(virtual_call(LIST, "isEmpty", "()Z", l)?),
                If(E),
                NIL,
                Return,
                End,
                LocalGet(1),
                I32Const(0),
                Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        let (list, init) = collections::constructor(class, LIST, "()V", l)?;
        if matches!(self, Self::Snapshot) {
            field(class, IMAGES, 0, c);
            c.push(LocalSet(1));
        }
        c.extend([StructNewDefault(list), LocalTee(2), Call(init)]);
        c.extend([
            LocalGet(1),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(2),
            LocalGet(1),
        ]);
        let add = if matches!(self, Self::Single) {
            virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?
        } else {
            virtual_call(LIST, "addAll", "(Ljava/util/Collection;)Z", l)?
        };
        c.extend([Call(add), Drop, End]);
        match self {
            Self::Snapshot => {
                c.push(LocalGet(2));
                Ok(vec![PAYLOAD; 2])
            }
            Self::Single => {
                c.extend([
                    LocalGet(0),
                    LocalGet(2),
                    Call(virtual_call(
                        WIN,
                        "setIconImages",
                        "(Ljava/util/List;)V",
                        l,
                    )?),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Replace => {
                put(class, 0, IMAGES, LocalGet(2), c);
                let mut locals = vec![PAYLOAD];
                if l.browser.is_some() {
                    rasterize(class, l, c)?;
                    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]);
                    locals.extend([ValType::I32; 6]);
                }
                // Even a repeated assignment fires a change with two null values.
                c.extend([
                    LocalGet(0),
                    literal("iconImage", l),
                    NIL,
                    NIL,
                    Call(virtual_call_from(
                        class,
                        COMPONENT,
                        "firePropertyChange",
                        "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
                        l,
                    )?),
                ]);
                Ok(locals)
            }
            Self::First => unreachable!(),
        }
    }
}

fn rasterize<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (candidate, best, pixels, graphics) = (3, 4, 5, 6);
    let (index, width, height, score, lowest, side) = (7, 8, 9, 10, 11, 12);
    let image = Builtin::Desktop(Image);
    let image_ty = l.classes.load_builtin(image);
    put(class, 0, PIXELS, NIL, c);
    c.extend([
        I32Const(i32::MAX),
        LocalSet(lowest),
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(2),
        Call(virtual_call(LIST, "size", "()I", l)?),
        I32GeU,
        BrIf(1),
        LocalGet(2),
        LocalGet(index),
        Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        LocalSet(candidate),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        LocalGet(candidate),
        RefTestNonNull(HeapType::Concrete(image_ty)),
        I32Eqz,
        BrIf(0),
    ]);
    if l.classes.target_release() >= 9 {
        let multi = Builtin::Desktop(MultiResolutionImage);
        let ty = l.classes.load_builtin(multi);
        c.push(LocalGet(candidate));
        l.type_test(ty, c);
        c.extend([
            If(E),
            LocalGet(candidate),
            F64Const((SIZE as f64).into()),
            F64Const((SIZE as f64).into()),
            Call(virtual_call(
                multi,
                "getResolutionVariant",
                "(DD)Ljava/awt/Image;",
                l,
            )?),
            LocalSet(candidate),
            End,
            LocalGet(candidate),
            RefIsNull,
            BrIf(0),
        ]);
    }
    // Sum the distances from the desired dimensions, keeping the first tie.
    c.extend([I32Const(0), LocalSet(score)]);
    for (local, method) in [(width, "getWidth"), (height, "getHeight")] {
        c.extend([
            LocalGet(candidate),
            NIL,
            Call(virtual_call(
                image,
                method,
                "(Ljava/awt/image/ImageObserver;)I",
                l,
            )?),
            LocalTee(local),
            I32Const(0),
            I32LeS,
            BrIf(0),
            LocalGet(score),
            LocalGet(local),
            I32Const(SIZE),
            I32Sub,
            I32Const(SIZE),
            LocalGet(local),
            I32Sub,
            LocalGet(local),
            I32Const(SIZE),
            I32GeS,
            Select,
            I32Add,
            LocalSet(score),
        ]);
    }
    c.extend([
        LocalGet(score),
        LocalGet(lowest),
        I32LtU,
        If(E),
        LocalGet(candidate),
        LocalSet(best),
        LocalGet(score),
        LocalSet(lowest),
        End,
        LocalGet(lowest),
        BrIf(0),
        End,
        End,
        LocalGet(best),
        RefIsNull,
        I32Eqz,
        If(E),
        I32Const(SIZE),
        LocalSet(side),
        I32Const(SIZE * SIZE),
        ArrayNewDefault(l.classes.load("[I")?),
        LocalSet(pixels),
    ]);
    let buffered = Builtin::Desktop(BufferedImage);
    let surface = l.builtin_instance(buffered);
    super::super::image::canvas_surface(l, surface, graphics, side, side, pixels, c);
    let g = Builtin::Desktop(Graphics);
    c.extend([
        Call(virtual_call(
            buffered,
            "createGraphics",
            "()Ljava/awt/Graphics2D;",
            l,
        )?),
        LocalTee(graphics),
        LocalGet(best),
        I32Const(0),
        I32Const(0),
        LocalGet(side),
        LocalGet(side),
        NIL,
        Call(virtual_call(
            g,
            "drawImage",
            "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z",
            l,
        )?),
        If(E),
    ]);
    put(class, 0, PIXELS, LocalGet(pixels), c);
    c.extend([
        End,
        LocalGet(graphics),
        Call(virtual_call(g, "dispose", "()V", l)?),
        End,
    ]);
    Ok(())
}

// A window without its own icon inherits the nearest owner's display image.
// The public getters still expose only the window's own list.
pub(super) fn render<R: Read + Seek>(
    node: u32,
    tmp: u32,
    number: u32,
    to_chars: u32,
    exchange: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let win = l.classes.load_builtin(WIN);
    c.extend([LocalGet(node), LocalSet(tmp), Block(E), Loop(E)]);
    field(win, PIXELS, tmp, c);
    c.extend([RefIsNull, I32Eqz, If(E), literal("icon\t", l)]);
    field(win, ID, node, c);
    c.extend([
        Call(number),
        Call(l.concatenate_strings(2)),
        Call(to_chars),
        RefCastNonNull(ARRAY_HEAP),
    ]);
    field(win, PIXELS, tmp, c);
    c.extend([
        RefCastNonNull(ARRAY_HEAP),
        RefNull(ARRAY_HEAP),
        Call(exchange),
        Drop,
        Br(2),
        End,
    ]);
    field(win, window::OWNER, tmp, c);
    c.extend([LocalTee(tmp), RefIsNull, I32Eqz, BrIf(0), End, End]);
}
