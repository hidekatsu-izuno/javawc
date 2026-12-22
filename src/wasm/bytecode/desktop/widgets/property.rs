//! Component bound properties use the same listener lists and event snapshots
//! as java.beans.PropertyChangeSupport. Allocate support on first registration.
use super::*;
use crate::wasm::bytecode::collections;
use W::*;

const SUPPORT: Builtin = Builtin::Beans(beans::Class::PropertyChangeSupport);
const SLOT: u32 = 70;
const OBJECT: &str = "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V";
pub(super) const BOOL: &str = "(Ljava/lang/String;ZZ)V";
const E: BlockType = BlockType::Empty;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Name(bool),
    Edit(bool, bool),
    List(bool),
    Fire(Option<Primitive>),
    Set(u32, &'static str),
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (name, desc, args) = match self {
            Self::Name(menu) => {
                name_of(class, menu, l, c)?;
                return Ok(vec![]);
            }
            Self::Edit(add, named) => (
                if add {
                    "addPropertyChangeListener"
                } else {
                    "removePropertyChangeListener"
                },
                if named {
                    "(Ljava/lang/String;Ljava/beans/PropertyChangeListener;)V"
                } else {
                    "(Ljava/beans/PropertyChangeListener;)V"
                },
                if named { 2 } else { 1 },
            ),
            Self::List(named) => (
                "getPropertyChangeListeners",
                if named {
                    "(Ljava/lang/String;)[Ljava/beans/PropertyChangeListener;"
                } else {
                    "()[Ljava/beans/PropertyChangeListener;"
                },
                u32::from(named),
            ),
            Self::Fire(primitive) => {
                field(class, SLOT, 0, c);
                c.extend([RefIsNull, If(E), Return, End]);
                if let Some(p) = primitive {
                    let eq = match p {
                        Primitive::Long => I64Eq,
                        Primitive::Float => F32Eq,
                        Primitive::Double => F64Eq,
                        _ => I32Eq,
                    };
                    c.extend([LocalGet(2), LocalGet(3), eq, If(E), Return, End]);
                }
                field(class, SLOT, 0, c);
                c.push(LocalGet(1));
                let boxed = if let Some(p) = primitive {
                    Some(static_call(
                        class,
                        Builtin::Wrapper(p),
                        "valueOf",
                        &format!("({})L{};", p.descriptor(), p.wrapper()),
                        l,
                    )?)
                } else {
                    None
                };
                for local in [2, 3] {
                    c.push(LocalGet(local));
                    if let Some(call) = boxed {
                        c.push(Call(call));
                    }
                }
                c.push(Call(virtual_call(
                    SUPPORT,
                    "firePropertyChange",
                    OBJECT,
                    l,
                )?));
                return Ok(vec![]);
            }
            Self::Set(slot, name) => {
                if slot == NAME {
                    put(class, 0, NAME_SET, I32Const(1), c);
                    if class == l.classes.load_builtin(MENU) {
                        put(class, 0, NAME, LocalGet(1), c);
                        return Ok(vec![]);
                    }
                }
                if slot == TEXT && class == l.classes.load_builtin(Builtin::Desktop(Frame)) {
                    c.extend([
                        LocalGet(1),
                        RefIsNull,
                        If(E),
                        literal("", l),
                        LocalSet(1),
                        End,
                    ]);
                }
                if matches!(slot, focus::ROOT | focus::PROVIDER | focus::POLICY)
                    && let Some(d) = l.browser
                {
                    c.extend([I32Const(1), GlobalSet(d.track_focus)]);
                }
                let desc = if matches!(slot, focus::ROOT | focus::PROVIDER) {
                    BOOL
                } else {
                    OBJECT
                };
                c.extend([LocalGet(0), literal(name, l)]);
                field(class, slot, 0, c);
                put(class, 0, slot, LocalGet(1), c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call_from(
                        class,
                        COMPONENT,
                        "firePropertyChange",
                        desc,
                        l,
                    )?),
                ]);
                return Ok(vec![]);
            }
        };
        field(class, SLOT, 0, c);
        c.extend([RefIsNull, If(E)]);
        let mut locals = vec![];
        match self {
            Self::Edit(true, _) => {
                let (ty, init) =
                    collections::constructor(class, SUPPORT, "(Ljava/lang/Object;)V", l)?;
                locals.push(PAYLOAD);
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(args + 1),
                    LocalGet(0),
                    Call(init),
                ]);
                put(class, 0, SLOT, LocalGet(args + 1), c);
            }
            Self::List(_) => c.extend([
                I32Const(0),
                ArrayNewDefault(l.classes.load("[Ljava/beans/PropertyChangeListener;")?),
                Return,
            ]),
            _ => c.push(Return),
        }
        c.push(End);
        field(class, SLOT, 0, c);
        for arg in 1..=args {
            c.push(LocalGet(arg));
        }
        c.push(Call(virtual_call(SUPPORT, name, desc, l)?));
        Ok(locals)
    }
}

// getName assigns a number only on demand. Test subclasses before bases
// so a PopupMenu does not consume a Menu or MenuItem number.
fn name_of<R: Read + Seek>(
    class: u32,
    menu: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, NAME_SET, 0, c);
    c.push(I32Eqz);
    field(class, NAME, 0, c);
    c.extend([RefIsNull, I32And, If(E), Block(E)]);
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        l,
    )?;
    let kinds: &[(Class, &str)] = if menu {
        &[
            (PopupMenu, "popup"),
            (Menu, "menu"),
            (CheckboxMenuItem, "chkmenuitem"),
            (MenuItem, "menuitem"),
            (MenuBar, "menubar"),
        ]
    } else {
        &[
            (Frame, "frame"),
            (Dialog, "dialog"),
            (Window, "win"),
            (Canvas, "canvas"),
            (Button, "button"),
            (Label, "label"),
            (Checkbox, "checkbox"),
            (Choice, "choice"),
            (AwtList, "list"),
            (Scrollbar, "scrollbar"),
            (ScrollPane, "scrollpane"),
            (TextField, "textfield"),
            (TextArea, "text"),
        ]
    };
    let panel = (!menu).then_some((Builtin::Beans(beans::Class::Panel), "panel"));
    for (kind, prefix) in kinds
        .iter()
        .map(|&(k, p)| (Builtin::Desktop(k), p))
        .chain(panel)
    {
        let ty = l.classes.load_builtin(kind);
        let counter = l.global(Value::Int);
        c.extend([
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(ty)),
            If(E),
            LocalGet(0),
            cast(class),
            literal(prefix, l),
            GlobalGet(counter),
            Call(number),
            Call(l.concatenate_strings(2)),
            store(class, NAME),
            GlobalGet(counter),
            I32Const(1),
            I32Add,
            GlobalSet(counter),
            Br(1),
            End,
        ]);
    }
    c.extend([End, End]);
    field(class, NAME, 0, c);
    Ok(())
}
