//! AWTEventMulticaster is an immutable binary tree of listener references.
use super::*;
use crate::java::classfile::PRIVATE;
use crate::wasm::bytecode::documents::{nonnull, throw};
use W::*;

const OWNER: Builtin = Builtin::Desktop(AWTEventMulticaster);
const E: BlockType = BlockType::Empty;
const PAIR: &str = "(Ljava/util/EventListener;Ljava/util/EventListener;)Ljava/util/EventListener;";
const REMOVE: &str = "(Ljava/util/EventListener;)Ljava/util/EventListener;";
const LIST: &str = "(Ljava/util/EventListener;Ljava/lang/Class;)[Ljava/util/EventListener;";
const WALK: &str = "(Ljava/util/EventListener;Ljava/lang/Class;[Ljava/util/EventListener;I)I";
const BALANCE: &str = "([Ljava/util/EventListener;II)Ljava/util/EventListener;";
const SAVE: &str = "(Ljava/io/ObjectOutputStream;Ljava/lang/String;Ljava/util/EventListener;)V";
const WRITE: &str = "(Ljava/io/ObjectOutputStream;Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    New,
    Add,
    Remove,
    Join,
    DropListener,
    Without,
    List,
    Walk,
    Balance,
    Save,
    Write,
    Dispatch(Class, &'static str, &'static str),
}

macro_rules! listeners {
    ($($listener:ident, $event:ident, [$($method:literal),+];)*) => {
        pub(in crate::wasm::bytecode::desktop) const INTERFACES: &[Builtin] =
            &[$(Builtin::Desktop($listener)),*];
        const METHODS: &[(&str,&str,Op)] = &[
            ("<init>", "(Ljava/util/EventListener;Ljava/util/EventListener;)V", Op::New),
            ("remove", REMOVE, Op::Without),
            ("addInternal", PAIR, Op::Join),
            ("removeInternal", PAIR, Op::DropListener),
            ("getListeners", LIST, Op::List),
            ("collectListeners", WALK, Op::Walk),
            ("rebalance", BALANCE, Op::Balance),
            ("save", SAVE, Op::Save),
            ("saveInternal", WRITE, Op::Write),
            $(
                ("add", pair!($listener), Op::Add),
                ("remove", pair!($listener), Op::Remove),
                $(($method, callback!($event), Op::Dispatch($listener,$method,callback!($event))),)+
            )*
        ];
    };
}
macro_rules! pair {
    ($ty:ident) => {
        concat!(
            "(Ljava/awt/event/",
            stringify!($ty),
            ";Ljava/awt/event/",
            stringify!($ty),
            ";)Ljava/awt/event/",
            stringify!($ty),
            ";"
        )
    };
}
macro_rules! callback {
    ($ty:ident) => {
        concat!("(Ljava/awt/event/", stringify!($ty), ";)V")
    };
}

listeners! {
    ComponentListener, ComponentEvent, ["componentResized","componentMoved","componentShown","componentHidden"];
    ContainerListener, ContainerEvent, ["componentAdded","componentRemoved"];
    FocusListener, FocusEvent, ["focusGained","focusLost"];
    KeyListener, KeyEvent, ["keyTyped","keyPressed","keyReleased"];
    MouseListener, MouseEvent, ["mouseClicked","mousePressed","mouseReleased","mouseEntered","mouseExited"];
    MouseMotionListener, MouseEvent, ["mouseDragged","mouseMoved"];
    WindowListener, WindowEvent, ["windowOpened","windowClosing","windowClosed","windowIconified","windowDeiconified","windowActivated","windowDeactivated"];
    WindowFocusListener, WindowEvent, ["windowGainedFocus","windowLostFocus"];
    WindowStateListener, WindowEvent, ["windowStateChanged"];
    ActionListener, ActionEvent, ["actionPerformed"];
    ItemListener, ItemEvent, ["itemStateChanged"];
    AdjustmentListener, AdjustmentEvent, ["adjustmentValueChanged"];
    TextListener, TextEvent, ["textValueChanged"];
    InputMethodListener, InputMethodEvent, ["inputMethodTextChanged","caretPositionChanged"];
    HierarchyListener, HierarchyEvent, ["hierarchyChanged"];
    HierarchyBoundsListener, HierarchyEvent, ["ancestorMoved","ancestorResized"];
    MouseWheelListener, MouseWheelEvent, ["mouseWheelMoved"];
}

pub(in crate::wasm::bytecode::desktop) fn operation(
    class: Class,
    name: &str,
    desc: &str,
) -> Option<Method> {
    if class != AWTEventMulticaster {
        return None;
    }
    METHODS
        .iter()
        .find(|(n, d, _)| *n == name && *d == desc)
        .map(|m| Method::Multi(m.2))
}

pub(in crate::wasm::bytecode::desktop) fn signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    METHODS
        .iter()
        .filter(move |_| class == AWTEventMulticaster)
        .map(|m| (m.0, m.1))
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::New | Self::Without | Self::Write => PROTECTED,
            Self::Join | Self::DropListener | Self::Save => PROTECTED | STATIC,
            Self::Dispatch(..) => PUBLIC,
            Self::Walk | Self::Balance => PRIVATE | STATIC,
            _ => PUBLIC | STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let multi = RefTestNonNull(HeapType::Concrete(class));
        match self {
            Self::New => {
                for i in 0..2 {
                    put(class, 0, i, LocalGet(i + 1), c);
                }
            }
            Self::Dispatch(kind, name, desc) => {
                let owner = Builtin::Desktop(kind);
                let ty = l.classes.load_builtin(owner);
                let call = virtual_call(owner, name, desc, l)?;
                for i in 0..2 {
                    field(class, i, 0, c);
                    c.push(LocalSet(2));
                    nonnull(2, l, c);
                    c.push(LocalGet(2));
                    l.type_test(ty, c);
                    c.extend([I32Eqz, If(E)]);
                    throw(Builtin::ClassCastException, l, c);
                    c.extend([End, LocalGet(2), LocalGet(1), Call(call)]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Add | Self::Remove => {
                let name = if matches!(self, Self::Add) {
                    "addInternal"
                } else {
                    "removeInternal"
                };
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(static_call(class, OWNER, name, PAIR, l)?),
                ]);
            }
            Self::Join => {
                for i in 0..2 {
                    c.extend([LocalGet(i), RefIsNull, If(E), LocalGet(1 - i), Return, End]);
                }
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    StructNew(l.builtin_instance(OWNER)),
                    LocalTee(2),
                    LocalSet(3),
                ]);
                // Bound recursion when listeners are repeatedly appended or prepended.
                c.extend([Loop(E), LocalGet(4), I32Const(100), I32GeU, If(E)]);
                let listener = l.classes.load("java/util/EventListener")?;
                let array = l.classes.load("[Ljava/util/EventListener;")?;
                c.extend([
                    LocalGet(2),
                    Call(l.class_mirror(listener).1),
                    Call(static_call(class, OWNER, "getListeners", LIST, l)?),
                    LocalTee(3),
                    I32Const(0),
                    LocalGet(3),
                    cast(array),
                    ArrayLen,
                    I32Const(1),
                    I32Sub,
                    Call(static_call(class, OWNER, "rebalance", BALANCE, l)?),
                    Return,
                    End,
                ]);
                for i in 0..2 {
                    field(class, i, 3, c);
                    c.extend([multi.clone(), LocalSet(5 + i)]);
                }
                c.extend([
                    LocalGet(5),
                    LocalGet(6),
                    I32Eq,
                    If(E),
                    LocalGet(2),
                    Return,
                    End,
                ]);
                for i in 0..2 {
                    field(class, i, 3, c);
                }
                c.extend([
                    LocalGet(5),
                    TypedSelect(PAYLOAD),
                    LocalSet(3),
                    LocalGet(4),
                    I32Const(1),
                    I32Add,
                    LocalSet(4),
                    Br(0),
                    End,
                    Unreachable,
                ]);
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                ]);
            }
            Self::Balance => {
                let array = l.classes.load("[Ljava/util/EventListener;")?;
                let recurse = static_call(class, OWNER, "rebalance", BALANCE, l)?;
                c.extend([
                    LocalGet(1),
                    LocalGet(2),
                    I32Eq,
                    If(E),
                    LocalGet(0),
                    cast(array),
                    LocalGet(1),
                    ArrayGet(array),
                    Return,
                    End,
                    LocalGet(1),
                    LocalGet(2),
                    I32Add,
                    I32Const(1),
                    I32ShrU,
                    LocalSet(3),
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(3),
                    Call(recurse),
                    LocalGet(0),
                    LocalGet(3),
                    I32Const(1),
                    I32Add,
                    LocalGet(2),
                    Call(recurse),
                    StructNew(l.builtin_instance(OWNER)),
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::DropListener => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    RefEq,
                    If(E),
                    NIL,
                    Return,
                    End,
                    LocalGet(0),
                    multi,
                    If(BlockType::Result(PAYLOAD)),
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call_from(class, OWNER, "remove", REMOVE, l)?),
                    Else,
                    LocalGet(0),
                    End,
                ]);
            }
            Self::Without => {
                for i in 0..2 {
                    field(class, i, 0, c);
                    c.extend([LocalGet(1), RefEq, If(E)]);
                    field(class, 1 - i, 0, c);
                    c.extend([Return, End]);
                }
                let remove = static_call(class, OWNER, "removeInternal", PAIR, l)?;
                for i in 0..2 {
                    field(class, i, 0, c);
                    c.extend([LocalGet(1), Call(remove), LocalTee(2 + i)]);
                    field(class, i, 0, c);
                    c.push(RefEq);
                }
                c.extend([
                    I32And,
                    If(E),
                    LocalGet(0),
                    Return,
                    End,
                    LocalGet(2),
                    LocalGet(3),
                    Call(static_call(class, OWNER, "addInternal", PAIR, l)?),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::List => {
                let walk = static_call(class, OWNER, "collectListeners", WALK, l)?;
                c.extend([LocalGet(1), RefIsNull, If(E)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NullPointerException),
                    literal("Listener type should not be null", l),
                    c,
                );
                c.extend([
                    End,
                    LocalGet(1),
                    LocalGet(0),
                    LocalGet(1),
                    NIL,
                    I32Const(0),
                    Call(walk),
                    Call(static_call(
                        class,
                        Builtin::ReflectArray,
                        "newInstance",
                        "(Ljava/lang/Class;I)Ljava/lang/Object;",
                        l,
                    )?),
                    LocalTee(2),
                ]);
                let array = l.classes.load("[Ljava/util/EventListener;")?;
                l.type_test(array, c);
                c.extend([I32Eqz, If(E)]);
                throw(Builtin::ClassCastException, l, c);
                c.extend([
                    End,
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(2),
                    I32Const(0),
                    Call(walk),
                    Drop,
                    LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Walk => {
                // A null destination counts matching leaves. The second pass
                // fills an array of the requested runtime component type.
                c.extend([LocalGet(0), multi, If(E)]);
                let walk = static_call(class, OWNER, "collectListeners", WALK, l)?;
                for i in 0..2 {
                    field(class, i, 0, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        Call(walk),
                        LocalSet(3),
                    ]);
                }
                c.extend([
                    LocalGet(3),
                    Return,
                    End,
                    LocalGet(1),
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Class,
                        "isInstance",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    If(E),
                    LocalGet(2),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(2),
                    LocalGet(3),
                    LocalGet(0),
                    Call(static_call(
                        class,
                        Builtin::ReflectArray,
                        "set",
                        "(Ljava/lang/Object;ILjava/lang/Object;)V",
                        l,
                    )?),
                    End,
                    LocalGet(3),
                    I32Const(1),
                    I32Add,
                    Return,
                    End,
                    LocalGet(3),
                ]);
            }
            Self::Write => {
                let save = static_call(class, OWNER, "save", SAVE, l)?;
                for i in 0..2 {
                    c.extend([LocalGet(1), LocalGet(2)]);
                    field(class, i, 0, c);
                    c.push(Call(save));
                }
            }
            Self::Save => {
                c.extend([
                    LocalGet(2),
                    multi,
                    If(E),
                    LocalGet(2),
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call_from(class, OWNER, "saveInternal", WRITE, l)?),
                    Return,
                    End,
                    LocalGet(2),
                ]);
                let serial = l.classes.load_builtin(Builtin::Serializable);
                l.type_test(serial, c);
                c.push(If(E));
                nonnull(0, l, c);
                let write = virtual_call(
                    Builtin::ObjectOutputStream,
                    "writeObject",
                    "(Ljava/lang/Object;)V",
                    l,
                )?;
                for i in 1..=2 {
                    c.extend([LocalGet(0), LocalGet(i), Call(write)]);
                }
                c.push(End);
            }
        }
        Ok(vec![])
    }
}

// Each control exposes only its own listener interfaces. Use the typed
// getters so array order and snapshots match the corresponding AWT API.
pub(super) fn listeners<R: Read + Seek>(
    menu: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let mut getter = |kind: Class, name: &str| -> Result<()> {
        let receiver = Builtin::Desktop(kind);
        let class = l.classes.load_builtin(receiver);
        let package = if name == "PropertyChangeListener" {
            "java/beans"
        } else {
            "java/awt/event"
        };
        let listener = l.classes.load(&format!("{package}/{name}"))?;
        c.extend([
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(class)),
            LocalGet(1),
            Call(l.class_mirror(listener).1),
            RefEq,
            I32And,
            If(E),
            LocalGet(0),
            Call(virtual_call(
                receiver,
                &format!("get{name}s"),
                &format!("()[L{package}/{name};"),
                l,
            )?),
            Return,
            End,
        ]);
        Ok(())
    };
    if menu {
        getter(MenuItem, "ActionListener")?;
        getter(CheckboxMenuItem, "ItemListener")?;
    } else {
        for name in [
            "ComponentListener",
            "FocusListener",
            "HierarchyListener",
            "HierarchyBoundsListener",
            "KeyListener",
            "MouseListener",
            "MouseMotionListener",
            "MouseWheelListener",
            "InputMethodListener",
            "PropertyChangeListener",
        ] {
            getter(Component, name)?;
        }
        getter(Container, "ContainerListener")?;
        for name in [
            "WindowListener",
            "WindowFocusListener",
            "WindowStateListener",
        ] {
            getter(Window, name)?;
        }
        for kind in [Button, AwtList, TextField] {
            getter(kind, "ActionListener")?;
        }
        for kind in [Choice, AwtList, Checkbox] {
            getter(kind, "ItemListener")?;
        }
        getter(TextComponent, "TextListener")?;
        getter(Scrollbar, "AdjustmentListener")?;
    }
    let owner = l.classes.load_builtin(OWNER);
    c.extend([
        NIL,
        LocalGet(1),
        Call(static_call(owner, OWNER, "getListeners", LIST, l)?),
    ]);
    Ok(())
}
