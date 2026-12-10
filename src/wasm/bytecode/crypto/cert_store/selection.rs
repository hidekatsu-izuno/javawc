//! Evaluate selectors against the live Collection and return a fresh set.

use super::*;

pub(super) fn select<R: Read + Seek>(
    class: u32,
    crls: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOURCE: u32 = 2;
    const RESULT: u32 = 3;
    const ITERATOR: u32 = 4;
    const VALUE: u32 = 5;
    const ATTEMPT: u32 = 6;
    const ITERATOR_API: Builtin = Builtin::Collections(Collection::Iterator);
    let (element, selector, descriptor) = if crls {
        (Class::Crl, Class::CrlSelector, CRL_MATCH)
    } else {
        (Class::Certificate, Class::CertSelector, CERT_MATCH)
    };
    let element = linker.classes.load_builtin(Builtin::Crypto(element));
    let matches = virtual_call(Builtin::Crypto(selector), "match", descriptor, linker)?;
    let iter = virtual_call(COLLECTION, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR_API, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR_API, "next", OBJECT, linker)?;
    let set_api = Builtin::Collections(Collection::HashSet);
    let (set, init) = collections::constructor(class, set_api, "()V", linker)?;
    let add = virtual_call(set_api, "add", "(Ljava/lang/Object;)Z", linker)?;
    let collision = linker.exception(Builtin::ConcurrentModificationException);
    field(class, 0, 0, code);
    code.extend([W::LocalTee(SOURCE), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(
        Builtin::Crypto(Class::CertStoreError),
        "Collection is null",
        linker,
        code,
    );
    code.extend([W::End, W::Loop(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::StructNewDefault(set),
        W::LocalTee(RESULT),
        W::Call(init),
        W::LocalGet(SOURCE),
        W::Call(iter),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
        W::LocalTee(VALUE),
        W::RefTestNonNull(HeapType::Concrete(element)),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(1),
        W::LocalGet(VALUE),
        W::Call(matches),
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(VALUE),
        W::Call(add),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(VALUE),
        W::RefTestNonNull(HeapType::Concrete(collision)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(ATTEMPT),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(ATTEMPT),
        W::I32Const(10),
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
    fail(
        Builtin::ConcurrentModificationException,
        "Too many ConcurrentModificationExceptions",
        linker,
        code,
    );
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
