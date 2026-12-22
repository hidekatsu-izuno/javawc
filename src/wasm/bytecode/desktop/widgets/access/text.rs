//! AccessibleText exposes UTF-16 positions and uses Java BreakIterator for
//! word and sentence navigation, including locale-dependent boundaries.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, text::Class as TextClass};

const EDITOR: Builtin = Builtin::Desktop(TextComponent);
const BI: Builtin = Builtin::Text(TextClass::BreakIterator);
const I: ValType = ValType::I32;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum ReadText {
    Context,
    Count,
    Position(&'static str),
    Selected,
    Segment(i32),
    NoIndex,
}

impl ReadText {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Context => c.push(LocalGet(0)),
            Self::NoIndex => c.push(I32Const(-1)),
            Self::Position(name) => {
                field(class, OWNER, 0, c);
                c.push(Call(virtual_call(EDITOR, name, "()I", l)?));
            }
            Self::Selected => {
                field(class, OWNER, 0, c);
                c.extend([
                    Call(virtual_call(EDITOR, "getSelectedText", STRING, l)?),
                    LocalTee(1),
                    Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                    If(BlockType::Result(PAYLOAD)),
                    NIL,
                    Else,
                    LocalGet(1),
                    End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Count | Self::Segment(_) => {
                field(class, OWNER, 0, c);
                c.push(Call(virtual_call(EDITOR, "getText", STRING, l)?));
                let len = virtual_call(Builtin::String, "length", "()I", l)?;
                if let Self::Segment(direction) = self {
                    c.extend([LocalTee(TEXT_VALUE), Call(len), LocalSet(LENGTH)]);
                    segment(class, direction, l, c)?;
                    return Ok(vec![PAYLOAD, I, PAYLOAD, I, I, I]);
                }
                c.push(Call(len));
            }
        }
        Ok(vec![])
    }
}
const PART: u32 = 1;
const INDEX: u32 = 2;
const TEXT_VALUE: u32 = 3;
const LENGTH: u32 = 4;
const ITER: u32 = 5;
const START: u32 = 6;
const END: u32 = 7;
const POS: u32 = 8;
fn absent(c: &mut Vec<W<'static>>) {
    c.extend([If(E), NIL, Return, End]);
}
fn segment<R: Read + Seek>(
    class: u32,
    direction: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    c.extend([LocalGet(INDEX), LocalGet(LENGTH), I32GeU]);
    absent(c);
    c.extend([
        LocalGet(PART),
        I32Const(1),
        I32Eq,
        If(E),
        LocalGet(INDEX),
        I32Const(direction),
        I32Add,
        LocalTee(START),
        LocalGet(LENGTH),
        I32GeU,
    ]);
    absent(c);
    c.extend([
        LocalGet(TEXT_VALUE),
        LocalGet(START),
        LocalGet(START),
        I32Const(1),
        I32Add,
        Call(slice),
        Return,
        End,
        LocalGet(PART),
        I32Const(2),
        I32Sub,
        I32Const(1),
        I32GtU,
    ]);
    absent(c);
    c.extend([
        LocalGet(PART),
        I32Const(2),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
    ]);
    for method in ["getWordInstance", "getSentenceInstance"] {
        if method == "getSentenceInstance" {
            c.push(Else);
        }
        c.push(Call(static_call(
            class,
            BI,
            method,
            "()Ljava/text/BreakIterator;",
            l,
        )?));
    }
    c.extend([
        End,
        LocalTee(ITER),
        LocalGet(TEXT_VALUE),
        Call(virtual_call(BI, "setText", "(Ljava/lang/String;)V", l)?),
    ]);
    let following = virtual_call(BI, "following", "(I)I", l)?;
    let previous = virtual_call(BI, "previous", "()I", l)?;
    c.extend([
        LocalGet(ITER),
        LocalGet(INDEX),
        Call(following),
        LocalSet(END),
        LocalGet(ITER),
        Call(previous),
        LocalSet(START),
    ]);
    if direction != 0 {
        let forward = direction > 0;
        let (near, far) = if forward { (START, END) } else { (END, START) };
        // Move one segment at a time. For words the adjacent segment
        // qualifies only if at least one of its characters is a letter.
        if forward {
            c.extend([
                LocalGet(ITER),
                Call(virtual_call(BI, "next", "()I", l)?),
                Drop,
            ]);
        }
        let step = if forward {
            virtual_call(BI, "next", "()I", l)?
        } else {
            previous
        };
        c.extend([
            Block(E),
            Loop(E),
            LocalGet(far),
            LocalSet(near),
            LocalGet(ITER),
            Call(step),
            LocalTee(far),
            LocalGet(LENGTH),
            I32GeU,
        ]);
        absent(c);
        c.extend([
            LocalGet(PART),
            I32Const(3),
            I32Eq,
            BrIf(1),
            LocalGet(START),
            LocalSet(POS),
            Loop(E),
            LocalGet(TEXT_VALUE),
            LocalGet(POS),
            Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?),
            Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Char),
                "isLetter",
                "(C)Z",
                l,
            )?),
            BrIf(2),
            LocalGet(POS),
            I32Const(1),
            I32Add,
            LocalTee(POS),
            LocalGet(END),
            I32LtU,
            BrIf(0),
            End,
            Br(0),
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(TEXT_VALUE),
        LocalGet(START),
        LocalGet(END),
        Call(slice),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::desktop::widgets) fn changed<R: Read + Seek>(
    class: u32,
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, CONTEXT, node, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, CONTEXT, node, c);
    c.extend([
        literal("AccessibleText", l),
        NIL,
        LocalGet(node),
        Call(virtual_call(EDITOR, "getCaretPosition", "()I", l)?),
        Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Accessibility(A::AccessibleContext),
            "firePropertyChange",
            "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}
