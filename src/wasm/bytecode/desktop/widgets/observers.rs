//! Toolkit-wide event listeners. Edits replace the registration array and
//! the affected listener's counts, leaving an in-flight dispatch undisturbed.
use super::*;
use W::*;
const E: BlockType = BlockType::Empty;
const I: ValType = ValType::I32;
const J: ValType = ValType::I64;
const TOOLKIT: Builtin = Builtin::Desktop(Toolkit);
const LISTENER: Builtin = Builtin::Desktop(AWTEventListener);
const PROXY: Builtin = Builtin::Desktop(AWTEventListenerProxy);
const ARRAY: &str = "[Ljava/awt/event/AWTEventListener;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Forward,
    Edit(bool),
    List(bool),
}

pub(super) fn mask<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.builtin_global("java/awt/Toolkit/enabledOnToolkitMask", Value::Long)
}

fn delegate<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        LocalGet(local),
        Call(virtual_call(
            PROXY,
            "getListener",
            "()Ljava/util/EventListener;",
            l,
        )?),
    ]);
    Ok(())
}

fn increment(index: u32, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(index), I32Const(1), I32Add, LocalSet(index)]);
}

fn load_array(class: u32, array: u32, local: u32, c: &mut Vec<W<'static>>) {
    field(class, 0, 0, c);
    c.extend([
        LocalTee(local),
        RefIsNull,
        If(E),
        I32Const(0),
        ArrayNewDefault(array),
        LocalSet(local),
        End,
    ]);
}

fn next(array: u32, src: u32, i: u32, entry: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(i),
        LocalGet(src),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(src),
        cast(array),
        LocalGet(i),
        ArrayGet(array),
        LocalSet(entry),
    ]);
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                put(class, 0, 0, LocalGet(2), c);
                put(class, 0, 1, LocalGet(1), c);
            }
            Self::Forward => {
                delegate(0, l, c)?;
                c.extend([LocalTee(2), RefIsNull, If(E)]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::NullPointerException),
                ));
                c.extend([
                    End,
                    LocalGet(2),
                    LocalGet(1),
                    Call(virtual_call(
                        LISTENER,
                        "eventDispatched",
                        routing::EVENT,
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Edit(add) => return edit(class, add, l, c),
            Self::List(filtered) => {
                let array = l.classes.load(ARRAY)?;
                let proxy = l.classes.load_builtin(PROXY);
                let (src, i, entry, out, count) = (2, 3, 4, 5, 6);
                load_array(class, array, src, c);
                // Return detached proxies, never the registry's private counts.
                for copy in [false, true] {
                    next(array, src, i, entry, c);
                    field(proxy, 1, entry, c);
                    c.extend([LocalGet(1), I64And, LocalGet(1), I64Eq, If(E)]);
                    if copy {
                        c.extend([LocalGet(out), cast(array), LocalGet(count)]);
                        field(proxy, 0, entry, c);
                        field(proxy, 1, entry, c);
                        c.extend([NIL, StructNew(proxy), ArraySet(array)]);
                    }
                    increment(count, c);
                    c.push(End);
                    increment(i, c);
                    c.extend([Br(0), End, End]);
                    if !copy {
                        c.extend([
                            LocalGet(count),
                            ArrayNewDefault(array),
                            LocalSet(out),
                            I32Const(0),
                            LocalSet(i),
                            I32Const(0),
                            LocalSet(count),
                        ]);
                    }
                }
                c.push(LocalGet(out));
                let mut locals = vec![PAYLOAD, I, PAYLOAD, PAYLOAD, I];
                if !filtered {
                    locals.insert(0, J);
                }
                return Ok(locals);
            }
        }
        Ok(vec![])
    }
}

fn edit<R: Read + Seek>(
    class: u32,
    add: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load(ARRAY)?;
    let counts = l.classes.load("[I")?;
    let proxy = l.classes.load_builtin(PROXY);
    let (src, i, entry, out, freq, all, bit, len) = (3, 4, 5, 6, 7, 8, 9, 10);
    c.extend([
        LocalGet(1),
        RefTestNonNull(HeapType::Concrete(proxy)),
        If(E),
    ]);
    delegate(1, l, c)?;
    c.extend([LocalSet(1), End, LocalGet(1), RefIsNull, If(E), Return, End]);
    load_array(class, array, src, c);
    c.extend([LocalGet(src), cast(array), ArrayLen, LocalSet(len)]);
    next(array, src, i, entry, c);
    field(proxy, 0, entry, c);
    c.extend([LocalGet(1), RefEq, BrIf(1)]);
    increment(i, c);
    c.extend([Br(0), End, End]);
    let copy = ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    if add {
        c.extend([
            I32Const(64),
            ArrayNewDefault(counts),
            LocalSet(freq),
            LocalGet(len),
            LocalGet(i),
            LocalGet(len),
            I32Eq,
            I32Add,
            ArrayNewDefault(array),
            LocalSet(out),
            LocalGet(out),
            cast(array),
            I32Const(0),
            LocalGet(src),
            cast(array),
            I32Const(0),
            LocalGet(len),
            copy,
            LocalGet(i),
            LocalGet(len),
            I32LtU,
            If(E),
            LocalGet(freq),
            cast(counts),
            I32Const(0),
        ]);
        field(proxy, 2, entry, c);
        c.extend([
            cast(counts),
            I32Const(0),
            I32Const(64),
            ArrayCopy {
                array_type_index_dst: counts,
                array_type_index_src: counts,
            },
        ]);
        field(proxy, 1, entry, c);
        c.extend([
            LocalSet(all),
            End,
            Loop(E),
            LocalGet(2),
            I64Const(1),
            LocalGet(bit),
            I64ExtendI32U,
            I64Shl,
            I64And,
            I64Eqz,
            I32Eqz,
            If(E),
            LocalGet(freq),
            cast(counts),
            LocalGet(bit),
            LocalGet(freq),
            cast(counts),
            LocalGet(bit),
            ArrayGet(counts),
            I32Const(1),
            I32Add,
            ArraySet(counts),
            End,
        ]);
        increment(bit, c);
        c.extend([
            LocalGet(bit),
            I32Const(64),
            I32LtU,
            BrIf(0),
            End,
            LocalGet(out),
            cast(array),
            LocalGet(i),
            LocalGet(1),
            LocalGet(all),
            LocalGet(2),
            I64Or,
            LocalGet(freq),
            StructNew(proxy),
            ArraySet(array),
        ]);
    } else {
        c.extend([
            LocalGet(i),
            LocalGet(len),
            I32Eq,
            If(E),
            Return,
            End,
            LocalGet(len),
            I32Const(1),
            I32Sub,
            ArrayNewDefault(array),
            LocalSet(out),
            LocalGet(out),
            cast(array),
            I32Const(0),
            LocalGet(src),
            cast(array),
            I32Const(0),
            LocalGet(i),
            copy.clone(),
            LocalGet(out),
            cast(array),
            LocalGet(i),
            LocalGet(src),
            cast(array),
            LocalGet(i),
            I32Const(1),
            I32Add,
            LocalGet(len),
            LocalGet(i),
            I32Sub,
            I32Const(1),
            I32Sub,
            copy,
        ]);
    }
    put(class, 0, 0, LocalGet(out), c);
    // Only the default toolkit controls subscriptions on the display.
    c.extend([
        LocalGet(0),
        GlobalGet(l.object_constant(TOOLKIT, "toolkit").index),
        RefEq,
        If(E),
        I32Const(0),
        LocalSet(i),
        I64Const(0),
        LocalSet(all),
    ]);
    next(array, out, i, entry, c);
    field(proxy, 1, entry, c);
    c.extend([LocalGet(all), I64Or, LocalSet(all)]);
    increment(i, c);
    c.extend([Br(0), End, End, LocalGet(all), GlobalSet(mask(l))]);
    if let Some(d) = l.browser {
        c.extend([
            LocalGet(all),
            I64Const(4 | 8 | 524288),
            I64And,
            I64Eqz,
            I32Eqz,
            If(E),
            I32Const(1),
            GlobalSet(d.track_focus),
            End,
        ]);
    }
    c.push(End);
    let mut locals = vec![PAYLOAD, I, PAYLOAD, PAYLOAD, PAYLOAD, J, I, I];
    if !add {
        locals.insert(0, J);
    }
    Ok(locals)
}

pub(super) fn notify<R: Read + Seek>(
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load(ARRAY)?;
    let counts = l.classes.load("[I")?;
    let proxy = l.classes.load_builtin(PROXY);
    let toolkit = l.classes.load_builtin(TOOLKIT);
    let event = l.classes.load_builtin(Builtin::Desktop(AWTEvent));
    let (src, i, entry, bit, n) = (base, base + 1, base + 2, base + 3, base + 4);
    c.extend([Block(E), GlobalGet(mask(l)), I64Eqz, BrIf(0), Block(E)]);
    field(event, 1, 1, c);
    c.push(LocalSet(i));
    for (id, index) in routing::event_bits() {
        c.extend([
            LocalGet(i),
            I32Const(id),
            I32Eq,
            If(E),
            I32Const(index),
            LocalSet(bit),
            Br(1),
            End,
        ]);
    }
    c.extend([
        Br(1),
        End,
        GlobalGet(l.object_constant(TOOLKIT, "toolkit").index),
        LocalSet(src),
    ]);
    field(toolkit, 0, src, c);
    c.extend([LocalSet(src), I32Const(0), LocalSet(i)]);
    next(array, src, i, entry, c);
    field(proxy, 2, entry, c);
    c.extend([cast(counts), LocalGet(bit), ArrayGet(counts), LocalSet(n)]);
    // The broad window mask takes precedence over focus and state masks.
    c.extend([LocalGet(bit), I32Const(18), I32GeU, If(E)]);
    field(proxy, 2, entry, c);
    c.extend([
        cast(counts),
        I32Const(6),
        ArrayGet(counts),
        LocalTee(n),
        I32Eqz,
        If(E),
    ]);
    field(proxy, 2, entry, c);
    c.extend([
        cast(counts),
        LocalGet(bit),
        ArrayGet(counts),
        LocalSet(n),
        End,
        End,
        Block(E),
        Loop(E),
        LocalGet(n),
        I32Eqz,
        BrIf(1),
    ]);
    field(proxy, 0, entry, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            LISTENER,
            "eventDispatched",
            routing::EVENT,
            l,
        )?),
        LocalGet(n),
        I32Const(1),
        I32Sub,
        LocalSet(n),
        Br(0),
        End,
        End,
    ]);
    increment(i, c);
    c.extend([Br(0), End, End, End]);
    Ok(())
}
