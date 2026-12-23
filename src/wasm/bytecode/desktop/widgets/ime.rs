//! Browser composition events are separate from editor state updates.
//! Only the latter change committed text, selection and TextListener state.
use super::*;
use crate::wasm::bytecode::{collections, documents::throw, text::Class as T};
use W::*;
const E: BlockType = BlockType::Empty;
const REF: BlockType = BlockType::Result(PAYLOAD);
const I: ValType = ValType::I32;
pub(super) const LISTENERS: u32 = 66;
pub(super) const DISABLED: u32 = 67;
const CONTEXT_SLOT: u32 = 68;
const REQUESTS: u32 = 69;
const IM: Builtin = Builtin::Desktop(InputContext);
const EDITOR: Builtin = Builtin::Desktop(TextComponent);
const EVENT: Builtin = Builtin::Desktop(InputMethodEvent);
const CHARS: Builtin = Builtin::Text(T::CharacterIterator);
const ATTR: Builtin = Builtin::Text(T::AttributedString);
const ITER: &str = "()Ljava/text/AttributedCharacterIterator;";
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Context,
    Requests,
    Event(u32),
    Highlight(u32),
    Consume,
    Describe,
    NewContext,
    InitContext,
    Caret,
    Length,
    Selected,
    Committed,
    Unsupported,
    Null,
}

fn invalid<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal(msg, l),
        c,
    );
    c.push(End);
}

// A width of zero is valid for an empty iterator. Its begin index may be nonzero.
fn length<R: Read + Seek>(it: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        LocalGet(it),
        Call(virtual_call(CHARS, "getEndIndex", "()I", l)?),
        LocalGet(it),
        Call(virtual_call(CHARS, "getBeginIndex", "()I", l)?),
        I32Sub,
    ]);
    Ok(())
}

fn event<R: Read + Seek>(
    n: u32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([LocalGet(1), RefIsNull]);
    invalid("null source", l, c);
    c.extend([LocalGet(2), I32Const(1100), I32Sub, I32Const(1), I32GtU]);
    invalid("id outside of valid range", l, c);
    if n != 4 {
        let text = n - 3;
        let count = n - 2;
        c.extend([
            LocalGet(text),
            RefIsNull,
            I32Eqz,
            LocalGet(2),
            I32Const(1101),
            I32Eq,
            I32And,
        ]);
        invalid("text must be null for CARET_POSITION_CHANGED", l, c);
        c.extend([
            LocalGet(count),
            LocalGet(text),
            RefIsNull,
            If(BlockType::Result(I)),
            I32Const(0),
            Else,
        ]);
        length(text, l, c)?;
        c.extend([End, I32GtU]);
        invalid("committedCharacterCount outside of valid range", l, c);
        put(class, 0, 3, LocalGet(text), c);
        put(class, 0, 4, LocalGet(count), c);
    }
    put(class, 0, 0, LocalGet(1), c);
    put(class, 0, 1, LocalGet(2), c);
    let when = if n == 7 {
        LocalGet(3)
    } else {
        Call(static_call(
            class,
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?)
    };
    put(class, 0, 2, when, c);
    put(class, 0, 5, LocalGet(n - 1), c);
    put(class, 0, 6, LocalGet(n), c);
    Ok(())
}

// The caller leaves the source String on the stack. Snapshot it into
// a fresh attributed iterator so later edits cannot change the result.
fn iterator<R: Read + Seek>(
    class: u32,
    tmp: u32,
    attr: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, new) = collections::constructor(class, ATTR, "(Ljava/lang/String;)V", l)?;
    c.extend([
        LocalSet(tmp),
        StructNewDefault(ty),
        LocalTee(attr),
        LocalGet(tmp),
        Call(new),
        LocalGet(attr),
        Call(virtual_call(ATTR, "getIterator", ITER, l)?),
    ]);
    Ok(())
}
impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Null => c.push(NIL),
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, l, c),
            Self::Consume => put(class, 0, 7, I32Const(1), c),
            Self::Event(n) => event(n, class, l, c)?,
            Self::Highlight(n) => {
                c.extend([LocalGet(2), I32Const(1), I32GtU]);
                invalid("unknown input method highlight state", l, c);
                for i in 1..=n {
                    put(class, 0, i - 1, LocalGet(i), c);
                }
            }
            Self::Describe => return describe(class, l, c),
            Self::InitContext => {}
            Self::NewContext => c.push(StructNewDefault(l.builtin_instance(IM))),
            Self::Context => {
                // Resolve through the current parent chain after reparenting.
                c.extend([LocalGet(0), LocalSet(1), Block(E), Loop(E)]);
                for root in [Builtin::Desktop(Window), APPLET] {
                    c.extend([
                        LocalGet(1),
                        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(root))),
                        BrIf(1),
                    ]);
                }
                field(class, PARENT, 1, c);
                c.extend([
                    LocalTee(1),
                    RefIsNull,
                    If(E),
                    NIL,
                    Return,
                    End,
                    Br(0),
                    End,
                    End,
                ]);
                field(class, CONTEXT_SLOT, 1, c);
                c.extend([RefIsNull, If(E)]);
                put(
                    class,
                    1,
                    CONTEXT_SLOT,
                    StructNewDefault(l.builtin_instance(IM)),
                    c,
                );
                c.push(End);
                field(class, CONTEXT_SLOT, 1, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Requests => {
                field(class, REQUESTS, 0, c);
                c.extend([
                    RefIsNull,
                    If(E),
                    LocalGet(0),
                    cast(class),
                    LocalGet(0),
                    StructNew(l.builtin_instance(Builtin::Desktop(EditorRequests))),
                    store(class, REQUESTS),
                    End,
                ]);
                field(class, REQUESTS, 0, c);
            }
            Self::Caret | Self::Length | Self::Selected | Self::Committed => {
                field(class, 0, 0, c);
                if matches!(self, Self::Caret) {
                    c.push(Call(virtual_call(EDITOR, "getCaretPosition", "()I", l)?));
                    return Ok(vec![]);
                }
                let selected = matches!(self, Self::Selected);
                c.push(Call(virtual_call(
                    EDITOR,
                    if selected {
                        "getSelectedText"
                    } else {
                        "getText"
                    },
                    STRING,
                    l,
                )?));
                if matches!(self, Self::Length) {
                    c.push(Call(virtual_call(Builtin::String, "length", "()I", l)?));
                } else {
                    if selected {
                        c.extend([
                            LocalTee(2),
                            Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                            If(E),
                            NIL,
                            Return,
                            End,
                            LocalGet(2),
                        ]);
                    } else {
                        c.extend([
                            LocalTee(4),
                            Call(virtual_call(Builtin::String, "length", "()I", l)?),
                            LocalGet(2),
                            I32LtU,
                            LocalGet(1),
                            LocalGet(2),
                            I32GtU,
                            I32Or,
                        ]);
                        invalid("invalid committed text range", l, c);
                        c.extend([
                            LocalGet(4),
                            LocalGet(1),
                            LocalGet(2),
                            Call(virtual_call(
                                Builtin::String,
                                "substring",
                                "(II)Ljava/lang/String;",
                                l,
                            )?),
                        ]);
                    }
                    iterator(
                        class,
                        if selected { 2 } else { 4 },
                        if selected { 3 } else { 5 },
                        l,
                        c,
                    )?;
                    return Ok(vec![PAYLOAD; 2]);
                }
            }
        }
        Ok(vec![])
    }
}

fn enabled<R: Read + Seek>(class: u32, node: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    routing::enabled(class, node, LISTENERS, l, c);
    field(class, DISABLED, node, c);
    c.extend([I32Eqz, I32And]);
}
pub(super) fn render<R: Read + Seek>(
    class: u32,
    node: u32,
    number: u32,
    to_chars: u32,
    exchange: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    enabled(class, node, l, c);
    c.extend([If(E), literal("ime\t", l)]);
    field(class, ID, node, c);
    c.extend([Call(number), Call(l.concatenate_strings(2))]);
    display::send(to_chars, exchange, c);
    c.push(End);
}

pub(super) fn receive<R: Read + Seek>(
    class: u32,
    node: u32,
    op: u32,
    buffer: u32,
    len: u32,
    tmp: u32,
    attr: u32,
    value: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    enabled(class, node, l, c);
    c.extend([
        LocalGet(op),
        I32Const(17),
        I32Sub,
        I32Const(1),
        I32LeU,
        I32And,
        If(E),
        LocalGet(node),
        LocalGet(node),
        I32Const(1100),
        Call(static_call(
            class,
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?),
        LocalGet(len),
        I32Const(2),
        I32Eq,
        If(REF),
        NIL,
        Else,
        LocalGet(buffer),
        I32Const(2),
        LocalGet(len),
        I32Const(2),
        I32Sub,
        Call(value),
    ]);
    iterator(class, tmp, attr, l, c)?;
    c.extend([
        End,
        LocalGet(len),
        I32Const(2),
        I32Sub,
        I32Const(0),
        LocalGet(op),
        I32Const(18),
        I32Eq,
        Select,
        NIL,
        NIL,
        I32Const(0),
        StructNew(l.builtin_instance(EVENT)),
        Call(virtual_call(
            COMPONENT,
            "dispatchEvent",
            "(Ljava/awt/AWTEvent;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}

fn describe<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = l.classes.load("[C")?;
    c.extend([
        literal("INPUT_METHOD_TEXT_CHANGED, ", l),
        literal("CARET_POSITION_CHANGED, ", l),
    ]);
    field(class, 1, 0, c);
    c.extend([I32Const(1100), I32Eq, TypedSelect(PAYLOAD)]);
    field(class, 3, 0, c);
    c.extend([LocalTee(1), RefIsNull, If(REF), literal("no text", l), Else]);
    // Read from first() even for slices whose begin index is nonzero.
    length(1, l, c)?;
    c.extend([
        ArrayNewDefault(chars),
        LocalSet(2),
        LocalGet(1),
        Call(virtual_call(CHARS, "first", "()C", l)?),
        LocalSet(4),
        Block(E),
        Loop(E),
        LocalGet(3),
        LocalGet(2),
        cast(chars),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(2),
        cast(chars),
        LocalGet(3),
        LocalGet(4),
        ArraySet(chars),
        LocalGet(3),
        I32Const(1),
        I32Add,
        LocalSet(3),
        LocalGet(1),
        Call(virtual_call(CHARS, "next", "()C", l)?),
        LocalSet(4),
        Br(0),
        End,
        End,
        LocalGet(2),
        cast(chars),
        StructNew(l.runtime_string()),
        LocalSet(2),
        literal("\"", l),
        LocalGet(2),
        I32Const(0),
    ]);
    field(class, 4, 0, c);
    c.extend([
        Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        literal("\" + \"", l),
        LocalGet(2),
    ]);
    field(class, 4, 0, c);
    c.extend([
        Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        literal("\"", l),
        Call(l.concatenate_strings(5)),
        End,
        literal(", ", l),
    ]);
    field(class, 4, 0, c);
    c.extend([
        Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
        literal(" characters committed", l),
    ]);
    for (slot, empty, prefix) in [
        (5, ", no caret", ", caret: "),
        (6, ", no visible position", ", visible position: "),
    ] {
        field(class, slot, 0, c);
        c.extend([
            LocalTee(1),
            RefIsNull,
            If(REF),
            literal(empty, l),
            Else,
            literal(prefix, l),
            LocalGet(1),
            Call(virtual_call(
                Builtin::Desktop(TextHitInfo),
                "toString",
                STRING,
                l,
            )?),
            Call(l.concatenate_strings(2)),
            End,
        ]);
    }
    c.push(Call(l.concatenate_strings(7)));
    Ok(vec![PAYLOAD, PAYLOAD, I, I])
}
