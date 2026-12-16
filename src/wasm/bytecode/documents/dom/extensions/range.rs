//! Keep DOM node wrappers in the guest while editing their native tree.
use super::*;

pub(super) fn check_container<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    // Entity, DocumentType and Notation are not legal boundary containers.
    c.extend([
        W::I32Const((1 << 6) | (1 << 10) | (1 << 12)),
        W::I32Const(1),
        W::LocalGet(1),
        call(Node, "getNodeType", "()S", l)?,
        W::I32Shl,
        W::I32And,
        W::If(BlockType::Empty),
        NULL,
        NULL,
        NULL,
        W::I32Const(0),
        NULL,
        W::I32Const(2),
        W::StructNew(l.exception(Builtin::Document(RangeException))),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}

pub(super) fn points<R: Read + Seek>(k: u32, tmp: u32, l: &mut Linker<R>, c: &mut Code) {
    for i in [1, 3] {
        field(k, i, 0, c);
        c.push(W::LocalSet(tmp));
        native(instance(NodeImpl, l), tmp, c);
        field(k, i + 1, 0, c);
    }
}

pub(super) fn compare<R: Read + Seek>(
    k: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(2, l, c);
    // OpenJDK falls through to END_TO_END for any other short value.
    for how in [0, 1, 3, 2] {
        let first = if how == 0 || how == 3 { 1 } else { 3 };
        let source_start = how < 2;
        if how != 2 {
            c.extend([
                W::LocalGet(1),
                W::I32Const(how),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
        }
        field(k, first, 0, c);
        c.push(W::LocalSet(3));
        native(instance(NodeImpl, l), 3, c);
        field(k, first + 1, 0, c);
        c.extend([
            W::LocalGet(2),
            call(
                Range,
                if source_start {
                    "getStartContainer"
                } else {
                    "getEndContainer"
                },
                XML_NODE,
                l,
            )?,
            W::LocalSet(3),
        ]);
        native(instance(NodeImpl, l), 3, c);
        c.extend([
            W::LocalGet(2),
            call(
                Range,
                if source_start {
                    "getStartOffset"
                } else {
                    "getEndOffset"
                },
                "()I",
                l,
            )?,
            W::Call(l.import(Import::DomRangeCompare)),
            W::LocalTee(4),
            W::I32Const(-2),
            W::I32Eq,
        ]);
        guard(4, l, c);
        c.push(W::LocalGet(4));
        if how != 2 {
            c.extend([W::Return, W::End]);
        }
    }
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn edit<R: Read + Seek>(
    k: u32,
    op: i32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let arg = matches!(op, doc::RANGE_INSERT | doc::RANGE_SURROUND);
    let mut locals = if arg { vec![] } else { vec![PAYLOAD] };
    if arg {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    locals.push(PAYLOAD);
    locals.extend([ValType::I32; 8]);
    if matches!(
        op,
        doc::RANGE_CLONE | doc::RANGE_EXTRACT | doc::RANGE_DELETE
    ) {
        events::ranges::leaf_selection(k, op, l, c)?;
    }
    if op != doc::RANGE_CLONE {
        events::ranges::edit(k, op, l, c)?;
    }
    points(k, 2, l, c);
    c.push(W::I32Const(op));
    if arg {
        native(instance(NodeImpl, l), 1, c);
    } else {
        c.push(W::RefNull(RefType::EXTERNREF.heap_type));
    }
    if op == doc::RANGE_CLONE {
        locals.extend([PAYLOAD; 9]);
        c.push(W::Call(l.import(Import::DomRangeEdit)));
    } else {
        locals.extend([
            PAYLOAD,
            PAYLOAD,
            EXTERN,
            ValType::I32,
            ValType::I32,
            ValType::I32,
        ]);
        let scratch = if matches!(op, doc::RANGE_DELETE | doc::RANGE_EXTRACT) {
            12
        } else {
            6
        };
        locals.extend(std::iter::repeat_n(PAYLOAD, scratch));
        // A single live range only needs the returned start/end triples.
        field(k, NEXT, 0, c);
        c.push(W::RefIsNull);
        field(k, PREV, 0, c);
        c.extend([
            W::RefIsNull,
            W::I32And,
            W::I32Eqz,
            W::Call(l.import(Import::DomRangeEditTracked)),
            W::LocalSet(13),
        ]);
    }
    for slot in (3..=10).rev() {
        c.push(W::LocalSet(slot));
    }
    if op != doc::RANGE_CLONE {
        c.extend([
            W::LocalGet(13),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(k, 0, 0, c);
        c.push(W::LocalSet(11));
        field(instance(DocumentImpl, l), HEAD, 11, c);
        c.push(W::LocalSet(12));
        apply(11, true, l, c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        NULL,
        NULL,
        NULL,
        W::I32Const(0),
        NULL,
        W::I32Const(0),
        W::LocalGet(3),
        W::I32Sub,
        W::StructNew(l.exception(Builtin::Document(RangeException))),
        W::Throw(TAG),
        W::End,
        W::LocalGet(3),
        W::If(BlockType::Empty),
    ]);
    throw_dom([W::LocalGet(3)], l, c);
    c.push(W::End);
    if op != doc::RANGE_CLONE {
        for (slot, base) in [(1, 5), (3, 8)] {
            c.extend([W::LocalGet(base), W::LocalGet(base + 1)]);
            field(k, 0, 0, c);
            c.extend([W::Call(l.dom_node()), W::LocalSet(2)]);
            put(k, slot, W::LocalGet(2), c);
            put(k, slot + 1, W::LocalGet(base + 2), c);
        }
    }
    if matches!(op, doc::RANGE_CLONE | doc::RANGE_EXTRACT) {
        c.extend([W::I32Const(doc::XML_FRAGMENT), W::LocalGet(4)]);
        field(k, 0, 0, c);
        c.push(W::Call(l.dom_node()));
    }
    Ok(locals)
}

// Keep the document's active ranges in the guest. No host roots or integer
// identities are needed, and detach unlinks a range in constant time.
pub(super) const HEAD: u32 = 6;
pub(super) const NEXT: u32 = 6;
const PREV: u32 = 7;

fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

pub(super) fn create<R: Read + Seek>(clone: bool, l: &mut Linker<R>, c: &mut Code) -> Vec<ValType> {
    let document = instance(DocumentImpl, l);
    let range = instance(RangeImpl, l);
    if clone {
        field(range, 0, 0, c);
    } else {
        c.push(W::LocalGet(0));
    }
    c.push(W::LocalSet(1));
    if clone {
        for i in 0..5 {
            field(range, i, 0, c);
        }
    } else {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(1),
            W::I32Const(0),
            W::LocalGet(1),
            W::I32Const(0),
        ]);
    }
    c.push(W::I32Const(0));
    field(document, HEAD, 1, c);
    c.extend([
        W::LocalTee(2),
        NULL,
        W::StructNew(range),
        W::LocalSet(3),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        cast(range),
        W::LocalGet(3),
        store(range, PREV),
        W::End,
        W::LocalGet(1),
        cast(document),
        W::LocalGet(3),
        store(document, HEAD),
        W::LocalGet(3),
    ]);
    vec![PAYLOAD; 3]
}

pub(super) fn detach<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Vec<ValType> {
    let document = instance(DocumentImpl, l);
    let range = instance(RangeImpl, l);
    field(range, NEXT, 0, c);
    c.push(W::LocalSet(1));
    field(range, PREV, 0, c);
    c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
    field(range, 0, 0, c);
    c.extend([
        cast(document),
        W::LocalGet(1),
        store(document, HEAD),
        W::Else,
        W::LocalGet(2),
        cast(range),
        W::LocalGet(1),
        store(range, NEXT),
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(range),
        W::LocalGet(2),
        store(range, PREV),
        W::End,
    ]);
    put(range, NEXT, NULL, c);
    put(range, PREV, NULL, c);
    put(range, 5, W::I32Const(1), c);
    vec![PAYLOAD; 2]
}

pub(in crate::wasm::bytecode::documents::dom) fn text_changed<R: Read + Seek>(
    op: i32,
    cursor: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let range = instance(RangeImpl, l);
    let document = instance(DocumentImpl, l);
    let node = instance(NodeImpl, l);
    let offset = cursor + 1;
    let inserted = cursor + 2;
    let splice = matches!(
        op,
        doc::DOM_INSERT_DATA | doc::DOM_DELETE_DATA | doc::DOM_REPLACE_DATA
    );
    locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
    // Xerces only adjusts character offsets on TEXT_NODE (not CDATA).
    c.push(W::Block(BlockType::Empty));
    field(node, doc::DOM_OWNER_FIELD as u32, 0, c);
    c.extend([W::LocalTee(cursor), W::RefIsNull, W::BrIf(0)]);
    field(document, HEAD, cursor, c);
    c.extend([
        W::LocalTee(cursor),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(0),
        call(Node, "getNodeType", "()S", l)?,
        W::I32Const(3),
        W::I32Ne,
        W::BrIf(0),
    ]);
    if op == doc::DOM_APPEND_DATA {
        c.extend([W::LocalGet(1), W::RefIsNull, W::BrIf(0)]);
    }
    if matches!(op, doc::DOM_INSERT_DATA | doc::DOM_REPLACE_DATA) {
        let value = if op == doc::DOM_INSERT_DATA { 2 } else { 3 };
        c.extend([
            W::LocalGet(value),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(4),
            W::Else,
        ]);
        string_chars(value, false, l, c)?;
        c.extend([W::ArrayLen, W::End, W::LocalSet(inserted)]);
    }
    c.push(W::Loop(BlockType::Empty));
    for side in [1, 3] {
        field(range, side, cursor, c);
        c.extend([W::LocalGet(0), W::RefEq, W::If(BlockType::Empty)]);
        if splice {
            field(range, side + 1, cursor, c);
            c.extend([
                W::LocalTee(offset),
                W::LocalGet(1),
                W::I32GtU,
                W::If(BlockType::Empty),
                W::LocalGet(cursor),
                cast(range),
            ]);
            // Replacement deletes first. Points inside the deleted interval
            // stay at its start and do not move when new text is inserted.
            if op != doc::DOM_INSERT_DATA {
                c.extend([
                    W::LocalGet(offset),
                    W::LocalGet(1),
                    W::I32Sub,
                    W::LocalGet(2),
                    W::I32LeU,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(offset),
                    W::LocalGet(2),
                    W::I32Sub,
                    W::LocalGet(inserted),
                    W::I32Add,
                    W::End,
                ]);
            } else {
                c.extend([W::LocalGet(offset), W::LocalGet(inserted), W::I32Add]);
            }
            c.extend([store(range, side + 1), W::End]);
        } else {
            c.extend([
                W::LocalGet(cursor),
                cast(range),
                W::I32Const(0),
                store(range, side + 1),
            ]);
        }
        c.push(W::End);
    }
    field(range, NEXT, cursor, c);
    c.extend([
        W::LocalTee(cursor),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

// The caller has pushed the mutation operands. Pass a tracking
// flag so documents without live ranges need no extra walk or allocation.
pub(in crate::wasm::bytecode::documents::dom) fn mutate<R: Read + Seek>(
    operation: Import,
    status: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    locals.extend([
        PAYLOAD,
        PAYLOAD,
        EXTERN,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ]);
    begin_mutation(operation, status, l, c);
    apply(status + 1, false, l, c);
}

// Multiple phases of a single edit share the same scratch locals.
pub(super) fn begin_mutation<R: Read + Seek>(
    operation: Import,
    status: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    let document = instance(DocumentImpl, l);
    let node = instance(NodeImpl, l);
    let owner = status + 1;
    let cursor = status + 2;
    let change = status + 3;
    owner_document(node, NodeImpl, l, c);
    c.extend([
        W::LocalTee(owner),
        W::RefTestNonNull(HeapType::Concrete(document)),
        W::If(BlockType::Empty),
    ]);
    field(document, HEAD, owner, c);
    c.extend([
        W::LocalSet(cursor),
        W::End,
        W::LocalGet(cursor),
        W::RefIsNull,
        W::I32Eqz,
        W::Call(l.import(operation)),
        W::LocalSet(change),
        W::LocalSet(status),
    ]);
    // Bulk edits return the replaceWholeText retention flag.
    if matches!(operation, Import::DomRangeMutate) {
        c.extend([W::LocalGet(status), W::If(BlockType::Empty)]);
        throw_dom([W::LocalGet(status)], l, c);
        c.push(W::End);
    }
}

// Java can detach the previous head range during an insertion callback.
pub(super) fn finish_mutation<R: Read + Seek>(status: u32, l: &mut Linker<R>, c: &mut Code) {
    let owner = status + 1;
    c.extend([
        W::LocalGet(owner + 2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(instance(DocumentImpl, l), HEAD, owner, c);
    c.push(W::LocalSet(owner + 1));
    apply(owner, false, l, c);
    c.push(W::End);
}

// Apply a native change log to all active guest ranges. The editing range
// receives its own new endpoints separately from the range-edit operation.
fn apply<R: Read + Seek>(owner: u32, skip_receiver: bool, l: &mut Linker<R>, c: &mut Code) {
    let range = instance(RangeImpl, l);
    let node = instance(NodeImpl, l);
    let cursor = owner + 1;
    let change = owner + 2;
    let kind = owner + 3;
    let id = owner + 4;
    let offset = owner + 5;
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    if skip_receiver {
        c.extend([
            W::LocalGet(cursor),
            W::LocalGet(0),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    for side in [1, 3] {
        c.extend([W::LocalGet(change), W::RefAsNonNull]);
        field(range, side, cursor, c);
        c.extend([
            cast(node),
            W::StructGet {
                struct_type_index: node,
                field_index: doc::DOM_HANDLE_FIELD as u32,
            },
            W::RefAsNonNull,
        ]);
        field(range, side + 1, cursor, c);
        c.extend([
            W::Call(l.import(Import::DomRangeAdjust)),
            W::LocalSet(offset),
            W::LocalSet(id),
            W::LocalTee(kind),
            W::If(BlockType::Empty),
            W::LocalGet(cursor),
            cast(range),
            W::LocalGet(kind),
            W::LocalGet(id),
            W::LocalGet(owner),
            W::Call(l.dom_node()),
            store(range, side),
            W::End,
            W::LocalGet(cursor),
            cast(range),
            W::LocalGet(offset),
            store(range, side + 1),
        ]);
    }
    if skip_receiver {
        c.push(W::End);
    }
    field(range, NEXT, cursor, c);
    c.extend([W::LocalSet(cursor), W::Br(0), W::End, W::End]);
}
