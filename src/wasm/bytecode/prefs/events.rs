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
    code.push(W::Call(spi::call(linker, name, desc)?));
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
                return start(class, linker, code);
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
        Method::Notify(node) => return enqueue(node, class, linker, code),
        Method::Queue => {
            let queue = linker.builtin_global("preferences.events", Value::Ref(OBJECT));
            code.extend([
                W::LocalGet(0),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::GlobalSet(queue),
                W::End,
                W::GlobalGet(queue),
            ]);
        }
        Method::Dispatch => return dispatch(class, linker, code),
        _ => unreachable!(),
    }
    Ok(vec![])
}

const QUEUE: Builtin = Builtin::Concurrent(super::super::concurrent::Class::LinkedBlockingQueue);

// Both the base implementation and its internal memory-backed subclass
// emit these AbstractPreferences methods. Resolve the package-local helper
// using the declaring class, just as for the SPI entry points.
fn queue_access<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    let base = linker.classes.load_builtin(BASE);
    static_call(base, BASE, "eventQueue", QUERY, linker)
}

// The only path that starts a daemon is listener registration. In particular,
// a put on a tree with no listeners must not construct a queue or a thread.
fn start<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let access = queue_access(linker)?;
    let queue = linker.builtin_instance(QUEUE);
    let worker = linker.builtin_instance(Builtin::Prefs(EventDispatcher));
    let thread = linker.builtin_instance(Builtin::Thread);
    let init = linker
        .construct(class, &reference(QUEUE, "()V"), queue, queue)?
        .expect("notification queue");
    let spawn = linker
        .construct(
            class,
            &reference(Builtin::Thread, "(Ljava/lang/Runnable;Ljava/lang/String;)V"),
            thread,
            thread,
        )?
        .expect("notification thread");
    code.extend([
        W::RefNull(NULL_REF),
        W::Call(access),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(queue),
        W::LocalTee(2),
        W::Call(init),
        W::LocalGet(2),
        W::Call(access),
        W::Drop,
        W::Call(linker.initialize(thread)),
        W::StructNewDefault(thread),
        W::LocalTee(3),
        W::LocalGet(2),
        W::StructNew(worker),
        W::Call(word("Event Dispatch Thread", linker)),
        W::Call(spawn),
        W::LocalGet(3),
        W::I32Const(1),
        W::Call(virtual_call(Builtin::Thread, "setDaemon", "(Z)V", linker)?),
        W::LocalGet(3),
        W::Call(virtual_call(Builtin::Thread, "start", "()V", linker)?),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn enqueue<R: Read + Seek>(
    node: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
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
    code.extend([
        W::LocalTee(3),
        W::Call(virtual_call(LIST, "size", "()I", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::RefNull(NULL_REF),
        W::Call(queue_access(linker)?),
        W::LocalGet(3),
        W::LocalGet(0),
        W::LocalGet(1),
    ]);
    if node {
        code.extend([
            W::StructNew(event),
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
        ]);
    } else {
        code.extend([W::LocalGet(2), W::StructNew(event), W::I32Const(0)]);
    }
    code.extend([
        W::StructNew(linker.builtin_instance(Builtin::Prefs(Delivery))),
        W::Call(virtual_call(
            Builtin::Collections(Collection::Queue),
            "offer",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD])
}

fn dispatch<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITEM: u32 = 1;
    const SNAPSHOT: u32 = 2;
    const INDEX: u32 = 3;
    const EVENT: u32 = 4;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let delivery = linker.builtin_instance(Builtin::Prefs(Delivery));
    code.push(W::Loop(BlockType::Empty));
    field(class, 0, 0, code);
    code.extend([
        W::Call(virtual_call(QUEUE, "take", "()Ljava/lang/Object;", linker)?),
        W::LocalSet(ITEM),
    ]);
    // OpenJDK selects the listener snapshot at delivery time. A callback
    // can enqueue another event without recursively re-entering itself.
    field(delivery, 0, ITEM, code);
    code.extend([
        W::Call(virtual_call(
            LIST,
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(SNAPSHOT),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(INDEX),
    ]);
    field(delivery, 1, ITEM, code);
    code.extend([W::LocalSet(EVENT), W::Loop(BlockType::Empty)]);
    for (kind, target, name, desc) in [
        (0, PreferenceChangeListener, "preferenceChange", VALUE_EVENT),
        (1, NodeChangeListener, "childRemoved", CHILD_EVENT),
        (2, NodeChangeListener, "childAdded", CHILD_EVENT),
    ] {
        field(delivery, 2, ITEM, code);
        code.extend([
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(SNAPSHOT),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
            W::LocalGet(EVENT),
            W::Call(virtual_call(Builtin::Prefs(target), name, desc, linker)?),
            W::End,
        ]);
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
    ]);
    for local in [ITEM, SNAPSHOT, EVENT] {
        code.extend([W::RefNull(NULL_REF), W::LocalSet(local)]);
    }
    code.extend([W::Br(0), W::End]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}
