//! Jakarta REST extension and container interface default methods.
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;

pub(super) fn emit<R: Read + Seek>(
    owner: &str,
    name: &str,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    match (owner, name) {
        ("jakarta/ws/rs/ext/MessageBodyWriter", "getSize") => c.push(I64Const(-1)),
        (
            "jakarta/ws/rs/ext/InterceptorContext"
            | "jakarta/ws/rs/container/ContainerRequestContext",
            "hasProperty",
        ) => {
            c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(virtual_call_from(
                    id,
                    builtin(owner),
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    l,
                )?),
                RefIsNull,
                I32Eqz,
            ]);
        }
        (
            "jakarta/ws/rs/container/ContainerRequestContext"
            | "jakarta/ws/rs/container/ContainerResponseContext",
            "containsHeaderString",
        ) => {
            // The implementation controls tokenization and evaluation of the predicate.
            c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(l.string_literal(&[b',' as u16]).1),
                LocalGet(2),
                Call(virtual_call_from(
                    id,
                    builtin(owner),
                    "containsHeaderString",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/util/function/Predicate;)Z",
                    l,
                )?),
            ]);
        }
        _ => anyhow::bail!("unknown Jakarta REST interface default {owner}.{name}{desc}"),
    }
    Ok(vec![])
}
