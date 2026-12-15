//! Event dispatch over a snapshot of the ancestor path. Each target has a
//! linked list in registration order. Removed entries are unlinked and marked
//! so an in-progress delivery can safely skip them.
use super::*;
mod bulk;
mod children;
pub(super) mod ranges;
const LISTENERS: u32 = 3;
// A conservative fast path. A document that has never registered any
// listener does not need snapshots, event construction or ancestor walks.
const OBSERVED: u32 = 7;
const ATTR_LISTENERS: u32 = 8;
const DOCUMENT_SCOPE: u32 = 9;
const ENTRY_SCOPE: u32 = 4;
const INSERTED_INTO_DOCUMENT: &str = "DOMNodeInsertedIntoDocument";
const REMOVED_FROM_DOCUMENT: &str = "DOMNodeRemovedFromDocument";
const WATCH_INSERTION: i32 = 2;
const WATCH_REMOVAL: i32 = 4;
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

// A registration belongs to the document in which it was made. An
// adopted subtree can later return there. Use a small identity token so
// entries on a moved node do not keep the previous document tree alive.
fn scope<R: Read + Seek>(local: u32, create: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let document = instance(DocumentImpl, l);
    owner_document(instance(NodeImpl, l), NodeImpl, l, c);
    c.extend([
        W::LocalTee(local),
        W::RefTestNonNull(HeapType::Concrete(document)),
        W::If(BlockType::Empty),
    ]);
    if create {
        field(document, DOCUMENT_SCOPE, local, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(local),
            cast(document),
            W::I32Const(0),
            W::ArrayNewDefault(l.classes.load("[Ljava/lang/Object;")?),
            W::StructSet {
                struct_type_index: document,
                field_index: DOCUMENT_SCOPE,
            },
            W::End,
        ]);
    }
    field(document, DOCUMENT_SCOPE, local, c);
    c.extend([W::LocalSet(local), W::End]);
    Ok(())
}

// Unlike the conservative observation flags, this count affects which
// node receives DOMSubtreeModified. Unlinking a duplicate also decrements it.
fn attribute_listener<R: Read + Seek>(delta: i32, l: &mut Linker<R>, c: &mut Code) {
    const DOC: u32 = 7;
    let document = instance(DocumentImpl, l);
    c.extend([
        W::LocalGet(1),
        literal("DOMAttrModified", l),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
    ]);
    owner_document(instance(NodeImpl, l), NodeImpl, l, c);
    c.extend([
        W::LocalTee(DOC),
        W::RefTestNonNull(HeapType::Concrete(document)),
        W::If(BlockType::Empty),
    ]);
    if delta < 0 {
        field(document, ATTR_LISTENERS, DOC, c);
        c.push(W::If(BlockType::Empty));
    }
    c.extend([W::LocalGet(DOC), cast(document)]);
    field(document, ATTR_LISTENERS, DOC, c);
    c.extend([
        W::I32Const(delta),
        W::I32Add,
        W::StructSet {
            struct_type_index: document,
            field_index: ATTR_LISTENERS,
        },
    ]);
    if delta < 0 {
        c.push(W::End);
    }
    c.extend([W::End, W::End]);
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
    const SCOPE: u32 = 8;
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
    scope(SCOPE, add, l, c)?;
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
    field(entry, ENTRY_SCOPE, CURRENT, c);
    c.extend([W::LocalGet(SCOPE), W::RefEq]);
    field(entry, 0, CURRENT, c);
    c.extend([W::LocalGet(1), W::Call(l.string_equals()), W::I32And]);
    field(entry, 1, CURRENT, c);
    c.extend([W::LocalGet(2), W::RefEq, W::I32And]);
    field(entry, 2, CURRENT, c);
    c.extend([W::LocalGet(3), W::I32Eq, W::I32And, W::If(BlockType::Empty)]);
    attribute_listener(-1, l, c);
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
        attribute_listener(1, l, c);
        let document = instance(DocumentImpl, l);
        owner_document(instance(NodeImpl, l), NodeImpl, l, c);
        c.extend([
            W::LocalTee(NEXT),
            W::RefTestNonNull(HeapType::Concrete(document)),
            W::If(BlockType::Empty),
        ]);
        // Membership events visit every descendant. Avoid that traversal
        // unless someone has requested the corresponding event on this document.
        c.extend([W::LocalGet(NEXT), cast(document)]);
        field(document, OBSERVED, NEXT, c);
        c.extend([W::I32Const(1), W::I32Or]);
        for (name, flag) in [
            (INSERTED_INTO_DOCUMENT, WATCH_INSERTION),
            (REMOVED_FROM_DOCUMENT, WATCH_REMOVAL),
        ] {
            c.extend([
                W::I32Const(flag),
                W::I32Const(0),
                W::LocalGet(1),
                literal(name, l),
                W::Call(l.string_equals()),
                W::Select,
                W::I32Or,
            ]);
        }
        c.push(W::StructSet {
            struct_type_index: document,
            field_index: OBSERVED,
        });
        c.push(W::End);
        c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            NULL,
            W::LocalGet(SCOPE),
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
    Ok(vec![PAYLOAD; 5])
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
    const SCOPE: u32 = 11;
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
    // Snapshot the dispatch document as well as the ancestor chain.
    scope(SCOPE, false, l, c)?;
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
        field(entry, ENTRY_SCOPE, ENTRY, c);
        c.extend([W::LocalGet(SCOPE), W::RefEq]);
        field(entry, 0, ENTRY, c);
        c.extend([W::LocalGet(TYPE), W::Call(l.string_equals()), W::I32And]);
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
        PAYLOAD,
    ])
}

// Java references stay in locals across the native edit. Dispatch runs
// only after the arena lock has been released and live ranges repaired.
pub(in crate::wasm::bytecode::documents::dom) struct Mutation {
    target: u32,
    related: u32,
    old: u32,
    key: u32,
    change: u32,
}

impl Mutation {
    pub(in crate::wasm::bytecode::documents::dom) fn new(base: u32) -> Self {
        Self {
            target: base,
            related: base + 1,
            old: base + 2,
            key: base + 3,
            change: base + 4,
        }
    }

    fn observed<R: Read + Seek>(&self, l: &mut Linker<R>, c: &mut Code) {
        let document = instance(DocumentImpl, l);
        owner_document(instance(NodeImpl, l), NodeImpl, l, c);
        c.extend([
            W::LocalTee(self.key),
            W::RefTestNonNull(HeapType::Concrete(document)),
            W::If(BlockType::Result(ValType::I32)),
        ]);
        field(document, OBSERVED, self.key, c);
        c.extend([W::Else, W::I32Const(0), W::End]);
    }

    fn value<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
        c.extend([W::LocalGet(local), call(Node, "getNodeValue", STRING, l)?]);
        Ok(())
    }

    pub(in crate::wasm::bytecode::documents::dom) fn before_data<R: Read + Seek>(
        &self,
        append: bool,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        self.observed(l, c);
        if append {
            c.extend([W::LocalGet(1), W::RefIsNull, W::I32Eqz, W::I32And]);
        }
        c.push(W::If(BlockType::Empty));
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(instance(AttrImpl, l))),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalSet(self.related),
            W::LocalGet(0),
            call(Attr, "getOwnerElement", XML_ELEMENT, l)?,
            W::LocalSet(self.target),
            W::I32Const(1),
            W::LocalSet(self.change),
            W::Else,
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(instance(CharacterDataImpl, l))),
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(instance(ProcessingInstructionImpl, l))),
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalSet(self.target),
            W::End,
            W::End,
        ]);
        c.extend([
            W::LocalGet(self.target),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        Self::value(0, l, c)?;
        c.extend([W::LocalSet(self.old), W::End]);
        // Character changes below an attached attribute first notify the
        // text node, then report the aggregate value on the owner element.
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(instance(TextImpl, l))),
            W::If(BlockType::Empty),
        ]);
        field(instance(DocumentImpl, l), ATTR_LISTENERS, self.key, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            node("getParentNode", l)?,
            W::LocalTee(self.key),
            W::RefTestNonNull(HeapType::Concrete(instance(AttrImpl, l))),
            W::If(BlockType::Empty),
            W::LocalGet(self.key),
            call(Attr, "getOwnerElement", XML_ELEMENT, l)?,
            W::LocalTee(self.change + 1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(self.change + 1),
            W::LocalSet(self.target),
            W::LocalGet(self.key),
            W::LocalSet(self.related),
            W::LocalGet(self.old),
            W::LocalSet(self.key),
            W::I32Const(1),
            W::LocalSet(self.change),
        ]);
        Self::value(self.related, l, c)?;
        c.extend([
            W::LocalSet(self.old),
            W::End,
            W::End,
            W::End,
            W::End,
            W::End,
        ]);
        Ok(())
    }

    fn lookup<R: Read + Seek>(&self, ns: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
        c.push(W::LocalGet(0));
        if ns {
            c.push(W::LocalGet(1));
        }
        c.push(W::LocalGet(self.key));
        c.push(if ns {
            call(
                Element,
                "getAttributeNodeNS",
                "(Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/Attr;",
                l,
            )?
        } else {
            call(
                Element,
                "getAttributeNode",
                "(Ljava/lang/String;)Lorg/w3c/dom/Attr;",
                l,
            )?
        });
        Ok(())
    }

    pub(in crate::wasm::bytecode::documents::dom) fn before_attribute<R: Read + Seek>(
        &self,
        ns: bool,
        setting: bool,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        self.observed(l, c);
        let name = if ns { 2 } else { 1 };
        c.extend([
            W::LocalGet(name),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(name),
        ]);
        if ns && setting {
            c.extend([
                W::LocalGet(name),
                W::I32Const(58),
                W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
                W::I32Const(1),
                W::I32Add,
                W::Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
            ]);
        }
        c.push(W::LocalSet(self.key));
        self.lookup(ns, l, c)?;
        c.extend([
            W::LocalTee(self.related),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        if setting {
            c.extend([
                W::I32Const(2),
                W::LocalSet(self.change),
                W::LocalGet(0),
                W::LocalSet(self.target),
            ]);
        }
        c.push(W::Else);
        if ns && setting {
            // OpenJDK changes the qualified name before reordering the map.
            // Run each edit separately so callbacks observe the detached Attr
            // and the reattached Attr with its previous value.
            c.extend([
                W::LocalGet(self.related),
                call(Node, "getNodeName", STRING, l)?,
                W::LocalGet(name),
                W::Call(l.string_equals()),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            native(instance(AttrImpl, l), self.related, c);
            c.push(W::I32Const(doc::DOM_RENAME));
            string_chars(name, true, l, c)?;
            string_chars(1, true, l, c)?;
            c.extend([
                NULL_CHARS,
                W::Call(l.import(Import::DomSet)),
                W::LocalTee(self.change),
                W::If(BlockType::Empty),
            ]);
            throw_dom([W::I32Const(0), W::LocalGet(self.change), W::I32Sub], l, c);
            c.push(W::End);
            for method in ["removeAttributeNode", "setAttributeNodeNS"] {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(self.related),
                    call(Element, method, "(Lorg/w3c/dom/Attr;)Lorg/w3c/dom/Attr;", l)?,
                    W::Drop,
                ]);
            }
            c.extend([
                W::LocalGet(self.related),
                W::LocalGet(3),
                call(Attr, "setValue", SET_STRING, l)?,
                W::Return,
                W::End,
            ]);
        }
        Self::value(self.related, l, c)?;
        c.extend([
            W::LocalSet(self.old),
            W::I32Const(if setting { 1 } else { 3 }),
            W::LocalSet(self.change),
            W::LocalGet(0),
            W::LocalSet(self.target),
            W::End,
            W::End,
        ]);
        Ok(())
    }

    // Attribute map edits return the previous Attr. Keep it alive across
    // callbacks so the caller receives the same Java wrapper afterwards.
    pub(in crate::wasm::bytecode::documents::dom) fn attribute_node<R: Read + Seek>(
        &self,
        op: i32,
        owner: Class,
        previous: u32,
        locals: &mut Vec<ValType>,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let attach = matches!(op, doc::DOM_ATTACH_ATTRIBUTE | doc::DOM_ATTACH_ATTRIBUTE_NS);
        let document = instance(DocumentImpl, l);
        owner_document(instance(owner, l), owner, l, c);
        c.extend([
            cast(document),
            W::StructGet {
                struct_type_index: document,
                field_index: OBSERVED,
            },
        ]);
        if attach {
            c.extend([
                W::LocalGet(previous),
                W::LocalGet(1),
                W::RefEq,
                W::I32Eqz,
                W::I32And,
            ]);
        }
        c.push(W::If(BlockType::Empty));
        if owner == AttributeMapImpl {
            field(instance(owner, l), doc::DOM_OWNER_FIELD as u32, 0, c);
        } else {
            c.push(W::LocalGet(0));
        }
        c.extend([
            W::LocalSet(self.target),
            W::LocalGet(if attach { 1 } else { previous }),
            W::LocalSet(self.related),
            W::LocalGet(previous),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(2),
            W::LocalSet(self.change),
            W::Else,
        ]);
        Self::value(previous, l, c)?;
        c.extend([
            W::LocalSet(self.old),
            W::I32Const(if attach { 1 } else { 3 }),
            W::LocalSet(self.change),
            W::End,
        ]);
        let removal_ns = op == doc::DOM_REMOVE_NAMED_ITEM_NS;
        if removal_ns {
            c.extend([W::LocalGet(2), W::LocalSet(self.key)]);
        }
        c.push(W::End);
        self.finish(removal_ns.then_some((true, false)), locals, l, c)
    }

    fn send<R: Read + Seek>(
        target: u32,
        name: &str,
        fields: [W<'static>; 5],
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let bubbles = !matches!(name, INSERTED_INTO_DOCUMENT | REMOVED_FROM_DOCUMENT);
        let class = instance(MutationImpl, l);
        let clock = crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?;
        c.extend([
            W::LocalGet(target),
            literal(name, l),
            NULL,
            NULL,
            W::I32Const(0),
            W::I32Const(i32::from(bubbles)),
            W::I32Const(0),
            W::Call(clock),
            W::I32Const(0),
            W::I32Const(0),
            W::I32Const(1),
        ]);
        c.extend(fields);
        c.extend([
            W::StructNew(class),
            call(
                EventTarget,
                "dispatchEvent",
                "(Lorg/w3c/dom/events/Event;)Z",
                l,
            )?,
            W::Drop,
        ]);
        Ok(())
    }

    fn subtree<R: Read + Seek>(target: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
        Self::send(
            target,
            "DOMSubtreeModified",
            [NULL, NULL, NULL, NULL, W::I32Const(0)],
            l,
            c,
        )
    }

    pub(in crate::wasm::bytecode::documents::dom) fn finish<R: Read + Seek>(
        &self,
        attr: Option<(bool, bool)>,
        locals: &mut Vec<ValType>,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let name = self.change + 1;
        let new = self.change + 2;
        locals.extend([
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
        ]);
        c.extend([
            W::LocalGet(self.target),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if attr.is_none() {
            c.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(instance(TextImpl, l))),
                W::LocalGet(self.related),
                W::RefIsNull,
                W::I32Eqz,
                W::I32And,
                W::If(BlockType::Empty),
            ]);
            Self::value(0, l, c)?;
            c.push(W::LocalSet(new));
            Self::send(
                0,
                "DOMCharacterDataModified",
                [
                    NULL,
                    W::LocalGet(self.key),
                    W::LocalGet(new),
                    NULL,
                    W::I32Const(0),
                ],
                l,
                c,
            )?;
            c.push(W::End);
        }
        if let Some((ns, true)) = attr {
            self.lookup(ns, l, c)?;
            c.push(W::LocalSet(self.related));
        }
        c.extend([
            W::LocalGet(self.related),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        Self::value(0, l, c)?;
        c.push(W::LocalSet(new));
        Self::send(
            self.target,
            "DOMCharacterDataModified",
            [
                NULL,
                W::LocalGet(self.old),
                W::LocalGet(new),
                NULL,
                W::I32Const(0),
            ],
            l,
            c,
        )?;
        c.push(W::Else);
        c.extend([
            W::LocalGet(self.related),
            call(Node, "getNodeName", STRING, l)?,
            W::LocalSet(name),
        ]);
        if attr == Some((true, false)) {
            // removeAttributeNS reports the requested local name.
            c.extend([W::LocalGet(self.key), W::LocalSet(name)]);
        }
        c.extend([
            W::LocalGet(self.change),
            W::I32Const(3),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        Self::value(self.related, l, c)?;
        c.extend([W::LocalSet(new), W::End]);
        Self::send(
            self.target,
            "DOMAttrModified",
            [
                W::LocalGet(self.related),
                W::LocalGet(self.old),
                W::LocalGet(new),
                W::LocalGet(name),
                W::LocalGet(self.change),
            ],
            l,
            c,
        )?;
        c.extend([
            W::LocalGet(self.change),
            W::I32Const(3),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        Self::subtree(self.related, l, c)?;
        c.extend([W::End, W::End]);
        Self::subtree(self.target, l, c)?;
        c.push(W::End);
        Ok(())
    }
}
