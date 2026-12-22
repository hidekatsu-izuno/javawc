//! Container mutation and synchronous notification of the updated tree.
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;
use W::*;
const E: BlockType = BlockType::Empty;
const OWNER: Builtin = Builtin::Desktop(Container);
const REMOVE: &str = "(Ljava/awt/Component;)V";
pub(super) const LISTENERS: u32 = 44;
pub(super) const ADD: &str = "(Ljava/awt/Component;Ljava/lang/Object;I)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Add(bool, bool, bool),
    Insert,
    Ancestor,
    All,
    Clear,
    New,
    Order,
}

pub(super) fn notify<R: Read + Seek>(
    added: bool,
    child: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.classes.load_builtin(OWNER);
    let array = l.classes.load("[Ljava/awt/event/ContainerListener;")?;
    let (event, index) = (tmp + 1, tmp + 2);
    let (id, name) = if added {
        (300, "componentAdded")
    } else {
        (301, "componentRemoved")
    };
    field(class, LISTENERS, 0, c);
    c.extend([
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(0),
        Call(virtual_call(
            OWNER,
            "getContainerListeners",
            "()[Ljava/awt/event/ContainerListener;",
            l,
        )?),
        LocalSet(tmp),
        LocalGet(0),
        I32Const(id),
        LocalGet(child),
        StructNew(l.builtin_instance(Builtin::Desktop(ContainerEvent))),
        LocalSet(event),
        I32Const(0),
        LocalSet(index),
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(tmp),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(tmp),
        cast(array),
        LocalGet(index),
        ArrayGet(array),
        LocalGet(event),
        Call(virtual_call(
            Builtin::Desktop(ContainerListener),
            name,
            "(Ljava/awt/event/ContainerEvent;)V",
            l,
        )?),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
        End,
    ]);
    Ok(())
}

fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(End);
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let component = l.classes.load_builtin(COMPONENT);
        match self {
            Self::New => {
                c.extend([LocalGet(1), RefIsNull]);
                reject(l, c);
                for slot in 0..3 {
                    put(class, 0, slot, LocalGet(slot + 1), c);
                }
            }
            Self::Add(named, constraint, indexed) => {
                let child = if named { 2 } else { 1 };
                c.extend([
                    LocalGet(0),
                    LocalGet(child),
                    if named {
                        LocalGet(1)
                    } else if constraint {
                        LocalGet(2)
                    } else {
                        NIL
                    },
                    if indexed {
                        LocalGet(if constraint { 3 } else { 2 })
                    } else {
                        I32Const(-1)
                    },
                    Call(virtual_call_from(class, OWNER, "addImpl", ADD, l)?),
                ]);
                if !constraint || named {
                    c.push(LocalGet(child));
                }
            }
            Self::Insert => {
                null_check(l, c);
                c.extend([LocalGet(3), I32Const(-1), I32LtS, LocalGet(3)]);
                field(component, COUNT, 0, c);
                c.extend([
                    I32GtS,
                    I32Or,
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::Desktop(Window)),
                    )),
                    I32Or,
                ]);
                reject(l, c);
                // Reject cycles before detaching from an existing parent.
                c.extend([
                    LocalGet(0),
                    LocalSet(4),
                    Loop(E),
                    LocalGet(4),
                    LocalGet(1),
                    RefEq,
                ]);
                reject(l, c);
                field(component, PARENT, 4, c);
                c.extend([LocalTee(4), RefIsNull, I32Eqz, BrIf(0), End]);
                let remove = virtual_call(OWNER, "remove", REMOVE, l)?;
                field(component, PARENT, 1, c);
                c.extend([
                    LocalTee(4),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(4),
                    LocalGet(1),
                    Call(remove),
                    LocalGet(3),
                ]);
                field(component, COUNT, 0, c);
                c.push(I32GtS);
                reject(l, c);
                c.push(End);
                c.extend([
                    LocalGet(0),
                    RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::Desktop(ScrollPane)),
                    )),
                    If(E),
                ]);
                field(component, FIRST, 0, c);
                c.extend([
                    LocalTee(4),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(0),
                    LocalGet(4),
                    Call(remove),
                    End,
                    I32Const(-1),
                    LocalSet(3),
                    End,
                ]);
                put(component, 1, REGION, NIL, c);
                put(component, 1, CARD_NAME, NIL, c);
                put(component, 1, MEASURED, NIL, c);
                layout::constraint(component, 4, l, c);
                bag::add(component, l, c)?;
                layout::add_card(component, true, l, c);
                put(component, 1, PARENT, LocalGet(0), c);
                // A negative index appends in constant time. For insertion, find
                // the predecessor and retain both links before overwriting them.
                c.extend([LocalGet(3), I32Const(-1), I32Eq, If(E)]);
                field(component, LAST, 0, c);
                c.extend([LocalSet(4), Else, NIL, LocalSet(4)]);
                field(component, FIRST, 0, c);
                c.extend([
                    LocalSet(5),
                    Block(E),
                    Loop(E),
                    LocalGet(3),
                    I32Eqz,
                    BrIf(1),
                    LocalGet(5),
                    LocalSet(4),
                ]);
                field(component, NEXT, 5, c);
                c.extend([
                    LocalSet(5),
                    LocalGet(3),
                    I32Const(1),
                    I32Sub,
                    LocalSet(3),
                    Br(0),
                    End,
                    End,
                    End,
                ]);
                put(component, 1, NEXT, LocalGet(5), c);
                c.extend([LocalGet(4), RefIsNull, If(E)]);
                put(component, 0, FIRST, LocalGet(1), c);
                c.push(Else);
                put(component, 4, NEXT, LocalGet(1), c);
                c.extend([End, LocalGet(5), RefIsNull, If(E)]);
                put(component, 0, LAST, LocalGet(1), c);
                c.extend([End, LocalGet(0), cast(component)]);
                field(component, COUNT, 0, c);
                c.extend([I32Const(1), I32Add, store(component, COUNT)]);
                custom::child(true, 1, 4, l, c)?;
                notify(true, 1, 4, l, c)?;
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Clear => {
                c.extend([Block(E), Loop(E)]);
                field(component, LAST, 0, c);
                c.extend([
                    LocalTee(1),
                    RefIsNull,
                    BrIf(1),
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(OWNER, "remove", REMOVE, l)?),
                    Br(0),
                    End,
                    End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Ancestor => {
                c.extend([Block(E), Loop(E), LocalGet(1), RefIsNull, BrIf(1)]);
                field(component, PARENT, 1, c);
                c.extend([
                    LocalTee(1),
                    LocalGet(0),
                    RefEq,
                    If(E),
                    I32Const(1),
                    Return,
                    End,
                    Br(0),
                    End,
                    End,
                    I32Const(0),
                ]);
            }
            Self::All | Self::Order => {
                let array = l.classes.load("[Ljava/awt/Component;")?;
                if matches!(self, Self::All) {
                    field(component, COUNT, 0, c);
                    c.extend([ArrayNewDefault(array), LocalSet(1)]);
                }
                field(component, FIRST, 0, c);
                c.extend([
                    LocalSet(2),
                    Block(E),
                    Loop(E),
                    LocalGet(2),
                    RefIsNull,
                    BrIf(1),
                    LocalGet(1),
                ]);
                if matches!(self, Self::All) {
                    c.extend([cast(array), LocalGet(3), LocalGet(2), ArraySet(array)]);
                } else {
                    c.extend([LocalGet(2), RefEq, If(E), LocalGet(3), Return, End]);
                }
                field(component, NEXT, 2, c);
                c.extend([
                    LocalSet(2),
                    LocalGet(3),
                    I32Const(1),
                    I32Add,
                    LocalSet(3),
                    Br(0),
                    End,
                    End,
                ]);
                if matches!(self, Self::All) {
                    c.push(LocalGet(1));
                    return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
                }
                c.push(I32Const(-1));
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}
