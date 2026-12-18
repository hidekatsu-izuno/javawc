//! Thread dump formatting for both live and restored snapshots.
use super::*;
use crate::wasm::bytecode::{documents::nonnull, formatter};

const BUILDER: u32 = 1;
const ITEM: u32 = 2;
const ROW: u32 = 3;
const INDEX: u32 = 4;
const MAX_FRAMES: i32 = 8;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let storage = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker.classes.reference_array().unwrap_or(storage);
    let append = |arg: &str, l: &mut Linker<R>| {
        virtual_call(
            Builtin::StringBuilder,
            "append",
            &format!("({arg})Ljava/lang/StringBuilder;"),
            l,
        )
    };
    let string = append("Ljava/lang/String;", linker)?;
    let object = append("Ljava/lang/Object;", linker)?;
    let int = append("I", linker)?;
    let long = append("J", linker)?;
    let literal = |text: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(BUILDER),
            W::Call(word(text, l)),
            W::Call(string),
            W::Drop,
        ]);
    };
    let member = |index, method, c: &mut Vec<W<'static>>| {
        c.push(W::LocalGet(BUILDER));
        field(class, index, 0, c);
        c.extend([W::Call(method), W::Drop]);
    };
    let optional = |index, c: &mut Vec<W<'static>>| {
        field(class, index, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    };
    formatter::new_builder(class, BUILDER, linker, code)?;
    code.push(W::Drop);
    literal("\"", linker, code);
    member(NAME, string, code);
    literal("\"", linker, code);
    if linker.classes.target_release() >= 9 {
        field(class, DAEMON, 0, code);
        code.push(W::If(BlockType::Empty));
        literal(" daemon", linker, code);
        code.push(W::End);
        literal(" prio=", linker, code);
        member(PRIORITY, int, code);
    }
    literal(" Id=", linker, code);
    member(ID, long, code);
    literal(" ", linker, code);
    member(STATUS, object, code);
    optional(WAIT_LOCK_NAME, code);
    literal(" on ", linker, code);
    member(WAIT_LOCK_NAME, string, code);
    code.push(W::End);
    optional(OWNER_NAME, code);
    literal(" owned by \"", linker, code);
    member(OWNER_NAME, string, code);
    literal("\" Id=", linker, code);
    member(OWNER_ID, long, code);
    code.push(W::End);
    for (flag, label) in [(SUSPENDED, " (suspended)"), (IN_NATIVE, " (in native)")] {
        field(class, flag, 0, code);
        code.push(W::If(BlockType::Empty));
        literal(label, linker, code);
        code.push(W::End);
    }
    literal("\n", linker, code);

    let array = |index, c: &mut Vec<W<'static>>| {
        field(class, index, 0, c);
        c.push(W::RefCastNonNull(HeapType::Concrete(storage)));
    };
    let begin = |index, slot, c: &mut Vec<W<'static>>| {
        c.extend([
            W::I32Const(0),
            W::LocalSet(slot),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(slot),
        ]);
        array(index, c);
        c.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
        if index == STACK {
            c.extend([
                W::LocalGet(slot),
                W::I32Const(MAX_FRAMES),
                W::I32GeU,
                W::BrIf(1),
            ]);
        }
        array(index, c);
        c.extend([W::LocalGet(slot), W::ArrayGet(storage), W::LocalSet(ITEM)]);
    };
    let end = |slot, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(slot),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(slot),
            W::Br(0),
            W::End,
            W::End,
        ]);
    };
    let line = |prefix: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        literal(prefix, l, c);
        c.extend([
            W::LocalGet(BUILDER),
            W::LocalGet(ITEM),
            W::Call(object),
            W::Drop,
        ]);
        literal("\n", l, c);
    };
    begin(STACK, ROW, code);
    nonnull(ITEM, linker, code);
    line("\tat ", linker, code);
    code.extend([W::LocalGet(ROW), W::I32Eqz, W::If(BlockType::Empty)]);
    optional(WAIT_LOCK, code);
    for (states, label) in [
        (&["BLOCKED"][..], "\t-  blocked on "),
        (&["WAITING", "TIMED_WAITING"][..], "\t-  waiting on "),
    ] {
        for (i, state) in states.iter().enumerate() {
            let slot = linker.object_constant(Builtin::ThreadState, state);
            field(class, STATUS, 0, code);
            code.extend([W::GlobalGet(slot.index), W::RefEq]);
            if i > 0 {
                code.push(W::I32Or);
            }
        }
        code.push(W::If(BlockType::Empty));
        literal(label, linker, code);
        member(WAIT_LOCK, object, code);
        literal("\n", linker, code);
        code.push(W::End);
    }
    code.extend([W::End, W::End]);
    begin(OWNED_MONITORS, INDEX, code);
    nonnull(ITEM, linker, code);
    code.extend([
        W::LocalGet(ITEM),
        W::Call(virtual_call(HELD, "getLockedStackDepth", "()I", linker)?),
        W::LocalGet(ROW),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    line("\t-  locked ", linker, code);
    code.push(W::End);
    end(INDEX, code);
    end(ROW, code);
    array(STACK, code);
    code.extend([
        W::ArrayLen,
        W::I32Const(MAX_FRAMES),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    literal("\t...\n", linker, code);
    code.push(W::End);
    array(OWNED_SYNCHRONIZERS, code);
    code.extend([W::ArrayLen, W::If(BlockType::Empty)]);
    literal("\n\tNumber of locked synchronizers = ", linker, code);
    code.push(W::LocalGet(BUILDER));
    array(OWNED_SYNCHRONIZERS, code);
    code.extend([W::ArrayLen, W::Call(int), W::Drop]);
    literal("\n", linker, code);
    begin(OWNED_SYNCHRONIZERS, INDEX, code);
    line("\t- ", linker, code);
    end(INDEX, code);
    code.push(W::End);
    literal("\n", linker, code);
    code.extend([
        W::LocalGet(BUILDER),
        W::Call(virtual_call(
            Builtin::StringBuilder,
            "toString",
            STRING,
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
