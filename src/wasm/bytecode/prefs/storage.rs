//! Keep the Wasm tree (including node identity and listeners) across sync.
use super::*;
use crate::wasm::archive_runtime::Import;
const ERROR: Builtin = Builtin::Prefs(BackingStoreException);

pub(super) fn refresh<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    op: i32,
) -> Result<()> {
    let class = l.classes.load_builtin(MEMORY);
    let target = MethodRef {
        class: MEMORY.name().into(),
        name: "refresh".into(),
        descriptor: "(I)Z".into(),
    };
    c.extend([
        W::I32Const(op),
        W::Call(l.virtual_call(class, &target, false)?.0),
    ]);
    if op != 0 {
        c.push(W::Drop);
    }
    Ok(())
}

// Avoid allocating arrays or resolving a guest path on ordinary cache hits.
// Capture the epoch before consuming the snapshot so a racing tick is retried.
pub(super) fn poll<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const EPOCH: u32 = 11;
    let epoch = l.import(Import::PreferencesEpoch);
    field(class, EPOCH, 0, c);
    c.extend([
        W::Call(epoch),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::Call(epoch),
        W::StructSet {
            struct_type_index: class,
            field_index: EPOCH,
        },
        W::LocalGet(0),
    ]);
    refresh(l, c, 3)?;
    c.push(W::End);
    Ok(())
}

pub(super) fn change<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    method: Method,
) {
    let string = l.runtime_string();
    field(class, PATH, 0, c);
    c.push(cast(string));
    field(class, USER, 0, c);
    for (local, present) in [
        (1, !matches!(method, Method::RemoveNode)),
        (2, matches!(method, Method::Put)),
    ] {
        if present {
            c.extend([W::LocalGet(local), cast(string)]);
        } else {
            c.push(W::RefNull(wasm_encoder::HeapType::Concrete(string)));
        }
    }
    c.push(W::Call(l.import(Import::PreferencesChange)));
    if matches!(method, Method::RemoveNode) {
        reject_if(ERROR, l, c);
    } else {
        c.push(W::Drop);
    }
}

// op 0 opens a node, 1 merges local edits and reloads it, 2 discovers children,
// 3 takes a periodic snapshot if one is ready.
// A missing guest store leaves the original in-memory map intact.
pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    field(class, PATH, 0, c);
    c.push(cast(string));
    field(class, USER, 0, c);
    c.extend([
        W::LocalGet(1),
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::Call(l.import(Import::PreferencesRead)),
        W::LocalSet(3),
        W::LocalSet(2),
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::I32Const(2),
        W::I32LtU,
        W::I32And,
    ]);
    reject_if(ERROR, l, c);
    c.extend([
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::I32Const(1),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(class, VALUES, 0, c);
    c.extend([
        W::Call(virtual_call(MAP, "clear", "()V", l)?),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(2),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(2),
        cast(objects),
        W::LocalGet(4),
        W::ArrayGet(objects),
        W::Call(virtual_call(PREFS, "node", NODE, l)?),
        W::Drop,
        W::Else,
    ]);
    field(class, VALUES, 0, c);
    for offset in [0, 1] {
        c.extend([
            W::LocalGet(2),
            cast(objects),
            W::LocalGet(4),
            W::I32Const(offset),
            W::I32Add,
            W::ArrayGet(objects),
        ]);
    }
    c.extend([
        W::Call(virtual_call(MAP, "put", INSERT, l)?),
        W::Drop,
        W::End,
        W::LocalGet(4),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(1),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

pub(super) fn sync<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    flush: bool,
) -> Result<Vec<ValType>> {
    let custom = class == l.classes.load_builtin(BASE);
    if custom && flush {
        c.extend([W::LocalGet(0), W::Call(spi::call(l, "flushSpi", "()V")?)]);
    }
    if flush {
        field(class, REMOVED, 0, c);
        c.extend([W::If(BlockType::Empty), W::Return, W::End]);
    } else {
        check_live(class, l, c);
    }
    if !custom {
        c.push(W::LocalGet(0));
        refresh(l, c, 1)?;
    } else if !flush {
        c.extend([W::LocalGet(0), W::Call(spi::call(l, "syncSpi", "()V")?)]);
    }
    field(class, CHILDREN, 0, c);
    let iter = Builtin::Collections(Collection::Iterator);
    c.extend([
        W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
        W::Call(virtual_call(
            Builtin::Collections(Collection::Collection),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        W::Call(virtual_call(
            PREFS,
            if flush { "flush" } else { "sync" },
            "()V",
            l,
        )?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}
