//! Copy partially selected ancestors on both sides of the common ancestor.
//! Move fully selected siblings in the order visible to mutation listeners.
use super::*;

const LAST: u32 = 23;
const COMMON: u32 = 24;
const LEFT: u32 = 25;
const RIGHT: u32 = 26;
const PART: u32 = 27;
const SHELL: u32 = 28;

fn push<R: Read + Seek>(
    parent: u32,
    child: u32,
    front: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([W::LocalGet(parent), W::LocalGet(child)]);
    if front {
        c.extend([
            W::LocalGet(parent),
            node("getFirstChild", l)?,
            call(Node, "insertBefore", NODE_ARGS, l)?,
        ]);
    } else {
        c.push(call(Node, "appendChild", NODE_ARG, l)?);
    }
    c.push(W::Drop);
    Ok(())
}

// The node immediately outside a selection is a stable stop marker even
// as preceding siblings are removed. NodeList.item returns null at either edge.
fn child_at<R: Read + Seek>(
    parent: u32,
    offset: u32,
    previous: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::LocalGet(parent),
        call(Node, "getChildNodes", NODES, l)?,
        W::LocalGet(offset),
    ]);
    if previous {
        c.extend([W::I32Const(1), W::I32Sub]);
    }
    c.push(call(NodeList, "item", "(I)Lorg/w3c/dom/Node;", l)?);
    Ok(())
}

fn adjacent<R: Read + Seek>(reverse: bool, l: &mut Linker<R>) -> Result<W<'static>> {
    node(
        if reverse {
            "getPreviousSibling"
        } else {
            "getNextSibling"
        },
        l,
    )
}

// CURRENT is the first selected child. Walk backwards on the right and
// prepend each node to keep the extracted fragment in document order.
fn transfer<R: Read + Seek>(
    stop: Option<u32>,
    out: u32,
    reverse: bool,
    keep: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    if let Some(stop) = stop {
        c.extend([
            W::LocalGet(CURRENT),
            W::LocalGet(stop),
            W::RefEq,
            W::BrIf(1),
        ]);
    }
    c.extend([
        W::LocalGet(CURRENT),
        adjacent(reverse, l)?,
        W::LocalSet(NEXT),
    ]);
    if keep {
        push(out, CURRENT, reverse, l, c)?;
    } else {
        c.extend([
            W::LocalGet(CURRENT),
            node("getParentNode", l)?,
            W::LocalSet(PARENT),
        ]);
        bulk::remove(PARENT, CURRENT, l, c)?;
    }
    c.extend([
        W::LocalGet(NEXT),
        W::LocalSet(CURRENT),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn boundary<R: Read + Seek>(left: bool, keep: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (leaf, offset, root) = if left {
        (START, OFFSET, LEFT)
    } else {
        (LAST, END, RIGHT)
    };
    bulk::text(leaf, l, c);
    c.push(W::If(BlockType::Empty));
    Mutation::value(leaf, l, c)?;
    c.extend([
        W::LocalTee(OLD),
        W::I32Const(0),
        W::LocalGet(offset),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(PREFIX),
        W::LocalGet(OLD),
        W::LocalGet(offset),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(TAIL),
        W::LocalGet(leaf),
        W::LocalGet(if left { PREFIX } else { TAIL }),
        call(Node, "setNodeValue", SET_STRING, l)?,
    ]);
    if keep {
        c.extend([
            W::LocalGet(DOC),
            W::LocalGet(if left { TAIL } else { PREFIX }),
            bulk::create_text(l)?,
            W::LocalSet(PART),
        ]);
    }
    c.push(W::Else);
    if keep {
        c.extend([
            W::LocalGet(leaf),
            W::I32Const(0),
            call(Node, "cloneNode", "(Z)Lorg/w3c/dom/Node;", l)?,
            W::LocalSet(PART),
        ]);
    }
    child_at(leaf, offset, !left, l, c)?;
    c.push(W::LocalSet(CURRENT));
    transfer(None, PART, !left, keep, l, c)?;
    c.push(W::End);
    c.extend([
        W::LocalGet(leaf),
        W::LocalSet(PARENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PARENT),
        W::LocalGet(root),
        W::RefEq,
        W::BrIf(1),
        W::LocalGet(PARENT),
        node("getParentNode", l)?,
        W::LocalSet(OLD),
    ]);
    if keep {
        c.extend([
            W::LocalGet(OLD),
            W::I32Const(0),
            call(Node, "cloneNode", "(Z)Lorg/w3c/dom/Node;", l)?,
            W::LocalSet(SHELL),
        ]);
        push(SHELL, PART, false, l, c)?;
    }
    c.extend([
        W::LocalGet(PARENT),
        adjacent(!left, l)?,
        W::LocalSet(CURRENT),
    ]);
    transfer(None, SHELL, !left, keep, l, c)?;
    if keep {
        c.extend([W::LocalGet(SHELL), W::LocalSet(PART)]);
    }
    c.extend([
        W::LocalGet(OLD),
        W::LocalSet(PARENT),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if keep {
        push(FRAGMENT, PART, false, l, c)?;
    }
    Ok(())
}

pub(super) fn edit<R: Read + Seek>(
    k: u32,
    keep: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    // Two surrounding blocks here: the distinct-container branch and
    // the observed editor. Fall through to native validation before edits.
    field(k, 3, 0, c);
    c.push(W::LocalSet(LAST));
    supported(LAST, l, c);
    c.extend([
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        call(Range, "getCommonAncestorContainer", XML_NODE, l)?,
        W::LocalTee(COMMON),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    for (leaf, offset, root) in [(START, OFFSET, LEFT), (LAST, END, RIGHT)] {
        c.extend([
            W::LocalGet(leaf),
            W::LocalGet(COMMON),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        // An endpoint on the common ancestor has no partial branch.
        child_at(leaf, offset, leaf == START, l, c)?;
        c.extend([
            W::LocalSet(root),
            W::Else,
            W::LocalGet(leaf),
            W::LocalSet(root),
            W::Loop(BlockType::Empty),
            W::LocalGet(root),
            node("getParentNode", l)?,
            W::LocalTee(PARENT),
            W::LocalGet(COMMON),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(PARENT),
            W::LocalSet(root),
            W::Br(1),
            W::End,
            W::End,
            W::End,
        ]);
    }
    if keep {
        c.extend([
            W::LocalGet(DOC),
            call(Document, "createDocumentFragment", FRAG, l)?,
            W::LocalSet(FRAGMENT),
        ]);
    }
    // With an ancestor start, process the right branch first and then
    // walk back towards the start. Otherwise work from left to right.
    c.extend([
        W::LocalGet(START),
        W::LocalGet(COMMON),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    boundary(true, keep, l, c)?;
    c.extend([W::LocalGet(LEFT), adjacent(false, l)?, W::LocalSet(CURRENT)]);
    transfer(Some(RIGHT), FRAGMENT, false, keep, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(LAST),
        W::LocalGet(COMMON),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    boundary(false, keep, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(START),
        W::LocalGet(COMMON),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(RIGHT),
        adjacent(true, l)?,
        W::LocalSet(CURRENT),
    ]);
    transfer(Some(LEFT), FRAGMENT, true, keep, l, c)?;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(RIGHT),
        call(Range, "setEndBefore", NODE_VOID, l)?,
    ]);
    copy(k, 3, 1, c);
    copy(k, 4, 2, c);
    c.extend([
        W::Else,
        W::LocalGet(0),
        W::LocalGet(LEFT),
        call(Range, "setStartAfter", NODE_VOID, l)?,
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
