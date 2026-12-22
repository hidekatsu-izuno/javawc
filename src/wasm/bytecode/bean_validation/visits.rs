//! Jakarta Validation 3.1 §5.7. One map per navigation path, shared only
//! by passes of the same validation call. A declaration owns all elements
//! extracted from it. A cascade instead owns one child map per occurrence.
use super::index::{RESULT, TEMP};
use super::*;

pub(super) const CACHE: u32 = 7;
const PREVIOUS: u32 = RESULT + 1;
pub(super) const SCRATCH: u32 = PREVIOUS + 1;
pub(super) const END: &str = "(Ljava/util/Map;ILjava/util/Set;Ljava/util/Set;)Z";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn ensure<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([W::LocalGet(CACHE), W::RefIsNull, W::If(EMPTY)]);
    custom::metadata::collection(J(C::HashMap), CACHE, l, c)?;
    c.push(W::End);
    Ok(())
}

// Unlike a descriptor id, a site distinguishes identical annotations on
// different members. It is allocated once when emitting the scan body.
fn site(registry: &custom::Registry) -> i32 {
    let n = registry.next_site.get();
    registry.next_site.set(n + 1);
    n
}

pub(super) fn begin<R: Read + Seek>(
    registry: &custom::Registry,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Option<i32>> {
    if !registry.track_visits {
        return Ok(None);
    }
    let id = site(registry);
    c.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::LocalGet(CACHE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(RESULT),
        W::LocalSet(PREVIOUS),
        W::LocalGet(CACHE),
        W::I32Const(id),
        W::Call(l.wrapper_factory(Primitive::Int)),
        W::Call(virtual_call(J(C::Map), "get", GET, l)?),
        W::LocalTee(RESULT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::I32Const(-1), // Cache hit. Skip evaluation and publication.
        W::Br(2),
        W::End,
        W::LocalGet(SCRATCH),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    custom::metadata::collection(J(C::HashSet), SCRATCH, l, c)?;
    c.extend([W::End, W::LocalGet(SCRATCH), W::LocalSet(RESULT), W::End]);
    Ok(Some(id))
}

pub(super) fn end<R: Read + Seek>(id: Option<i32>, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let Some(id) = id else { return Ok(()) };
    let engine = l.builtin_instance(B(Engine));
    let merge = virtual_call_from(engine, B(Engine), "javawcEndVisit", END, l)?;
    c.extend([
        W::I32Const(id),
        W::End,
        W::LocalSet(index::INDEX),
        W::LocalGet(CACHE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(0),
        W::LocalGet(CACHE),
        W::LocalGet(index::INDEX),
        W::LocalGet(PREVIOUS),
        W::LocalGet(RESULT),
        W::Call(merge),
        W::If(EMPTY),
        W::I32Const(1),
        W::LocalSet(sequence_default::FAILED),
        // A nonempty set belongs to the cache and must never be reused.
        W::RefNull(NULL_REF),
        W::LocalSet(SCRATCH),
        W::End,
        W::LocalGet(PREVIOUS),
        W::LocalSet(RESULT),
        W::End,
    ]);
    Ok(())
}

// Emit once per engine. A success publishes only the immutable empty set,
// allowing the next declaration to write into the still-empty scratch set.
pub(super) fn merge<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(4),
        W::Call(virtual_call(J(C::Set), "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::LocalTee(5),
        W::If(EMPTY),
        // A previously reported failure still stops this sequence, even
        // if the destination already contains all of these violations.
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(virtual_call(
            J(C::Set),
            "addAll",
            "(Ljava/util/Collection;)Z",
            l,
        )?),
        W::Drop,
        W::End,
        W::LocalGet(2),
        W::I32Const(0),
        W::I32GeS,
        W::If(EMPTY),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(l.wrapper_factory(Primitive::Int)),
        W::LocalGet(5),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(4),
        W::Else,
        W::Call(static_call(
            0,
            J(C::Collections),
            "emptySet",
            "()Ljava/util/Set;",
            l,
        )?),
        W::End,
        W::Call(virtual_call(J(C::Map), "put", PUT, l)?),
        W::Drop,
        W::End,
        W::LocalGet(5),
    ]);
    Ok(())
}

pub(super) fn child<R: Read + Seek>(
    registry: &custom::Registry,
    layers: &[container::Layer],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use container::Kind::*;
    if !registry.track_visits {
        c.push(W::RefNull(NULL_REF));
        return Ok(());
    }
    let boxed = l.wrapper_factory(Primitive::Int);
    c.extend([
        W::LocalGet(CACHE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::I32Const(site(registry)),
        W::Call(boxed),
    ]);
    for layer in layers {
        match layer.kind {
            Optional => continue,
            Key | Value => c.push(W::LocalGet(layer.key)),
            List | Array | Iterable => c.extend([W::LocalGet(layer.index), W::Call(boxed)]),
            Custom(_, receiver) => {
                field(receiver, extractor::ORDINAL, layer.source, c);
                c.push(W::Call(boxed));
            }
        }
        c.push(W::StructNew(l.builtin_instance(J(C::EntrySnapshot))));
    }
    c.extend([
        W::LocalSet(PREVIOUS),
        W::LocalGet(CACHE),
        W::LocalGet(PREVIOUS),
        W::Call(virtual_call(J(C::Map), "get", GET, l)?),
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    custom::metadata::collection(J(C::HashMap), TEMP, l, c)?;
    c.extend([
        W::LocalGet(CACHE),
        W::LocalGet(PREVIOUS),
        W::LocalGet(TEMP),
        W::Call(virtual_call(J(C::Map), "put", PUT, l)?),
        W::Drop,
        W::End,
        W::LocalGet(TEMP),
        W::End,
    ]);
    Ok(())
}
