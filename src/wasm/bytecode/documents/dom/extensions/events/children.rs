//! Validate before calling Java, then recheck each actual edit because a
//! listener may have changed the tree. Never hold an arena lock across Java.
use super::*;

fn arguments<R: Read + Seek>(op: i32, child: u32, l: &mut Linker<R>, c: &mut Code) {
    native(instance(NodeImpl, l), 0, c);
    c.push(W::I32Const(op));
    let op = op & !doc::DOM_CHECK_ONLY;
    checked_node(
        child,
        if op == doc::DOM_REMOVE {
            doc::DOM_NOT_FOUND_ERR
        } else {
            doc::DOM_WRONG_DOCUMENT_ERR
        },
        l,
        c,
    );
    let null = W::RefNull(RefType::EXTERNREF.heap_type);
    if matches!(
        op,
        doc::DOM_INSERT | doc::DOM_REPLACE | doc::DOM_REPLACE_INSERT
    ) {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(EXTERN)),
            null,
            W::Else,
        ]);
        checked_node(2, doc::DOM_NOT_FOUND_ERR, l, c);
        c.push(W::End);
    } else {
        c.push(null);
    }
}

fn checked_edit<R: Read + Seek>(op: i32, child: u32, status: u32, l: &mut Linker<R>, c: &mut Code) {
    arguments(op, child, l, c);
    c.extend([
        W::Call(l.import(Import::DomMutate)),
        W::LocalTee(status),
        W::If(BlockType::Empty),
    ]);
    throw_dom([W::LocalGet(status)], l, c);
    c.push(W::End);
}

// Save and restore the getter value around each callback phase. A nested
// edit must not discard an outer replacement's saved root.
fn replacement_view<R: Read + Seek>(saved: u32, enter: bool, l: &mut Linker<R>, c: &mut Code) {
    let document = instance(DocumentImpl, l);
    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(document)),
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(instance(ElementImpl, l))),
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(instance(DocumentTypeImpl, l))),
        W::I32Or,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    if enter {
        field(document, REPLACED_CHILD, 0, c);
        c.push(W::LocalSet(saved));
    }
    set(
        document,
        0,
        REPLACED_CHILD,
        W::LocalGet(if enter { 2 } else { saved }),
        c,
    );
    c.push(W::End);
}

impl Mutation {
    fn removing<R: Read + Seek>(
        &self,
        child: u32,
        status: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        arguments(doc::DOM_REMOVE | doc::DOM_CHECK_ONLY, child, l, c);
        range::begin_mutation(Import::DomRangeMutate, status + 5, l, c);
        range::finish_mutation(status + 5, l, c);
        if child == 2 {
            replacement_view(self.old, true, l, c);
        }
        self.child_event(child, false, l, c)?;
        if child == 2 {
            replacement_view(self.old, false, l, c);
        }
        checked_edit(doc::DOM_REMOVE, child, status, l, c);
        Ok(())
    }

    fn child_event<R: Read + Seek>(
        &self,
        child: u32,
        insert: bool,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let (name, membership) = if insert {
            ("DOMNodeInserted", INSERTED_INTO_DOCUMENT)
        } else {
            ("DOMNodeRemoved", REMOVED_FROM_DOCUMENT)
        };
        Self::send(
            child,
            name,
            [W::LocalGet(0), NULL, NULL, NULL, W::I32Const(0)],
            l,
            c,
        )?;
        // Deliver non-bubbling membership events in preorder, stopping at
        // the edited root even when it has following siblings.
        let cursor = self.target;
        let next = self.related;
        c.push(W::Block(BlockType::Empty));
        field(instance(DocumentImpl, l), OBSERVED, self.key, c);
        c.extend([
            W::I32Const(if insert {
                WATCH_INSERTION
            } else {
                WATCH_REMOVAL
            }),
            W::I32And,
            W::I32Eqz,
            W::BrIf(0),
        ]);
        if insert {
            c.extend([
                W::LocalGet(0),
                W::LocalSet(cursor),
                W::Loop(BlockType::Empty),
                W::LocalGet(cursor),
                W::RefTestNonNull(HeapType::Concrete(instance(DocumentImpl, l))),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(cursor),
                node("getParentNode", l)?,
                W::LocalTee(cursor),
                W::RefIsNull,
                W::BrIf(2),
                W::Br(1),
                W::End,
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(child),
            W::LocalSet(cursor),
            W::Loop(BlockType::Empty),
        ]);
        Self::send(
            cursor,
            membership,
            [NULL, NULL, NULL, NULL, W::I32Const(0)],
            l,
            c,
        )?;
        c.extend([
            W::LocalGet(cursor),
            node("getFirstChild", l)?,
            W::LocalSet(next),
            W::Loop(BlockType::Empty),
            W::LocalGet(next),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(cursor),
            W::LocalGet(child),
            W::RefEq,
            W::BrIf(3),
            W::LocalGet(cursor),
            node("getNextSibling", l)?,
            W::LocalSet(next),
            W::LocalGet(cursor),
            node("getParentNode", l)?,
            W::LocalTee(cursor),
            W::RefIsNull,
            W::BrIf(3),
            W::Br(1),
            W::End,
            W::End,
            W::LocalGet(next),
            W::LocalSet(cursor),
            W::Br(0),
            W::End,
            W::End,
        ]);
        Ok(())
    }

    pub(in crate::wasm::bytecode::documents::dom) fn children<R: Read + Seek>(
        &self,
        op: i32,
        status: u32,
        locals: &mut Vec<ValType>,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let result = if op == doc::DOM_REPLACE { 2 } else { 1 };
        locals.extend([PAYLOAD; 4]);
        locals.push(ValType::I32);
        self.observed(l, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        arguments(op, 1, l, c);
        range::mutate(Import::DomRangeMutate, status + 5, locals, l, c);
        c.extend([W::LocalGet(result), W::Return, W::End]);

        if op != doc::DOM_REMOVE {
            checked_edit(op | doc::DOM_CHECK_ONLY, 1, status, l, c);
        }
        // Child edits inside an Attr change the value visible on its
        // owner element. A move can also remove a child from an Attr.
        let attr = Mutation::new(status + 12);
        field(instance(DocumentImpl, l), ATTR_LISTENERS, self.key, c);
        c.push(W::If(BlockType::Empty));
        c.extend([W::LocalGet(0), W::LocalSet(attr.related)]);
        if op != doc::DOM_REMOVE {
            c.extend([
                W::LocalGet(1),
                node("getParentNode", l)?,
                W::LocalTee(attr.key),
                W::RefTestNonNull(HeapType::Concrete(instance(AttrImpl, l))),
                W::If(BlockType::Empty),
                W::LocalGet(attr.key),
                W::LocalSet(attr.related),
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(attr.related),
            W::RefTestNonNull(HeapType::Concrete(instance(AttrImpl, l))),
            W::If(BlockType::Empty),
            W::LocalGet(attr.related),
            call(Attr, "getOwnerElement", XML_ELEMENT, l)?,
            W::LocalSet(attr.target),
            W::I32Const(1),
            W::LocalSet(attr.change),
        ]);
        Self::value(attr.related, l, c)?;
        c.extend([W::LocalSet(attr.old), W::End, W::End]);
        if op == doc::DOM_REMOVE {
            self.removing(1, status, l, c)?;
        } else {
            // A fragment is emptied one child at a time. Each move
            // notifies listeners on both the fragment and the new parent.
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(instance(FragmentImpl, l))),
            ]);
            c.extend([
                W::If(BlockType::Empty),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(1),
                node("getFirstChild", l)?,
                W::LocalTee(self.target),
                W::RefIsNull,
                W::BrIf(1),
                W::LocalGet(0),
                W::LocalGet(self.target),
                if op != doc::DOM_APPEND {
                    W::LocalGet(2)
                } else {
                    NULL
                },
                call(Node, "insertBefore", NODE_ARGS, l)?,
                W::Drop,
                W::Br(0),
                W::End,
                W::End,
            ]);
            if op == doc::DOM_REPLACE {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    call(Node, "removeChild", NODE_ARG, l)?,
                    W::Drop,
                ]);
            }
            c.extend([W::LocalGet(result), W::Return, W::End]);
            if op == doc::DOM_INSERT || op == doc::DOM_REPLACE {
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    node("getNextSibling", l)?,
                    W::LocalSet(self.old),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    call(Node, "removeChild", NODE_ARG, l)?,
                    W::Drop,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(self.old),
                    call(Node, "insertBefore", NODE_ARGS, l)?,
                    W::Drop,
                ]);
                if op == doc::DOM_REPLACE {
                    Self::subtree(0, l, c)?;
                }
                c.extend([W::LocalGet(1), W::Return, W::End]);
            }
            c.extend([
                W::LocalGet(1),
                node("getParentNode", l)?,
                W::LocalTee(self.target),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(self.target),
                W::LocalGet(1),
                call(Node, "removeChild", NODE_ARG, l)?,
                W::Drop,
                W::End,
            ]);
        }
        if op != doc::DOM_REMOVE {
            let insert = if op == doc::DOM_REPLACE {
                doc::DOM_REPLACE_INSERT
            } else {
                op
            };
            arguments(insert, 1, l, c);
            range::begin_mutation(Import::DomRangeMutate, status + 5, l, c);
            if op == doc::DOM_REPLACE {
                replacement_view(self.old, true, l, c);
            }
            self.child_event(1, true, l, c)?;
            if op == doc::DOM_REPLACE {
                replacement_view(self.old, false, l, c);
                range::finish_mutation(status + 5, l, c);
                self.removing(2, status, l, c)?;
                replacement_view(self.old, true, l, c);
            }
        }
        c.extend([
            W::LocalGet(attr.target),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        Self::subtree(0, l, c)?;
        c.push(W::Else);
        attr.finish(None, locals, l, c)?;
        c.push(W::End);
        if op == doc::DOM_REPLACE {
            replacement_view(self.old, false, l, c);
        } else if op != doc::DOM_REMOVE {
            range::finish_mutation(status + 5, l, c);
        }
        c.push(W::LocalGet(result));
        Ok(())
    }
}
