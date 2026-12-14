//! Listener registration and change events for the in-memory preferences tree.
use super::*;

const CHILD_CHANGE: &str = "(Ljava/util/prefs/Preferences;Z)V";
const CHILD_EVENT: &str = "(Ljava/util/prefs/NodeChangeEvent;)V";
const VALUE_EVENT: &str = "(Ljava/util/prefs/PreferenceChangeEvent;)V";

pub(super) fn notify<R: Read + Seek>(
    node: bool,
    owner: u32,
    key_or_child: u32,
    value: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(owner), W::LocalGet(key_or_child)]);
    let (name, desc) = if node {
        code.push(W::I32Const(i32::from(value.is_some())));
        ("notifyChild", CHILD_CHANGE)
    } else {
        code.push(value.map(W::LocalGet).unwrap_or(W::RefNull(NULL_REF)));
        ("notifyValue", PUT)
    };
    // Both the receiver class and these dispatch methods are package-private.
    // Resolve them as a self call, not a call from java.lang.Object.
    let caller = linker.classes.load_builtin(MEMORY);
    let target = MethodRef {
        class: MEMORY.name().into(),
        name: name.into(),
        descriptor: desc.into(),
    };
    code.push(W::Call(linker.virtual_call(caller, &target, false)?.0));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::EventInit(node) => {
            let owner = Builtin::Beans(beans::Class::EventObject);
            let parent = linker.classes.load_builtin(owner);
            let init = linker
                .construct(
                    class,
                    &reference(owner, "(Ljava/lang/Object;)V"),
                    parent,
                    class,
                )?
                .expect("EventObject constructor");
            code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(init)]);
            for slot in 1..=if node { 1 } else { 2 } {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(slot + 1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: slot,
                    },
                ]);
            }
        }
        Method::EventField(slot) => field(class, slot, 0, code),
        Method::Listener { node, add } => {
            if add {
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::NullPointerException),
                    W::Call(word("Change listener is null.", linker)),
                    code,
                );
                code.push(W::End);
            }
            check_live(class, linker, code);
            field(
                class,
                if node {
                    NODE_LISTENERS
                } else {
                    VALUE_LISTENERS
                },
                0,
                code,
            );
            if add {
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?),
                    W::Drop,
                ]);
            } else {
                // Remove a single registration by identity, including when equals is overridden.
                const LISTENERS: u32 = 2;
                const INDEX: u32 = 3;
                code.extend([
                    W::LocalSet(LISTENERS),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(INDEX),
                    W::LocalGet(LISTENERS),
                    W::Call(virtual_call(LIST, "size", "()I", linker)?),
                    W::I32GeU,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::Call(word("Listener not registered.", linker)),
                    code,
                );
                code.extend([
                    W::End,
                    W::LocalGet(LISTENERS),
                    W::LocalGet(INDEX),
                    W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::LocalGet(LISTENERS),
                    W::LocalGet(INDEX),
                    W::Call(virtual_call(
                        LIST,
                        "remove",
                        "(I)Ljava/lang/Object;",
                        linker,
                    )?),
                    W::Drop,
                    W::Return,
                    W::End,
                    W::LocalGet(INDEX),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(INDEX),
                    W::Br(0),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
        }
        Method::Notify(node) => return dispatch(node, class, linker, code),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn dispatch<R: Read + Seek>(
    node: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SNAPSHOT: u32 = 3;
    const INDEX: u32 = 4;
    const EVENT: u32 = 5;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let event = linker.builtin_instance(Builtin::Prefs(if node {
        NodeChangeEvent
    } else {
        PreferenceChangeEvent
    }));
    field(
        class,
        if node {
            NODE_LISTENERS
        } else {
            VALUE_LISTENERS
        },
        0,
        code,
    );
    // Capture registration order before callbacks can change the list.
    code.extend([
        W::LocalTee(SNAPSHOT),
        W::Call(virtual_call(LIST, "size", "()I", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(SNAPSHOT),
        W::Call(virtual_call(
            LIST,
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(SNAPSHOT),
        W::LocalGet(0),
        W::LocalGet(1),
    ]);
    if !node {
        code.push(W::LocalGet(2));
    }
    code.extend([W::StructNew(event), W::LocalSet(EVENT)]);
    // Listener failures must not propagate to the application that changed the tree.
    exceptions::open_catch(code);
    code.push(W::Loop(BlockType::Empty));
    let call = |name,
                target,
                descriptor,
                linker: &mut Linker<R>,
                code: &mut Vec<W<'static>>|
     -> Result<()> {
        code.extend([
            W::LocalGet(SNAPSHOT),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::LocalGet(EVENT),
            W::Call(virtual_call(
                Builtin::Prefs(target),
                name,
                descriptor,
                linker,
            )?),
        ]);
        Ok(())
    };
    if node {
        code.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
        call("childAdded", NodeChangeListener, CHILD_EVENT, linker, code)?;
        code.push(W::Else);
        call(
            "childRemoved",
            NodeChangeListener,
            CHILD_EVENT,
            linker,
            code,
        )?;
        code.push(W::End);
    } else {
        call(
            "preferenceChange",
            PreferenceChangeListener,
            VALUE_EVENT,
            linker,
            code,
        )?;
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(SNAPSHOT),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.push(W::Drop);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}
