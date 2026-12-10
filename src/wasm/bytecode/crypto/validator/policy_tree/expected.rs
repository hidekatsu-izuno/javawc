//! Expose a policy node's expected identifiers as an unmodifiable Java set.

use super::*;
use crate::wasm::bytecode::streams::Class as Stream;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let as_list = static_call(
        class,
        Builtin::Streams(Stream::Arrays),
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let (set, init) =
        collections::constructor(class, HASH_SET, "(Ljava/util/Collection;)V", linker)?;
    let immutable = static_call(
        class,
        COLLECTIONS,
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    let chars = linker.classes.load("[C")?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    code.extend([W::StructNewDefault(set), W::LocalTee(1), W::LocalGet(1)]);
    field(class, GRAPH, 0, code);
    code.push(W::RefAsNonNull);
    field(class, ID, 0, code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(strings),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::StructNew(linker.runtime_string()),
        W::Call(linker.import(Import::CertificatePolicyExpected)),
        W::Call(as_list),
        W::Call(init),
        W::Call(immutable),
    ]);
    Ok(())
}
