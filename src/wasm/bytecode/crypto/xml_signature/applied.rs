//! JSR 105 pre-applied transforms and optional reference result caching.
use super::*;
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
const LIST: Builtin = Builtin::Collections(Collection::List);
const EMPTY: BlockType = BlockType::Empty;

pub(super) fn reference<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(3, l, c);
    c.extend([Get(3), Call(virtual_call(LIST, "isEmpty", "()Z", l)?)]);
    fail_if(Builtin::NullPointerException, l, c);
    nonnull(4, l, c);
    // Both lists are marshalled, but only the second list remains to be run.
    let list = Builtin::Collections(Collection::ArrayList);
    let (ty, init) = collections::constructor(class, list, "()V", l)?;
    let add = virtual_call(list, "addAll", "(Ljava/util/Collection;)Z", l)?;
    c.extend([
        W::StructNewDefault(ty),
        Tee(8),
        Call(init),
        Get(8),
        Get(3),
        Call(add),
        W::Drop,
        Get(5),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(8),
        Get(5),
        Call(add),
        W::Drop,
        Get(5),
        Call(virtual_call(LIST, "size", "()I", l)?),
        Set(9),
        W::End,
    ]);
    text(1, true, l, c)?;
    method_text(2, l, c)?;
    list_array(8, false, l, c)?;
    text(6, true, l, c)?;
    text(7, true, l, c)?;
    c.extend([NONE, Call(l.import(Import::XmlDsigReference)), Set(10)]);
    fail_if(ARGUMENT, l, c);
    c.extend([
        Get(10),
        Get(4),
        Get(9),
        W::StructNew(instance(XmlReferenceImpl, l)),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, EXTERN])
}

// Consume octets only at sign time. Keep the prepared inputs local to this
// call so verification always dereferences the URI from the signed document.
pub(super) fn inputs<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let reference = instance(XmlReferenceImpl, l);
    c.push(Set(4));
    field(class, 2, 0, c);
    c.extend([Tee(5), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    field(instance(XmlInfoImpl, l), 1, 5, c);
    c.extend([
        Tee(6),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(7),
        Get(6),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        Get(6),
        cast(array),
        Get(7),
        W::ArrayGet(array),
        Set(8),
    ]);
    field(reference, 1, 8, c);
    c.extend([Tee(9), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    field(reference, 2, 8, c);
    fail_if(SIGNATURE, l, c);
    c.extend([
        Get(9),
        W::RefTestNonNull(HeapType::Concrete(instance(XmlOctets, l))),
        W::I32Eqz,
    ]);
    fail_if(SIGNATURE, l, c);
    c.extend([
        Get(9),
        Call(virtual_call(
            Builtin::Crypto(XmlOctets),
            "getOctetStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
        Set(9),
        Get(4),
        Get(7),
    ]);
    documents::read_stream(9, 10, false, l, c)?;
    c.extend([
        Call(l.import(Import::XmlDsigApply)),
        Set(4),
        W::End,
        Get(7),
        W::I32Const(1),
        W::I32Add,
        Set(7),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::End,
        Get(4),
    ]);
    Ok(())
}

pub(super) fn cached<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    native(class, c);
    c.extend([
        W::I32Const(ds::CACHED_DATA),
        Call(l.import(Import::XmlDsigCount)),
        Tee(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(EMPTY),
        NONE,
        W::Return,
        W::End,
        Get(1),
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    // Already transformed octets have no DOM node set.
    let (ty, init) = collections::constructor(class, Builtin::ByteArrayInputStream, "([B)V", l)?;
    native(class, c);
    c.push(W::I32Const(ds::DIGEST_BYTES));
    array_template("[B", l, c)?;
    c.extend([
        Call(l.import(Import::XmlDsigValue)),
        Set(2),
        W::StructNewDefault(ty),
        Tee(3),
        Get(2),
        Call(init),
        Get(3),
        NONE,
        NONE,
        W::StructNew(instance(XmlOctets, l)),
        W::Return,
        W::End,
    ]);
    native(class, c);
    c.extend([
        W::I32Const(ds::CACHED_DATA),
        W::I32Const(0),
        Call(l.import(Import::XmlDsigPart)),
        W::RefAsNonNull,
    ]);
    documents::dom::new_document(l, c)?;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    c.extend([
        Set(2),
        Get(1),
        W::ArrayNewDefault(array),
        Set(3),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(4),
        Get(1),
        W::I32GeU,
        W::BrIf(1),
        Get(3),
        cast(array),
        Get(4),
    ]);
    native(class, c);
    c.extend([
        Get(4),
        Call(l.import(Import::XmlDsigCachedNode)),
        Get(2),
        Call(l.dom_node()),
        W::ArraySet(array),
        Get(4),
        W::I32Const(1),
        W::I32Add,
        Set(4),
        W::Br(0),
        W::End,
        W::End,
    ]);
    collections::snapshot_list(l, c, |_, c| {
        c.push(Get(3));
        Ok(())
    })?;
    c.push(W::StructNew(instance(XmlNodeSetImpl, l)));
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32])
}
