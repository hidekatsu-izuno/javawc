//! Per-toolkit desktop properties, including the protected initialization
//! hooks used by application toolkits. Local 0 is the toolkit instance.
use super::*;
use crate::wasm::bytecode::{beans, boxing::Primitive, documents::virtual_call_from};

const PROPERTIES: u32 = 1;
const SUPPORT: u32 = 2;
pub(super) const REQUESTED: u32 = 3;
const CHANGES: Builtin = Builtin::Beans(beans::Class::PropertyChangeSupport);
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const LAZY: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const DYNAMIC: &str = "awt.dynamicLayoutSupported";

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (slot, ty, desc) in [
        (PROPERTIES, MAP, "()V"),
        (SUPPORT, CHANGES, "(Ljava/lang/Object;)V"),
    ] {
        let (instance, init) = collections::constructor(class, ty, desc, l)?;
        c.extend([StructNewDefault(instance), LocalTee(1)]);
        if slot == SUPPORT {
            c.push(LocalGet(0));
        }
        c.extend([
            Call(init),
            LocalGet(0),
            cast(class),
            LocalGet(1),
            StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let default = GlobalGet(l.object_constant(TOOLKIT, "toolkit").index);
    match op {
        Method::Init => {
            initialize(class, l, c)?;
            return Ok(vec![PAYLOAD]);
        }
        Method::InitializeProperties => {
            // Only the platform toolkit supplies defaults. The base hook
            // remains empty for application-defined Toolkit subclasses.
            c.extend([LocalGet(0), default, RefEq, If(EMPTY)]);
            let put = virtual_call(MAP, "put", PUT, l)?;
            let boxed = static_call(
                class,
                Builtin::Wrapper(Primitive::Int),
                "valueOf",
                "(I)Ljava/lang/Integer;",
                l,
            )?;
            for (key, value) in [
                ("DnD.Autoscroll.initialDelay", 50),
                ("DnD.Autoscroll.interval", 50),
                ("DnD.Autoscroll.cursorHysteresis", 5),
                ("awt.mouse.numButtons", 3),
            ] {
                if key == "awt.mouse.numButtons" && l.browser.is_none() {
                    continue;
                }
                field(class, PROPERTIES, 0, c);
                c.extend([
                    literal(key, l),
                    I32Const(value),
                    Call(boxed),
                    Call(put),
                    Drop,
                ]);
            }
            field(class, PROPERTIES, 0, c);
            c.extend([
                literal("Shell.shellFolderManager", l),
                literal("sun.awt.shell.ShellFolderManager", l),
                Call(put),
                Drop,
                End,
            ]);
        }
        Method::LazyProperty => {
            if l.browser.is_some() {
                c.extend([
                    LocalGet(0),
                    default,
                    RefEq,
                    If(EMPTY),
                    literal(DYNAMIC, l),
                    LocalGet(1),
                    Call(virtual_call(
                        Builtin::String,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    If(EMPTY),
                    I32Const(1),
                    Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Boolean),
                        "valueOf",
                        "(Z)Ljava/lang/Boolean;",
                        l,
                    )?),
                    Return,
                    End,
                    End,
                ]);
            }
            c.push(NIL);
        }
        Method::GetProperty => {
            let lazy = virtual_call_from(class, TOOLKIT, "lazilyLoadDesktopProperty", LAZY, l)?;
            field(class, PROPERTIES, 0, c);
            c.extend([
                Call(virtual_call(MAP, "isEmpty", "()Z", l)?),
                If(EMPTY),
                LocalGet(0),
                Call(virtual_call_from(
                    class,
                    TOOLKIT,
                    "initializeDesktopProperties",
                    "()V",
                    l,
                )?),
                End,
            ]);
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                literal(DYNAMIC, l),
                Call(virtual_call(
                    Builtin::String,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                If(EMPTY),
                Call(static_call(
                    class,
                    TOOLKIT,
                    "getDefaultToolkit",
                    "()Ljava/awt/Toolkit;",
                    l,
                )?),
                LocalGet(1),
                Call(lazy),
                Return,
                End,
            ]);
            field(class, PROPERTIES, 0, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call(
                    MAP,
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                LocalTee(2),
                RefIsNull,
                If(EMPTY),
                LocalGet(0),
                LocalGet(1),
                Call(lazy),
                LocalTee(2),
                RefIsNull,
                I32Eqz,
                If(EMPTY),
                LocalGet(0),
                LocalGet(1),
                LocalGet(2),
                Call(virtual_call_from(
                    class,
                    TOOLKIT,
                    "setDesktopProperty",
                    "(Ljava/lang/String;Ljava/lang/Object;)V",
                    l,
                )?),
                End,
                End,
            ]);
            let hints = Builtin::Desktop(RenderingHints);
            c.extend([
                LocalGet(2),
                RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(hints))),
                If(EMPTY),
                LocalGet(2),
                Call(virtual_call(hints, "clone", "()Ljava/lang/Object;", l)?),
                Return,
                End,
                LocalGet(2),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Method::SetProperty => {
            field(class, PROPERTIES, 0, c);
            c.extend([
                LocalGet(1),
                LocalGet(2),
                Call(virtual_call(MAP, "put", PUT, l)?),
                LocalTee(3),
                RefIsNull,
                LocalGet(2),
                RefIsNull,
                I32And,
                If(EMPTY),
                Return,
                End,
            ]);
            field(class, SUPPORT, 0, c);
            c.extend([
                LocalGet(1),
                LocalGet(3),
                LocalGet(2),
                Call(virtual_call(
                    CHANGES,
                    "firePropertyChange",
                    "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Method::SetDynamic | Method::RequestedDynamic | Method::ActiveDynamic => {
            c.extend([
                Call(static_call(class, ENVIRONMENT, "isHeadless", "()Z", l)?),
                If(EMPTY),
            ]);
            c.extend(exceptions::throw_new(l.exception(HEADLESS)));
            c.push(End);
            c.extend([
                Call(static_call(
                    class,
                    TOOLKIT,
                    "getDefaultToolkit",
                    "()Ljava/awt/Toolkit;",
                    l,
                )?),
                cast(class),
            ]);
            if matches!(op, Method::SetDynamic) {
                c.extend([
                    LocalGet(1),
                    StructSet {
                        struct_type_index: class,
                        field_index: REQUESTED,
                    },
                ]);
            } else {
                c.push(StructGet {
                    struct_type_index: class,
                    field_index: REQUESTED,
                });
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
