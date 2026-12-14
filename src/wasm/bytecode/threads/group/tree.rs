//! Walk subgroups without recursing on the native Wasm call stack. The
//! pending list holds strong references only for the duration of the walk.
use super::super::PAYLOAD;
use super::*;
const INT: ValType = ValType::I32;
const PENDING: u32 = 3;
const CURRENT: u32 = 4;
const CHILDREN_LIST: u32 = 5;
const CHILD: u32 = 6;
const INDEX: u32 = 7;
const END: u32 = 8;
const COUNT: u32 = 9;
const LIMIT: u32 = 10;
const FORWARD: u32 = 11;
const OUT: u32 = 11;
const INDENT: u32 = 12;
const NODE: u32 = 13;
const THREAD: u32 = 14;

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let enumerate = matches!(method, Method::Groups(true));
    let counting = matches!(method, Method::GroupCount);
    let legacy = l.classes.target_release() < 21;
    let destroying = matches!(method, Method::Destroy);
    let mut locals = vec![];
    if !enumerate {
        locals.extend([PAYLOAD, INT]);
    }
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT, INT]);
    let array = if enumerate {
        nonnull(1, l, c);
        // A caller can pass an array of a ThreadGroup subclass. Use the
        // common reference storage so the Java store check reports a
        // covariant mismatch before the WasmGC cast can trap.
        l.classes.load("[Ljava/lang/ThreadGroup;")?;
        let a = l
            .classes
            .reference_array()
            .expect("reference array storage");
        c.extend([
            W::LocalGet(1),
            cast(a),
            W::ArrayLen,
            W::LocalTee(LIMIT),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
        Some(a)
    } else {
        None
    };
    if matches!(method, Method::List) {
        locals.extend([PAYLOAD; 4]);
        let (init, out) = l.standard_output();
        c.extend([W::Call(init), W::GlobalGet(out), W::LocalSet(OUT)]);
    }
    if destroying {
        check_live(class, 0, l, c);
        let count = virtual_call(Builtin::ThreadGroup, "activeCount", "()I", l)?;
        c.extend([W::LocalGet(0), W::Call(count), W::If(BlockType::Empty)]);
        throw(Builtin::IllegalThreadStateException, l, c);
        c.push(W::End);
        detach(class, l, c)?;
    }
    let (list, init) = constructor(class, LIST, "()V", l)?;
    let push = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
    let size = virtual_call(LIST, "size", "()I", l)?;
    let pop = virtual_call(LIST, "remove", "(I)Ljava/lang/Object;", l)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?;
    c.extend([
        W::StructNewDefault(list),
        W::LocalTee(PENDING),
        W::Call(init),
        W::LocalGet(PENDING),
        W::LocalGet(0),
        W::Call(push),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PENDING),
        W::Call(size),
        W::LocalTee(END),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PENDING),
        W::LocalGet(END),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(END),
        W::Call(pop),
        W::LocalSet(CURRENT),
    ]);
    if matches!(method, Method::List) {
        print_group(class, l, c)?
    }
    if destroying {
        super::super::store(class, CURRENT, DESTROYED, W::I32Const(1), c)
    }
    if let Some(a) = array.filter(|_| !legacy) {
        c.extend([
            W::LocalGet(CURRENT),
            W::LocalGet(0),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        record(CURRENT, a, l, c);
        c.extend([W::LocalGet(2), W::I32Eqz, W::BrIf(1), W::End]);
    }
    // The system group's main (and virtual) child is bootstrapped directly,
    // without passing through the user ThreadGroup constructor.
    c.extend([
        W::LocalGet(CURRENT),
        W::Call(l.system_thread_group()),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    if legacy {
        c.extend([W::Call(l.main_thread_group()), W::LocalSet(CHILD)]);
        enqueue(array, counting, push, l, c)?;
    } else {
        for child in [l.virtual_thread_group(), l.main_thread_group()] {
            c.extend([W::Call(child), W::LocalSet(CHILD)]);
            enqueue(None, counting, push, l, c)?;
        }
    }
    c.push(W::End);
    field(class, CHILDREN, CURRENT, c);
    c.extend([W::LocalTee(CHILDREN_LIST), W::RefIsNull, W::BrIf(0)]);
    if destroying {
        super::super::store(class, CURRENT, CHILDREN, W::RefNull(NULL_REF), c)
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(CHILDREN_LIST),
        W::Call(size),
        W::LocalSet(INDEX),
    ]);
    if legacy && enumerate {
        // Before JDK 19, all siblings were written before their descendants.
        c.extend([W::I32Const(0), W::LocalSet(FORWARD)]);
        locals.push(INT);
        c.extend([
            W::Loop(BlockType::Empty),
            W::LocalGet(FORWARD),
            W::LocalGet(INDEX),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(CHILDREN_LIST),
            W::LocalGet(FORWARD),
            W::Call(get),
            W::LocalSet(CHILD),
        ]);
        enqueue(array, counting, push, l, c)?;
        c.extend([
            W::LocalGet(FORWARD),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(FORWARD),
        ]);
    } else {
        // Reverse insertion makes the next pop visit the oldest surviving child.
        c.extend([
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(CHILDREN_LIST),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(INDEX),
            W::Call(get),
        ]);
        if !legacy {
            c.push(W::Call(virtual_call(
                REFERENCE,
                "get",
                "()Ljava/lang/Object;",
                l,
            )?))
        }
        c.push(W::LocalSet(CHILD));
        enqueue(None, counting, push, l, c)?;
    }
    c.extend([W::Br(0), W::End, W::End, W::Br(0), W::End, W::End]);
    if enumerate || matches!(method, Method::GroupCount) {
        c.push(W::LocalGet(COUNT))
    }
    Ok(locals)
}

fn record<R: Read + Seek>(child: u32, array: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(1),
        cast(array),
        W::LocalGet(child),
        W::Call(l.array_helper(ArrayHelper::Store)),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(COUNT),
        W::LocalGet(child),
        W::ArraySet(array),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(COUNT),
        W::LocalGet(LIMIT),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::Return,
        W::End,
    ]);
}
fn enqueue<R: Read + Seek>(
    array: Option<u32>,
    counting: bool,
    push: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(CHILD),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if let Some(a) = array {
        record(CHILD, a, l, c);
        let insert = virtual_call(LIST, "add", "(ILjava/lang/Object;)V", l)?;
        c.extend([
            W::LocalGet(2),
            W::If(BlockType::Empty),
            W::LocalGet(PENDING),
            W::LocalGet(END),
            W::LocalGet(CHILD),
            W::Call(insert),
            W::End,
        ]);
    } else {
        c.extend([
            W::LocalGet(PENDING),
            W::LocalGet(CHILD),
            W::Call(push),
            W::Drop,
        ]);
        if counting {
            c.extend([
                W::LocalGet(COUNT),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(COUNT),
            ]);
        }
    }
    c.push(W::End);
    Ok(())
}
fn detach<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    field(class, PARENT, 0, c);
    c.extend([
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(class, CHILDREN, CURRENT, c);
    c.extend([
        W::LocalTee(CHILDREN_LIST),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CHILDREN_LIST),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CHILDREN_LIST),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(INDEX),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalGet(0),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(CHILDREN_LIST),
        W::LocalGet(INDEX),
        W::Call(virtual_call(LIST, "remove", "(I)Ljava/lang/Object;", l)?),
        W::Drop,
        W::End,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn print_group<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let print = virtual_call(Builtin::PrintStream, "print", "(Ljava/lang/String;)V", l)?;
    let println = virtual_call(Builtin::PrintStream, "println", "(Ljava/lang/Object;)V", l)?;
    let spaces = concat::word("    ", l);
    let append = l.concatenate_strings(2);
    c.extend([
        W::Call(concat::word("", l)),
        W::LocalSet(INDENT),
        W::LocalGet(CURRENT),
        W::LocalSet(CHILD),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CHILD),
        W::LocalGet(0),
        W::RefEq,
        W::BrIf(1),
    ]);
    field(class, PARENT, CHILD, c);
    c.extend([
        W::LocalSet(CHILD),
        W::LocalGet(INDENT),
        W::Call(spaces),
        W::Call(append),
        W::LocalSet(INDENT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
        W::LocalGet(INDENT),
        W::Call(print),
        W::LocalGet(OUT),
        W::LocalGet(CURRENT),
        W::Call(println),
        W::LocalGet(INDENT),
        W::Call(spaces),
        W::Call(append),
        W::LocalSet(INDENT),
    ]);
    let ty = l.classes.load_builtin(Builtin::Thread);
    scheduler::first_group_member(l, NODE, c);
    c.extend([
        W::Call(l.current_thread()),
        W::LocalSet(THREAD),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    super::super::platform_alive(ty, THREAD, l, c);
    field(ty, GROUP, THREAD, c);
    c.extend([
        W::LocalGet(CURRENT),
        W::RefEq,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(OUT),
        W::LocalGet(INDENT),
        W::Call(print),
        W::LocalGet(OUT),
        W::LocalGet(THREAD),
        W::Call(println),
        W::End,
        W::LocalGet(NODE),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    scheduler::next_group_member(NODE, THREAD, c);
    c.extend([W::Br(0), W::End, W::End]);
    Ok(())
}
