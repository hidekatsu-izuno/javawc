//! Execute observed range edits through ordinary DOM operations so callbacks
//! see each intermediate tree. The native editor handles unobserved trees
//! and unsupported boundary combinations.
use super::*;
mod branches;

// Reuse the range editor's scratch space before the native fallback.
const START: u32 = 2;
const OFFSET: u32 = 3;
const END: u32 = 4;
const COUNT: u32 = 5;
const DOC: u32 = 11;
const FRAGMENT: u32 = 12;
const CURRENT: u32 = 17;
const NEXT: u32 = 18;
const PARENT: u32 = 19;
const TAIL: u32 = 20;
const OLD: u32 = 21;
const PREFIX: u32 = 22;
const FRAG: &str = "()Lorg/w3c/dom/DocumentFragment;";
const NODE_VOID: &str = "(Lorg/w3c/dom/Node;)V";

fn item<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(START),
        call(Node, "getChildNodes", NODES, l)?,
        W::LocalGet(OFFSET),
        call(NodeList, "item", "(I)Lorg/w3c/dom/Node;", l)?,
    ]);
    Ok(())
}

fn length<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(PARENT),
        call(Node, "getChildNodes", NODES, l)?,
        call(NodeList, "getLength", "()I", l)?,
    ]);
    Ok(())
}

fn extract<R: Read + Seek>(k: u32, keep: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    if keep {
        c.extend([
            W::LocalGet(DOC),
            call(Document, "createDocumentFragment", FRAG, l)?,
            W::LocalSet(FRAGMENT),
        ]);
    }
    c.extend([
        W::LocalGet(END),
        W::LocalGet(OFFSET),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::If(BlockType::Empty),
    ]);
    bulk::text(START, l, c);
    c.push(W::If(BlockType::Empty));
    if keep {
        c.extend([
            W::LocalGet(DOC),
            W::LocalGet(START),
            W::LocalGet(OFFSET),
            W::LocalGet(COUNT),
            call(CharacterData, "substringData", "(II)Ljava/lang/String;", l)?,
            bulk::create_text(l)?,
            W::LocalSet(CURRENT),
        ]);
    }
    c.extend([
        W::LocalGet(START),
        W::LocalGet(OFFSET),
        W::LocalGet(COUNT),
        call(CharacterData, "deleteData", "(II)V", l)?,
    ]);
    if keep {
        c.extend([
            W::LocalGet(FRAGMENT),
            W::LocalGet(CURRENT),
            call(Node, "appendChild", NODE_ARG, l)?,
            W::Drop,
        ]);
    }
    c.push(W::Else);
    item(l, c)?;
    c.extend([
        W::LocalSet(CURRENT),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        node("getNextSibling", l)?,
        W::LocalSet(NEXT),
    ]);
    // Moving the actual node into the fragment preserves Java identity.
    if keep {
        c.extend([
            W::LocalGet(FRAGMENT),
            W::LocalGet(CURRENT),
            call(Node, "appendChild", NODE_ARG, l)?,
            W::Drop,
        ]);
    } else {
        bulk::remove(START, CURRENT, l, c)?;
    }
    c.extend([
        W::LocalGet(NEXT),
        W::LocalSet(CURRENT),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    copy(k, 1, 3, c);
    copy(k, 2, 4, c);
    c.push(W::End);
    if keep {
        c.push(W::LocalGet(FRAGMENT));
    }
    c.push(W::Return);
    Ok(())
}

fn surround<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    // Reject an ancestor as wrapper before extracting any nodes.
    c.extend([
        W::LocalGet(START),
        W::LocalSet(CURRENT),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::LocalGet(1),
        W::RefEq,
    ]);
    guard(doc::DOM_HIERARCHY_ERR, l, c);
    c.extend([
        W::LocalGet(CURRENT),
        node("getParentNode", l)?,
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(0),
        call(Range, "extractContents", FRAG, l)?,
        W::LocalSet(FRAGMENT),
        W::LocalGet(0),
        W::LocalGet(1),
        call(Range, "insertNode", NODE_VOID, l)?,
        W::LocalGet(1),
        W::LocalGet(FRAGMENT),
        call(Node, "appendChild", NODE_ARG, l)?,
        W::Drop,
        W::LocalGet(0),
        W::LocalGet(1),
        call(Range, "selectNode", NODE_VOID, l)?,
        W::Return,
    ]);
    Ok(())
}

// A range split preserves the offsets in the original text until both
// insertions complete. A public setNodeValue would reset all of them.
fn split<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(START),
        call(Node, "getNodeValue", STRING, l)?,
        W::LocalTee(OLD),
        W::I32Const(0),
        W::LocalGet(OFFSET),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(PREFIX),
        W::LocalGet(DOC),
        W::LocalGet(OLD),
        W::LocalGet(OFFSET),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        bulk::create_text(l)?,
        W::LocalSet(TAIL),
    ]);
    native(instance(NodeImpl, l), START, c);
    c.extend([W::I32Const(doc::DOM_SET_NODE_VALUE), NULL_CHARS, NULL_CHARS]);
    string_chars(PREFIX, false, l, c)?;
    c.extend([W::Call(l.import(Import::DomSet)), W::Drop]);
    Mutation::send(
        START,
        "DOMCharacterDataModified",
        [
            NULL,
            W::LocalGet(OLD),
            W::LocalGet(PREFIX),
            NULL,
            W::I32Const(0),
        ],
        l,
        c,
    )?;
    Mutation::subtree(START, l, c)
}

fn adjust_split<R: Read + Seek>(k: u32, l: &mut Linker<R>, c: &mut Code) {
    field(k, 3, 0, c);
    c.extend([
        W::LocalGet(START),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(END),
        W::LocalGet(OFFSET),
        W::I32Sub,
        W::LocalSet(END),
    ]);
    put(k, 3, W::LocalGet(TAIL), c);
    put(k, 4, W::LocalGet(END), c);
    c.push(W::End);
    field(instance(DocumentImpl, l), range::HEAD, DOC, c);
    c.extend([
        W::LocalSet(CURRENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(CURRENT),
        W::LocalGet(0),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    for side in [1, 3] {
        field(k, side, CURRENT, c);
        c.extend([W::LocalGet(START), W::RefEq]);
        field(k, side + 1, CURRENT, c);
        c.extend([
            W::LocalTee(END),
            W::LocalGet(OFFSET),
            W::I32GtS,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(END),
            W::LocalGet(OFFSET),
            W::I32Sub,
            W::LocalSet(END),
        ]);
        set(k, CURRENT, side, W::LocalGet(TAIL), c);
        set(k, CURRENT, side + 1, W::LocalGet(END), c);
        c.push(W::End);
    }
    c.push(W::End);
    field(k, range::NEXT, CURRENT, c);
    c.extend([W::LocalSet(CURRENT), W::Br(0), W::End, W::End]);
}

fn insert<R: Read + Seek>(k: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    bulk::text(START, l, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(START),
        node("getParentNode", l)?,
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(START),
        node("getNextSibling", l)?,
        W::LocalSet(NEXT),
        W::Else,
        W::LocalGet(START),
        W::LocalSet(PARENT),
    ]);
    item(l, c)?;
    c.extend([W::LocalSet(NEXT), W::End]);
    // Validate before shortening a text node.
    let base = instance(NodeImpl, l);
    native(base, PARENT, c);
    c.push(W::I32Const(doc::DOM_INSERT | doc::DOM_CHECK_ONLY));
    native(base, 1, c);
    c.extend([
        W::LocalGet(NEXT),
        W::RefIsNull,
        W::If(BlockType::Result(EXTERN)),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::Else,
    ]);
    native(base, NEXT, c);
    c.extend([W::End, W::Call(l.import(Import::DomMutate)), W::BrIf(0)]);
    length(l, c)?;
    c.push(W::LocalSet(COUNT));
    bulk::text(START, l, c);
    c.push(W::If(BlockType::Empty));
    split(l, c)?;
    c.push(W::End);
    for child in [1, TAIL] {
        c.extend([
            W::LocalGet(child),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(PARENT),
            W::LocalGet(child),
            W::LocalGet(NEXT),
            call(Node, "insertBefore", NODE_ARGS, l)?,
            W::Drop,
            W::End,
        ]);
    }
    field(k, 3, 0, c);
    c.extend([
        W::LocalGet(PARENT),
        W::RefEq,
        W::LocalGet(END),
        W::I32Eqz,
        W::I32Eqz,
        W::LocalGet(TAIL),
        W::RefIsNull,
        W::I32Eqz,
        W::I32Or,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    length(l, c)?;
    c.extend([
        W::LocalGet(COUNT),
        W::I32Sub,
        W::LocalGet(END),
        W::I32Add,
        W::LocalSet(END),
    ]);
    put(k, 4, W::LocalGet(END), c);
    c.extend([
        W::End,
        W::LocalGet(TAIL),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    adjust_split(k, l, c);
    c.extend([W::End, W::Return]);
    Ok(())
}

fn non_text_leaf<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) {
    for class in [CDataImpl, CommentImpl, ProcessingInstructionImpl] {
        c.extend([
            W::LocalGet(local),
            W::RefTestNonNull(HeapType::Concrete(instance(class, l))),
        ]);
    }
    c.extend([W::I32Or, W::I32Or]);
}

fn supported<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) {
    non_text_leaf(local, l, c);
    for class in [ElementImpl, FragmentImpl, DocumentImpl, AttrImpl, TextImpl] {
        c.extend([
            W::LocalGet(local),
            W::RefTestNonNull(HeapType::Concrete(instance(class, l))),
            W::I32Or,
        ]);
    }
}

// Xerces validates offsets in character units but traverses a same-container
// selection on a non-Text leaf as whole siblings, beginning at the leaf.
pub(in crate::wasm::bytecode::documents::dom::extensions) fn leaf_selection<R: Read + Seek>(
    k: u32,
    op: i32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let keep = op != doc::RANGE_DELETE;
    c.push(W::Block(BlockType::Empty));
    same(k, c);
    c.extend([W::I32Eqz, W::BrIf(0)]);
    field(k, 1, 0, c);
    c.push(W::LocalSet(CURRENT));
    non_text_leaf(CURRENT, l, c);
    c.extend([W::I32Eqz, W::BrIf(0)]);
    field(k, 4, 0, c);
    field(k, 2, 0, c);
    c.extend([W::I32Sub, W::LocalTee(COUNT), W::I32Eqz, W::BrIf(0)]);
    if keep {
        field(k, 0, 0, c);
        c.extend([
            call(Document, "createDocumentFragment", FRAG, l)?,
            W::LocalSet(FRAGMENT),
        ]);
    }
    c.push(W::Loop(BlockType::Empty));
    nonnull(CURRENT, l, c);
    c.extend([
        W::LocalGet(CURRENT),
        node("getNextSibling", l)?,
        W::LocalSet(NEXT),
    ]);
    if keep {
        c.extend([W::LocalGet(FRAGMENT), W::LocalGet(CURRENT)]);
        if op == doc::RANGE_CLONE {
            c.extend([
                W::I32Const(1),
                call(Node, "cloneNode", "(Z)Lorg/w3c/dom/Node;", l)?,
            ]);
        }
        c.extend([call(Node, "appendChild", NODE_ARG, l)?, W::Drop]);
    } else {
        c.extend([
            W::LocalGet(CURRENT),
            node("getParentNode", l)?,
            W::LocalSet(PARENT),
        ]);
        nonnull(PARENT, l, c);
        bulk::remove(PARENT, CURRENT, l, c)?;
    }
    c.extend([
        W::LocalGet(NEXT),
        W::LocalSet(CURRENT),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::BrIf(0),
        W::End,
    ]);
    if op != doc::RANGE_CLONE {
        copy(k, 1, 3, c);
        copy(k, 2, 4, c);
    }
    if keep {
        c.push(W::LocalGet(FRAGMENT));
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode::documents::dom::extensions) fn edit<R: Read + Seek>(
    k: u32,
    op: i32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    field(k, 0, 0, c);
    c.push(W::LocalSet(DOC));
    field(instance(DocumentImpl, l), OBSERVED, DOC, c);
    c.extend([W::I32Eqz, W::BrIf(0)]);
    field(k, 1, 0, c);
    c.push(W::LocalSet(START));
    supported(START, l, c);
    c.extend([W::I32Eqz, W::BrIf(0)]);
    if op == doc::RANGE_SURROUND {
        // Only a Text node can be partially wrapped. Both ends must
        // resolve to the same parent before any extraction is attempted.
        field(k, 3, 0, c);
        c.push(W::LocalSet(NEXT));
        supported(NEXT, l, c);
        c.extend([W::I32Eqz, W::BrIf(0)]);
        for local in [START, NEXT] {
            bulk::text(local, l, c);
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(local),
                node("getParentNode", l)?,
                W::Else,
                W::LocalGet(local),
                W::End,
            ]);
        }
        c.extend([W::RefEq, W::I32Eqz, W::BrIf(0)]);
    }
    if matches!(op, doc::RANGE_INSERT | doc::RANGE_SURROUND) {
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(instance(ElementImpl, l))),
        ]);
        if op == doc::RANGE_INSERT {
            for class in [FragmentImpl, CharacterDataImpl, ProcessingInstructionImpl] {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(instance(class, l))),
                    W::I32Or,
                ]);
            }
        }
        c.extend([
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(1),
            W::LocalGet(START),
            W::RefEq,
            W::BrIf(0),
            W::LocalGet(1),
            call(Node, "getOwnerDocument", DOCUMENT, l)?,
            W::LocalGet(DOC),
            W::RefEq,
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    field(k, 2, 0, c);
    c.push(W::LocalSet(OFFSET));
    field(k, 4, 0, c);
    c.push(W::LocalSet(END));
    match op {
        doc::RANGE_INSERT => insert(k, l, c)?,
        doc::RANGE_SURROUND => surround(l, c)?,
        _ => {
            same(k, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            branches::edit(k, op == doc::RANGE_EXTRACT, l, c)?;
            c.push(W::End);
            extract(k, op == doc::RANGE_EXTRACT, l, c)?;
        }
    }
    c.push(W::End);
    Ok(())
}
