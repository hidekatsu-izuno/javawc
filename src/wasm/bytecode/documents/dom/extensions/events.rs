//! Event dispatch over a snapshot of the ancestor path. Each target has a
//! linked list in registration order. Removed entries are unlinked and marked
//! so an in-progress delivery can safely skip them.
use super::*;
const LISTENERS: u32 = 3;
fn set(k: u32, local: u32, i: u32, value: W<'static>, c: &mut Code) {
    c.extend([
        W::LocalGet(local),
        cast(k),
        value,
        W::StructSet {
            struct_type_index: k,
            field_index: i,
        },
    ]);
}
fn literal<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(l.string_literal(&s.encode_utf16().collect::<Vec<_>>()).1)
}
pub(super) fn emit<R: Read + Seek>(
    action: Action,
    k: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match action {
        Action::MakeEvent => {
            nonnull(1, l, c);
            let clock = crate::wasm::bytecode::instant::static_call(
                k,
                Builtin::System,
                "currentTimeMillis",
                "()J",
                l,
            )?;
            for (name, t) in [("Event", EventImpl), ("MutationEvent", MutationImpl)] {
                let class = instance(t, l);
                c.extend([
                    W::LocalGet(1),
                    literal(name, l),
                    W::Call(l.string_equals()),
                    W::LocalGet(1),
                    literal(&format!("{name}s"), l),
                    W::Call(l.string_equals()),
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(class),
                    W::LocalSet(2),
                ]);
                set(class, 2, 6, W::Call(clock), c);
                c.extend([W::LocalGet(2), W::Return, W::End]);
            }
            throw_dom([W::I32Const(9)], l, c);
            return Ok(vec![PAYLOAD]);
        }
        Action::Init(mutation) => {
            for (i, arg) in [(0, 1), (4, 2), (5, 3)] {
                put(k, i, W::LocalGet(arg), c);
            }
            put(k, 9, W::I32Const(1), c);
            if mutation {
                for i in 0..5 {
                    put(k, i + 10, W::LocalGet(i + 4), c);
                }
            }
        }
        Action::Stop(i) => put(k, i, W::I32Const(1), c),
        Action::Listen(add) => return listen(k, add, l, c),
        Action::Dispatch => return dispatch(k, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn listen<R: Read + Seek>(
    k: u32,
    add: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const CURRENT: u32 = 4;
    const PREV: u32 = 5;
    const NEXT: u32 = 6;
    let entry = instance(ListenerEntry, l);
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    string_chars(1, false, l, c)?;
    c.extend([
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(k, LISTENERS, 0, c);
    c.extend([
        W::LocalSet(CURRENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(entry, 3, CURRENT, c);
    c.push(W::LocalSet(NEXT));
    field(entry, 0, CURRENT, c);
    c.extend([W::LocalGet(1), W::Call(l.string_equals())]);
    field(entry, 1, CURRENT, c);
    c.extend([W::LocalGet(2), W::RefEq, W::I32And]);
    field(entry, 2, CURRENT, c);
    c.extend([W::LocalGet(3), W::I32Eq, W::I32And, W::If(BlockType::Empty)]);
    set(entry, CURRENT, 1, NULL, c);
    c.extend([W::LocalGet(PREV), W::RefIsNull, W::If(BlockType::Empty)]);
    put(k, LISTENERS, W::LocalGet(NEXT), c);
    c.push(W::Else);
    set(entry, PREV, 3, W::LocalGet(NEXT), c);
    c.push(W::End);
    if !add {
        c.push(W::Return);
    }
    c.extend([
        W::Else,
        W::LocalGet(CURRENT),
        W::LocalSet(PREV),
        W::End,
        W::LocalGet(NEXT),
        W::LocalSet(CURRENT),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if add {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            NULL,
            W::StructNew(entry),
            W::LocalSet(CURRENT),
            W::LocalGet(PREV),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        put(k, LISTENERS, W::LocalGet(CURRENT), c);
        c.push(W::Else);
        set(entry, PREV, 3, W::LocalGet(CURRENT), c);
        c.push(W::End);
    }
    Ok(vec![PAYLOAD; 3])
}

fn dispatch<R: Read + Seek>(k: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    const EVENT: u32 = 1;
    const NODE: u32 = 2;
    const PATH: u32 = 3;
    const DEPTH: u32 = 4;
    const INDEX: u32 = 5;
    const ENTRY: u32 = 6;
    const TYPE: u32 = 7;
    const SNAPSHOT: u32 = 8;
    const COUNT: u32 = 9;
    const POS: u32 = 10;
    let event = instance(EventImpl, l);
    let entry = instance(ListenerEntry, l);
    let a = l.classes.load("[Ljava/lang/Object;")?;
    let up = node("getParentNode", l)?;
    let handle = call(
        EventListener,
        "handleEvent",
        "(Lorg/w3c/dom/events/Event;)V",
        l,
    )?;
    c.extend([
        W::LocalGet(EVENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(event, 0, EVENT, c);
    c.extend([
        W::LocalTee(TYPE),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    string_chars(TYPE, false, l, c)?;
    c.extend([
        W::ArrayLen,
        W::I32Eqz,
        W::End,
        W::If(BlockType::Empty),
        NULL,
        NULL,
        NULL,
        W::I32Const(0),
        NULL,
        W::I32Const(0),
        W::StructNew(l.exception(Builtin::Document(EventException))),
        W::Throw(TAG),
        W::End,
    ]);
    set(event, EVENT, 1, W::LocalGet(0), c);
    for i in [7, 8] {
        set(event, EVENT, i, W::I32Const(0), c);
    }
    // Walk the chain before invoking user code, which may move the target.
    c.extend([
        W::LocalGet(0),
        W::LocalSet(NODE),
        W::Loop(BlockType::Empty),
        W::LocalGet(DEPTH),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(DEPTH),
        W::LocalGet(NODE),
        up.clone(),
        W::LocalTee(NODE),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(DEPTH),
        W::ArrayNewDefault(a),
        W::LocalSet(PATH),
        W::LocalGet(0),
        W::LocalSet(NODE),
        W::Loop(BlockType::Empty),
        W::LocalGet(PATH),
        cast(a),
        W::LocalGet(INDEX),
        W::LocalGet(NODE),
        W::ArraySet(a),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(NODE),
        up,
        W::LocalTee(NODE),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
    for phase in 1..=3 {
        c.push(W::Block(BlockType::Empty));
        if phase == 3 {
            field(event, 4, EVENT, c);
            c.extend([W::I32Eqz, W::BrIf(0)]);
        }
        set(event, EVENT, 3, W::I32Const(phase), c);
        if phase == 1 {
            c.extend([W::LocalGet(DEPTH), W::I32Const(1), W::I32Sub]);
        } else {
            c.push(W::I32Const(phase - 2));
        }
        c.extend([W::LocalSet(INDEX), W::Loop(BlockType::Empty)]);
        field(event, 7, EVENT, c);
        c.push(W::BrIf(1));
        if phase == 1 {
            c.extend([W::LocalGet(INDEX), W::I32Eqz, W::BrIf(1)]);
        }
        if phase == 3 {
            c.extend([
                W::LocalGet(INDEX),
                W::LocalGet(DEPTH),
                W::I32GeU,
                W::BrIf(1),
            ]);
        }
        c.extend([
            W::LocalGet(PATH),
            cast(a),
            W::LocalGet(INDEX),
            W::ArrayGet(a),
            W::LocalSet(NODE),
        ]);
        set(event, EVENT, 2, W::LocalGet(NODE), c);
        // Snapshot registration identities before callbacks. A removed entry
        // is still present in this array but its listener field becomes null.
        // Reuse the scratch array for subsequent targets in the same dispatch.
        field(k, LISTENERS, NODE, c);
        c.extend([
            W::LocalTee(ENTRY),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(COUNT),
            W::Loop(BlockType::Empty),
            W::LocalGet(COUNT),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(COUNT),
        ]);
        field(entry, 3, ENTRY, c);
        c.extend([
            W::LocalTee(ENTRY),
            W::RefIsNull,
            W::I32Eqz,
            W::BrIf(0),
            W::End,
            W::LocalGet(SNAPSHOT),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(SNAPSHOT),
            cast(a),
            W::ArrayLen,
            W::LocalGet(COUNT),
            W::I32LtU,
            W::End,
            W::If(BlockType::Empty),
            W::LocalGet(COUNT),
            W::ArrayNewDefault(a),
            W::LocalSet(SNAPSHOT),
            W::End,
        ]);
        field(k, LISTENERS, NODE, c);
        c.extend([
            W::LocalSet(ENTRY),
            W::I32Const(0),
            W::LocalSet(POS),
            W::Loop(BlockType::Empty),
            W::LocalGet(SNAPSHOT),
            cast(a),
            W::LocalGet(POS),
            W::LocalGet(ENTRY),
            W::ArraySet(a),
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(POS),
        ]);
        field(entry, 3, ENTRY, c);
        c.extend([
            W::LocalTee(ENTRY),
            W::RefIsNull,
            W::I32Eqz,
            W::BrIf(0),
            W::End,
            W::I32Const(0),
            W::LocalSet(POS),
            W::Loop(BlockType::Empty),
            W::LocalGet(SNAPSHOT),
            cast(a),
            W::LocalGet(POS),
            W::ArrayGet(a),
            W::LocalSet(ENTRY),
        ]);
        field(entry, 0, ENTRY, c);
        c.extend([W::LocalGet(TYPE), W::Call(l.string_equals())]);
        field(entry, 2, ENTRY, c);
        c.extend([W::I32Const(i32::from(phase == 1)), W::I32Eq, W::I32And]);
        field(entry, 1, ENTRY, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
        exceptions::open_catch(c);
        field(entry, 1, ENTRY, c);
        c.extend([W::LocalGet(EVENT), handle.clone(), NULL, W::Br(1)]);
        exceptions::close_catch(c);
        c.push(W::Drop);
        c.extend([
            W::End,
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::LocalTee(POS),
            W::LocalGet(COUNT),
            W::I32LtU,
            W::BrIf(0),
            W::End,
            W::End,
        ]);
        if phase != 2 {
            c.extend([
                W::LocalGet(INDEX),
                W::I32Const(phase - 2),
                W::I32Add,
                W::LocalSet(INDEX),
                W::Br(0),
            ]);
        }
        c.extend([W::End, W::End]);
    }
    field(event, 8, EVENT, c);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}
