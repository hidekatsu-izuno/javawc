//! Persistent Component state. A page ID, peer, pending events and measured
//! HTML bounds belong to the current display and never travel in the stream.
use super::*;
use W::*;

pub(in crate::wasm::bytecode) const BASE_CLASS: Builtin = COMPONENT;
pub(in crate::wasm::bytecode) const DIRECTION: Builtin = Builtin::Desktop(ComponentOrientation);
pub(in crate::wasm::bytecode) const LINK_CLASS: Builtin = LINK;
pub(in crate::wasm::bytecode) const DIRECTION_SLOT: u32 = ORIENTATION;
pub(in crate::wasm::bytecode) const FOCUS_MODE: u32 = focus::MODE;
pub(in crate::wasm::bytecode) const INPUT_DISABLED: u32 = ime::DISABLED;
pub(in crate::wasm::bytecode) const MEMBERS: &[(&str, &str)] = &[
    ("autoFocusTransferOnDisposal", "Z"),
    ("boundsOp", "I"),
    ("componentSerializedDataVersion", "I"),
    ("enabled", "Z"),
    ("eventMask", "J"),
    ("focusTraversalKeysEnabled", "Z"),
    ("focusable", "Z"),
    ("height", "I"),
    ("ignoreRepaint", "Z"),
    ("isFocusTraversableOverridden", "I"),
    ("isPacked", "Z"),
    ("maxSizeSet", "Z"),
    ("minSizeSet", "Z"),
    ("nameExplicitlySet", "Z"),
    ("newEventsOnly", "Z"),
    ("prefSizeSet", "Z"),
    ("valid", "Z"),
    ("visible", "Z"),
    ("width", "I"),
    ("x", "I"),
    ("y", "I"),
    (
        "accessibleContext",
        "Ljavax/accessibility/AccessibleContext;",
    ),
    ("background", "Ljava/awt/Color;"),
    ("changeSupport", "Ljava/beans/PropertyChangeSupport;"),
    ("cursor", "Ljava/awt/Cursor;"),
    ("dropTarget", "Ljava/awt/dnd/DropTarget;"),
    ("focusTraversalKeys", "[Ljava/util/Set;"),
    ("font", "Ljava/awt/Font;"),
    ("foreground", "Ljava/awt/Color;"),
    ("locale", "Ljava/util/Locale;"),
    ("maxSize", "Ljava/awt/Dimension;"),
    ("minSize", "Ljava/awt/Dimension;"),
    ("name", "Ljava/lang/String;"),
    ("peerFont", "Ljava/awt/Font;"),
    ("popups", "Ljava/util/Vector;"),
    ("prefSize", "Ljava/awt/Dimension;"),
];

pub(in crate::wasm::bytecode) fn slot(name: &str) -> Option<u32> {
    Some(match name {
        "enabled" => DISABLED,
        "visible" => HIDDEN,
        "eventMask" => routing::MASK,
        "focusTraversalKeysEnabled" => focus::TRAVERSAL_DISABLED,
        "height" => HEIGHT,
        "width" => WIDTH,
        "x" => X,
        "y" => Y,
        "ignoreRepaint" => IGNORE_REPAINT,
        "nameExplicitlySet" => NAME_SET,
        "newEventsOnly" => routing::NEW_EVENTS,
        "valid" => validation::STATE,
        "accessibleContext" => CONTEXT,
        "background" => style::BG,
        "foreground" => style::FG,
        "changeSupport" => property::SLOT,
        "cursor" => drag::CURSOR,
        "dropTarget" => drag::TARGET,
        "font" => FONT,
        "locale" => property::LOCALE,
        "maxSize" => MAXIMUM,
        "minSize" => MINIMUM,
        "name" => NAME,
        "prefSize" => PREFERRED,
        _ => return None,
    })
}

pub(in crate::wasm::bytecode) fn inverted(name: &str) -> bool {
    matches!(name, "enabled" | "visible" | "focusTraversalKeysEnabled")
}

pub(in crate::wasm::bytecode) fn value<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut c = Vec::new();
    match name {
        "autoFocusTransferOnDisposal" => c.push(I32Const(1)),
        "boundsOp" => c.push(I32Const(3)),
        "componentSerializedDataVersion" => c.push(I32Const(4)),
        "isPacked" => c.push(I32Const(0)),
        "focusable" => {
            field(class, focus::MODE, 1, &mut c);
            c.extend([I32Const(2), I32Ne]);
        }
        "isFocusTraversableOverridden" => {
            field(class, focus::MODE, 1, &mut c);
            c.extend([I32Eqz, I32Eqz, I32Const(2), I32Mul]);
        }
        "eventMask" => {
            field(class, routing::MASK, 1, &mut c);
            c.extend([I64Const(!4096), I64And, I64Const(0), I64Const(4096)]);
            field(class, ime::DISABLED, 1, &mut c);
            c.extend([Select, I64Or]);
        }
        "maxSizeSet" | "minSizeSet" | "prefSizeSet" => {
            field(
                class,
                slot(name.trim_end_matches("Set")).unwrap(),
                1,
                &mut c,
            );
            c.extend([RefIsNull, I32Eqz]);
        }
        "focusTraversalKeys" => {
            for i in 53..57 {
                field(class, i, 1, &mut c);
                c.push(RefIsNull);
                if i != 53 {
                    c.push(I32And);
                }
            }
            c.extend([If(BlockType::Result(PAYLOAD)), NIL, Else]);
            // Containers also accept DOWN_CYCLE_TRAVERSAL_KEYS.
            let sets = l.classes.load("[Ljava/util/Set;")?;
            let container = l.classes.load_builtin(CONTAINER);
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(container)),
                If(BlockType::Result(PAYLOAD)),
            ]);
            for size in [4, 3] {
                if size == 3 {
                    c.push(Else);
                }
                for i in 53..53 + size {
                    field(class, i, 1, &mut c);
                }
                c.push(ArrayNewFixed {
                    array_type_index: sets,
                    array_size: size,
                });
            }
            c.extend([End, End]);
        }
        "peerFont" | "popups" => c.push(NIL),
        _ => {
            field(class, slot(name).expect("component field"), 1, &mut c);
            if inverted(name) {
                c.push(I32Eqz);
            }
        }
    }
    Ok(c)
}

// Null terminates each group. The orientation follows the first group.
pub(in crate::wasm::bytecode) const GROUPS: [&[(&str, u32, &str)]; 3] = [
    &[
        ("componentL", events::COMPONENTS, "Component"),
        ("focusL", focus::LISTENERS, "Focus"),
        ("keyL", input::KEYS, "Key"),
        ("mouseL", input::MOUSE, "Mouse"),
        ("mouseMotionL", input::MOTION, "MouseMotion"),
        ("inputMethodL", ime::LISTENERS, "InputMethod"),
    ],
    &[
        ("hierarchyL", hierarchy::CHANGE, "Hierarchy"),
        ("hierarchyBoundsL", hierarchy::BOUNDS, "HierarchyBounds"),
    ],
    &[("mouseWheelL", WHEEL, "MouseWheel")],
];

pub(in crate::wasm::bytecode) const CONTAINER: Builtin = Builtin::Desktop(Container);
pub(in crate::wasm::bytecode) const ORDER_POLICY: Builtin =
    Builtin::Desktop(ContainerOrderFocusTraversalPolicy);
pub(in crate::wasm::bytecode) const POLICY_SLOT: u32 = focus::POLICY;
pub(in crate::wasm::bytecode) const POLICY_CLASS: Builtin = Builtin::Desktop(FocusTraversalPolicy);
pub(in crate::wasm::bytecode) const CONTAINER_MEMBERS: &[(&str, &str)] = &[
    ("containerSerializedDataVersion", "I"),
    ("focusCycleRoot", "Z"),
    ("focusTraversalPolicyProvider", "Z"),
    ("ncomponents", "I"),
    ("component", "[Ljava/awt/Component;"),
    ("dispatcher", "Ljava/awt/LightweightDispatcher;"),
    ("layoutMgr", "Ljava/awt/LayoutManager;"),
    ("maxSize", "Ljava/awt/Dimension;"),
];
pub(in crate::wasm::bytecode) const CONTAINER_GROUPS: [&[(&str, u32, &str)]; 1] =
    [&[("containerL", container::LISTENERS, "Container")]];

pub(in crate::wasm::bytecode) fn container_slot(name: &str) -> Option<u32> {
    Some(match name {
        "focusCycleRoot" => focus::ROOT,
        "focusTraversalPolicyProvider" => focus::PROVIDER,
        "ncomponents" => COUNT,
        "layoutMgr" => LAYOUT,
        "maxSize" => MAXIMUM,
        _ => return None,
    })
}

// Get the actual child list, even for subclasses overriding getComponents.
pub(in crate::wasm::bytecode) fn children<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let (get, _) = linker.special_call(
        class,
        &crate::java::classfile::MethodRef {
            class: CONTAINER.name().into(),
            name: "getComponents".into(),
            descriptor: "()[Ljava/awt/Component;".into(),
        },
        false,
    )?;
    // Container.writeObject uses one shared empty Component[] for all
    // empty containers, so subsequent occurrences are handle references.
    let array = linker.classes.load("[Ljava/awt/Component;")?;
    let empty = linker.global(Value::Ref(array));
    let mut code = Vec::new();
    field(class, COUNT, 1, &mut code);
    code.extend([
        If(BlockType::Result(PAYLOAD)),
        LocalGet(1),
        Call(get),
        Else,
        GlobalGet(empty),
        RefIsNull,
        If(BlockType::Empty),
        I32Const(0),
        ArrayNewDefault(array),
        GlobalSet(empty),
        End,
        GlobalGet(empty),
        End,
    ]);
    Ok(code)
}

// Rebuild the sibling chain without invoking addImpl, firing events or
// re-registering constraints already stored in the layout manager.
pub(in crate::wasm::bytecode) fn restore_children<R: Read + Seek>(
    instance: u32,
    children: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let component = l.classes.load_builtin(COMPONENT);
    let array = l.classes.load("[Ljava/awt/Component;")?;
    let index = scratch + 1;
    let child = scratch + 2;
    let invalid = Builtin::IoException(crate::wasm::bytecode::exceptions::io::Class::InvalidObject);
    let reject = |message: &'static str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.push(If(BlockType::Empty));
        exceptions::throw_new_with_message(l.exception(invalid), literal(message, l), c);
        c.push(End);
    };
    c.push(LocalGet(children));
    l.checked_cast(array, scratch, c);
    c.push(LocalSet(children));
    field(component, COUNT, instance, c);
    c.extend([
        LocalGet(children),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
        LocalGet(children),
        cast(array),
        ArrayLen,
        End,
        I32GtU,
    ]);
    reject("Incorrect number of components", l, c);
    c.extend([
        I32Const(0),
        LocalSet(index),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(index),
    ]);
    field(component, COUNT, instance, c);
    c.extend([
        I32GeU,
        BrIf(1),
        LocalGet(children),
        cast(array),
        LocalGet(index),
        ArrayGet(array),
        LocalTee(child),
        RefIsNull,
    ]);
    reject("Null child component", l, c);
    field(component, PARENT, child, c);
    c.extend([RefIsNull, I32Eqz]);
    reject("Duplicate child component", l, c);
    // A malformed graph must not turn tree traversal into an infinite loop.
    c.extend([
        LocalGet(instance),
        LocalSet(scratch),
        Loop(BlockType::Empty),
        LocalGet(child),
        LocalGet(scratch),
        RefEq,
    ]);
    reject("Cyclic component hierarchy", l, c);
    field(component, PARENT, scratch, c);
    c.extend([LocalTee(scratch), RefIsNull, I32Eqz, BrIf(0), End]);
    put(component, child, PARENT, LocalGet(instance), c);
    field(component, LAST, instance, c);
    c.extend([LocalTee(scratch), RefIsNull, If(BlockType::Empty)]);
    put(component, instance, FIRST, LocalGet(child), c);
    c.push(Else);
    put(component, scratch, NEXT, LocalGet(child), c);
    c.push(End);
    put(component, instance, LAST, LocalGet(child), c);
    c.extend([
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) const BAR: Builtin = Builtin::Desktop(Scrollbar);
pub(in crate::wasm::bytecode) const LABEL: Builtin = Builtin::Desktop(Label);
pub(in crate::wasm::bytecode) const BUTTON: Builtin = Builtin::Desktop(Button);
pub(in crate::wasm::bytecode) const CHECKBOX: Builtin = Builtin::Desktop(Checkbox);
pub(in crate::wasm::bytecode) const GROUP: Builtin = Builtin::Desktop(CheckboxGroup);

pub(in crate::wasm::bytecode) fn control_slot(owner: Builtin, name: &str) -> Option<u32> {
    Some(match (owner, name) {
        (BAR, "orientation") => BASE,
        (BAR, "value") => BASE + 1,
        (BAR, "visibleAmount") => BASE + 2,
        (BAR, "minimum") => BASE + 3,
        (BAR, "maximum") => BASE + 4,
        (BAR, "lineIncrement") => BASE + 5,
        (BAR, "pageIncrement") => BASE + 6,
        (LABEL, "alignment") => COLUMNS,
        (LABEL, "text") | (BUTTON | CHECKBOX, "label") => TEXT,
        (BUTTON, "actionCommand") => COMMAND,
        (CHECKBOX, "state") => CHECKED,
        (CHECKBOX, "group") => BASE,
        (GROUP, "selectedCheckbox") => 0,
        _ => return None,
    })
}

type ListenerGroup = &'static [(&'static str, u32, &'static str)];
pub(in crate::wasm::bytecode) fn groups(owner: Builtin) -> &'static [ListenerGroup] {
    match owner {
        BASE_CLASS => &GROUPS,
        CONTAINER => &CONTAINER_GROUPS,
        BAR => &[&[("adjustmentL", ITEMS, "Adjustment")]],
        BUTTON => &[&[("actionL", LISTENERS, "Action")]],
        CHECKBOX => &[&[("itemL", ITEMS, "Item")]],
        _ => &[],
    }
}

pub(in crate::wasm::bytecode) fn check_display<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(Call(static_call(
        class,
        ENVIRONMENT,
        "checkHeadless",
        "()V",
        l,
    )?));
    Ok(())
}
