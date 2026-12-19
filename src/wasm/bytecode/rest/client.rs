//! Jakarta REST 4 client context, reactive invoker bridges and SSE defaults.
use super::*;
use crate::wasm::bytecode::{concurrent, documents::virtual_call, exceptions};
use W::*;

pub(super) fn emit<R: Read + Seek>(
    owner: &str,
    name: &str,
    desc: &str,
    _id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = super::builtin(owner);
    match (owner, name) {
        ("jakarta/ws/rs/client/ClientRequestContext", "hasProperty") => {
            c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(virtual_call(
                    ty,
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    l,
                )?),
                RefIsNull,
                I32Eqz,
            ]);
        }
        (
            "jakarta/ws/rs/client/ClientRequestContext"
            | "jakarta/ws/rs/client/ClientResponseContext",
            "containsHeaderString",
        ) => {
            c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(l.string_literal(&[b',' as u16]).1),
                LocalGet(2),
                Call(virtual_call(
                    ty,
                    name,
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/util/function/Predicate;)Z",
                    l,
                )?),
            ]);
        }
        ("jakarta/ws/rs/client/CompletionStageRxInvoker", _) => {
            // The erased RxInvoker bridge forwards all reference arguments to
            // the covariant overload, preserving the returned stage identity.
            let Some(params) = desc.strip_suffix("Ljava/lang/Object;") else {
                anyhow::bail!("unexpected reactive invoker bridge {name}{desc}");
            };
            let target = format!("{params}Ljava/util/concurrent/CompletionStage;");
            c.extend((0..=params.matches(';').count() as u32).map(LocalGet));
            c.push(Call(virtual_call(ty, name, &target, l)?));
        }
        ("jakarta/ws/rs/sse/SseEventSource", "close") => {
            let seconds =
                l.object_constant(Builtin::Concurrent(concurrent::Class::TimeUnit), "SECONDS");
            c.extend([
                Call(l.initialize(seconds.owner)),
                LocalGet(0),
                I64Const(5),
                GlobalGet(seconds.index),
                Call(virtual_call(
                    ty,
                    "close",
                    "(JLjava/util/concurrent/TimeUnit;)Z",
                    l,
                )?),
                Drop,
            ]);
        }
        ("jakarta/ws/rs/sse/Sse", "newEvent") => {
            let named = desc.starts_with("(Ljava/lang/String;Ljava/lang/String;");
            let data = if named { 2 } else { 1 };
            for (arg, message) in [
                (data, "Parameter 'data' must not be null."),
                (1, "Parameter 'name' must not be null."),
            ]
            .into_iter()
            .take(data as usize)
            {
                c.extend([LocalGet(arg), RefIsNull, If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    Call(
                        l.string_literal(&message.encode_utf16().collect::<Vec<_>>())
                            .1,
                    ),
                    c,
                );
                c.push(End);
            }
            let builder = super::builtin("jakarta/ws/rs/sse/OutboundSseEvent$Builder");
            let string = l.classes.load_builtin(Builtin::String);
            c.extend([
                LocalGet(0), Call(virtual_call(ty, "newEventBuilder", "()Ljakarta/ws/rs/sse/OutboundSseEvent$Builder;", l)?),
                Call(l.class_mirror(string).1), LocalGet(data),
                Call(virtual_call(builder, "data", "(Ljava/lang/Class;Ljava/lang/Object;)Ljakarta/ws/rs/sse/OutboundSseEvent$Builder;", l)?),
            ]);
            if named {
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        builder,
                        "name",
                        "(Ljava/lang/String;)Ljakarta/ws/rs/sse/OutboundSseEvent$Builder;",
                        l,
                    )?),
                ]);
            }
            c.push(Call(virtual_call(
                builder,
                "build",
                "()Ljakarta/ws/rs/sse/OutboundSseEvent;",
                l,
            )?));
        }
        _ => anyhow::bail!("unsupported REST client method {owner}.{name}{desc}"),
    }
    Ok(vec![])
}
