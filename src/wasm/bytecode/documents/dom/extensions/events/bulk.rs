//! Observed bulk edits go through the same guest calls as direct edits so
//! listeners can inspect intermediate siblings and make nested changes.
use super::*;

pub(super) fn remove<R: Read + Seek>(
    parent: u32,
    child: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::LocalGet(parent),
        W::LocalGet(child),
        call(Node, "removeChild", NODE_ARG, l)?,
        W::Drop,
    ]);
    Ok(())
}

pub(super) fn create_text<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    call(
        Document,
        "createTextNode",
        "(Ljava/lang/String;)Lorg/w3c/dom/Text;",
        l,
    )
}

// CDATA implements Text but must remain a separate node in Node.normalize().
pub(super) fn text<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(instance(TextImpl, l))),
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(instance(CDataImpl, l))),
        W::I32Eqz,
        W::I32And,
    ]);
}

fn append<R: Read + Seek>(left: u32, right: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(W::LocalGet(left));
    Mutation::value(right, l, c)?;
    c.push(call(CharacterData, "appendData", SET_STRING, l)?);
    Ok(())
}

impl Mutation {
    pub(in crate::wasm::bytecode::documents::dom) fn replace_children<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        // before_data has already saved the document in key. Its target
        // remains unset for container nodes.
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(instance(ElementImpl, l))),
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(instance(FragmentImpl, l))),
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        field(instance(DocumentImpl, l), OBSERVED, self.key, c);
        c.extend([
            W::If(BlockType::Empty),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            node("getFirstChild", l)?,
            W::LocalTee(self.related),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        remove(0, self.related, l, c)?;
        c.extend([
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        string_chars(1, false, l, c)?;
        c.extend([
            W::ArrayLen,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(self.key),
            W::LocalGet(1),
            create_text(l)?,
            call(Node, "appendChild", NODE_ARG, l)?,
            W::Drop,
            W::End,
            W::Return,
            W::End,
            W::End,
        ]);
        Ok(())
    }

    pub(in crate::wasm::bytecode::documents::dom) fn normalize<R: Read + Seek>(
        &self,
        flags: Option<u32>,
        locals: &mut Vec<ValType>,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let parent = self.target;
        let child = self.related;
        let next = self.old;
        let prev = self.change;
        let index = prev + 1;
        locals.extend([PAYLOAD; 5]);
        locals.push(ValType::I32);
        self.observed(l, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalSet(parent),
            W::LocalGet(0),
            node("getFirstChild", l)?,
            W::LocalSet(child),
            W::Loop(BlockType::Empty),
        ]);
        // Walk in document order without growing the Wasm call stack.
        c.extend([
            W::LocalGet(child),
            W::RefIsNull,
            W::If(BlockType::Empty),
            // Attributes are not on the child axis. Visit them after the
            // children, reusing the now dead sibling scratch locals.
            W::LocalGet(parent),
            call(Node, "hasAttributes", "()Z", l)?,
            W::If(BlockType::Empty),
            W::LocalGet(parent),
            call(Node, "getAttributes", ATTRIBUTES, l)?,
            W::LocalSet(next),
            W::I32Const(0),
            W::LocalSet(index),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(next),
            W::LocalGet(index),
            call(NamedNodeMap, "item", "(I)Lorg/w3c/dom/Node;", l)?,
            W::LocalTee(prev),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(prev),
            call(Node, "normalize", "()V", l)?,
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::End,
            W::LocalGet(parent),
            W::LocalGet(0),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(parent),
            node("getNextSibling", l)?,
            W::LocalSet(child),
            W::LocalGet(parent),
            node("getParentNode", l)?,
            W::LocalTee(parent),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::Br(1),
            W::End,
            W::LocalGet(child),
            W::RefTestNonNull(HeapType::Concrete(instance(ElementImpl, l))),
            W::If(BlockType::Empty),
            W::LocalGet(child),
            W::LocalTee(parent),
            node("getFirstChild", l)?,
            W::LocalSet(child),
            W::Br(1),
            W::End,
            W::LocalGet(child),
            node("getNextSibling", l)?,
            W::LocalSet(next),
        ]);
        text(child, l, c);
        c.push(W::If(BlockType::Empty));
        text(next, l, c);
        c.push(W::If(BlockType::Empty));
        append(child, next, l, c)?;
        remove(parent, next, l, c)?;
        c.extend([
            W::Br(2),
            W::End,
            W::LocalGet(child),
            call(CharacterData, "getLength", "()I", l)?,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        remove(parent, child, l, c)?;
        c.extend([W::End, W::End]);
        if let Some(flags) = flags {
            for (kind, mask) in [(CommentImpl, 1), (CDataImpl, 2)] {
                c.extend([
                    W::LocalGet(flags),
                    W::I32Const(mask),
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(child),
                    W::RefTestNonNull(HeapType::Concrete(instance(kind, l))),
                    W::If(BlockType::Empty),
                    W::LocalGet(child),
                    node("getPreviousSibling", l)?,
                    W::LocalSet(prev),
                ]);
                if kind == CommentImpl {
                    remove(parent, child, l, c)?;
                    // The following Text survives a merge across a discarded comment.
                    text(prev, l, c);
                    text(next, l, c);
                    c.extend([
                        W::I32And,
                        W::If(BlockType::Empty),
                        W::LocalGet(next),
                        W::I32Const(0),
                    ]);
                    Self::value(prev, l, c)?;
                    c.push(call(
                        CharacterData,
                        "insertData",
                        "(ILjava/lang/String;)V",
                        l,
                    )?);
                    remove(parent, prev, l, c)?;
                    c.extend([W::End, W::LocalGet(next), W::LocalSet(child)]);
                } else {
                    text(prev, l, c);
                    c.push(W::If(BlockType::Empty));
                    append(prev, child, l, c)?;
                    remove(parent, child, l, c)?;
                    c.extend([W::Else, W::LocalGet(parent), W::LocalGet(self.key)]);
                    Self::value(child, l, c)?;
                    c.extend([
                        create_text(l)?,
                        W::LocalTee(prev),
                        W::LocalGet(child),
                        call(Node, "replaceChild", NODE_ARGS, l)?,
                        W::Drop,
                        W::End,
                        W::LocalGet(prev),
                        W::LocalSet(child),
                    ]);
                }
                c.extend([W::Br(2), W::End, W::End]);
            }
        }
        c.extend([
            W::LocalGet(next),
            W::LocalSet(child),
            W::Br(0),
            W::End,
            W::Return,
            W::End,
        ]);
        Ok(())
    }
}
