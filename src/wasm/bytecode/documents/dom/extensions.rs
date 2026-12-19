//! DOM extensions keep Java references in the guest so filters can call back
//! into the document without taking the native tree lock.
use super::super::virtual_call;
use super::*;
use Direction::*;
pub(super) mod events;
mod load_save;
pub(in crate::wasm::bytecode::documents) use load_save::filter_event;
pub(super) mod range;
mod registry;
use crate::wasm::bytecode::Code;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Direction {
    NextNode,
    PreviousNode,
    FirstChild,
    LastChild,
    NextSibling,
    PreviousSibling,
    ParentNode,
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Action {
    Document,
    Around(u32),
    Provider,
    Registry(bool),
    AddSource,
    List(bool),
    Feature(bool),
    MakeEvent,
    Listen(bool),
    Dispatch,
    Init(bool),
    Stop(u32),
    LSConfig,
    Abort,
    ParseContext,
    Uri(bool),
    Parser,
    Sync,
    Parse,
    Serialize,
    Write,
    New(Class),
    Get(u32),
    Set(u32),
    Abstract,
    Cursor(Class),
    Current,
    Move(Direction),
    Detach(u32),
    CreateRange,
    ComparePoints,
    Edit(i32),
    Collapsed,
    Collapse,
    Clone,
    Contents,
    Ancestor,
    Boundary(bool),
    Text,
}

fn put(class: u32, i: u32, value: W<'static>, code: &mut Code) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: i,
        },
    ]);
}
fn copy(class: u32, from: u32, to: u32, code: &mut Code) {
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, from, 0, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: to,
    });
}
fn guard<R: Read + Seek>(err: i32, l: &mut Linker<R>, c: &mut Code) {
    c.push(W::If(BlockType::Empty));
    throw_dom([W::I32Const(err)], l, c);
    c.push(W::End);
}
fn call<R: Read + Seek>(
    class: Class,
    name: &str,
    d: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(Builtin::Document(class), name, d, l)?))
}
fn node<R: Read + Seek>(name: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    call(Node, name, XML_NODE, l)
}
fn same(class: u32, code: &mut Code) {
    for i in [1, 3] {
        field(class, i, 0, code);
    }
    code.push(W::RefEq);
}
impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        k: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        if owner == RangeImpl || owner == IteratorImpl && matches!(self, Self::Move(_)) {
            field(k, if owner == RangeImpl { 5 } else { 6 }, 0, c);
            guard(11, l, c);
        }
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Provider => registry::provider(1, l, c),
            Self::AddSource | Self::Registry(_) | Self::List(_) | Self::Feature(_) => {
                return registry::emit(self, k, l, c);
            }
            Self::MakeEvent | Self::Listen(_) | Self::Dispatch | Self::Init(_) | Self::Stop(_) => {
                return events::emit(self, k, l, c);
            }
            Self::LSConfig
            | Self::Abort
            | Self::ParseContext
            | Self::Uri(_)
            | Self::Parser
            | Self::Sync
            | Self::Parse
            | Self::Write
            | Self::Serialize => {
                return load_save::emit(self, k, l, c);
            }
            Self::New(SerializerLSImpl) => c.extend([
                W::Call(l.string_literal(&[10]).1),
                NULL,
                NULL,
                W::StructNew(instance(SerializerLSImpl, l)),
            ]),
            Self::New(t) => c.push(W::StructNewDefault(instance(t, l))),
            Self::Get(i) => field(k, i, 0, c),
            Self::Set(i) => put(k, i, W::LocalGet(1), c),
            Self::Detach(5) => return Ok(range::detach(l, c)),
            Self::Detach(i) => {
                put(k, i, W::I32Const(1), c);
                put(k, 7, W::RefNull(RefType::EXTERNREF.heap_type), c);
            }
            Self::Cursor(t) => {
                c.extend([W::LocalGet(1), W::RefIsNull]);
                guard(9, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Const(0),
                ]);
                if t == IteratorImpl {
                    let base = instance(NodeImpl, l);
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(base)),
                        W::If(BlockType::Result(EXTERN)),
                    ]);
                    native(base, 1, c);
                    c.extend([
                        W::Call(l.import(Import::DomIteratorNew)),
                        W::Else,
                        W::RefNull(RefType::EXTERNREF.heap_type),
                        W::End,
                    ]);
                }
                c.push(W::StructNew(instance(t, l)));
            }
            Self::Current => {
                c.extend([W::LocalGet(1), W::RefIsNull]);
                guard(9, l, c);
                put(k, 4, W::LocalGet(1), c);
            }
            Self::Move(d) => return traverse(k, owner == IteratorImpl, d, l, c),
            Self::ComparePoints => return range::compare(k, l, c),
            Self::Edit(op) => return range::edit(k, op, l, c),
            Self::CreateRange => return Ok(range::create(false, l, c)),
            Self::Collapsed => {
                same(k, c);
                field(k, 2, 0, c);
                field(k, 4, 0, c);
                c.extend([W::I32Eq, W::I32And]);
            }
            Self::Collapse => {
                c.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                copy(k, 1, 3, c);
                copy(k, 2, 4, c);
                c.push(W::Else);
                copy(k, 3, 1, c);
                copy(k, 4, 2, c);
                c.push(W::End);
            }
            Self::Clone => return Ok(range::create(true, l, c)),
            Self::Ancestor => {
                locals.extend([PAYLOAD; 2]);
                field(k, 1, 0, c);
                c.extend([W::LocalSet(1), W::Loop(BlockType::Empty)]);
                field(k, 3, 0, c);
                c.extend([
                    W::LocalSet(2),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    node("getParentNode", l)?,
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                    W::LocalGet(1),
                    node("getParentNode", l)?,
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                    NULL,
                ]);
            }
            Self::Contents | Self::Boundary(_) => {
                nonnull(1, l, c);
                range::check_container(l, c)?;
                field(k, 0, 0, c);
                c.extend([W::LocalGet(1), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
                field(k, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    call(Node, "getOwnerDocument", DOCUMENT, l)?,
                    W::RefEq,
                    W::I32Eqz,
                ]);
                guard(4, l, c);
                c.push(W::End);
                if let Self::Boundary(start) = self {
                    length(l, c)?;
                    c.extend([W::LocalGet(2), W::I32LtU]);
                    guard(1, l, c);
                    let (a, b) = if start { (1, 3) } else { (3, 1) };
                    put(k, a, W::LocalGet(1), c);
                    put(k, a + 1, W::LocalGet(2), c);
                    locals.push(PAYLOAD);
                    range::points(k, 3, l, c);
                    c.extend([
                        W::Call(l.import(Import::DomRangeCompare)),
                        // Only -1 (ordered) and 0 (equal) preserve both ends.
                        // A disconnected fragment (-2) starts a fresh range.
                        W::I32Const(1),
                        W::I32Add,
                        W::I32Const(1),
                        W::I32GtU,
                        W::If(BlockType::Empty),
                    ]);
                    copy(k, a, b, c);
                    copy(k, a + 1, b + 1, c);
                    c.push(W::End);
                } else {
                    locals.push(ValType::I32);
                    // Xerces selectNodeContents counts children even for Text.
                    child_count(l, c)?;
                    c.push(W::LocalSet(2));
                    put(k, 1, W::LocalGet(1), c);
                    put(k, 2, W::I32Const(0), c);
                    put(k, 3, W::LocalGet(1), c);
                    put(k, 4, W::LocalGet(2), c);
                }
            }
            Self::Text => {
                locals.push(PAYLOAD);
                for i in [1, 3] {
                    field(k, i, 0, c);
                    c.push(W::LocalSet(1));
                    native(instance(NodeImpl, l), 1, c);
                    field(k, i + 1, 0, c);
                }
                c.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(l.classes.load("[C")?),
                    W::Call(l.import(Import::DomRangeText)),
                    W::StructNew(l.runtime_string()),
                ]);
            }
            Self::Around(which) => {
                nonnull(1, l, c);
                locals.extend([PAYLOAD, ValType::I32]);
                c.extend([
                    W::LocalGet(1),
                    node("getParentNode", l)?,
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    node("getPreviousSibling", l)?,
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::BrIf(1),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                for (start, after) in [(true, which == 2), (false, which == 0 || which == 4)] {
                    if which != 0 && (which <= 2) != start {
                        continue;
                    }
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I32Const(after as i32),
                        W::I32Add,
                        call(
                            Range,
                            if start { "setStart" } else { "setEnd" },
                            "(Lorg/w3c/dom/Node;I)V",
                            l,
                        )?,
                    ]);
                }
            }
            Self::Document => {
                locals.push(PAYLOAD);
                c.extend([
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(l.import(Import::DomNew)),
                ]);
                new_document(l, c)?;
                let dt = instance(DocumentTypeImpl, l);
                c.extend([
                    W::Else,
                    W::LocalGet(3),
                    W::RefTestNonNull(HeapType::Concrete(dt)),
                    W::I32Eqz,
                ]);
                guard(4, l, c);
                native(dt, 3, c);
                c.extend([
                    W::I32Const(doc::DTD_ATTACHED),
                    W::Call(l.import(Import::DocumentInt)),
                ]);
                guard(4, l, c);
                field(dt, doc::DOM_OWNER_FIELD as u32, 3, c);
                c.extend([
                    W::End,
                    W::LocalSet(4),
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    call(Node, "appendChild", NODE_ARG, l)?,
                    W::Drop,
                    W::End,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32And,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(4),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    call(
                        Document,
                        "createElementNS",
                        "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Element;",
                        l,
                    )?,
                    call(Node, "appendChild", NODE_ARG, l)?,
                    W::Drop,
                    W::End,
                    W::LocalGet(4),
                ]);
            }
        }
        Ok(locals)
    }
}
fn length<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instance(CharacterDataImpl, l))),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instance(ProcessingInstructionImpl, l))),
        W::I32Or,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    native(instance(NodeImpl, l), 1, c);
    c.extend([
        W::I32Const(doc::CHARACTER_LENGTH),
        W::Call(l.import(Import::DocumentInt)),
        W::Else,
    ]);
    child_count(l, c)?;
    c.push(W::End);
    Ok(())
}

fn child_count<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        call(Node, "getChildNodes", NODES, l)?,
        call(NodeList, "getLength", "()I", l)?,
    ]);
    Ok(())
}

// Cursor fields are root, mask, filter, expand, reference, before and detached.
// Keep a candidate separate from the reference until a callback accepts it.
fn traverse<R: Read + Seek>(
    k: u32,
    iter: bool,
    d: Direction,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const N: u32 = 1;
    const TMP: u32 = 2;
    const STATUS: u32 = 3;
    let reverse = matches!(d, PreviousNode | PreviousSibling | LastChild);
    let child = matches!(d, FirstChild | LastChild);
    let sibling = matches!(d, NextSibling | PreviousSibling);
    let parent = matches!(d, ParentNode);
    let down = node(
        if reverse {
            "getLastChild"
        } else {
            "getFirstChild"
        },
        l,
    )?;
    let side = node(
        if reverse {
            "getPreviousSibling"
        } else {
            "getNextSibling"
        },
        l,
    )?;
    let up = node("getParentNode", l)?;
    let kind = call(Node, "getNodeType", "()S", l)?;
    let accept = call(NodeFilter, "acceptNode", "(Lorg/w3c/dom/Node;)S", l)?;
    let at_root = |c: &mut Code| {
        field(k, 0, 0, c);
        c.extend([W::LocalGet(N), W::RefEq]);
    };
    let stop_null = |c: &mut Code| {
        c.extend([
            W::LocalGet(N),
            W::RefIsNull,
            W::If(BlockType::Empty),
            NULL,
            W::Return,
            W::End,
        ])
    };
    let filter = |c: &mut Code| {
        field(k, 1, 0, c);
        c.extend([
            W::I32Const(1),
            W::LocalGet(N),
            kind.clone(),
            W::I32Const(1),
            W::I32Sub,
            W::I32Shl,
            W::I32And,
            W::If(BlockType::Result(ValType::I32)),
        ]);
        field(k, 2, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
        ]);
        field(k, 2, 0, c);
        c.extend([
            W::LocalGet(N),
            accept.clone(),
            W::End,
            W::Else,
            W::I32Const(3),
            W::End,
            W::LocalSet(STATUS),
        ]);
    };
    let accepted = |l: &mut Linker<R>, c: &mut Code| {
        put(k, 5, W::I32Const(reverse as i32), c);
        // A Java filter can call detach while accepting the candidate.
        field(k, 7, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        field(k, 7, 0, c);
        c.push(W::RefAsNonNull);
        native(instance(NodeImpl, l), N, c);
        c.extend([
            W::I32Const(reverse as i32),
            W::Call(l.import(Import::DomIteratorAccept)),
            W::End,
        ]);
    };
    if iter {
        // Read any pending repair before invoking the application's filter.
        const ID: u32 = 4;
        const BEFORE: u32 = 5;
        let base = instance(NodeImpl, l);
        field(k, 0, 0, c);
        c.push(W::LocalSet(TMP));
        field(k, 7, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        field(k, 7, 0, c);
        c.push(W::RefAsNonNull);
        c.extend([
            W::Call(l.import(Import::DomIteratorPosition)),
            W::LocalSet(BEFORE),
            W::LocalSet(ID),
            W::LocalTee(STATUS),
            W::If(BlockType::Empty),
            W::LocalGet(STATUS),
            W::LocalGet(ID),
        ]);
        field(base, doc::DOM_OWNER_FIELD as u32, TMP, c);
        c.extend([
            W::LocalTee(N),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(TMP),
            W::Else,
            W::LocalGet(N),
            W::End,
            W::Call(l.dom_node()),
            W::LocalSet(N),
        ]);
        put(k, 4, W::LocalGet(N), c);
        put(k, 5, W::LocalGet(BEFORE), c);
        c.extend([W::End, W::End]);
    }
    field(k, 4, 0, c);
    c.push(W::LocalSet(N));
    if iter {
        field(k, 5, 0, c);
        c.extend([
            W::I32Const(reverse as i32),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        filter(c);
        c.extend([
            W::LocalGet(STATUS),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        accepted(l, c);
        c.extend([W::LocalGet(N), W::Return, W::End, W::End]);
    }
    c.push(W::Loop(BlockType::Empty));
    if parent {
        at_root(c);
        c.extend([
            W::If(BlockType::Empty),
            NULL,
            W::Return,
            W::End,
            W::LocalGet(N),
            up.clone(),
            W::LocalSet(N),
        ]);
        stop_null(c);
        filter(c);
    } else {
        // Find the next candidate by descending or climbing to a sibling.
        c.push(W::Block(BlockType::Empty));
        if !matches!(d, PreviousNode) {
            if sibling {
                c.extend([W::LocalGet(STATUS), W::I32Const(3), W::I32Eq]);
            } else if iter {
                c.push(W::I32Const(1));
            } else {
                c.extend([W::LocalGet(STATUS), W::I32Const(2), W::I32Ne]);
            }
            c.extend([
                W::If(BlockType::Empty),
                W::LocalGet(N),
                down.clone(),
                W::LocalTee(TMP),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(TMP),
                W::LocalSet(N),
                W::Br(2),
                W::End,
                W::End,
            ]);
        }
        c.push(W::Loop(BlockType::Empty));
        at_root(c);
        c.extend([W::If(BlockType::Empty), NULL, W::Return, W::End]);
        if child {
            field(k, 4, 0, c);
            c.extend([
                W::LocalGet(N),
                W::RefEq,
                W::If(BlockType::Empty),
                NULL,
                W::Return,
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(N),
            side,
            W::LocalTee(TMP),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(TMP),
            W::LocalSet(N),
        ]);
        if matches!(d, PreviousNode) {
            c.push(W::Loop(BlockType::Empty));
            if !iter {
                filter(c);
                c.extend([W::LocalGet(STATUS), W::I32Const(2), W::I32Eq, W::BrIf(4)]);
            }
            c.extend([
                W::LocalGet(N),
                down,
                W::LocalTee(TMP),
                W::RefIsNull,
                W::BrIf(3),
                W::LocalGet(TMP),
                W::LocalSet(N),
                W::Br(0),
                W::End,
            ]);
        }
        c.extend([W::Br(2), W::End, W::LocalGet(N), up, W::LocalSet(N)]);
        stop_null(c);
        if sibling {
            filter(c);
            c.extend([
                W::LocalGet(STATUS),
                W::I32Const(1),
                W::I32Eq,
                W::If(BlockType::Empty),
                NULL,
                W::Return,
                W::End,
            ]);
        }
        if !matches!(d, PreviousNode) {
            c.push(W::Br(0));
        }
        c.push(W::End);
        if !iter && matches!(d, PreviousNode) {
            filter(c);
        }
        c.push(W::End);
        if iter || !matches!(d, PreviousNode) {
            filter(c);
        }
    }
    c.extend([
        W::LocalGet(STATUS),
        W::I32Const(1),
        W::I32Ne,
        W::BrIf(0),
        W::End,
    ]);
    put(k, 4, W::LocalGet(N), c);
    if iter {
        accepted(l, c);
    }
    c.push(W::LocalGet(N));
    let mut locals = vec![PAYLOAD, PAYLOAD, ValType::I32];
    if iter {
        locals.extend([ValType::I32; 2]);
    }
    Ok(locals)
}
