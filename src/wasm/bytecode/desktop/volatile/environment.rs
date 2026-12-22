//! Software graphics devices and the font collection of this environment.
use super::*;
use crate::wasm::bytecode::{collections, documents::field};
const FONT: Builtin = Builtin::Desktop(Font);
const FAMILIES: &[&str] = &[
    "DejaVu Sans",
    "DejaVu Sans Mono",
    "DejaVu Serif",
    "Dialog",
    "DialogInput",
    "Monospaced",
    "SansSerif",
    "Serif",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Graphics,
    Best,
    Fonts(bool, bool),
    Register,
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let env = l
        .classes
        .load_builtin(Builtin::Desktop(HeadlessEnvironment));
    match op {
        Op::Init => {}
        Op::Graphics => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call(BI, "createGraphics", CREATE, l)?),
            ]);
        }
        Op::Best => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                LocalGet(0),
                Call(virtual_call(
                    Builtin::Desktop(GraphicsDevice),
                    "getConfigurations",
                    DEVICES,
                    l,
                )?),
                Call(virtual_call(
                    Builtin::Desktop(GraphicsConfigTemplate),
                    "getBestConfiguration",
                    "([Ljava/awt/GraphicsConfiguration;)Ljava/awt/GraphicsConfiguration;",
                    l,
                )?),
            ]);
        }
        Op::Register => {
            nonnull(1, l, c);
            let font = l.classes.load_builtin(FONT);
            field(font, 7, 1, c);
            c.extend([
                I32Eqz,
                LocalGet(0),
                RefTestNonNull(HeapType::Concrete(env)),
                I32Eqz,
                I32Or,
                If(EMPTY),
                I32Const(0),
                Return,
                End,
            ]);
            let family = virtual_call(FONT, "getFamily", STRING, l)?;
            let equal = virtual_call(
                Builtin::String,
                "equalsIgnoreCase",
                "(Ljava/lang/String;)Z",
                l,
            )?;
            c.extend([LocalGet(1), Call(family), LocalSet(5)]);
            for name in FAMILIES {
                c.extend([
                    LocalGet(5),
                    literal(name, l),
                    Call(equal),
                    If(EMPTY),
                    I32Const(0),
                    Return,
                    End,
                ]);
            }
            let array = l.classes.load("[Ljava/awt/Font;")?;
            field(env, 0, 0, c);
            c.extend([
                LocalTee(2),
                RefIsNull,
                I32Eqz,
                If(EMPTY),
                LocalGet(2),
                cast(array),
                ArrayLen,
                LocalSet(3),
                Block(EMPTY),
                Loop(EMPTY),
                LocalGet(6),
                LocalGet(3),
                I32GeU,
                BrIf(1),
                LocalGet(2),
                cast(array),
                LocalGet(6),
                ArrayGet(array),
                Call(family),
                LocalGet(5),
                Call(equal),
                If(EMPTY),
                LocalGet(2),
                cast(array),
                LocalGet(6),
                LocalGet(1),
                F32Const(1f32.into()),
                Call(virtual_call(FONT, "deriveFont", "(F)Ljava/awt/Font;", l)?),
                ArraySet(array),
                I32Const(1),
                Return,
                End,
                LocalGet(6),
                I32Const(1),
                I32Add,
                LocalSet(6),
                Br(0),
                End,
                End,
                End,
                LocalGet(3),
                I32Const(1),
                I32Add,
                ArrayNewDefault(array),
                LocalSet(4),
                LocalGet(3),
                If(EMPTY),
                LocalGet(4),
                cast(array),
                I32Const(0),
                LocalGet(2),
                cast(array),
                I32Const(0),
                LocalGet(3),
                ArrayCopy {
                    array_type_index_dst: array,
                    array_type_index_src: array,
                },
                End,
                LocalGet(4),
                cast(array),
                LocalGet(3),
                LocalGet(1),
                F32Const(1f32.into()),
                Call(virtual_call(FONT, "deriveFont", "(F)Ljava/awt/Font;", l)?),
                ArraySet(array),
                LocalGet(0),
                cast(env),
                LocalGet(4),
                set(env, 0),
                I32Const(1),
            ]);
            return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, ValType::I32]);
        }
        Op::Fonts(names, locale) => {
            let start = if locale { 2 } else { 1 };
            let [extra, count, out, tmp, i] = [0, 1, 2, 3, 4].map(|x| start + x);
            let fonts = l.classes.load("[Ljava/awt/Font;")?;
            let arr = if names {
                l.classes.load("[Ljava/lang/String;")?
            } else {
                fonts
            };
            let base = FAMILIES.len() as i32;
            field(env, 0, 0, c);
            c.extend([
                LocalTee(extra),
                RefIsNull,
                I32Eqz,
                If(EMPTY),
                LocalGet(extra),
                cast(fonts),
                ArrayLen,
                LocalSet(count),
                End,
                I32Const(base),
                LocalGet(count),
                I32Add,
                ArrayNewDefault(arr),
                LocalSet(out),
            ]);
            for (idx, name) in FAMILIES.iter().enumerate() {
                c.extend([LocalGet(out), cast(arr), I32Const(idx as i32)]);
                if names {
                    c.push(literal(name, l));
                } else {
                    let (ty, init) =
                        collections::constructor(class, FONT, "(Ljava/lang/String;II)V", l)?;
                    c.extend([
                        StructNewDefault(ty),
                        LocalTee(tmp),
                        literal(name, l),
                        I32Const(0),
                        I32Const(1),
                        Call(init),
                        LocalGet(tmp),
                    ]);
                }
                c.push(ArraySet(arr));
            }
            c.extend([
                Block(EMPTY),
                Loop(EMPTY),
                LocalGet(i),
                LocalGet(count),
                I32GeU,
                BrIf(1),
                LocalGet(out),
                cast(arr),
                LocalGet(i),
                I32Const(base),
                I32Add,
                LocalGet(extra),
                cast(fonts),
                LocalGet(i),
                ArrayGet(fonts),
            ]);
            if names {
                c.push(Call(virtual_call(FONT, "getFamily", STRING, l)?));
            }
            c.extend([
                ArraySet(arr),
                LocalGet(i),
                I32Const(1),
                I32Add,
                LocalSet(i),
                Br(0),
                End,
                End,
                LocalGet(out),
            ]);
            return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, ValType::I32]);
        }
    }
    Ok(vec![])
}
